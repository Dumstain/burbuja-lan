//! Lo que se dicen Burbuja y el proceso encerrado: largo de 4 bytes y un mensaje `postcard`.
//!
//! El hijo se trata como a un desconocido: si alguien rompiera el motor de JavaScript, esto es lo único que tendría.
use crate::Persona;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{self, Read, Write},
    net::Ipv4Addr,
};

/// Lo más grande que acepta el hijo: el guion de una cápsula, que como mucho pesa 8 MB.
pub const TOPE_AL_HIJO: usize = 9 << 20;
/// Lo más grande que acepta Burbuja de él.
pub const TOPE_AL_PADRE: usize = 300 << 10;
/// Lo más que se puede mandar por TCP de una vez.
pub const TOPE_TCP: usize = 256 << 10;
/// El datagrama más grande que puede llegar.
pub const TOPE_DATAGRAMA: usize = 65_507;
/// El más grande que puede mandar una cápsula. Los juegos no pasan de unos 1400 bytes: uno enorme se partiría en decenas de
/// paquetes, y basta perder uno para perderlo entero.
pub const TOPE_UDP: usize = 8 << 10;
pub const TOPE_REGISTRO: usize = 500;

pub type Senas = (Ipv4Addr, u16);

/// Cada uno hace correr, como mucho, una función de la cápsula, y el hijo contesta [`AlPadre::Hecho`] al acabar.
#[derive(Debug, Serialize, Deserialize)]
pub enum AlHijo {
    Inicio {
        archivo: String,
        guion: String,
        ip: Ipv4Addr,
        puertos: Vec<String>,
        memoria: u64,
        gente: Vec<Persona>,
    },
    Gente(Vec<Persona>),
    Udp {
        puerto: u16,
        de: Senas,
        #[serde(with = "bytes")]
        datos: Vec<u8>,
    },
    Conecto {
        conexion: u32,
        puerto: u16,
        de: Senas,
    },
    Tcp {
        conexion: u32,
        #[serde(with = "bytes")]
        datos: Vec<u8>,
    },
    Cerro {
        conexion: u32,
    },
    Reloj {
        reloj: u32,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub enum AlPadre {
    /// Ya se encerró y espera el guion.
    Encerrado,
    Hecho,
    Udp {
        puerto: u16,
        a: Senas,
        #[serde(with = "bytes")]
        datos: Vec<u8>,
    },
    Tcp {
        conexion: u32,
        #[serde(with = "bytes")]
        datos: Vec<u8>,
    },
    Cerrar {
        conexion: u32,
    },
    Reloj {
        reloj: u32,
        ms: u32,
        repite: bool,
    },
    Parar {
        reloj: u32,
    },
    Registro(String),
    /// El guion no se pudo leer o falló antes de terminar de cargar.
    NoCarga(String),
    /// Solo con `--comprobar`: lo que el encierro no logró impedir.
    Comprobado(Vec<String>),
}

/// De una vez y no byte por byte.
mod bytes {
    use serde::{Deserializer, Serializer, de};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        struct V;
        impl de::Visitor<'_> for V {
            type Value = Vec<u8>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("bytes")
            }
            fn visit_bytes<E: de::Error>(self, b: &[u8]) -> Result<Vec<u8>, E> {
                Ok(b.to_vec())
            }
        }
        d.deserialize_bytes(V)
    }
}

pub fn escribir(w: &mut impl Write, m: &impl Serialize) -> io::Result<()> {
    let v = postcard::to_stdvec(m).map_err(io::Error::other)?;
    let largo = u32::try_from(v.len()).map_err(io::Error::other)?;
    w.write_all(&largo.to_le_bytes())?;
    w.write_all(&v)
}

/// `Ok(None)` si el otro lado cerró entre dos mensajes.
pub fn leer<T: DeserializeOwned>(r: &mut impl Read, tope: usize) -> io::Result<Option<T>> {
    let mut largo = [0u8; 4];
    match r.read_exact(&mut largo) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        r => r?,
    }
    let largo = u32::from_le_bytes(largo) as usize;
    let malo = |que| io::Error::new(io::ErrorKind::InvalidData, que);
    if largo > tope {
        return Err(malo("mensaje demasiado largo"));
    }
    let mut v = vec![0u8; largo];
    r.read_exact(&mut v)?;
    match postcard::take_from_bytes(&v) {
        Ok((m, [])) => Ok(Some(m)),
        _ => Err(malo("mensaje mal formado")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve_y_rechaza_basura() {
        let mut v = Vec::new();
        let m = AlPadre::Udp {
            puerto: 27900,
            a: (Ipv4Addr::LOCALHOST, 5),
            datos: (0..=255).collect(),
        };
        escribir(&mut v, &m).unwrap();
        assert_eq!(
            format!(
                "{:?}",
                leer::<AlPadre>(&mut &v[..], TOPE_AL_PADRE)
                    .unwrap()
                    .unwrap()
            ),
            format!("{m:?}")
        );
        // Cortado en cualquier punto: error, salvo que no haya empezado.
        for n in 0..v.len() {
            assert_eq!(
                leer::<AlPadre>(&mut &v[..n], TOPE_AL_PADRE).is_err(),
                n >= 4,
                "{n}"
            );
        }
        assert!(
            leer::<AlPadre>(&mut &[255u8, 255, 255, 255, 0][..], TOPE_AL_PADRE).is_err(),
            "no debe reservar 4 GB"
        );
        assert!(leer::<AlPadre>(&mut &[1u8, 0, 0, 0, 200][..], TOPE_AL_PADRE).is_err());
        assert!(
            leer::<AlPadre>(&mut &[2u8, 0, 0, 0, 1, 0][..], TOPE_AL_PADRE).is_err(),
            "sobran bytes"
        );
    }
}
