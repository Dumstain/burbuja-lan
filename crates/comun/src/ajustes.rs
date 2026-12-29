//! Lo que cada quien decide sobre su Burbuja.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub sonido: bool,
    /// El mar que se oye de fondo.
    pub ambiente: bool,
    pub luz: Luz,
    pub calidad: Calidad,
    pub idioma: Idioma,
    /// Todo pasa por un puente: nadie de la sala puede ver mi IP, a cambio de más retraso a veces.
    pub ocultar_ip: bool,
    /// Eligió ir oculto leyendo que a veces es más lento, o ya se le dijo. Falta en los perfiles de la 0.1.0: ahí no se sabe.
    pub conoce_oculta: bool,
    /// Dirección de un puente propio (`https://…`). Vacío: los puentes públicos.
    pub puente: Option<String>,
    /// Puerto UDP fijo, para quien quiera abrirlo a mano en su módem.
    pub puerto: Option<u16>,
    /// Preguntar una vez al día si hay una Burbuja más nueva. Apagado no se le pregunta a nadie.
    pub avisar_versiones: bool,
    /// Ya leyó el aviso de jugar solo con gente de confianza.
    pub leyo_confianza: bool,
    /// Ya leyó que en el emulador que abre Burbuja solo se ve el juego de la partida, y que ahí no cambie sus carpetas de juegos.
    pub leyo_piloto: bool,
}
impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            sonido: true,
            ambiente: true,
            luz: Luz::Auto,
            calidad: Calidad::Auto,
            idioma: Idioma::Auto,
            ocultar_ip: false,
            conoce_oculta: false,
            puente: None,
            puerto: None,
            avisar_versiones: true,
            leyo_confianza: false,
            leyo_piloto: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Luz {
    /// De día o de noche según el reloj.
    #[default]
    Auto,
    Dia,
    Noche,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Calidad {
    #[default]
    Auto,
    Alta,
    Media,
    Baja,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Idioma {
    #[default]
    Auto,
    Es,
    En,
}
