//! La tarjeta de red virtual. La app la abre con [`abrir`] y nunca tiene permisos de administrador: los tiene un
//! proceso aparte, el ayudante, que es este mismo ejecutable corriendo [`ayudante`].
//!
//! Quien use este crate debe, al principio de `main` y antes de tocar nada más, mirar si el primer argumento es
//! [`MODO`] y en ese caso salir con el número que devuelva [`ayudante`].

// En Linux los avisos «a todos» salen por la tarjeta gracias a una ruta: no se capturan ni se reescriben.
#[cfg_attr(not(windows), allow(dead_code))]
mod avisos;
mod cliente;
/// No toca el sistema: sus pruebas corren también aquí.
#[cfg(all(windows, test))]
#[path = "linux/puro.rs"]
mod linux_puro;
mod mensaje;
mod mentira;
mod otras;
#[cfg(not(windows))]
#[path = "linux/mod.rs"]
mod sistema;
#[cfg(windows)]
#[path = "windows/mod.rs"]
mod sistema;

use bytes::Bytes;
use std::{fmt, net::Ipv4Addr, pin::Pin, sync::Arc};
use tokio::sync::mpsc::UnboundedSender;

pub use mensaje::MAX_PAQUETE;
pub use mentira::{Programas, de_mentira};
pub use otras::es_de_casa;

/// Primer argumento con el que el ejecutable se convierte en ayudante.
pub const MODO: &str = "--adaptador";
/// Cuántos grupos de multidifusión se pueden pedir.
pub const MAX_GRUPOS: usize = 16;
/// Cuántas direcciones de las otras tarjetas de los demás se pueden llevar a la burbuja.
pub const MAX_OTRAS: usize = 64;

/// Lo único que se le puede pedir a la tarjeta. La red siempre es /24.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Dentro de `192.168.0.0/16`, y no puede terminar en 0 ni en 255.
    pub ip: Ipv4Addr,
    /// De 576 a 1500.
    pub mtu: u16,
    /// Grupos de multidifusión que usa el juego de la sala.
    pub grupos: Vec<Ipv4Addr>,
}
impl Config {
    /// La app lo llama antes de pedir permiso; el ayudante lo repite porque no se fía de nadie.
    pub fn comprobar(&self) -> Result<(), Fallo> {
        let [a, b, _, d] = self.ip.octets();
        if (a, b) != (192, 168) || d == 0 || d == 255 {
            return Err(Fallo::Sistema("esa dirección no es de una burbuja".into()));
        }
        if !(576..=1500).contains(&self.mtu) {
            return Err(Fallo::Sistema(format!(
                "tamaño de paquete fuera de rango: {}",
                self.mtu
            )));
        }
        comprobar_grupos(&self.grupos)
    }
}

/// Se aceptan grupos de juegos. No los que usa el propio sistema: `224.0.0.0/24` (control de la red, mDNS y LLMNR)
/// ni el de SSDP.
pub(crate) fn comprobar_grupos(g: &[Ipv4Addr]) -> Result<(), Fallo> {
    if g.len() > MAX_GRUPOS {
        return Err(Fallo::Sistema(format!("demasiados grupos: {}", g.len())));
    }
    let malo =
        |g: &Ipv4Addr| !g.is_multicast() || g.octets()[..3] == [224, 0, 0] || *g == avisos::SSDP;
    match g.iter().any(malo) {
        true => Err(Fallo::Sistema("ese grupo no es de un juego".into())),
        false => Ok(()),
    }
}

/// Por qué no hay tarjeta. Los textos son detalle técnico: nunca llevan una IP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fallo {
    /// La persona dijo que no, o no es administradora.
    PermisoNegado,
    /// Otra Burbuja de esta PC ya tiene la tarjeta.
    YaHayOtra,
    /// Este sistema no puede tener la tarjeta.
    NoCompatible,
    /// Otra tarjeta de esta PC ya usa la misma red: hay que elegir otra.
    RedOcupada,
    Sistema(String),
}
impl fmt::Display for Fallo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Fallo::PermisoNegado => "no se dio permiso para crear la tarjeta de red",
            Fallo::YaHayOtra => "otra Burbuja ya está usando la tarjeta de red",
            Fallo::NoCompatible => "este sistema no puede crear la tarjeta de red",
            Fallo::RedOcupada => "otra tarjeta de esta PC ya usa esa red",
            Fallo::Sistema(s) => s,
        })
    }
}
impl std::error::Error for Fallo {}

/// Lo que va pasando con la tarjeta, para contárselo a la persona.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Aviso {
    /// El sistema está mostrando su ventana de permiso.
    PidiendoPermiso,
    /// Hubo permiso: creando la tarjeta. La primera vez puede tardar varios segundos.
    Preparando,
    /// Se murió sin que nadie la cerrara. Después de esto [`Tarjeta::siguiente`] devuelve `None`.
    Murio(Fallo),
}
pub type Avisos = UnboundedSender<Aviso>;

pub type Futuro<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// La tarjeta ya lista. Soltar el último `Arc` también la cierra, pero sin esperar a que termine la limpieza.
pub trait Tarjeta: Send + Sync {
    fn ip(&self) -> Ipv4Addr;
    /// Espera el siguiente paquete que un programa de esta PC manda hacia la burbuja. Siempre es IPv4 bien formado, de
    /// [`MAX_PAQUETE`] bytes como mucho. `None`: la tarjeta se cerró o se murió. Se puede abandonar a medias sin perder nada.
    fn siguiente(&self) -> Futuro<'_, Option<Bytes>>;
    /// Entrega a esta PC un paquete que llegó de la burbuja. Nunca espera: si no cabe o está mal formado, se pierde y
    /// devuelve `false`.
    fn escribir(&self, paquete: Bytes) -> bool;
    /// Cambia los grupos de multidifusión que se vigilan.
    fn poner_grupos(&self, grupos: Vec<Ipv4Addr>) -> Result<(), Fallo>;
    /// Lo que se le mande a estas direcciones sale por aquí, y lo que llegue de ellas entra. Es la lista completa. El ayudante deja fuera
    /// las que le quitarían algo a esta PC, sin avisar: a esas se les sigue hablando por donde siempre.
    fn poner_otras(&self, otras: Vec<Ipv4Addr>) -> Result<(), Fallo>;
    /// Quita la tarjeta y su rastro. Espera a que termine, con un límite de unos segundos.
    fn cerrar(&self) -> Futuro<'_, ()>;
}

/// Pide permiso a la persona, lanza el ayudante y espera a que la tarjeta esté lista. Si se abandona a medias, el
/// ayudante se da cuenta y limpia solo.
pub async fn abrir(config: Config, avisos: Avisos) -> Result<Arc<dyn Tarjeta>, Fallo> {
    config.comprobar()?;
    sistema::abrir(config, avisos).await
}

/// Las direcciones IPv4 de esta PC, con el largo de su red. No pide permisos.
pub fn direcciones() -> Vec<(Ipv4Addr, u8)> {
    sistema::direcciones()
}

/// Todo lo que hace el proceso con permisos. `argumentos` es lo que sigue a [`MODO`]. Devuelve con qué número salir.
pub fn ayudante(argumentos: &[String]) -> i32 {
    sistema::ayudante(argumentos)
}

/// Quita lo que pudo quedar en esta PC: reglas del firewall, archivos, restos del registro y el controlador, si lo trajo Burbuja. Pide
/// permiso a la persona. No se puede hacer con la tarjeta abierta.
pub async fn quitar_de_esta_pc() -> Result<(), Fallo> {
    sistema::quitar().await
}

/// ¿Un corte (se fue la luz, mataron al ayudante) dejó puesta alguna regla del firewall o carpeta? No pide permisos. Sirve
/// para preguntar al abrir la app y ofrecer [`quitar_de_esta_pc`]; abrir otra sala también lo limpia. Puede tardar unas
/// décimas de segundo. En Linux siempre es `false`: nada de lo que se pone se guarda en el disco.
pub fn hay_restos() -> bool {
    #[cfg(windows)]
    return sistema::hay_restos();
    #[cfg(not(windows))]
    false
}

/// ¿Hay algo que [`quitar_de_esta_pc`] pueda quitar? Quien nunca abrió una burbuja no tiene por qué ver el permiso. No pide
/// permisos y puede tardar una décima de segundo. El controlador que trajo otro programa no cuenta. En Linux siempre es `false`.
pub fn hay_que_quitar() -> bool {
    #[cfg(windows)]
    return sistema::hay_que_quitar();
    #[cfg(not(windows))]
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn direcciones_de_los_demas() {
        use crate::otras::comprobar_otras;
        let ip = |n: u32| Ipv4Addr::from((26 << 24) + n);
        let muchas = |n| (0..n).map(ip).collect::<Vec<_>>();
        assert!(comprobar_otras(&[]).is_ok());
        assert!(comprobar_otras(&muchas(MAX_OTRAS as u32)).is_ok());
        assert!(comprobar_otras(&muchas(MAX_OTRAS as u32 + 1)).is_err());
        assert!(comprobar_otras(&[ip(1), Ipv4Addr::new(8, 8, 8, 8)]).is_err());
    }

    #[test]
    fn solo_redes_de_burbuja() {
        let c = |ip: [u8; 4], mtu, grupos: &[[u8; 4]]| {
            Config {
                ip: ip.into(),
                mtu,
                grupos: grupos.iter().map(|g| (*g).into()).collect(),
            }
            .comprobar()
            .is_ok()
        };
        assert!(c([192, 168, 213, 1], 1400, &[[224, 0, 2, 60]]));
        assert!(c([192, 168, 0, 254], 576, &[]) && c([192, 168, 255, 2], 1500, &[]));
        for ip in [
            [10, 0, 0, 1],
            [192, 169, 1, 1],
            [192, 168, 1, 0],
            [192, 168, 1, 255],
            [127, 0, 0, 1],
            [0; 4],
            [255; 4],
            [8, 8, 8, 8],
        ] {
            assert!(!c(ip, 1400, &[]), "{ip:?}");
        }
        for mtu in [0, 575, 1501, u16::MAX] {
            assert!(!c([192, 168, 213, 1], mtu, &[]), "{mtu}");
        }
        for g in [
            [224, 0, 0, 251],
            [224, 0, 0, 1],
            [239, 255, 255, 250],
            [192, 168, 213, 255],
            [255; 4],
            [8, 8, 8, 8],
        ] {
            assert!(!c([192, 168, 213, 1], 1400, &[g]), "{g:?}");
        }
        assert!(!c(
            [192, 168, 213, 1],
            1400,
            &[[224, 0, 2, 60]; MAX_GRUPOS + 1]
        ));
    }
}
