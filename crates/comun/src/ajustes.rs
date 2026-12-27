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
    /// Todo pasa por un puente: nadie de la sala puede ver mi IP, a cambio de más retraso.
    pub ocultar_ip: bool,
    /// Dirección de un puente propio (`https://…`). Vacío: los puentes públicos.
    pub puente: Option<String>,
    /// Puerto UDP fijo, para quien quiera abrirlo a mano en su módem.
    pub puerto: Option<u16>,
    /// Ya leyó el aviso de jugar solo con gente de confianza.
    pub leyo_confianza: bool,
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
            puente: None,
            puerto: None,
            leyo_confianza: false,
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
