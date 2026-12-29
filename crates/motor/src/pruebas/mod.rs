//! Varios motores enteros en este proceso, con puente y directorio locales, y computadoras de mentira.
mod al_salir;
mod alojar;
mod amigos;
mod atajo;
mod caidas;
mod compartir;
mod contrato;
mod cuidados;
mod directo;
mod disco;
mod distancias;
mod emulador;
mod emulador_falso;
mod escudo;
mod intruso;
mod juegos;
mod medidas;
mod mudanza;
mod otras;
mod paquetes;
mod partida;
mod pc;
mod presencia;
mod raros;
mod salas;
mod tramposos;
mod turnos;
mod varios;

pub(crate) use pc::{PUERTO_JUEGO, Pc, tcp};

use crate::{Opciones, Tiempos, motor::MotorReal};
use comun::{
    Id,
    api::{Estado, Fase, Miembro, Motor, Orden, Presencia, Resultado, Suceso},
};
use pc::Juegos;
use red::{Escenario, Puentes};
use std::{
    collections::{HashMap, HashSet},
    ops::Deref,
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tokio::runtime::Runtime;

/// Una cápsula con servidor. Abre un puerto de verdad en 127.0.0.1: las pruebas que la usan, de una en una.
static TURNO_DE_SALUDO: Mutex<()> = Mutex::new(());
const SALUDO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../capsulas/ejemplos/hello");
const PACIENCIA: Duration = Duration::from_secs(25);

/// Una carpeta que se borra sola.
pub(crate) struct Carpeta(PathBuf);
impl Carpeta {
    pub fn nueva(nombre: &str) -> Self {
        static CUENTA: AtomicU32 = AtomicU32::new(0);
        let n = CUENTA.fetch_add(1, Ordering::Relaxed);
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("motor-pruebas");
        let ruta = base.join(format!("{nombre}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&ruta).unwrap();
        Carpeta(ruta)
    }
    pub fn ruta(&self) -> &Path {
        &self.0
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Donde escriben su registro todas las pruebas.
fn carpeta_del_registro() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .with_file_name("motor-registro")
}

/// El internet de mentira, uno para todas las pruebas.
static MUNDO: LazyLock<(Runtime, Puentes)> = LazyLock::new(|| {
    let registro = carpeta_del_registro();
    let _ = std::fs::remove_dir_all(&registro);
    std::fs::create_dir_all(&registro).unwrap();
    crate::registrar(&registro);
    let r = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let e = r.block_on(Escenario::nuevo());
    let puentes = e.puentes();
    std::mem::forget(e);
    (r, puentes)
});

fn tiempos() -> Tiempos {
    let ms = Duration::from_millis;
    Tiempos {
        reintentos_amigo: vec![ms(300), ms(600), ms(1000)],
        reintentos_numero: vec![ms(500), ms(1500)],
        reintentos_enlace: vec![ms(200), ms(400), ms(800)],
        sin_leer: ms(60_000),
        entre_tarjetas: ms(3000),
        parpadeo: ms(1000),
        respuesta: ms(8000),
        sin_enlace: ms(2000),
        rescate: ms(2000),
        asentar: ms(300),
        entre_caminos: ms(500),
        faro_gana: ms(1500),
        entre_faros: ms(3000),
        lugar: ms(30_000),
        sin_anfitrion: ms(4000),
        vigia: ms(300),
        arranque: ms(900),
        saludo: ms(1200),
    }
}

/// Un motor con su computadora.
struct Nodo {
    motor: Arc<MotorReal>,
    carpeta: Arc<Carpeta>,
    pc: Pc,
    juegos: Juegos,
    sin_enlace_con: Arc<Mutex<HashSet<Id>>>,
    solo_puente_con: Arc<Mutex<HashMap<Id, u32>>>,
    lento_con: Arc<Mutex<HashMap<Id, Duration>>>,
    pisados: Arc<Mutex<HashSet<String>>>,
    buscados: Arc<Mutex<Vec<String>>>,
    cable_cerrado: Arc<AtomicBool>,
    sucesos: Mutex<Vec<Suceso>>,
}
impl Deref for Nodo {
    type Target = MotorReal;
    fn deref(&self) -> &MotorReal {
        &self.motor
    }
}

fn ejemplo() -> PathBuf {
    let yo = std::env::current_exe().unwrap();
    let nombre = format!("consola{}", std::env::consts::EXE_SUFFIX);
    let hallado = yo
        .ancestors()
        .map(|a| a.join("examples").join(&nombre))
        .find(|p| p.is_file());
    hallado.expect("falta el ejemplo «consola»: lo compila `cargo test`")
}

impl Nodo {
    fn nuevo(nombre: &str) -> Nodo {
        Self::con(nombre, |_| {})
    }
    fn con(nombre: &str, cambia: impl FnOnce(&mut Opciones)) -> Nodo {
        let n = Self::en(Arc::new(Carpeta::nueva(nombre)), cambia);
        n.bien(Orden::PonerNombre(nombre.into()));
        n
    }
    /// Sobre una carpeta que ya existe: es volver a abrir la aplicación.
    fn en(carpeta: Arc<Carpeta>, cambia: impl FnOnce(&mut Opciones)) -> Nodo {
        Self::en_pc(Pc::default(), carpeta, cambia)
    }
    fn en_pc(pc: Pc, carpeta: Arc<Carpeta>, cambia: impl FnOnce(&mut Opciones)) -> Nodo {
        let juegos = Juegos::default();
        let mut o = Opciones::nuevas(carpeta.ruta());
        o.ejecutable = ejemplo();
        o.puentes = Some(MUNDO.1.clone());
        o.anunciar_numero = false;
        (o.equipo, o.ludoteca, o.tiempos) =
            (Arc::new(pc.clone()), Arc::new(juegos.clone()), tiempos());
        cambia(&mut o);
        let (sin_enlace_con, solo_puente_con) =
            (o.sin_enlace_con.clone(), o.solo_puente_con.clone());
        let lento_con = o.lento_con.clone();
        let (pisados, buscados) = (o.pisados.clone(), o.buscados.clone());
        let cable_cerrado = o.cable_cerrado.clone();
        let motor = MotorReal::encender(o).unwrap();
        Nodo {
            motor,
            carpeta,
            pc,
            juegos,
            sin_enlace_con,
            solo_puente_con,
            lento_con,
            pisados,
            buscados,
            cable_cerrado,
            sucesos: Mutex::default(),
        }
    }

    fn id(&self) -> Id {
        self.estado().yo.id
    }
    fn nombre(&self) -> String {
        self.estado().yo.nombre.clone()
    }
    fn pedir(&self, o: Orden) -> Resultado {
        self.mandar(o)
            .recv_timeout(PACIENCIA)
            .expect("una orden se quedó sin respuesta")
    }
    #[track_caller]
    fn bien(&self, o: Orden) {
        let dicho = format!("{o:?}");
        self.pedir(o).unwrap_or_else(|e| panic!("{dicho}: {e:?}"));
    }
    /// Como hace la persona: primero la mira.
    #[track_caller]
    fn instalar(&self, capsula: &Path) {
        self.bien(Orden::MirarCapsula(capsula.into()));
        self.bien(Orden::InstalarCapsula(capsula.into()));
    }
    /// Espera a que el estado diga algo.
    #[track_caller]
    fn hasta<T>(&self, que: &str, mut mira: impl FnMut(&Estado) -> Option<T>) -> T {
        let desde = Instant::now();
        loop {
            let e = self.estado();
            if let Some(t) = mira(&e) {
                return t;
            }
            assert!(
                desde.elapsed() < PACIENCIA,
                "{}: nunca pasó «{que}»\n{e:#?}",
                e.yo.nombre
            );
            thread::sleep(Duration::from_millis(15));
        }
    }
    #[track_caller]
    fn espera(&self, que: &str, mut mira: impl FnMut(&Estado) -> bool) {
        self.hasta(que, |e| mira(e).then_some(()));
    }
    fn hubo(&self, s: impl Fn(&Suceso) -> bool) -> usize {
        let mut v = self.sucesos.lock().unwrap();
        v.extend(self.sucesos());
        v.iter().filter(|x| s(x)).count()
    }
    #[track_caller]
    fn suceso(&self, que: &str, s: impl Fn(&Suceso) -> bool) {
        let desde = Instant::now();
        while self.hubo(&s) == 0 {
            assert!(
                desde.elapsed() < PACIENCIA,
                "{}: no hubo «{que}»: {:?}",
                self.nombre(),
                self.sucesos.lock()
            );
            thread::sleep(Duration::from_millis(15));
        }
    }
    fn presencia(&self, de: Id) -> Option<Presencia> {
        self.estado()
            .amigos
            .iter()
            .find(|a| a.id == de)
            .map(|a| a.presencia.clone())
    }
    fn miembro(&self, id: Id) -> Option<Miembro> {
        self.estado()
            .sala
            .as_ref()?
            .gente
            .iter()
            .find(|m| m.id == id)
            .cloned()
    }
    fn fase(&self) -> Option<Fase> {
        self.estado().sala.as_ref().map(|s| s.fase)
    }
}

/// Se hacen amigos por el enlace de `b`.
fn amigos(a: &Nodo, b: &Nodo) {
    a.bien(Orden::AbrirEnlace(b.estado().yo.enlace.clone()));
    b.hasta("la solicitud", |e| {
        e.solicitudes.iter().any(|s| s.de == a.id()).then_some(())
    });
    b.bien(Orden::ContestarSolicitud {
        de: a.id(),
        acepta: true,
    });
    for (x, y) in [(a, b), (b, a)] {
        x.espera("amigos y despiertos", |e| {
            e.amigos
                .iter()
                .any(|m| m.id == y.id() && m.presencia != Presencia::Dormido)
        });
    }
}

/// Abre la burbuja y espera a que se pueda entrar con su enlace.
fn abrir(a: &Nodo) -> String {
    a.bien(Orden::AbrirSala);
    a.espera("con red", |e| e.red == comun::api::Conexion::Lista);
    a.hasta("su enlace", |e| e.sala.as_ref()?.enlace.clone())
}

/// Todos dentro, cada uno viendo a los demás con enlace.
#[track_caller]
fn juntos(todos: &[&Nodo]) {
    for a in todos {
        for b in todos.iter().filter(|b| b.id() != a.id()) {
            a.espera("ver a todos conectados", |e| {
                let Some(s) = &e.sala else { return false };
                let m = s.gente.iter().find(|m| m.id == b.id());
                s.gente.len() + 1 == todos.len()
                    && matches!(s.fase, Fase::Abierta | Fase::SinTarjeta)
                    && m.is_some_and(|m| m.camino == comun::api::Camino::Directo)
            });
        }
    }
}

/// Una sala con todos adentro, el primero de anfitrión.
#[track_caller]
fn sala_de(todos: &[&Nodo]) -> String {
    let enlace = abrir(todos[0]);
    for n in &todos[1..] {
        n.bien(Orden::AbrirEnlace(enlace.clone()));
        n.espera("estar dentro", |e| {
            e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
        });
    }
    juntos(todos);
    enlace
}
