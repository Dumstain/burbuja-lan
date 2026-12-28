//! Una sola Burbuja abierta por carpeta de datos. La segunda le pasa su enlace a la primera y se cierra.
//!
//! Quién es la primera lo decide un archivo con cerrojo. El recado viaja por una tubería con nombre (Windows) o un
//! socket local (Linux) que solo puede usar la misma persona: los dos lados lo comprueban. El recado no es de fiar:
//! se limita su largo y solo pasa si tiene forma de enlace.
//!
//! Si la segunda es más nueva, espera: la primera le pregunta a la persona si le deja el lugar.
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod canal;

use anyhow::anyhow;
use std::{
    fs::File,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc},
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

/// Cada cuánto pregunta la nueva si ya le contestaron.
const VUELTA: Duration = Duration::from_millis(400);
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
    Abierta,
    Preguntando,
    /// Desde cuándo se dijo que no.
    SeQueda(Instant),
    Cerrando,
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
    /// Una copia más vieja le dejó el lugar.
    pub relevo: bool,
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

/// `true` si el lugar quedó para quien lo pide.
fn tomar(cerrojo: &File) -> std::io::Result<bool> {
    match cerrojo.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// El lugar de la primera copia, sin ventana ni recados. Nada si ya hay una abierta. Vale mientras viva el archivo.
pub fn a_solas(datos: &Path) -> std::io::Result<Option<File>> {
    let cerrojo = cerrojo(datos)?;
    Ok(tomar(&cerrojo)?.then_some(cerrojo))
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
    let cerrojo = cerrojo(datos)?;
    let sitio = canal::sitio(datos);
    let (mut pregunto, mut cierra, mut hasta) = (false, false, None);
    while !tomar(&cerrojo)? {
        match canal::entregar(&sitio, recado, PLAZO) {
            Ok(RECIBIDO) => return Ok(Copia::Entregado),
            Ok(ESPERA) => {
                (pregunto, hasta) = (true, None);
                std::thread::sleep(VUELTA);
            }
            // Pudo terminar justo ahora, sin alcanzar a contestar.
            Err(e) if !pregunto && !cierra => {
                if tomar(&cerrojo)? {
                    break;
                }
                return Err(e);
            }
            // Se está cerrando, o esta vez no contestó: entre tantas vueltas, una puede fallar.
            r => {
                cierra |= r.is_ok();
                if Instant::now() >= *hasta.get_or_insert_with(|| Instant::now() + DESPEDIDA) {
                    return Err(r
                        .err()
                        .unwrap_or(anyhow!("la otra copia no termina de cerrar")));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    let (manda, recados) = mpsc::channel();
    let aviso = Aviso::default();
    let puesto = Arc::new(Puesto {
        modo: Mutex::new(Modo::Abierta),
        version,
    });
    // Sin canal la app sirve igual; solo se pierde el pasar enlaces entre copias.
    match canal::Oido::nuevo(&sitio) {
        Ok(oido) => {
            let (aviso, puesto) = (aviso.clone(), puesto.clone());
            std::thread::Builder::new()
                .name("recados".into())
                .spawn(move || {
                    while let Ok(r) = oido.siguiente(&puesto) {
                        let Some(recado) = r else { continue };
                        if manda.send(recado).is_err() {
                            return;
                        }
                        if let Some(f) = aviso.get() {
                            f();
                        }
                    }
                })?;
        }
        Err(e) => tracing::warn!("no se pueden recibir enlaces de otra copia: {e:#}"),
    }
    Ok(Copia::Primera(Primera {
        recados,
        aviso,
        puesto,
        // Si le hubieran dicho que no, ya habría terminado: la que preguntó y tiene el lugar, lo tiene porque se lo dejaron.
        relevo: pregunto,
        _cerrojo: cerrojo,
    }))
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
/// Se le está preguntando a la persona si pasa a la nueva: vuelve a decirlo en un momento.
const ESPERA: u8 = 3;

/// Qué se contesta a quien llega, y qué recado llega a la ventana.
fn acusar(llega: Option<(Version, Recado)>, puesto: &Puesto) -> (Option<u8>, Option<Recado>) {
    let Some((version, recado)) = llega else {
        return (None, None);
    };
    let mut modo = puesto.modo();
    match *modo {
        Modo::Cerrando => (Some(CERRANDO), None),
        _ if version <= puesto.version => (Some(RECIBIDO), Some(recado)),
        Modo::Preguntando => (Some(ESPERA), None),
        Modo::SeQueda(desde) if desde.elapsed() < VALE_EL_NO => (
            Some(RECIBIDO),
            Some(recado).filter(|r| *r != Recado::Asomate),
        ),
        Modo::Abierta | Modo::SeQueda(_) => {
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
mod pruebas {
    use super::*;

    fn espera(p: &Primera) -> Option<Recado> {
        let hasta = Instant::now() + Duration::from_secs(4);
        while Instant::now() < hasta {
            if let Some(r) = p.recado() {
                return Some(r);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn solo_pasan_enlaces() {
        for bueno in ["burbuja://sala/abc", "BURBUJA://amigo/x?y=1"] {
            assert!(parece_enlace(bueno), "{bueno}");
        }
        let largo = format!("burbuja://{}", "a".repeat(MAX_ENLACE));
        for malo in [
            "",
            "burbuja://",
            "burbuja:/a",
            "http://burbuja://x",
            "burbuja://a b",
            "burbuja://a\n",
            "burbuja://ñ",
            "bürbuja://a",
            "--adaptador",
            &largo,
        ] {
            assert!(!parece_enlace(malo), "{malo}");
        }
    }

    #[test]
    fn un_recado_mal_hecho_se_tira() {
        let leer = |v: Vec<u8>| {
            let mut v = std::collections::VecDeque::from(v);
            desempacar(move |b| {
                for x in b {
                    *x = v.pop_front().ok_or(std::io::ErrorKind::UnexpectedEof)?;
                }
                Ok(())
            })
        };
        let v = [1, 2, 300];
        assert_eq!(
            leer(empacar(v, Some("burbuja://a"))),
            Some((v, Recado::Enlace("burbuja://a".into())))
        );
        let asomate = Some((v, Recado::Asomate));
        assert_eq!(leer(empacar(v, None)), asomate);
        // Un enlace no puede pedir otra cosa que abrirse.
        for raro in ["calc.exe", "--quitar", "\u{ffff}"] {
            assert_eq!(leer(empacar(v, Some(raro))), asomate);
        }
        assert_eq!(leer(empacar_quitar(v)), Some((v, Recado::Quitar)));
        assert_eq!(leer(vec![]), None);
        assert_eq!(leer(vec![5]), None);
        assert_eq!(leer(vec![0xff; 5000]), None);
        let con = |resto: &[u8]| leer([&[0; 6], resto].concat());
        assert_eq!(con(&[0, 0]), Some(([0; 3], Recado::Asomate)));
        assert_eq!(con(&[0]), None);
        assert_eq!(con(&[5, 0, b'a']), None);
        assert_eq!(con(b"\x0b\0burbuja//:a"), None);
        assert_eq!(con(&[&[11, 0][..], &[0xff; 11]].concat()), None);
    }

    #[test]
    fn la_segunda_copia_entrega_y_la_primera_recibe() {
        let datos = crate::sistema::carpeta_de_prueba("unica");
        let Copia::Primera(p) = abrir(&datos, None).unwrap() else {
            panic!("debía ser la primera")
        };
        let (manda, avisos) = mpsc::channel();
        p.al_llegar(move || manda.send(()).unwrap_or_default());
        for enlace in [
            Some("burbuja://sala/uno"),
            None,
            Some("burbuja://amigo/dos"),
        ] {
            assert!(matches!(abrir(&datos, enlace).unwrap(), Copia::Entregado));
            let recado = enlace.map_or(Recado::Asomate, |e| Recado::Enlace(e.into()));
            assert_eq!(espera(&p), Some(recado));
            avisos
                .recv_timeout(Duration::from_secs(2))
                .expect("no despertó a la ventana");
        }
        assert!(matches!(
            abrir_para_quitar(&datos).unwrap(),
            Copia::Entregado
        ));
        assert_eq!(espera(&p), Some(Recado::Quitar));
        // Otra carpeta es otra Burbuja.
        let otra = crate::sistema::carpeta_de_prueba("unica-otra");
        assert!(matches!(abrir(&otra, None).unwrap(), Copia::Primera(_)));
        // Al cerrarse la primera, la siguiente toma su lugar.
        drop(p);
        assert!(matches!(abrir(&datos, None).unwrap(), Copia::Primera(_)));
    }

    #[test]
    fn quien_se_conecta_y_calla_no_traba_a_los_demas() {
        let datos = crate::sistema::carpeta_de_prueba("unica-callado");
        let Copia::Primera(p) = abrir(&datos, None).unwrap() else {
            panic!()
        };
        let sitio = canal::sitio(&datos);
        let callado = canal::conectar(&sitio, PLAZO).unwrap();
        assert!(matches!(
            abrir(&datos, Some("burbuja://sala/x")).unwrap(),
            Copia::Entregado
        ));
        assert_eq!(espera(&p), Some(Recado::Enlace("burbuja://sala/x".into())));
        drop(callado);
        // Y la basura no llega a la app ni tira el hilo.
        assert!(canal::entregar(&sitio, &[0xff; 600], PLAZO).is_err());
        assert!(matches!(abrir(&datos, None).unwrap(), Copia::Entregado));
        assert_eq!(espera(&p), Some(Recado::Asomate));
    }

    /// Cerrar tarda hasta unos segundos: quien toque un enlace en ese rato no puede quedarse sin nada.
    #[test]
    fn quien_llega_mientras_se_cierra_espera_y_toma_el_lugar() {
        let datos = crate::sistema::carpeta_de_prueba("unica-cierra");
        let Copia::Primera(p) = abrir(&datos, None).unwrap() else {
            panic!()
        };
        p.cerrar();
        let suya = datos.clone();
        let segunda = std::thread::spawn(move || abrir(&suya, Some("burbuja://sala/x")));
        std::thread::sleep(Duration::from_millis(400));
        assert!(!segunda.is_finished(), "no esperó a que terminara");
        // Lo que nadie va a leer no se da por entregado.
        assert_eq!(p.recado(), None);
        drop(p);
        let r = segunda.join().unwrap().unwrap();
        // De la misma versión: no hay copia que cambiar.
        assert!(matches!(r, Copia::Primera(p) if !p.relevo));
    }

    /// Abre una copia de esa versión en otro hilo, como si fuera otro programa.
    fn abre(
        datos: &Path,
        version: Version,
        enlace: Option<&'static str>,
    ) -> std::thread::JoinHandle<Copia> {
        let datos = datos.to_owned();
        std::thread::spawn(move || abrir_como(&datos, enlace, version).unwrap())
    }

    #[test]
    fn una_mas_nueva_espera_a_que_le_dejen_el_lugar_y_sigue_sola() {
        let datos = crate::sistema::carpeta_de_prueba("unica-nueva");
        let Copia::Primera(p) = abrir_como(&datos, None, [0, 9, 0]).unwrap() else {
            panic!()
        };
        // Una más vieja solo se asoma.
        assert!(matches!(
            abrir_como(&datos, None, [0, 8, 7]).unwrap(),
            Copia::Entregado
        ));
        assert_eq!(espera(&p), Some(Recado::Asomate));
        let nueva = abre(&datos, [0, 10, 0], Some("burbuja://sala/x"));
        assert_eq!(espera(&p), Some(Recado::MasNueva));
        std::thread::sleep(3 * VUELTA);
        // Aunque insista, se pregunta una vez, y su enlace lo abre ella si se queda.
        assert!(!nueva.is_finished() && p.recado().is_none());
        p.cerrar();
        std::thread::sleep(2 * VUELTA);
        assert!(!nueva.is_finished(), "la vieja todavía está guardando");
        drop(p);
        assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
    }

    /// Sin una burbuja abierta, la vieja se cierra completa entre una pregunta y otra: la nueva no alcanza a oír que se está cerrando.
    #[test]
    fn a_la_nueva_le_dejan_el_lugar_aunque_la_vieja_se_cierre_de_golpe() {
        let datos = crate::sistema::carpeta_de_prueba("unica-golpe");
        let Copia::Primera(p) = abrir_como(&datos, None, [0, 9, 0]).unwrap() else {
            panic!()
        };
        let nueva = abre(&datos, [0, 10, 0], None);
        assert_eq!(espera(&p), Some(Recado::MasNueva));
        p.cerrar();
        drop(p);
        assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
    }

    #[test]
    fn si_se_queda_la_vieja_las_nuevas_terminan_y_su_enlace_no_se_pierde() {
        let datos = crate::sistema::carpeta_de_prueba("unica-se-queda");
        let Copia::Primera(p) = abrir_como(&datos, None, [0, 9, 0]).unwrap() else {
            panic!()
        };
        let dos = [None, Some("burbuja://sala/x")].map(|e| abre(&datos, [1, 0, 0], e));
        assert_eq!(espera(&p), Some(Recado::MasNueva));
        std::thread::sleep(2 * VUELTA);
        p.quedarse();
        for nueva in dos {
            assert!(matches!(nueva.join().unwrap(), Copia::Entregado));
        }
        assert_eq!(espera(&p), Some(Recado::Enlace("burbuja://sala/x".into())));
        assert_eq!(p.recado(), None);
        // Más tarde se vuelve a preguntar.
        *p.puesto.modo() = Modo::SeQueda(Instant::now() - VALE_EL_NO);
        let otra = abre(&datos, [1, 0, 0], None);
        assert_eq!(espera(&p), Some(Recado::MasNueva));
        p.quedarse();
        otra.join().unwrap();
    }

    /// Cerró la vieja con la pregunta puesta: un «no» que llegue tarde no despide a la nueva.
    #[test]
    fn decir_que_no_al_cerrar_no_deja_a_la_persona_sin_ninguna() {
        let datos = crate::sistema::carpeta_de_prueba("unica-x");
        let Copia::Primera(p) = abrir_como(&datos, None, [0, 9, 0]).unwrap() else {
            panic!()
        };
        let nueva = abre(&datos, [0, 10, 0], None);
        assert_eq!(espera(&p), Some(Recado::MasNueva));
        p.cerrar();
        p.quedarse();
        std::thread::sleep(2 * VUELTA);
        drop(p);
        assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
    }

    #[test]
    fn a_la_nueva_no_la_despide_una_vuelta_sin_respuesta() {
        let datos = crate::sistema::carpeta_de_prueba("unica-falla");
        let lugar = a_solas(&datos).unwrap().unwrap();
        let sitio = canal::sitio(&datos);
        let puesto = Puesto {
            modo: Mutex::new(Modo::Abierta),
            version: [0, 9, 0],
        };
        let oido = canal::Oido::nuevo(&sitio).unwrap();
        let nueva = abre(&datos, [0, 10, 0], None);
        let r = oido.siguiente(&puesto).unwrap();
        assert_eq!(r, Some(Recado::MasNueva));
        drop(oido);
        // Se conecta, y la cuelgan sin contestarle.
        let mudo = canal::Oido::nuevo(&sitio).unwrap();
        std::thread::sleep(2 * VUELTA);
        drop(mudo);
        std::thread::sleep(VUELTA);
        assert!(!nueva.is_finished(), "se rindió a la primera");
        // Vuelve a contestar, y esta vez que se cierra.
        let oido = canal::Oido::nuevo(&sitio).unwrap();
        *puesto.modo() = Modo::Cerrando;
        assert_eq!(oido.siguiente(&puesto).unwrap(), None);
        drop((oido, lugar));
        assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
    }

    #[test]
    fn a_solas_no_convive_con_otra_copia() {
        let datos = crate::sistema::carpeta_de_prueba("unica-solas");
        let Copia::Primera(p) = abrir(&datos, None).unwrap() else {
            panic!()
        };
        assert!(a_solas(&datos).unwrap().is_none());
        // Preguntar no molesta a la que está abierta.
        assert_eq!(p.recado(), None);
        drop(p);
        let sola = a_solas(&datos).unwrap();
        assert!(sola.is_some() && a_solas(&datos).unwrap().is_none());
    }
}
