//! Una sola Burbuja abierta por carpeta de datos. La segunda le pasa su enlace a la primera y se cierra.
//!
//! Quién es la primera lo decide un archivo con cerrojo. El recado viaja por una tubería con nombre (Windows) o un
//! socket local (Linux) que solo puede usar la misma persona: los dos lados lo comprueban. El recado no es de fiar:
//! se limita su largo y solo pasa si tiene forma de enlace.
//!
//! Si la segunda es más nueva, espera: la primera le pregunta a la persona si le deja el lugar. Quien espera ya está formado
//! en el cerrojo, y lo que llegue mientras tanto es para la que se quede.
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod canal;

use anyhow::anyhow;
use std::{
    fs::File,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Más largo que cualquier enlace de verdad.
pub const MAX_ENLACE: usize = 2048;
pub const ESQUEMA: &str = "burbuja://";
/// Con el procesador lleno, contestar puede tardar segundos.
const PLAZO: Duration = Duration::from_secs(5);
/// Lo más que se espera a que quien se conectó termine de hablar, y a que recoja su respuesta. Las dos juntas caben en
/// [`PLAZO`]: una que se calla no deja afuera a la siguiente.
const TURNO: Duration = Duration::from_secs(2);
/// Lo más que se espera a que una copia que se está cerrando termine de salir de la sala y de guardar, o a que vuelva a
/// contestar la que ya había contestado. Lo que tarda el motor en el peor caso (3 s de red y 10 de disco), y algo de aire.
const DESPEDIDA: Duration = Duration::from_secs(15);

/// Cada cuánto pregunta quien espera si ya le contestaron, y cada cuánto intenta la primera poner su canal.
const VUELTA: Duration = Duration::from_millis(400);
/// Lo mismo, si nadie contestó o la primera ya se está cerrando.
const PRONTO: Duration = Duration::from_millis(50);
/// Lo que vale un «no»: alcanza a todas las que se abrieron juntas.
const VALE_EL_NO: Duration = Duration::from_secs(3);

pub type Version = [u16; 3];

pub fn mi_version() -> Version {
    let n = |s: &str| s.parse().unwrap_or(0);
    [
        n(env!("CARGO_PKG_VERSION_MAJOR")),
        n(env!("CARGO_PKG_VERSION_MINOR")),
        n(env!("CARGO_PKG_VERSION_PATCH")),
    ]
}

/// Si algo escrito desde fuera tiene forma de enlace de Burbuja. Qué dice y si sirve lo decide el motor.
pub fn parece_enlace(s: &str) -> bool {
    let empieza = s
        .get(..ESQUEMA.len())
        .is_some_and(|p| p.eq_ignore_ascii_case(ESQUEMA));
    empieza
        && s.len() > ESQUEMA.len()
        && s.len() <= MAX_ENLACE
        && s.bytes().all(|b| b.is_ascii_graphic())
}

type Aviso = Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>;

/// Lo que pide otra copia que se abrió.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recado {
    Asomate,
    Enlace(String),
    /// Enseñar la pregunta para quitar Burbuja.
    Quitar,
    /// Es más nueva, y espera a que esta le deje el lugar o le diga que no.
    MasNueva,
}

/// En qué está la primera, para saber qué contestarle a quien llegue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Modo {
    /// Tiene el lugar, pero la ventana o el motor todavía pueden fallar.
    Abriendo,
    Abierta,
    Preguntando,
    /// Desde cuándo se dijo que no.
    SeQueda(Instant),
    Cerrando,
    /// Ya guardó todo: quien atiende el canal lo suelta.
    Fuera,
}

struct Puesto {
    modo: Mutex<Modo>,
    version: Version,
}
impl Puesto {
    fn modo(&self) -> MutexGuard<'_, Modo> {
        self.modo.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// La copia que se queda abierta.
pub struct Primera {
    recados: mpsc::Receiver<Recado>,
    aviso: Aviso,
    puesto: Arc<Puesto>,
    sitio: canal::Sitio,
    /// Atiende el canal, y al terminar lo suelta.
    oye: JoinHandle<()>,
    /// Esperó el lugar de otra copia, y se lo quedó.
    pub relevo: bool,
    /// La persona tenía al frente a la que se lo dejó.
    pub al_frente: bool,
    /// Mientras viva, ninguna otra copia puede ser la primera.
    _cerrojo: File,
}
impl Primera {
    pub fn recado(&self) -> Option<Recado> {
        self.recados.try_recv().ok()
    }
    /// Se llama desde otro hilo cuando llega un recado, para despertar a la ventana.
    pub fn al_llegar(&self, f: impl Fn() + Send + Sync + 'static) {
        let _ = self.aviso.set(Box::new(f));
    }
    /// Ya abrió. Hasta ahora, a quien llegó con algo o de otra versión se le dijo que esperara: si esta fallaba, le tocaba.
    pub fn abierta(&self) {
        let mut modo = self.puesto.modo();
        // La pudieron cerrar antes de que abriera.
        if *modo == Modo::Abriendo {
            *modo = Modo::Abierta;
        }
    }
    /// Ya nadie va a leer recados: a quien traiga uno se le dice que espere, y toma el lugar cuando esta termine. El
    /// cerrojo se queda puesto hasta el final, porque el motor todavía está guardando.
    pub fn cerrar(&self) {
        *self.puesto.modo() = Modo::Cerrando;
    }
    /// La persona no quiso pasar a la nueva, que con esto termina.
    pub fn quedarse(&self) {
        let mut modo = self.puesto.modo();
        // Si ya se está cerrando, el lugar es de la nueva.
        if *modo != Modo::Cerrando {
            *modo = Modo::SeQueda(Instant::now());
        }
    }
}
impl Drop for Primera {
    /// El canal se suelta antes que el cerrojo: quien tome el lugar los encuentra libres a los dos.
    fn drop(&mut self) {
        *self.puesto.modo() = Modo::Fuera;
        let hasta = Instant::now() + TURNO;
        while !self.oye.is_finished() && Instant::now() < hasta {
            // Está esperando a que alguien se conecte.
            let _ = canal::conectar(&self.sitio);
            thread::sleep(Duration::from_millis(5));
        }
    }
}

pub enum Copia {
    Primera(Primera),
    /// Ya había una abierta y recibió el recado.
    Entregado,
}

fn cerrojo(datos: &Path) -> std::io::Result<File> {
    let mut o = File::options();
    o.create(true).truncate(false).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(datos.join("abierta.cerrojo"))
}

/// Se forma para tomar el lugar, que llega por el canal. El sistema lo da en orden y en cuanto queda libre: no se lo gana quien
/// solo pasa a mirar cada tanto, como las copias hasta la 0.1.2.
fn formarse(cerrojo: File) -> std::io::Result<mpsc::Receiver<std::io::Result<File>>> {
    let (manda, turno) = mpsc::channel();
    if cerrojo.try_lock().is_ok() {
        let _ = manda.send(Ok(cerrojo));
        return Ok(turno);
    }
    let (avisa, ya) = mpsc::channel();
    let espera = move || {
        let _ = avisa.send(());
        // Si para cuando le toca ya nadie lo espera, se suelta aquí mismo.
        manda.send(cerrojo.lock().map(|()| cerrojo)).is_ok()
    };
    thread::Builder::new().name("turno".into()).spawn(espera)?;
    // Formado antes de que la otra sepa que está aquí: puede soltar el lugar enseguida.
    let _ = ya.recv();
    Ok(turno)
}

/// El lugar de la primera copia, sin ventana ni recados. Nada si ya hay una abierta. Vale mientras viva el archivo.
pub fn a_solas(datos: &Path) -> std::io::Result<Option<File>> {
    let cerrojo = cerrojo(datos)?;
    match cerrojo.try_lock() {
        Ok(()) => Ok(Some(cerrojo)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Si hay una que ya abrió. De paso, se asoma.
pub fn contesta(datos: &Path) -> bool {
    let r = canal::entregar(&canal::sitio(datos), &empacar(mi_version(), None));
    matches!(r, Ok((RECIBIDO, _)))
}

/// Decide si esta copia es la primera; si no, entrega `enlace` (o la pide al frente). Si la otra se está cerrando, espera
/// y toma su lugar; si es más vieja, espera también a que la persona conteste.
pub fn abrir(datos: &Path, enlace: Option<&str>) -> anyhow::Result<Copia> {
    abrir_como(datos, enlace, mi_version())
}
/// Lo mismo, y el recado es que se enseñe la pregunta para quitar Burbuja.
pub fn abrir_para_quitar(datos: &Path) -> anyhow::Result<Copia> {
    tomar_o_entregar(datos, &empacar_quitar(mi_version()), mi_version())
}

fn abrir_como(datos: &Path, enlace: Option<&str>, version: Version) -> anyhow::Result<Copia> {
    tomar_o_entregar(datos, &empacar(version, enlace), version)
}

fn tomar_o_entregar(datos: &Path, recado: &[u8], version: Version) -> anyhow::Result<Copia> {
    let turno = formarse(cerrojo(datos)?)?;
    let sitio = canal::sitio(datos);
    // El proceso de la que dijo que se espere, y si ya se asomó.
    let (mut vieja, mut asomada) = (None, false);
    let (mut cierra, mut al_frente) = (false, false);
    // La primera pudo terminar justo ahora, o apenas está poniendo su canal: se insiste.
    let (mut pausa, mut hasta) = (Duration::ZERO, Instant::now() + PLAZO);
    let cerrojo = loop {
        let vuelta = Instant::now() + pausa;
        let mio = loop {
            // El clic en «Cerrar y pasar» puede traerla al frente, y enseguida la esconde: se mira seguido.
            al_frente |= vieja.is_some_and(canal::al_frente);
            match turno.recv_timeout(Duration::from_millis(15)) {
                Err(_) if Instant::now() < vuelta => {}
                r => break r.ok(),
            }
        };
        if let Some(mio) = mio {
            break mio?;
        }
        pausa = PRONTO;
        match canal::entregar(&sitio, recado) {
            Ok((RECIBIDO, _)) => return Ok(Copia::Entregado),
            Ok((ESPERA, quien)) => {
                // Para que se vea la pregunta por la que se está esperando.
                if !asomada {
                    asomada = matches!(canal::entregar(&sitio, &asomate()), Ok((RECIBIDO, _)));
                }
                (vieja, cierra, al_frente) = (Some(quien), false, false);
                (pausa, hasta) = (VUELTA, Instant::now() + VUELTA + DESPEDIDA);
            }
            Ok(_) if !cierra => (cierra, hasta) = (true, Instant::now() + DESPEDIDA),
            _ if Instant::now() < hasta => {}
            r => {
                // Mientras no le contestaban le pudo tocar el lugar.
                if let Ok(mio) = turno.try_recv() {
                    break mio?;
                }
                let e = r.err();
                return Err(e.unwrap_or(anyhow!("la otra copia no termina de cerrar")));
            }
        }
    };
    let (manda, recados) = mpsc::channel();
    let aviso = Aviso::default();
    let puesto = Arc::new(Puesto {
        modo: Mutex::new(Modo::Abriendo),
        version,
    });
    let oye = {
        let (sitio, puesto, aviso) = (sitio.clone(), puesto.clone(), aviso.clone());
        thread::Builder::new()
            .name("recados".into())
            .spawn(move || oir(&sitio, &puesto, &aviso, &manda))?
    };
    Ok(Copia::Primera(Primera {
        recados,
        aviso,
        puesto,
        sitio,
        oye,
        // Si le hubieran dicho que no, ya habría terminado: tiene el lugar porque se lo dejaron, o porque la otra no pudo abrir.
        relevo: vieja.is_some(),
        al_frente,
        _cerrojo: cerrojo,
    }))
}

/// Recibe a las copias que se abran después. Sin canal la app sirve igual; solo se pierde el pasar enlaces entre copias.
fn oir(sitio: &canal::Sitio, puesto: &Puesto, aviso: &Aviso, manda: &mpsc::Sender<Recado>) {
    let desde = Instant::now();
    let mut tarda = false;
    // Hasta la 0.1.2, la que deja el lugar suelta el cerrojo al cerrarse, pero el canal hasta que muere su proceso.
    let oido = loop {
        match canal::Oido::nuevo(sitio) {
            Ok(oido) => break oido,
            Err(_) if *puesto.modo() == Modo::Fuera => return,
            Err(e) if !tarda => {
                tarda = true;
                tracing::warn!("todavía no se pueden recibir enlaces de otra copia: {e:#}");
            }
            Err(_) => {}
        }
        thread::sleep(VUELTA);
    };
    if tarda {
        let ms = desde.elapsed().as_millis();
        tracing::info!("ya se pueden recibir enlaces de otra copia, a los {ms} ms");
    }
    while let Ok(llega) = oido.siguiente(puesto) {
        if *puesto.modo() == Modo::Fuera {
            return;
        }
        let Some(recado) = llega else { continue };
        if manda.send(recado).is_err() {
            return;
        }
        if let Some(f) = aviso.get() {
            f();
        }
    }
}

/// El mismo para todas las copias que comparten carpeta, y distinto entre carpetas.
fn nombre_de(datos: &Path) -> String {
    let p = datos.canonicalize().unwrap_or_else(|_| datos.into());
    let texto = p.to_string_lossy();
    let texto = if cfg!(windows) {
        texto.to_lowercase()
    } else {
        texto.into_owned()
    };
    // FNV-1a de 64 bits: basta para no chocar por accidente; la seguridad no depende de este nombre.
    let h = texto.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    });
    format!("burbuja-{h:016x}")
}

// Lo que manda la segunda: su versión en tres números de dos bytes, el largo del enlace en dos y el enlace. Largo cero es
// «asómate», y uno más que el de cualquier enlace es «quitar». Se contesta con un byte.

const PIDE_QUITAR: u16 = MAX_ENLACE as u16 + 1;

const RECIBIDO: u8 = 1;
const CERRANDO: u8 = 2;
/// Todavía no abre, o se le está preguntando a la persona si pasa a la nueva: vuelve a decirlo en un momento.
const ESPERA: u8 = 3;

/// Qué se contesta a quien llega, y qué recado llega a la ventana.
fn acusar(llega: Option<(Version, Recado)>, puesto: &Puesto) -> (Option<u8>, Option<Recado>) {
    let Some((version, recado)) = llega else {
        return (None, None);
    };
    let (mas_nueva, trae) = (version > puesto.version, recado != Recado::Asomate);
    let mut modo = puesto.modo();
    match *modo {
        Modo::Cerrando | Modo::Fuera => (Some(CERRANDO), None),
        // Si esta falla, le toca a otra versión, o a la que trae algo. A la que es igual no le serviría de nada esperar.
        Modo::Abriendo if trae || version != puesto.version => (Some(ESPERA), None),
        // Lo que traiga es para la que se quede. Asomarse sí, que aquí está la pregunta.
        Modo::Preguntando if trae || mas_nueva => (Some(ESPERA), None),
        _ if !mas_nueva => (Some(RECIBIDO), Some(recado)),
        Modo::SeQueda(desde) if desde.elapsed() < VALE_EL_NO => (
            Some(RECIBIDO),
            Some(recado).filter(|r| *r != Recado::Asomate),
        ),
        _ => {
            *modo = Modo::Preguntando;
            (Some(ESPERA), Some(Recado::MasNueva))
        }
    }
}

fn empacar(version: Version, enlace: Option<&str>) -> Vec<u8> {
    let texto = enlace.filter(|e| parece_enlace(e)).unwrap_or_default();
    let mut v = cabeza(version, texto.len() as u16);
    v.extend_from_slice(texto.as_bytes());
    v
}
/// Sin versión: así ninguna cree que llegó una más nueva.
fn asomate() -> Vec<u8> {
    empacar([0; 3], None)
}
fn empacar_quitar(version: Version) -> Vec<u8> {
    cabeza(version, PIDE_QUITAR)
}
fn cabeza(version: Version, largo: u16) -> Vec<u8> {
    let numeros = version.into_iter().chain([largo]);
    numeros.flat_map(u16::to_le_bytes).collect()
}

/// Lee un recado con `leer`, que llena justo lo que se le pide. `None` si no era un recado bien hecho.
fn desempacar(mut leer: impl FnMut(&mut [u8]) -> std::io::Result<()>) -> Option<(Version, Recado)> {
    let mut numero = || {
        let mut n = [0u8; 2];
        leer(&mut n).ok().map(|()| u16::from_le_bytes(n))
    };
    let version = [numero()?, numero()?, numero()?];
    let largo = match numero()? {
        0 => return Some((version, Recado::Asomate)),
        PIDE_QUITAR => return Some((version, Recado::Quitar)),
        n => n as usize,
    };
    if largo > MAX_ENLACE {
        return None;
    }
    let mut v = vec![0u8; largo];
    leer(&mut v).ok()?;
    String::from_utf8(v)
        .ok()
        .filter(|s| parece_enlace(s))
        .map(|s| (version, Recado::Enlace(s)))
}

#[cfg(test)]
mod pruebas;
