//! La foto de una persona: una de las figuras incluidas o una imagen propia.
use serde::{Deserialize, Serialize};

/// Una de las figuras incluidas o una imagen propia, que se guarda por su huella.
/// En texto: `figura:gota` o `imagen:<64 hexadecimales>`. Una figura que esta versión no conoce se lee como la de fábrica: quien
/// tenga una Burbuja más nueva puede haber elegido una que aquí no está.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum Foto {
    Figura(Figura),
    Imagen([u8; 32]),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Figura {
    #[default]
    Gota,
    Margarita,
    Pez,
    Mariposa,
    Hoja,
    Globo,
    Planeta,
    Catarina,
    Tortuga,
    Medusa,
    Nube,
    Rana,
}
impl Figura {
    /// En el orden en que se ofrecen.
    pub const TODAS: [Figura; 12] = [
        Self::Gota,
        Self::Margarita,
        Self::Pez,
        Self::Mariposa,
        Self::Hoja,
        Self::Globo,
        Self::Planeta,
        Self::Catarina,
        Self::Tortuga,
        Self::Medusa,
        Self::Nube,
        Self::Rana,
    ];
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Gota => "gota",
            Self::Margarita => "margarita",
            Self::Pez => "pez",
            Self::Mariposa => "mariposa",
            Self::Hoja => "hoja",
            Self::Globo => "globo",
            Self::Planeta => "planeta",
            Self::Catarina => "catarina",
            Self::Tortuga => "tortuga",
            Self::Medusa => "medusa",
            Self::Nube => "nube",
            Self::Rana => "rana",
        }
    }
    fn de_nombre(nombre: &str) -> Self {
        let suya = Self::TODAS.into_iter().find(|f| f.nombre() == nombre);
        suya.unwrap_or_default()
    }
}
impl Default for Foto {
    fn default() -> Self {
        Foto::Figura(Figura::default())
    }
}
impl From<Foto> for String {
    fn from(f: Foto) -> String {
        match f {
            Foto::Figura(x) => format!("figura:{}", x.nombre()),
            Foto::Imagen(h) => h
                .iter()
                .fold(String::from("imagen:"), |s, b| s + &format!("{b:02x}")),
        }
    }
}
impl TryFrom<String> for Foto {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        const MALA: &str = "foto mal escrita";
        if let Some(n) = s.strip_prefix("figura:") {
            return Ok(Foto::Figura(Figura::de_nombre(n)));
        }
        let h = s
            .strip_prefix("imagen:")
            .filter(|h| h.len() == 64 && h.is_ascii())
            .ok_or(MALA)?;
        let mut v = [0u8; 32];
        for (i, b) in v.iter_mut().enumerate() {
            *b = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).map_err(|_| MALA)?;
        }
        Ok(Foto::Imagen(v))
    }
}

pub(crate) mod figura_texto {
    use super::Figura;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(f: &Figura, s: S) -> Result<S::Ok, S::Error> {
        f.nombre().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Figura, D::Error> {
        Ok(Figura::de_nombre(&String::deserialize(d)?))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn foto_en_texto() {
        for f in Figura::TODAS
            .map(Foto::Figura)
            .into_iter()
            .chain([Foto::Imagen([0xa7; 32])])
        {
            assert_eq!(Foto::try_from(String::from(f.clone())).unwrap(), f);
        }
        for mala in ["", "gota", "imagen:12", "imagen:zz", "imagen:ñ"] {
            assert!(Foto::try_from(mala.to_string()).is_err(), "{mala}");
        }
        assert!(Foto::try_from(format!("imagen:{}é", "a".repeat(62))).is_err());
    }

    /// Lo que mande una versión futura con más figuras no rompe a esta: se ve la de fábrica.
    #[test]
    fn una_figura_que_no_conozco_se_ve_como_la_de_fabrica() {
        for futura in ["figura:delfin", "figura:", "figura:Gota", "figura:ñandú 🎈"] {
            let leida = Foto::try_from(futura.to_string());
            assert_eq!(leida, Ok(Foto::default()), "{futura}");
        }
    }
}
