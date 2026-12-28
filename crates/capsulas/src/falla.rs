use comun::api::Idioma;
use std::fmt;

/// Lo que está mal en una cápsula, con el campo exacto y en palabras que entienda quien la escribió.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Falla {
    /// Dónde está el error: `network.ports[2]`, `steps[1].en`, `server.js`…
    pub campo: String,
    pub es: String,
    pub en: String,
}

pub type Resultado<T> = Result<T, Falla>;

impl Falla {
    pub fn nueva(campo: impl Into<String>, es: impl Into<String>, en: impl Into<String>) -> Self {
        Falla {
            campo: campo.into(),
            es: es.into(),
            en: en.into(),
        }
    }

    /// Una línea para la pantalla. `Auto` cuenta como español.
    pub fn texto(&self, idioma: Idioma) -> String {
        format!(
            "{}: {}",
            self.campo,
            if idioma == Idioma::En {
                &self.en
            } else {
                &self.es
            }
        )
    }
}
impl fmt::Display for Falla {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}: {} / {}", self.campo, self.es, self.en)
    }
}
impl std::error::Error for Falla {}
