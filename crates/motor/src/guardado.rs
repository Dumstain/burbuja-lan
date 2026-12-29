//! Lo que se recuerda entre arranques: un archivo JSON por tema, con número de versión.
use crate::secreto;
use anyhow::Context;
use comun::{
    Id,
    api::{Ajustes, Foto, Hora},
};
use red::Llave;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

const VERSION: u32 = 1;
const TOPE: u64 = 16 << 20;
/// Lo que se espera a quien tenga tomado un archivo: un antivirus o una copia de seguridad lo sueltan enseguida.
const INTENTOS: u32 = 10;
const ENTRE_INTENTOS: Duration = Duration::from_millis(100);
/// Lo que no se pudo guardar se vuelve a intentar cada tanto, aunque nadie cambie nada.
const OTRA_VEZ: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Perfil {
    pub nombre: String,
    pub foto: Foto,
    pub nacido: bool,
    /// Sube con cada cambio de nombre o foto.
    pub edicion: u64,
    /// Calcular el número cuesta décimas de segundo; va con la llave de la que salió.
    pub numero: Option<(Id, String)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct AmigoGuardado {
    pub id: Id,
    pub nombre: String,
    #[serde(default)]
    pub foto: Foto,
    #[serde(default)]
    pub visto: Option<Hora>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Pendientes {
    pub recibidas: Vec<RecibidaGuardada>,
    pub enviadas: Vec<EnviadaGuardada>,
    /// A quienes dije que no: siguen insistiendo solos y no deben volver a aparecer.
    pub rechazadas: Vec<(Id, Hora)>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecibidaGuardada {
    pub de: Id,
    pub nombre: String,
    pub foto: Foto,
    pub cuando: Hora,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct EnviadaGuardada {
    pub clave: String,
    /// Falta mientras no se sepa de quién es el número.
    pub de: Option<Id>,
    pub cuando: Hora,
    #[serde(default)]
    pub entregada: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct JuegosGuardados {
    pub juegos: Vec<JuegoGuardado>,
    /// Los de tienda que la persona quitó de la lista: no vuelven al buscar.
    pub olvidados: HashSet<String>,
    /// Con cuál de mis juegos jugué el que propuso alguien o puso una cápsula, por la esencia de su nombre.
    pub elegidos: BTreeMap<String, String>,
    /// Qué programa autorizó la persona para cada cápsula.
    pub programas: BTreeMap<String, ProgramaAutorizado>,
    /// El archivo del juego que se juega en cada emulador, por el nombre del emulador. Su ruta no sale de esta PC.
    pub archivos: BTreeMap<String, PathBuf>,
}
impl JuegosGuardados {
    /// Con tope: el nombre lo pone quien propone el juego. Olvidar uno solo hace que se vuelva a preguntar cuál es.
    pub fn elegir(&mut self, cual: String, mio: String) {
        const TOPE: usize = 500;
        while self.elegidos.len() >= TOPE && !self.elegidos.contains_key(&cual) {
            self.elegidos.pop_first();
        }
        self.elegidos.insert(cual, mio);
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct JuegoGuardado {
    pub juego: juegos::Juego,
    pub usado: Option<Hora>,
    pub imagen: Option<PathBuf>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ProgramaAutorizado {
    /// El sí vale para este programa de la cápsula, no para su nombre ni su versión: otro podría armar una orden distinta.
    #[serde(default)]
    pub huella: String,
    pub ruta: PathBuf,
}

/// Todo lo que había en la carpeta.
pub(crate) struct Recuerdos {
    pub llave: Llave,
    pub perfil: Perfil,
    pub amigos: Vec<AmigoGuardado>,
    pub pendientes: Pendientes,
    /// Los números de amigos y solicitudes, cada uno con la llave de la que salió.
    pub numeros: BTreeMap<Id, String>,
    pub juegos: JuegosGuardados,
    pub ajustes: Ajustes,
}

impl Recuerdos {
    /// Lo que se lee y no se entiende se aparta y empieza de nuevo, menos la llave. Lo que no se deja leer es un error: el
    /// archivo puede estar bien, y seguir sin él acabaría escribiéndole encima.
    pub fn leer(datos: &Path) -> anyhow::Result<Self> {
        Ok(Recuerdos {
            llave: secreto::llave(&datos.join("llave"))?,
            perfil: leer(datos, "perfil")?,
            amigos: leer(datos, "amigos")?,
            pendientes: leer(datos, "pendientes")?,
            numeros: leer(datos, "numeros")?,
            juegos: leer(datos, "juegos")?,
            ajustes: leer(datos, "ajustes")?,
        })
    }
}

#[derive(Serialize)]
struct Sobre<'a, T> {
    version: u32,
    datos: &'a T,
}
#[derive(Deserialize)]
struct SobreLeido<T> {
    version: u32,
    datos: T,
}

fn leer<T: DeserializeOwned + Default>(datos: &Path, tema: &str) -> anyhow::Result<T> {
    let ruta = datos.join(format!("{tema}.json"));
    let motivo = match con_paciencia(|| leer_acotado(&ruta, TOPE)) {
        Ok(b) => match serde_json::from_slice::<SobreLeido<T>>(&b) {
            Ok(s) if s.version == VERSION => return Ok(s.datos),
            Ok(_) => "es de otra versión".to_string(),
            Err(e) => e.to_string(),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(e) if del_sistema(&e) => return Err(e).with_context(|| tomado(&ruta)),
        Err(e) => e.to_string(),
    };
    tracing::warn!("{tema}.json no se entiende y se aparta: {motivo}");
    con_paciencia(|| fs::rename(&ruta, sin_usar(datos, tema))).with_context(|| tomado(&ruta))?;
    Ok(T::default())
}

/// Un nombre libre: lo que se apartó antes no se pisa.
fn sin_usar(datos: &Path, tema: &str) -> PathBuf {
    let primero = datos.join(format!("{tema}.json.roto"));
    let otros = (2u32..).map(|n| datos.join(format!("{tema}.json.roto-{n}")));
    std::iter::once(primero.clone())
        .chain(otros)
        .find(|r| !r.exists())
        .unwrap_or(primero)
}

fn tomado(ruta: &Path) -> String {
    format!(
        "No se puede leer {0}. Quizá otro programa lo tiene abierto: espera un momento y vuelve a abrir Burbuja. No se cambió nada.\n{0} can't be read. Another program may be using it: wait a moment and open Burbuja again. Nothing was changed.",
        ruta.display()
    )
}

/// Lo dijo el sistema, no el contenido.
fn del_sistema(e: &io::Error) -> bool {
    e.raw_os_error().is_some()
}

pub(crate) fn con_paciencia<T>(mut hacer: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut faltan = INTENTOS;
    loop {
        match hacer() {
            Err(e) if faltan > 0 && del_sistema(&e) && e.kind() != io::ErrorKind::NotFound => {
                faltan -= 1;
                thread::sleep(ENTRE_INTENTOS);
            }
            r => return r,
        }
    }
}

/// La crea si falta. En Linux solo la persona puede entrar; en Windows ya es así dentro de su perfil.
pub(crate) fn crear_carpeta(ruta: &Path) -> io::Result<()> {
    let mut c = fs::DirBuilder::new();
    c.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut c, 0o700);
    c.create(ruta)
}

pub(crate) fn leer_acotado(ruta: &Path, tope: u64) -> io::Result<Vec<u8>> {
    let mut v = vec![];
    File::open(ruta)?.take(tope + 1).read_to_end(&mut v)?;
    if v.len() as u64 > tope {
        Err(io::Error::other("demasiado grande"))
    } else {
        Ok(v)
    }
}

/// Queda lo de antes o lo nuevo, nunca la mitad: se escribe aparte, se fuerza al disco y se renombra.
pub(crate) fn escribir(ruta: &Path, datos: &[u8]) -> io::Result<()> {
    let aparte = ruta.with_extension("nuevo");
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&aparte)?;
    f.write_all(datos)?;
    f.sync_all()?;
    drop(f);
    // Un antivirus puede tener agarrado el archivo un instante.
    let mut r = fs::rename(&aparte, ruta);
    for _ in 0..5 {
        if r.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(40));
        r = fs::rename(&aparte, ruta);
    }
    r
}

enum Encargo {
    Escribir(&'static str, Vec<u8>),
    Listo(mpsc::Sender<()>),
}

/// Los temas pedidos que todavía no están en el disco, y cuántas veces se pidió cada uno desde entonces.
type Deudas = Arc<Mutex<BTreeMap<&'static str, usize>>>;

fn abrir(deudas: &Deudas) -> MutexGuard<'_, BTreeMap<&'static str, usize>> {
    deudas.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Un hilo que escribe en orden, para que el cerebro nunca espere al disco. Lo que falla no se olvida: se sigue intentando.
#[derive(Clone)]
pub(crate) struct Escritor {
    encargos: mpsc::Sender<Encargo>,
    deudas: Deudas,
}

impl Escritor {
    /// `avisa`: si lo último se pudo guardar. Se llama al fallar algo recién pedido, y cuando por fin entra todo.
    /// `tarda`: lo que se finge que le toma al disco cada archivo; fuera de las pruebas, nada.
    pub fn nuevo(
        datos: PathBuf,
        tarda: Duration,
        avisa: impl Fn(bool) + Send + 'static,
    ) -> io::Result<Self> {
        let (manda, encargos) = mpsc::channel::<Encargo>();
        let deudas = Deudas::default();
        let pagadas = deudas.clone();
        thread::Builder::new()
            .name("guardar".into())
            .spawn(move || {
                let mut faltan: BTreeMap<&'static str, (Vec<u8>, usize)> = BTreeMap::new();
                loop {
                    let habia = !faltan.is_empty();
                    let primero = if habia {
                        match encargos.recv_timeout(OTRA_VEZ) {
                            Err(RecvTimeoutError::Disconnected) => return,
                            r => r.ok(),
                        }
                    } else {
                        let Ok(e) = encargos.recv() else { return };
                        Some(e)
                    };
                    let (mut nuevos, mut esperan) = (false, vec![]);
                    // De varios cambios seguidos al mismo archivo solo importa el último.
                    for e in primero.into_iter().chain(encargos.try_iter()) {
                        match e {
                            Encargo::Escribir(tema, v) => {
                                let veces = faltan.get(tema).map_or(0, |(_, n)| *n);
                                faltan.insert(tema, (v, veces + 1));
                                nuevos = true;
                            }
                            Encargo::Listo(avisa) => esperan.push(avisa),
                        }
                    }
                    faltan.retain(|tema, (v, veces)| {
                        thread::sleep(tarda);
                        let r = escribir(&datos.join(format!("{tema}.json")), v);
                        if let (Err(e), true) = (&r, nuevos) {
                            tracing::error!("no se pudo guardar {tema}.json: {e}");
                        }
                        if r.is_ok() {
                            let mut debe = abrir(&pagadas);
                            // Mientras se escribía pudo llegar otro cambio: ese todavía se debe.
                            match debe.get_mut(tema) {
                                Some(n) if *n > *veces => *n -= *veces,
                                _ => _ = debe.remove(tema),
                            }
                        }
                        r.is_err()
                    });
                    if !faltan.is_empty() && nuevos {
                        avisa(false);
                    } else if faltan.is_empty() && habia {
                        avisa(true);
                    }
                    esperan.iter().for_each(|a| _ = a.send(()));
                }
            })?;
        Ok(Escritor {
            encargos: manda,
            deudas,
        })
    }

    pub fn guardar<T: Serialize>(&self, tema: &'static str, datos: &T) {
        match serde_json::to_vec_pretty(&Sobre {
            version: VERSION,
            datos,
        }) {
            Ok(v) => {
                *abrir(&self.deudas).entry(tema).or_default() += 1;
                let _ = self.encargos.send(Encargo::Escribir(tema, v));
            }
            Err(e) => tracing::error!("{tema} no se pudo escribir como texto: {e}"),
        }
    }

    /// Avisa cuando ya se intentó todo lo pedido hasta ahora.
    pub fn al_terminar(&self) -> mpsc::Receiver<()> {
        let (avisa, espera) = mpsc::channel();
        let _ = self.encargos.send(Encargo::Listo(avisa));
        espera
    }

    /// Espera a que todo lo pedido esté en el disco, y mientras quede plazo vuelve a intentar lo que no entra. Devuelve los temas que faltaron.
    pub fn esperar(&self, plazo: Duration) -> Vec<&'static str> {
        let limite = Instant::now() + plazo;
        loop {
            let resto = limite.saturating_duration_since(Instant::now());
            let _ = self.al_terminar().recv_timeout(resto);
            let faltan: Vec<_> = abrir(&self.deudas).keys().copied().collect();
            if faltan.is_empty() || Instant::now() >= limite {
                return faltan;
            }
            thread::sleep(ENTRE_INTENTOS.min(resto));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::Carpeta;

    /// Solo se agota si algo no pasa nunca: cada archivo espera a que el disco lo tenga, y con el disco ocupado cincuenta tardan.
    const PLAZO: Duration = Duration::from_secs(60);

    #[test]
    fn los_juegos_que_propone_la_gente_tienen_tope() {
        let mut g = JuegosGuardados::default();
        for n in 0..2_000 {
            g.elegir(format!("juego {n:04}"), "mio".into());
        }
        assert_eq!(g.elegidos.len(), 500);
        assert!(g.elegidos.contains_key("juego 1999"));
        // Cambiar uno que ya estaba no saca a otro.
        g.elegir("juego 1999".into(), "otro".into());
        assert_eq!(
            (g.elegidos.len(), &*g.elegidos["juego 1999"]),
            (500, "otro")
        );
    }

    #[test]
    fn va_vuelve_y_aparta_lo_roto() {
        let c = Carpeta::nueva("guardado");
        let r = Recuerdos::leer(c.ruta()).unwrap();
        assert!(!r.perfil.nacido && r.amigos.is_empty());
        let e =
            Escritor::nuevo(c.ruta().into(), Duration::ZERO, |_| panic!("no falló nada")).unwrap();
        let perfil = Perfil {
            nombre: "Ana".into(),
            nacido: true,
            edicion: 3,
            ..Perfil::default()
        };
        for n in 0..50 {
            e.guardar(
                "perfil",
                &Perfil {
                    edicion: n,
                    ..Perfil::default()
                },
            );
        }
        e.guardar("perfil", &perfil);
        let amigos = vec![AmigoGuardado {
            id: Id([7; 32]),
            nombre: "Beto".into(),
            foto: Foto::Imagen([1; 32]),
            visto: Some(9),
        }];
        e.guardar("amigos", &amigos);
        assert!(e.esperar(PLAZO).is_empty());
        let otra = Recuerdos::leer(c.ruta()).unwrap();
        assert_eq!((&otra.perfil, &otra.amigos), (&perfil, &amigos));
        assert_eq!(otra.llave.id(), r.llave.id(), "la identidad se conserva");

        // Uno a medio escribir y otro de una versión futura: se apartan esos y nada más.
        fs::write(
            c.ruta().join("perfil.json"),
            b"{\"version\":1,\"datos\":{\"nom",
        )
        .unwrap();
        fs::write(
            c.ruta().join("ajustes.json"),
            b"{\"version\":99,\"datos\":{}}",
        )
        .unwrap();
        let r = Recuerdos::leer(c.ruta()).unwrap();
        assert_eq!(
            (r.perfil, r.ajustes, r.amigos),
            (Perfil::default(), Ajustes::default(), amigos)
        );
        assert!(
            c.ruta().join("perfil.json.roto").exists()
                && c.ruta().join("ajustes.json.roto").exists()
        );
        assert!(!c.ruta().join("perfil.json").exists());

        // Se rompe otra vez: lo que se apartó antes sigue ahí.
        fs::write(c.ruta().join("perfil.json"), b"otro").unwrap();
        Recuerdos::leer(c.ruta()).unwrap();
        let apartado = |n: &str| fs::read(c.ruta().join(n)).unwrap();
        assert_eq!(apartado("perfil.json.roto-2"), b"otro");
        assert!(apartado("perfil.json.roto").starts_with(b"{\"version\""));
    }

    /// Un archivo que no se deja leer no es un archivo dañado: ni se aparta ni se le escribe encima.
    #[test]
    fn lo_que_no_se_deja_leer_no_se_toca() {
        let c = Carpeta::nueva("tomado");
        let ruta = c.ruta().join("amigos.json");
        // Una carpeta en su lugar: el sistema dice que no, en Windows y en Linux.
        fs::create_dir(&ruta).unwrap();
        fs::write(ruta.join("algo"), b"mio").unwrap();
        let e = Recuerdos::leer(c.ruta()).err().unwrap();
        assert!(e.to_string().contains("amigos.json"), "{e}");
        assert_eq!(fs::read(ruta.join("algo")).unwrap(), b"mio");
        assert!(!c.ruta().join("amigos.json.roto").exists());
    }

    #[cfg(windows)]
    #[test]
    fn se_espera_a_quien_lo_tenga_tomado() {
        use std::os::windows::fs::OpenOptionsExt;
        let c = Carpeta::nueva("antivirus");
        let ruta = c.ruta().join("amigos.json");
        let guardado = br#"{"version":1,"datos":[{"id":"aeaqcaibaeaqcaibaeaqcaibaeaqcaibaeaqcaibaeaqcaibaeaq","nombre":"Beto"}]}"#;
        fs::write(&ruta, guardado).unwrap();
        let tomar = || {
            let mut o = fs::OpenOptions::new();
            o.read(true).share_mode(0).open(&ruta).unwrap()
        };
        let mut suyo = Some(tomar());
        assert!(Recuerdos::leer(c.ruta()).is_err(), "no lo soltó nunca");
        // Lo suelta entre un intento y otro.
        let mut intentos = 0;
        let leido = con_paciencia(|| {
            intentos += 1;
            if intentos == 4 {
                suyo = None;
            }
            leer_acotado(&ruta, TOPE)
        });
        assert_eq!((leido.unwrap(), intentos), (guardado.to_vec(), 4));
        let r = Recuerdos::leer(c.ruta()).unwrap();
        assert_eq!(r.amigos[0].nombre, "Beto");
        assert_eq!(fs::read(&ruta).unwrap(), guardado);
        assert!(!c.ruta().join("amigos.json.roto").exists());
    }

    #[test]
    fn si_no_se_puede_guardar_se_dice_y_se_sigue_intentando() {
        let c = Carpeta::nueva("lleno");
        let (dice, oye) = mpsc::channel();
        let e = Escritor::nuevo(c.ruta().into(), Duration::ZERO, move |bien| {
            dice.send(bien).unwrap()
        })
        .unwrap();
        // Con una carpeta donde va el archivo nuevo, no hay forma de escribirlo.
        let estorbo = c.ruta().join("perfil.nuevo");
        fs::create_dir(&estorbo).unwrap();
        let perfil = Perfil {
            nombre: "Ana".into(),
            ..Perfil::default()
        };
        e.guardar("perfil", &perfil);
        assert!(!oye.recv_timeout(PLAZO).unwrap());
        e.guardar("ajustes", &Ajustes::default());
        assert!(!oye.recv_timeout(PLAZO).unwrap(), "sigue sin entrar todo");
        fs::remove_dir(&estorbo).unwrap();
        assert!(
            oye.recv_timeout(PLAZO).unwrap(),
            "solo, sin que nadie lo pida"
        );
        assert_eq!(Recuerdos::leer(c.ruta()).unwrap().perfil, perfil);
    }

    /// Al cerrar se dice qué faltó, y si lo que estorbaba se quita a tiempo no falta nada.
    #[test]
    fn al_cerrar_se_sabe_que_falto() {
        let c = Carpeta::nueva("faltan");
        let e = Escritor::nuevo(c.ruta().into(), Duration::ZERO, |_| {}).unwrap();
        let estorbo = c.ruta().join("perfil.nuevo");
        fs::create_dir(&estorbo).unwrap();
        e.guardar("perfil", &Perfil::default());
        e.guardar("ajustes", &Ajustes::default());
        e.guardar("ajustes", &Ajustes::default());
        // Lo que estorba no deja entrar a uno; el otro entra cuando le toque.
        let desde = Instant::now();
        while e.esperar(Duration::from_millis(500)) != ["perfil"] {
            assert!(desde.elapsed() < PLAZO);
        }
        assert!(c.ruta().join("ajustes.json").exists());
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(300));
                fs::remove_dir(&estorbo).unwrap();
            });
            assert!(e.esperar(PLAZO).is_empty());
        });
        assert!(c.ruta().join("perfil.json").exists());
    }

    #[test]
    fn una_llave_ilegible_no_se_cambia_por_otra() {
        let c = Carpeta::nueva("llave");
        Recuerdos::leer(c.ruta()).unwrap();
        let ruta = c.ruta().join("llave");
        fs::write(&ruta, b"basura").unwrap();
        assert!(Recuerdos::leer(c.ruta()).is_err());
        assert_eq!(fs::read(&ruta).unwrap(), b"basura", "ni se toca");
    }
}
