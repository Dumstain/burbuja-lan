//! Los sonidos de Burbuja: vidrio, agua y aire hechos en el momento, sin archivos, todos en Mi mayor con novena.
//!
//! [`muestras`] es una función pura que no toca la tarjeta de sonido; [`Altavoz`] los toca. Sin dispositivo de audio
//! no falla: calla.

mod altavoz;
mod ambiente;
mod filtros;
mod instrumento;
mod lugar;
mod mezcla;
mod recetas;
mod repertorio;

pub use altavoz::Altavoz;
pub use ambiente::Ambiente;
pub use recetas::muestras;

/// Un trozo de mar para exportarlo: `segundos` que empalman con su propio principio.
pub fn mar(donde: Ambiente, segundos: f32, frecuencia: u32) -> Vec<[f32; 2]> {
    let mut mar = ambiente::Mar::nuevo(frecuencia, 1);
    mar.poner(Some(donde));
    let cuadros = |s: f32| (s * frecuencia as f32) as usize;
    let (entra, empalme) = (cuadros(5.0), cuadros(2.0));
    let mut datos = vec![[0.0; 2]; entra + cuadros(segundos) + empalme];
    mar.sumar(&mut datos);
    datos.drain(..entra);
    let sobra = datos.split_off(datos.len() - empalme);
    for (i, (m, s)) in datos.iter_mut().zip(sobra).enumerate() {
        let a = i as f32 / empalme as f32 * std::f32::consts::FRAC_PI_2;
        *m = [0, 1].map(|l| m[l] * a.sin() + s[l] * a.cos());
    }
    datos
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sonido {
    /// Tocar algo. Los toques seguidos suben por la escala.
    Gota,
    /// Abrir la burbuja.
    Inflar,
    /// Alguien entra: dos notas hacia arriba.
    Entrar,
    /// Alguien sale: dos notas hacia abajo.
    Salir,
    /// Tocan a la puerta: dos golpes de cristal.
    Toque,
    /// Invitación o solicitud: motivo de tres notas.
    Invitacion,
    /// Alguien está listo: campanita.
    Listo,
    /// A jugar: arpegio que se abre en acorde.
    Jugar,
    /// La burbuja revienta.
    Reventar,
    Error,
    /// Un amigo se conecta: una gota que sube y un vidrio lejano.
    Despertar,
    /// Llega un dicho: dos gotas juntas.
    Mensaje,
    /// Se abre una hoja.
    Hoja,
    /// Se mueve un interruptor: `true` encendido, sube; `false` apagado, baja.
    Cambio(bool),
    /// Entrar al agua. Lo usan la página y el video.
    Zambullida,
    /// Salir del agua. Lo usan la página y el video.
    Superficie,
}

impl Sonido {
    pub const TODOS: [Sonido; 17] = [
        Self::Gota,
        Self::Inflar,
        Self::Entrar,
        Self::Salir,
        Self::Toque,
        Self::Invitacion,
        Self::Listo,
        Self::Jugar,
        Self::Reventar,
        Self::Error,
        Self::Despertar,
        Self::Mensaje,
        Self::Hoja,
        Self::Cambio(true),
        Self::Cambio(false),
        Self::Zambullida,
        Self::Superficie,
    ];

    /// Nombre, segundos con su cola, sonoridad en LUFS y pico más alto en dBFS.
    fn ficha(self) -> (&'static str, f32, f32, f32) {
        // Los picos dejan medio decibel para lo que asoma entre muestra y muestra.
        const AVISO: (f32, f32) = (-23.0, -6.5);
        const PRESENCIA: (f32, f32) = (-26.0, -8.5);
        const TOQUE: (f32, f32) = (-31.0, -12.5);
        let (nombre, segundos, (lufs, tope)) = match self {
            Self::Gota => ("gota", 0.85, TOQUE),
            Self::Inflar => ("inflar", 2.9, AVISO),
            Self::Entrar => ("entrar", 1.9, PRESENCIA),
            Self::Salir => ("salir", 1.9, PRESENCIA),
            Self::Toque => ("toque", 1.4, AVISO),
            Self::Invitacion => ("invitacion", 2.3, AVISO),
            Self::Listo => ("listo", 2.1, PRESENCIA),
            Self::Jugar => ("jugar", 2.9, AVISO),
            Self::Reventar => ("reventar", 1.4, PRESENCIA),
            Self::Error => ("error", 1.2, PRESENCIA),
            Self::Despertar => ("despertar", 1.7, TOQUE),
            Self::Mensaje => ("mensaje", 1.1, PRESENCIA),
            Self::Hoja => ("hoja", 1.3, TOQUE),
            Self::Cambio(true) => ("cambio", 0.9, TOQUE),
            Self::Cambio(false) => ("cambio-apagado", 0.9, TOQUE),
            Self::Zambullida => ("zambullida", 2.8, AVISO),
            Self::Superficie => ("superficie", 3.6, AVISO),
        };
        (nombre, segundos, lufs, tope)
    }

    pub fn nombre(self) -> &'static str {
        self.ficha().0
    }

    /// Lo que dura, en segundos, con su cola.
    pub fn segundos(self) -> f32 {
        self.ficha().1
    }

    pub(crate) fn nivel(self) -> (f32, f32) {
        let (_, _, lufs, tope) = self.ficha();
        (lufs, tope)
    }

    /// Cuántas veces distintas sabe sonar.
    pub fn variantes(self) -> u32 {
        // Los ocho pasos de la melodía, cada uno de cuatro maneras.
        if self == Self::Gota { 32 } else { 4 }
    }

    pub(crate) fn indice(self) -> usize {
        Self::TODOS.iter().position(|s| *s == self).unwrap_or(0)
    }
}

#[cfg(test)]
mod pruebas;
