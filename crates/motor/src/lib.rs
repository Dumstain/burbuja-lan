//! El cerebro de Burbuja: une amigos, salas, paquetes, juegos y cápsulas. Su especificación es `docs/motor.md`.
//!
//! Una sola tarea ([`cerebro`]) es dueña de todo el estado: recibe avisos por un canal, decide y publica una foto. Lo que tarda se
//! manda como trabajo aparte y vuelve como otro aviso. Los paquetes del juego van por [`reparto`] y nunca pasan por ella.
use comun::api::Motor;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

mod apagon;
mod avisos;
mod carpeta;
mod cerebro;
mod charlas;
mod consola;
mod cubeta;
mod emulador;
mod firma;
mod guardado;
mod hilos;
mod imagenes;
mod mensajes;
mod motor;
mod redes;
mod registro;
mod reparto;
mod secreto;
mod sistema;
mod texto;
mod vida;

#[cfg(test)]
mod pruebas;

pub use apagon::cuidar as cuidar_del_apagon;
pub use carpeta::{Mio, lo_mio};
pub use emulador::{Manejado, Piloto};
pub use redes::Red;
pub use sistema::{Equipo, Ludoteca, Oreja};

/// Cómo se enciende.
pub struct Opciones {
    /// Donde se guarda todo lo de la persona.
    pub datos: PathBuf,
    /// El ejecutable que, con `--capsula`, corre un servidor encerrado. Es este mismo programa.
    pub ejecutable: PathBuf,
    /// `None`: lo que digan los ajustes. Las pruebas ponen los suyos.
    pub puentes: Option<red::Puentes>,
    /// De dónde salen los pases del faro cercano. `None`: solo los faros de siempre.
    pub pases: Option<red::Pases>,
    /// Publicar mi número en el directorio, para que me encuentren con él.
    pub anunciar_numero: bool,
    pub equipo: Arc<dyn Equipo>,
    pub ludoteca: Arc<dyn Ludoteca>,
    pub piloto: Arc<dyn Piloto>,
    pub tiempos: Tiempos,
    /// A quién no se le puede hacer enlace, como si los dos módems lo impidieran.
    #[cfg(test)]
    pub(crate) sin_enlace_con: Arc<std::sync::Mutex<std::collections::HashSet<comun::Id>>>,
    /// Con quién se finge que solo hay puente, y cuánto tarda.
    #[cfg(test)]
    pub(crate) solo_puente_con: Arc<std::sync::Mutex<std::collections::HashMap<comun::Id, u32>>>,
    /// Con quién se finge que el enlace de siempre tarda eso.
    #[cfg(test)]
    pub(crate) lento_con: Arc<std::sync::Mutex<std::collections::HashMap<comun::Id, Duration>>>,
    /// Es una Burbuja que no sabe de atajos.
    #[cfg(test)]
    pub(crate) sin_atajos: bool,
    /// Números cuyo registro alguien pisó.
    #[cfg(test)]
    pub(crate) pisados: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    /// Cada búsqueda que se hizo en el directorio.
    #[cfg(test)]
    pub(crate) buscados: Arc<std::sync::Mutex<Vec<String>>>,
    /// Lo que se retrasa el cable de una sala.
    #[cfg(test)]
    pub(crate) cable_tarda: Duration,
    /// Lo que se atora al cerrarse.
    #[cfg(test)]
    pub(crate) cable_se_atora: Duration,
    /// Lo que tarda en apuntar a quien le llama.
    #[cfg(test)]
    pub(crate) cable_atiende_tarde: Duration,
    /// Lo que se finge que midió esta PC, y cuántas veces lo hizo. `None`: mide de verdad.
    #[cfg(test)]
    pub(crate) distancias: Option<red::Distancias>,
    #[cfg(test)]
    pub(crate) medidas: Arc<std::sync::atomic::AtomicU32>,
    /// Lo que se finge que tarda el disco con cada archivo.
    #[cfg(test)]
    pub(crate) disco_tarda: Duration,
    /// El último cable terminó de cerrarse.
    #[cfg(test)]
    pub(crate) cable_cerrado: Arc<std::sync::atomic::AtomicBool>,
}
impl Opciones {
    pub fn nuevas(datos: impl Into<PathBuf>) -> Self {
        Opciones {
            datos: datos.into(),
            ejecutable: std::env::current_exe().unwrap_or_default(),
            puentes: None,
            pases: None,
            anunciar_numero: true,
            equipo: Arc::new(sistema::EstaPc),
            ludoteca: Arc::<sistema::MisJuegos>::default(),
            piloto: Arc::new(emulador::DeVerdad),
            tiempos: Tiempos::default(),
            #[cfg(test)]
            sin_enlace_con: Arc::default(),
            #[cfg(test)]
            solo_puente_con: Arc::default(),
            #[cfg(test)]
            lento_con: Arc::default(),
            #[cfg(test)]
            sin_atajos: false,
            #[cfg(test)]
            pisados: Arc::default(),
            #[cfg(test)]
            buscados: Arc::default(),
            #[cfg(test)]
            cable_tarda: Duration::ZERO,
            #[cfg(test)]
            cable_se_atora: Duration::ZERO,
            #[cfg(test)]
            cable_atiende_tarde: Duration::ZERO,
            #[cfg(test)]
            distancias: None,
            #[cfg(test)]
            medidas: Arc::default(),
            #[cfg(test)]
            disco_tarda: Duration::ZERO,
            #[cfg(test)]
            cable_cerrado: Arc::default(),
        }
    }
}

/// Cuánto se espera cada cosa. Solo se cambian en las pruebas.
#[derive(Clone, Debug)]
pub struct Tiempos {
    /// Entre un intento y otro de hablar con un amigo. El último se repite.
    pub reintentos_amigo: Vec<Duration>,
    /// Entre una búsqueda y otra de un número que no aparece: quizá su dueño acaba de abrir Burbuja por primera vez.
    pub reintentos_numero: Vec<Duration>,
    /// Lo mismo que con un amigo, con alguien de la sala.
    pub reintentos_enlace: Vec<Duration>,
    /// Un mensaje que no sale en este rato es que la otra persona dejó de leer: se le cuelga.
    pub sin_leer: Duration,
    /// Cada cuánto se le hace caso a un nombre o una foto distintos de la misma persona, pasados los primeros.
    pub entre_tarjetas: Duration,
    /// Desde que se corta la conversación hasta enseñar al amigo dormido.
    pub parpadeo: Duration,
    /// Lo que tiene el anfitrión para contestar antes de rendirse.
    pub respuesta: Duration,
    /// Sin enlace con alguien durante este rato, sus paquetes van por el anfitrión.
    pub sin_enlace: Duration,
    /// Quien normalmente espera la llamada, llama él pasado este rato.
    pub rescate: Duration,
    /// Lo que se le da al cable de quien llega para encontrar camino, antes de llevar sus otras direcciones a la burbuja.
    pub asentar: Duration,
    /// Mínimo entre dos cambios de camino con la misma persona.
    pub entre_caminos: Duration,
    /// Rato seguido en que tiene que llegarse antes por el faro, o por el camino de siempre, para cambiar de uno a otro.
    pub faro_gana: Duration,
    /// Mínimo entre dos de esos cambios.
    pub entre_faros: Duration,
    /// Cuánto se le guarda el lugar a quien se cayó.
    pub lugar: Duration,
    /// Cuánto se espera al anfitrión antes de dar la sala por cerrada.
    pub sin_anfitrion: Duration,
    /// Cada cuánto se mira si el juego sigue abierto.
    pub vigia: Duration,
    /// Lo que puede tardar un juego en verse abierto desde que se pide.
    pub arranque: Duration,
    /// Cuánto se espera a que contesten el saludo de «Probar la red».
    pub saludo: Duration,
}
impl Default for Tiempos {
    fn default() -> Self {
        let s = Duration::from_secs;
        Tiempos {
            reintentos_amigo: [5, 15, 30, 60, 120, 300].map(s).into(),
            reintentos_numero: [10, 30, 60, 300].map(s).into(),
            reintentos_enlace: [1, 2, 4, 8, 15, 30].map(s).into(),
            sin_leer: s(20),
            entre_tarjetas: s(60),
            parpadeo: s(8),
            respuesta: s(25),
            sin_enlace: s(12),
            rescate: s(6),
            asentar: s(5),
            entre_caminos: s(5),
            faro_gana: s(10),
            entre_faros: s(60),
            lugar: s(180),
            sin_anfitrion: s(90),
            vigia: s(2),
            arranque: s(60),
            saludo: Duration::from_millis(1500),
        }
    }
}

/// Manda a `registro.txt`, en la carpeta de datos, lo que cuentan nuestras piezas. Una vez por proceso, antes de encender.
pub fn registrar(datos: &Path) {
    registro::poner(datos);
}

/// Enciende el motor y vuelve en cuanto tiene una primera foto del estado.
pub fn encender(opciones: Opciones) -> anyhow::Result<Arc<dyn Motor>> {
    Ok(motor::MotorReal::encender(opciones)?)
}

/// Sin ventana: órdenes en JSON por la entrada, lo que pasa en JSON por la salida. Vuelve cuando se cierra la entrada.
pub fn consola(opciones: Opciones) -> anyhow::Result<()> {
    let motor = encender(opciones)?;
    if let Err(e) = cuidar_del_apagon(&motor, || "Guardando · Saving".into()) {
        tracing::warn!("si el sistema se apaga, no se va a esperar a lo último: {e}");
    }
    consola::correr(motor, std::io::stdin().lock(), std::io::stdout())
}
