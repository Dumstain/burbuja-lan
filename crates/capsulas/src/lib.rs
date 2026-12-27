//! Cápsulas de la comunidad: leerlas, guardarlas y correr sus servidores. El formato está en `docs/capsulas.md`.
//!
//! - [`leer`] comprueba una carpeta o un `.burbuja`; [`Tienda`] guarda las instaladas y conoce las incluidas.
//! - [`Manifiesto::pasos`] y [`Manifiesto::argumentos`] dan lo que toca a cada quien, ya con los datos de la sala.
//! - [`encender`] corre el servidor en JavaScript de una cápsula en un proceso encerrado; [`preparar`] arma la orden
//!   para un programa que la persona ya tiene. Los dos dan una [`Marcha`], que al soltarse lo apaga todo.
//! - [`encerrado`] es ese proceso: lo que Burbuja debe correr cuando la abren con `--capsula`.
mod encierro;
mod falla;
mod manifiesto;
mod marcha;
mod paquete;
mod programa;
mod puerto;
mod servidor;
mod tabla;
mod texto;
mod tienda;

pub use falla::{Falla, Resultado};
pub use manifiesto::{Clase, FichaPrograma, FichaServidor, Interprete, Manifiesto};
pub use marcha::{Marcha, Motivo};
pub use paquete::{Paquete, leer};
pub use programa::{OrdenPrograma, preparar};
pub use puerto::{Puerto, siempre_cerrado};
pub use servidor::{Persona, comprobar_encierro, encender, encerrado};
pub use texto::{DatosSala, Texto};
pub use tienda::Tienda;
