//! Los videos de Burbuja (docs/video.md): la aplicación de verdad, sin ventana, con un cursor que toca los botones reales.
//!
//! ```text
//! cargo run --release -p app --no-default-features --features estudio --example video -- NOMBRE es|en CARPETA [desde hasta cada]
//! ```
//! `NOMBRE`: trailer, casa, casa-telefono, escudo o capsula. Deja el video sin sonido y, al lado, `NOMBRE-IDIOMA.sonidos.json`.
//! Para el video de presentación, `toma-…` y `foto-…` (ver `presentacion.rs`): cuadros sueltos y fotos, sin cursor.
//! Las portadas oficiales salen de la carpeta que diga `BURBUJA_PORTADAS`.
//! Con los tres números no graba: guarda como imagen un cuadro cada tantos segundos, para revisar.
mod camara;
mod compositor;
mod cortos;
mod cursor;
mod curva;
mod director;
mod portadas;
mod presentacion;
#[cfg(test)]
mod pruebas;
mod rodaje;
mod rotulista;
mod secuencias;
mod trailer;

use anyhow::{Context as _, bail};
use comun::api::Idioma;
use std::path::Path;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let uso = "se usa así: video trailer|casa|casa-telefono|escudo|capsula|toma-…|foto-… es|en CARPETA [desde hasta cada]";
    let (nombre, marca, carpeta) = match a.as_slice() {
        [n, i, c, ..] => (n.as_str(), i.as_str(), Path::new(c)),
        _ => bail!(uso),
    };
    let idioma = match marca {
        "es" => Idioma::Es,
        "en" => Idioma::En,
        _ => bail!(uso),
    };
    let numero = |i: usize| a.get(i).map(|x| x.parse::<f64>().context(uso)).transpose();
    let muestra = match (numero(3)?, numero(4)?, numero(5)?) {
        (Some(desde), Some(hasta), Some(cada)) => Some((desde, hasta, cada)),
        (None, ..) => None,
        _ => bail!(uso),
    };
    let obra = match nombre {
        "trailer" => trailer::obra(idioma)?,
        "casa" => cortos::casa(false)?,
        "casa-telefono" => cortos::casa(true)?,
        "escudo" => cortos::escudo(idioma)?,
        "capsula" => cortos::capsula(idioma, carpeta)?,
        _ => presentacion::obra(nombre, idioma)?.context(uso)?,
    };
    let nombre = nombre.trim_start_matches("foto-");
    rodaje::grabar(obra, idioma, &format!("{nombre}-{marca}"), carpeta, muestra)
}
