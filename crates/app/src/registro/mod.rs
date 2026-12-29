//! Que el sistema conozca a Burbuja: abrir los enlaces `burbuja://` y aparecer en el menú. Solo para esta persona, sin
//! permisos de administrador. Nada de aquí se llama solo: lo pide la persona, y [`quitar`] lo deshace todo.
//!
//! En Windows además copia el programa a una carpeta fija: el que se bajó puede acabar borrado o movido.
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod sistema;

pub use sistema::{
    borrar_al_terminar, copia, instalar, limpiar, pasar_a_la_instalada, quitar, se_puede_quitar,
};
