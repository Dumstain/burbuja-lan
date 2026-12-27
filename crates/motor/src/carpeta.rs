//! Lo que el motor escribe en la carpeta de datos. «Borrar mi perfil» quita exactamente esto: la carpeta puede ser cualquiera
//! (la que diga `--datos`), y lo demás que haya en ella no es nuestro.
use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

/// De cada uno se escribe `<tema>.json`; al lado pueden quedar `<tema>.nuevo`, a medio guardar, y los `<tema>.json.roto`.
const TEMAS: [&str; 6] = [
    "perfil",
    "amigos",
    "pendientes",
    "numeros",
    "juegos",
    "ajustes",
];
const SUELTOS: [&str; 4] = [
    "llave",
    "llave.nuevo",
    "registro.txt",
    "registro.anterior.txt",
];
/// Cada carpeta que crea, qué nombre lleva lo que pone ahí y cómo termina.
const CARPETAS: [(&str, Nombre, &[&str]); 3] = [
    ("imagenes", es_huella, &["", "nuevo"]),
    ("iconos", es_huella, &["png", "a-medias"]),
    ("capsulas", es_clave, &["burbuja", "nueva"]),
];
type Nombre = fn(&str) -> bool;

/// Lo que hay ahora mismo en una carpeta de datos y es del motor.
#[derive(Debug, Default)]
pub struct Mio {
    pub archivos: Vec<PathBuf>,
    /// Para quitarlas si se quedaron vacías: puede haber algo de la persona adentro.
    pub carpetas: Vec<PathBuf>,
}

pub fn lo_mio(datos: &Path) -> Mio {
    let mut mio = Mio::default();
    for ruta in dentro_de(datos) {
        if ruta.file_name().and_then(OsStr::to_str).is_some_and(es_mio) {
            mio.archivos.push(ruta);
        }
    }
    for (nombre, sirve, finales) in CARPETAS {
        let carpeta = datos.join(nombre);
        // Un enlace a otra parte no lo hicimos nosotros.
        if !es_carpeta(&carpeta) {
            continue;
        }
        for ruta in dentro_de(&carpeta) {
            let tronco = ruta.file_stem().and_then(OsStr::to_str).unwrap_or_default();
            let fin = ruta.extension().unwrap_or_default().to_str();
            if sirve(tronco) && fin.is_some_and(|f| finales.contains(&f)) && !es_carpeta(&ruta) {
                mio.archivos.push(ruta);
            }
        }
        mio.carpetas.push(carpeta);
    }
    mio
}

fn es_mio(nombre: &str) -> bool {
    SUELTOS.contains(&nombre)
        || TEMAS.iter().any(|t| match nombre.strip_prefix(t) {
            Some(".json" | ".nuevo" | ".json.roto") => true,
            Some(resto) => resto
                .strip_prefix(".json.roto-")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
            None => false,
        })
}
fn es_huella(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
fn es_clave(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'z' | b'-'))
}

fn dentro_de(carpeta: &Path) -> impl Iterator<Item = PathBuf> {
    let dentro = fs::read_dir(carpeta).into_iter().flatten().flatten();
    dentro.map(|x| x.path())
}
fn es_carpeta(ruta: &Path) -> bool {
    fs::symlink_metadata(ruta).is_ok_and(|m| m.is_dir())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_lo_suyo_y_nada_mas() {
        for s in [
            "llave",
            "llave.nuevo",
            "perfil.json",
            "numeros.json",
            "juegos.nuevo",
            "amigos.json.roto",
            "amigos.json.roto-12",
            "registro.anterior.txt",
        ] {
            assert!(es_mio(s), "{s}");
        }
        for s in [
            "",
            "perfil",
            "llave.txt",
            "perfil.json.bak",
            "amigos.json.roto-",
            "amigos.json.roto-2a",
            "mis amigos.json",
            "ventana.json",
        ] {
            assert!(!es_mio(s), "{s}");
        }
        assert!(es_huella(&"0a".repeat(32)) && !es_huella("0a") && !es_huella(&"0A".repeat(32)));
        assert!(es_clave("granja-feliz") && !es_clave("Granja") && !es_clave(""));
    }
}
