//! Las frases de Burbuja en español e inglés, tal como están escritas en `docs/interfaz.md`.
//!
//! Quien pinta elige el idioma una vez con [`para`]; las frases fijas son campos de [`Frases`] y las que llevan huecos
//! son métodos.
//!
//! ```
//! use comun::api::Idioma;
//! let t = textos::para(Idioma::Es);
//! assert_eq!(t.empezar, "Empezar");
//! assert_eq!(t.abrir_juego("Cometa"), "Abrir Cometa");
//! ```

mod problemas;
mod sistema;
mod tabla;

use comun::api::{Idioma, PasoEnviada};

pub use sistema::lengua_del_sistema;
pub use tabla::Frases;

/// El idioma ya resuelto: `Auto` no llega hasta aquí.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lengua {
    Es,
    En,
}

/// Las frases del idioma elegido en los ajustes. `Auto` sigue el idioma del sistema.
pub fn para(idioma: Idioma) -> &'static Frases {
    let lengua = match idioma {
        Idioma::Es => Lengua::Es,
        Idioma::En => Lengua::En,
        Idioma::Auto => lengua_del_sistema(),
    };
    match lengua {
        Lengua::Es => &tabla::ES,
        Lengua::En => &tabla::EN,
    }
}

impl Frases {
    /// Cómo va una solicitud de amistad que mandé.
    pub fn paso_enviada(&self, paso: PasoEnviada) -> &'static str {
        match paso {
            PasoEnviada::Buscando => self.buscando,
            PasoEnviada::NoEncontrada => self.nadie_con_numero,
            PasoEnviada::Estorbada => self.numero_estorbado,
            PasoEnviada::Esperando => self.se_lo_diremos,
            PasoEnviada::Entregada => self.ya_lo_tiene,
        }
    }

    /// Título y texto del segundo aviso de la primera vez, según el sistema de esta PC.
    pub fn aviso_permiso(&self) -> (&'static str, &'static str) {
        if cfg!(windows) {
            (self.permiso_windows_titulo, self.permiso_windows_texto)
        } else {
            (self.permiso_linux_titulo, self.permiso_linux_texto)
        }
    }

    /// Lo que se lee mientras el sistema pregunta si se puede crear la red.
    pub fn pidiendo_permiso(&self) -> &'static str {
        if cfg!(windows) {
            self.pidiendo_permiso_windows
        } else {
            self.pidiendo_permiso_linux
        }
    }
}

#[cfg(test)]
mod pruebas;
