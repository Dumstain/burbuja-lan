//! Decide qué paquetes de la sala pueden llegar a esta computadora y cuáles pueden salir de ella.
//!
//! Lo que esta PC empieza, vuelve. Lo que empieza alguien de la sala solo pasa si en ese puerto escucha lo que es de la
//! sala, uno de los juegos de la persona o un programa que abrió estando en la burbuja. Lo que ya corría cuando entró
//! sigue cerrado, y también los servicios del sistema, las herramientas de trabajo y la lista de siempre cerrados.
mod conocidos;
mod cortafuegos;
mod escudo;
mod flujos;
mod programa;
mod puertas;
mod sistema;

pub use cortafuegos::bloqueado_por_windows;
pub use escudo::{Causa, Escudo, Veredicto};
pub use programa::{Dueno, Programa};
pub use puertas::{Marca, siempre_cerrado};
pub use sistema::{Escucha, Origen, del_sistema};
