//! Toca por la persona los botones del juego en red del emulador que Burbuja acaba de abrir. Usa la accesibilidad del sistema,
//! la misma puerta de los lectores de pantalla: no mueve el ratón ni escribe teclas.
//!
//! Solo toca el proceso que se le da, y solo cuando se le pide. Si el emulador pregunta algo no lo contesta: lo dice.
//! Todo lo de aquí espera a otro programa: se llama desde un hilo que pueda hacerlo, nunca desde el que dibuja.
//!
//! ```no_run
//! use piloto::{Parar, Tropiezo, dolphin::{self, Dolphin, Juegos}};
//! use std::process::Command;
//!
//! /// El primer toque de quien aloja. Quien entra es igual, con `para_entrar` y `entrar`.
//! fn alojar(programa: &str, juegos: &Juegos, parar: &Parar) -> Result<Dolphin, Tropiezo> {
//!     let mut abrir = Command::new(programa);
//!     abrir.args(dolphin::para_alojar("Ana", 2626, dolphin::bufer(&[40]), juegos));
//!     abrir.env(dolphin::AMBIENTE.0, dolphin::AMBIENTE.1);
//!     let abierto = abrir.spawn().map_err(|_| Tropiezo::SeCerro)?;
//!     let mut dolphin = Dolphin::tomar(abierto.id(), parar)?;
//!     dolphin.alojar(&juegos.nombre, 2626, parar)?;
//!     Ok(dolphin)
//! }
//!
//! /// El segundo, con los que vio en la sala.
//! fn empezar(dolphin: &mut Dolphin, cuantos: usize, parar: &Parar) -> Result<(), Tropiezo> {
//!     match dolphin.sala(parar)? {
//!         Some(sala) if !sala.jugando => dolphin.empezar(cuantos, parar),
//!         _ => Ok(()),
//!     }
//! }
//! ```
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub mod dolphin;

#[cfg(not(windows))]
mod linux;
mod manos;
#[cfg(windows)]
mod windows;

#[cfg(test)]
mod apoyo;

#[cfg(not(windows))]
use self::linux::DeLinux as Sistema;
#[cfg(windows)]
use self::windows::DeWindows as Sistema;

/// El botón «Detener»: se puede tocar desde otro hilo a media maniobra. Sus copias son el mismo botón.
#[derive(Clone, Default)]
pub struct Parar(Arc<AtomicBool>);

impl Parar {
    pub fn ya(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn pidieron(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Por qué no se pudo. Con cualquiera de estos salen los pasos a mano.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tropiezo {
    Detenido,
    /// El emulador se cerró a media maniobra.
    SeCerro,
    /// Tiene abierta una pregunta o un aviso que le toca a la persona: lo que dice, tal cual. Es para enseñárselo, no para el registro:
    /// puede llevar nombres y rutas.
    Pregunta(String),
    /// Ese juego no sale en su lista: el archivo no está bien, o Dolphin no lo conoce.
    SinJuego,
    /// Tiene abierta otra sala, o la de antes, que ya se acabó y no se cierra sola. Con ella abierta no hay cómo ir a la que se pide: o la
    /// cierra la persona, o se abre otro Dolphin.
    SalaDeAntes,
    /// Sus ventanas no son las que se conocen. Lo que faltó, para el registro.
    NoSeParece(String),
    /// Todo estaba en su lugar y aun así no llegó a tiempo.
    Tardo(String),
    /// No se deja tocar: corre como administrador, o el sistema no da la accesibilidad.
    SinPermiso,
}

/// Lo que enseña la tabla de la sala.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sala {
    pub personas: Vec<Persona>,
    /// Ya hay una partida andando: nadie más puede entrar.
    pub jugando: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Persona {
    /// El que se puso en Dolphin, sin caracteres de control y hasta 30 letras.
    pub nombre: String,
    pub juego: Juego,
}

/// Cómo está el juego de cada quien, según el emulador. Hasta la 2603a, Dolphin dice `Bien` de todos, aunque a alguien le falte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Juego {
    Comparando,
    Bien,
    Falta,
    OtraRegion,
    OtraEdicion,
    OtroDisco,
    Distinto,
}

/// Todo lo que se lee en las ventanas de un programa. Lleva nombres y direcciones: es solo para probar.
#[cfg(feature = "pruebas")]
pub fn mirar(proceso: u32) -> Result<String, Tropiezo> {
    manos::mirar(&mut <Sistema as manos::Manos>::tomar(proceso)?)
}

/// Aprieta un botón, o un menú y una de sus opciones, como lo haría la persona. Falso si no lo hay. Es solo para probar.
#[cfg(feature = "pruebas")]
pub fn apretar(proceso: u32, camino: &[&str]) -> Result<bool, Tropiezo> {
    manos::apretar(&mut <Sistema as manos::Manos>::tomar(proceso)?, camino)
}
