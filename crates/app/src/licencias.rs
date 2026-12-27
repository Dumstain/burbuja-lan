//! Las licencias de lo que va dentro del programa. La lista la arma `herramientas/licencias.py` antes de compilar lo que se
//! publica y viaja en el ejecutable: cada copia lleva la suya, y leerla no pide internet.
use anyhow::ensure;
use std::path::{Path, PathBuf};

/// Vacía en lo que no se compiló para publicar.
const LISTA: &str = include_str!(concat!(env!("OUT_DIR"), "/licencias.txt"));
/// Cómo se llama la copia que se abre, en la carpeta de datos.
pub const ARCHIVO: &str = "LICENCIAS.txt";

pub fn abrir(datos: &Path) -> anyhow::Result<()> {
    crate::sistema::abrir_archivo(&guardar(LISTA, datos)?)
}

/// La deja en un archivo, que se lee, se busca y se imprime mejor que en una hoja.
fn guardar(lista: &str, datos: &Path) -> anyhow::Result<PathBuf> {
    ensure!(!lista.is_empty(), "esta copia no se compiló para publicar");
    let ruta = datos.join(ARCHIVO);
    std::fs::write(&ruta, lista)?;
    Ok(ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guarda_la_de_esta_copia_y_sin_lista_no_se_abre_nada() {
        let datos = crate::sistema::carpeta_de_prueba("licencias");
        assert!(guardar("", &datos).is_err() && !datos.join(ARCHIVO).exists());
        std::fs::write(datos.join(ARCHIVO), "la de otra versión, más larga").unwrap();
        let ruta = guardar("MIT…", &datos).unwrap();
        assert_eq!(std::fs::read_to_string(ruta).unwrap(), "MIT…");
    }
}
