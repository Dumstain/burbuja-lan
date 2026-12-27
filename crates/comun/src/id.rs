use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use std::{fmt, str::FromStr};

/// Llave pública Ed25519 de una computadora: su identidad para siempre.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Id(pub [u8; 32]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdMalo;
impl fmt::Display for IdMalo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("identidad mal escrita")
    }
}
impl std::error::Error for IdMalo {}

const LETRAS: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Texto en base32 sin relleno, en minúsculas: se puede dictar y no distingue mayúsculas al leer.
pub fn base32(datos: &[u8]) -> String {
    let mut s = String::with_capacity(datos.len().div_ceil(5) * 8);
    let (mut bolsa, mut bits) = (0u32, 0u32);
    for &b in datos {
        bolsa = bolsa << 8 | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            s.push(LETRAS[(bolsa >> bits & 31) as usize] as char);
        }
    }
    if bits > 0 {
        s.push(LETRAS[(bolsa << (5 - bits) & 31) as usize] as char);
    }
    s
}

/// Lo contrario de [`base32`]. Rechaza letras ajenas y sobrantes que no sean cero.
pub fn de_base32(s: &str) -> Option<Vec<u8>> {
    let (mut bolsa, mut bits, mut v) = (0u32, 0u32, Vec::with_capacity(s.len() * 5 / 8));
    for c in s.bytes() {
        let n = match c.to_ascii_lowercase() {
            c @ b'a'..=b'z' => c - b'a',
            c @ b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        bolsa = bolsa << 5 | n as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            v.push((bolsa >> bits) as u8);
            bolsa &= (1 << bits) - 1;
        }
    }
    (bolsa == 0 && bits < 5).then_some(v)
}

impl Id {
    /// Ocho letras, para los registros y como nombre de quien no dio ninguno. **No sirve para reconocer a nadie**: son 40
    /// bits, y otra persona puede fabricar una llave con las mismas. Para comparar identidades está el número de 16 cifras.
    pub fn corta(&self) -> String {
        base32(&self.0[..5])
    }
}
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&base32(&self.0))
    }
}
impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Id({})", self.corta())
    }
}
impl FromStr for Id {
    type Err = IdMalo;
    fn from_str(s: &str) -> Result<Self, IdMalo> {
        de_base32(s.trim())
            .and_then(|v| v.try_into().ok())
            .map(Id)
            .ok_or(IdMalo)
    }
}
// En JSON y TOML viaja como texto; en binario, como 32 bytes.
impl Serialize for Id {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            s.collect_str(self)
        } else {
            self.0.serialize(s)
        }
    }
}
impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if d.is_human_readable() {
            String::deserialize(d)?.parse().map_err(D::Error::custom)
        } else {
            <[u8; 32]>::deserialize(d).map(Id)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve() {
        for n in 0..70u8 {
            let v: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37) ^ n).collect();
            assert_eq!(de_base32(&base32(&v)).unwrap(), v);
        }
        let id = Id(std::array::from_fn(|i| i as u8 * 7));
        assert_eq!(id.to_string().len(), 52);
        assert_eq!(id.to_string().to_uppercase().parse::<Id>().unwrap(), id);
    }

    #[test]
    fn rechaza_lo_raro() {
        for s in [
            "",
            "abc",
            "hola mundo",
            &"a".repeat(51),
            &"a".repeat(53),
            &"1".repeat(52),
        ] {
            assert_eq!(s.parse::<Id>(), Err(IdMalo), "{s}");
        }
        // El último carácter solo aporta un bit: con otros sobrantes habría dos textos para la misma llave.
        assert!((String::from("a").repeat(51) + "b").parse::<Id>().is_err());
    }
}
