//! Lo que comparten todas las piezas. No conoce la red, ni Windows, ni la pantalla.
mod ajustes;
pub mod api;
pub mod enlace;
mod foto;
mod id;
pub mod paquete;

pub use id::{Id, IdMalo, base32, de_base32};

/// Cómo se llama el programa. Cambiarlo aquí basta: de aquí salen también las dos partes de la marca.
pub const NOMBRE: &str = "Burbuja LAN";
/// Quién lo publica.
pub const AUTOR: &str = "Dumstain";
/// Dónde está el código.
pub const CODIGO: &str = "https://github.com/Dumstain/burbuja-lan";

/// El nombre como se escribe en Linux, en carpetas y archivos: «burbuja-lan».
pub fn nombre_de_archivo() -> String {
    NOMBRE.to_lowercase().replace(' ', "-")
}

/// La marca: la palabra principal y su apellido, vacío si el nombre es de una sola palabra.
pub fn marca() -> (String, String) {
    en_dos(NOMBRE)
}

fn en_dos(nombre: &str) -> (String, String) {
    let nombre = nombre.to_lowercase();
    let (a, b) = nombre.split_once(' ').unwrap_or((&nombre, ""));
    (a.to_owned(), b.to_owned())
}

#[cfg(test)]
mod pruebas {
    /// Existen otros programas llamados «Burbuja»: con ese nombre a secas, lo nuestro caería en lo suyo.
    #[test]
    fn el_nombre_no_es_el_de_otro_programa() {
        assert_ne!(super::NOMBRE.to_lowercase(), "burbuja");
        assert_ne!(super::nombre_de_archivo(), "burbuja");
        assert!(!super::nombre_de_archivo().contains(' '));
    }

    #[test]
    fn la_marca_sale_del_nombre_con_o_sin_apellido() {
        let dos = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(super::en_dos("Burbuja LAN"), dos("burbuja", "lan"));
        assert_eq!(super::en_dos("Burbuja"), dos("burbuja", ""));
        let (nombre, apellido) = super::marca();
        assert!(!nombre.contains(' '), "el apellido va aparte: {nombre}");
        assert_eq!(
            format!("{nombre} {apellido}").trim(),
            super::NOMBRE.to_lowercase()
        );
    }
}
