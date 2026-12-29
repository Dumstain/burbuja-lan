//! Las portadas de los juegos de los videos. Las oficiales no son nuestras y no van en el repositorio: salen de la carpeta que diga
//! `BURBUJA_PORTADAS`. Sin ella, las que hicimos.
use anyhow::Context as _;
use image::DynamicImage;
use std::path::{Path, PathBuf};

/// Lo que mide de ancho el lugar de una portada en la hoja «Juegos», por cada punto de alto.
const LUGAR: f32 = 3. / 4.;
/// El color de un lugar vacío: apenas más oscuro que la hoja.
const HUECO: [u8; 3] = [0xe4, 0xf1, 0xf8];

/// Deja en `destino` la portada de cada juego, por su identificador.
pub fn preparar(
    juegos: &[&'static str],
    destino: &Path,
) -> anyhow::Result<Vec<(&'static str, PathBuf)>> {
    let suyas = std::env::var_os("BURBUJA_PORTADAS").map(PathBuf::from);
    let nuestras = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pagina/src/caratulas");
    let carpeta = suyas.unwrap_or(nuestras);
    std::fs::create_dir_all(destino)?;
    let una = |id: &&'static str| {
        let hay = ["jpg", "png", "webp"].map(|e| carpeta.join(format!("{id}.{e}")));
        let ruta = hay.iter().find(|r| r.exists());
        let ruta =
            ruta.with_context(|| format!("no está la portada de {id} en {}", carpeta.display()))?;
        let sale = destino.join(format!("{id}.png"));
        encajar(image::open(ruta)?, id).save(&sale)?;
        Ok((*id, sale))
    };
    juegos.iter().map(una).collect()
}

/// La recorta a la forma de su lugar sin tocar lo que lleva escrito: la que es más ancha pierde del lado izquierdo; la que es más
/// alta, mitad arriba y mitad abajo, y la de Blur, que tiene letras hasta el pie, solo arriba.
fn encajar(i: DynamicImage, id: &str) -> DynamicImage {
    let (w, h) = (i.width(), i.height());
    let ancho = w.min((h as f32 * LUGAR).round() as u32);
    let alto = h.min((w as f32 / LUGAR).round() as u32);
    let arriba = if id == "blur" {
        h - alto
    } else {
        (h - alto) / 2
    };
    i.crop_imm(w - ancho, arriba, ancho, alto)
}

/// Lo que queda en la hoja cuando las portadas se despegan de ella.
pub fn hueco(destino: &Path) -> anyhow::Result<PathBuf> {
    let ruta = destino.join("hueco.png");
    image::RgbImage::from_pixel(60, 80, image::Rgb(HUECO)).save(&ruta)?;
    Ok(ruta)
}
