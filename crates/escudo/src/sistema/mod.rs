//! De dónde sale la lista de quién escucha en cada puerto.
use crate::Programa;
use std::{net::IpAddr, path::PathBuf, sync::Arc};

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(windows)]
mod windows;

/// Un socket que espera visitas.
#[derive(Clone, Debug)]
pub struct Escucha {
    pub udp: bool,
    /// La dirección a la que se ató; `0.0.0.0` y `::` son todas.
    pub ip: IpAddr,
    pub puerto: u16,
    pub programa: Arc<Programa>,
    /// Hora en que nació el proceso, en la unidad de [`Origen::nacio`]. `None` si no se puede saber.
    pub nacio: Option<u64>,
}

/// Quién escucha en esta PC. El de verdad está en [`del_sistema`]; las pruebas usan uno de mentira.
pub trait Origen: Send {
    /// `None` si el sistema no contestó: se conserva lo que se sabía.
    fn leer(&mut self) -> Option<Vec<Escucha>>;
    /// Hora en que nació ese proceso, en la unidad que sea; `None` si ya no está. Los sistemas reutilizan los
    /// números, y esto es lo que distingue a dos procesos con el mismo.
    fn nacio(&mut self, _pid: u32) -> Option<u64> {
        Some(0)
    }
    /// La hora de ahora en el reloj de [`Origen::nacio`]. `None` si no se sabe: todo cuenta como que ya corría.
    fn ahora(&mut self) -> Option<u64> {
        None
    }
    /// Qué programa corre en cada proceso, escuche o no, y la hora en que nació.
    fn corriendo(&mut self) -> Vec<(Arc<Programa>, Option<u64>)> {
        Vec::new()
    }
    /// Programas a los que el Firewall de Windows no deja recibir nada.
    fn bloqueados(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
}

/// Las tablas de este sistema operativo.
pub fn del_sistema() -> Box<dyn Origen> {
    #[cfg(windows)]
    return Box::new(windows::Tablas::nuevas());
    #[cfg(target_os = "linux")]
    return Box::new(linux::Tablas::nuevas());
    #[cfg(not(any(windows, target_os = "linux")))]
    return Box::new(Nada);
}

/// Sin forma de saber quién escucha, nadie lo hace: todo queda cerrado.
#[cfg(not(any(windows, target_os = "linux")))]
struct Nada;
#[cfg(not(any(windows, target_os = "linux")))]
impl Origen for Nada {
    fn leer(&mut self) -> Option<Vec<Escucha>> {
        Some(Vec::new())
    }
}
