//! Por qué falla o se acaba una conexión. Ningún mensaje lleva direcciones: se pueden registrar tal cual.
use iroh::endpoint::{ConnectError, ConnectingError, ConnectionError, VarInt};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Motivo {
    /// Se despidió, o cerró el programa.
    Adios = 0,
    /// No está, o dejó de estar, entre los permitidos.
    NoPermitido = 1,
    /// Llegó un mensaje más grande de lo permitido.
    Grande = 2,
    /// A un desconocido se le acabó el tiempo: no dijo nada, llevaba demasiado, o hacía falta su sitio.
    Callado = 3,
    /// La misma persona abrió otra conexión más nueva.
    Reemplazado = 4,
    /// No habla nuestro protocolo, o manda demasiada basura.
    NoSeEntiende = 5,
    /// Dejó de contestar: se fue la red o se apagó la computadora.
    SinRespuesta = 6,
    /// Cualquier otro corte.
    Roto = 7,
}

/// Fin de una conexión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cierre {
    pub motivo: Motivo,
    /// La cerramos nosotros.
    pub de_este_lado: bool,
}

impl Motivo {
    pub(crate) fn codigo(self) -> VarInt {
        VarInt::from_u32(self as u32)
    }
    fn de_codigo(c: u64) -> Motivo {
        use Motivo::*;
        [
            Adios,
            NoPermitido,
            Grande,
            Callado,
            Reemplazado,
            NoSeEntiende,
        ]
        .into_iter()
        .find(|m| *m as u64 == c)
        .unwrap_or(Roto)
    }
}

impl Cierre {
    /// `propio`: el motivo que anotamos si cerramos nosotros.
    pub(crate) fn de(e: &ConnectionError, propio: Option<Motivo>) -> Cierre {
        let ajeno = |motivo| Cierre {
            motivo,
            de_este_lado: false,
        };
        match e {
            ConnectionError::ApplicationClosed(c) => {
                ajeno(Motivo::de_codigo(c.error_code.into_inner()))
            }
            ConnectionError::TimedOut | ConnectionError::Reset => ajeno(Motivo::SinRespuesta),
            ConnectionError::LocallyClosed => Cierre {
                motivo: propio.unwrap_or(Motivo::Adios),
                de_este_lado: true,
            },
            _ => ajeno(Motivo::Roto),
        }
    }
}

/// Por qué no se pudo abrir algo o llegar a alguien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// El sistema no dejó abrir los puertos de red.
    SinRed,
    /// No hay forma de hablar con el puente.
    SinPuente,
    /// La llave no es válida, o es la nuestra.
    LlaveMala,
    /// Nunca ha publicado dónde encontrarla.
    NoEsta,
    /// Está anunciada, pero no contesta: lo normal es que tenga Burbuja cerrada.
    NoContesta,
    /// No nos deja entrar, o no la hemos permitido nosotros.
    NoPermitido,
    /// Usa un puente que no es de los nuestros: conectarse le enseñaría nuestra IP a su dueño.
    PuenteAjeno,
    /// La puerta o el cable ya se cerró.
    Cerrada,
    /// Contestó algo que no es Burbuja, o de otra versión.
    NoSeEntiende,
}

/// Qué pasó al buscar o publicar un número.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorNumero {
    NoExiste,
    /// Hay un registro, pero su llave no produce ese número: alguien lo pisó.
    Pisado,
    SinRed,
}

/// Qué pasó al mandar o recibir por un [`crate::Hilo`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorHilo {
    /// Se acabó: no sirve seguir llamando.
    Cerrado(Cierre),
    /// Llegó un mensaje entero que no se pudo leer (quizá de una versión más nueva). El siguiente se lee bien.
    NoSeEntiende,
    /// El mensaje que se quiso mandar pasa del tope. No se mandó nada.
    Grande,
    /// Solo en [`crate::Hilo::mandar_ya`]: la otra persona va atrasada y la cola está llena.
    Lleno,
}

impl Error {
    pub(crate) fn al_llamar(e: &ConnectError) -> Error {
        let e = match e {
            ConnectError::Connection { source, .. } => source,
            ConnectError::Connecting {
                source: ConnectingError::ConnectionError { source, .. },
                ..
            } => source,
            ConnectError::Connecting {
                source: ConnectingError::LocallyRejected { .. },
                ..
            } => {
                return Error::NoPermitido;
            }
            _ => return Error::NoContesta,
        };
        match e {
            // `refuse()` llega como un cierre de QUIC, sin código nuestro.
            ConnectionError::ConnectionClosed(_) => Error::NoPermitido,
            e => Error::al_cortarse(Cierre::de(e, None)),
        }
    }

    pub(crate) fn al_cortarse(c: Cierre) -> Error {
        match c.motivo {
            Motivo::NoPermitido | Motivo::Reemplazado => Error::NoPermitido,
            Motivo::Grande | Motivo::NoSeEntiende => Error::NoSeEntiende,
            _ => Error::NoContesta,
        }
    }
}

macro_rules! con_texto {
    ($($t:ty),*) => {$(
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                fmt::Debug::fmt(self, f)
            }
        }
        impl std::error::Error for $t {}
    )*};
}
con_texto!(Error, ErrorNumero, ErrorHilo, Cierre);
