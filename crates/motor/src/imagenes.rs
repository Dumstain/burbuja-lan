//! Fotos de las personas, guardadas por su huella en `imagenes/`.
use crate::guardado::{escribir, leer_acotado};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage,
    codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use std::{
    collections::HashSet,
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError, RwLock},
};

pub(crate) type Huella = [u8; 32];

const TOPE_MIA: u64 = 20 << 20;
const LADO_MIA: u32 = 8000;
/// De mi foto ya achicada. Las más chicas son para la que no cabe en su peso con ninguna calidad.
const LADOS: [u32; 3] = [512, 384, 256];
const PESO_MIA: usize = 90 << 10;
/// De otra persona.
pub(crate) const PESO_AJENA: usize = 200 << 10;
const LADO_AJENA: u32 = 512;
const TIPOS: [ImageFormat; 4] = [
    ImageFormat::Png,
    ImageFormat::Jpeg,
    ImageFormat::WebP,
    ImageFormat::Bmp,
];

pub(crate) struct Album {
    carpeta: PathBuf,
    /// Para contestarle a la pantalla sin tocar el disco.
    tengo: RwLock<HashSet<Huella>>,
    /// Mi foto más nueva: entre guardarla y que el cerebro se entere, no debe borrarla una limpieza.
    mia: Mutex<Option<Huella>>,
}

impl Album {
    pub fn abrir(datos: &Path) -> Self {
        let carpeta = datos.join("imagenes");
        let tengo = fs::read_dir(&carpeta)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| de_nombre(e.file_name().to_str()?))
            .collect();
        Album {
            carpeta,
            tengo: RwLock::new(tengo),
            mia: Mutex::default(),
        }
    }

    fn ruta(&self, h: &Huella) -> PathBuf {
        self.carpeta
            .join(blake3::Hash::from_bytes(*h).to_hex().as_str())
    }
    pub fn dar(&self, h: &Huella) -> Option<PathBuf> {
        self.tengo
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(h)
            .then(|| self.ruta(h))
    }
    pub fn leer(&self, h: &Huella) -> Option<Vec<u8>> {
        leer_acotado(&self.dar(h)?, PESO_AJENA as u64).ok()
    }

    fn guardar(&self, datos: &[u8]) -> io::Result<Huella> {
        let h = *blake3::hash(datos).as_bytes();
        let mut c = fs::DirBuilder::new();
        c.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut c, 0o700);
        c.create(&self.carpeta)?;
        escribir(&self.ruta(&h), datos)?;
        self.tengo
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(h);
        Ok(h)
    }

    /// Mi foto nueva: derecha, cuadrada, chica y sin metadatos (una foto de teléfono lleva dónde se tomó).
    pub fn poner_mia(&self, ruta: &Path) -> Option<Huella> {
        let chica = achicar(&leer_acotado(ruta, TOPE_MIA).ok()?)?;
        *self.mia.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(*blake3::hash(&chica).as_bytes());
        self.guardar(&chica).ok()
    }

    /// Una que llegó de otra persona. Falso si no es la que se pidió o no es una imagen razonable.
    pub fn poner_ajena(&self, h: &Huella, datos: &[u8]) -> bool {
        datos.len() <= PESO_AJENA
            && blake3::hash(datos) == *h
            && descifrar(datos, LADO_AJENA).is_some()
            && self.guardar(datos).is_ok()
    }

    /// Borra las que ya nadie usa.
    pub fn limpiar(&self, usadas: &HashSet<Huella>) {
        let mia = *self.mia.lock().unwrap_or_else(PoisonError::into_inner);
        let mut tengo = self.tengo.write().unwrap_or_else(PoisonError::into_inner);
        tengo.retain(|h| {
            usadas.contains(h) || mia == Some(*h) || fs::remove_file(self.ruta(h)).is_err()
        });
    }
}

fn de_nombre(n: &str) -> Option<Huella> {
    blake3::Hash::from_hex(n).ok().map(|h| *h.as_bytes())
}

/// Lee una imagen con límites y ya derecha según lo que diga la cámara.
fn descifrar(datos: &[u8], lado: u32) -> Option<DynamicImage> {
    let mut lector = ImageReader::new(Cursor::new(datos))
        .with_guessed_format()
        .ok()?;
    lector.format().filter(|f| TIPOS.contains(f))?;
    let mut limites = Limits::default();
    (limites.max_image_width, limites.max_image_height) = (Some(lado), Some(lado));
    limites.max_alloc = Some(u64::from(lado) * u64::from(lado) * 8 + (8 << 20));
    lector.limits(limites);
    let mut d = lector.into_decoder().ok()?;
    let giro = d.orientation().ok()?;
    let mut imagen = DynamicImage::from_decoder(d).ok()?;
    imagen.apply_orientation(giro);
    Some(imagen)
}

fn achicar(datos: &[u8]) -> Option<Vec<u8>> {
    let imagen = descifrar(datos, LADO_MIA)?;
    let lado = imagen.width().min(imagen.height());
    let (x, y) = ((imagen.width() - lado) / 2, (imagen.height() - lado) / 2);
    let cuadrada = imagen.crop_imm(x, y, lado, lado);
    LADOS.into_iter().find_map(|lado| {
        let chica = cuadrada
            .resize_exact(lado, lado, FilterType::CatmullRom)
            .to_rgba8();
        // JPEG no tiene transparencia: lo transparente queda blanco.
        let sobre_blanco = RgbImage::from_fn(lado, lado, |x, y| {
            let [r, g, b, a] = chica.get_pixel(x, y).0.map(u32::from);
            Rgb([r, g, b].map(|c| ((c * a + 255 * (255 - a)) / 255) as u8))
        });
        [90, 80, 65, 45, 25].into_iter().find_map(|calidad| {
            let mut v = vec![];
            sobre_blanco
                .write_with_encoder(JpegEncoder::new_with_quality(&mut v, calidad))
                .ok()?;
            (v.len() <= PESO_MIA).then_some(v)
        })
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::Carpeta;

    fn ruido(ancho: u32, alto: u32) -> DynamicImage {
        let mut s = 1u32;
        RgbImage::from_fn(ancho, alto, |_, _| {
            s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Rgb([(s >> 24) as u8, (s >> 16) as u8, (s >> 8) as u8])
        })
        .into()
    }
    fn en(imagen: &DynamicImage, tipo: ImageFormat) -> Vec<u8> {
        let mut v = Cursor::new(vec![]);
        imagen.write_to(&mut v, tipo).unwrap();
        v.into_inner()
    }

    #[test]
    fn la_mia_queda_chica_derecha_y_sin_datos_de_la_camara() {
        // Arriba roja y abajo azul, con la nota EXIF de «girada 180 grados».
        let foto = RgbImage::from_fn(900, 600, |_, y| {
            if y < 300 {
                Rgb([250, 0, 0])
            } else {
                Rgb([0, 0, 250])
            }
        });
        let jpg = en(&foto.into(), ImageFormat::Jpeg);
        let mut exif = b"\xff\xe1\x00\x22Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x03\0\0\0\0\0\0".to_vec();
        assert_eq!(exif.len(), 0x22 + 2);
        let mut con_nota = jpg[..2].to_vec();
        con_nota.append(&mut exif);
        con_nota.extend_from_slice(&jpg[2..]);

        let c = Carpeta::nueva("foto");
        let (ruta, album) = (c.ruta().join("yo.jpg"), Album::abrir(c.ruta()));
        fs::write(&ruta, con_nota).unwrap();
        let h = album.poner_mia(&ruta).unwrap();
        let guardada = album.leer(&h).unwrap();
        assert!(guardada.len() <= PESO_MIA && !guardada.windows(4).any(|v| v == b"Exif"));
        let i = image::load_from_memory(&guardada).unwrap().to_rgb8();
        assert_eq!(i.dimensions(), (512, 512));
        assert!(
            i.get_pixel(256, 20).0[2] > 200 && i.get_pixel(256, 490).0[0] > 200,
            "no quedó derecha"
        );
        // Se encuentra al volver a abrir, y se borra cuando nadie la usa.
        let album = Album::abrir(c.ruta());
        assert!(album.dar(&h).unwrap().is_file());
        album.limpiar(&HashSet::from([h]));
        assert!(album.dar(&h).is_some());
        album.limpiar(&HashSet::new());
        assert!(album.dar(&h).is_none() && !album.ruta(&h).exists());
    }

    /// Cada punto de un color puro distinto al de junto: lo que peor se comprime.
    fn confeti(lado: u32) -> DynamicImage {
        let mut s = 7u32;
        RgbImage::from_fn(lado, lado, |_, _| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            Rgb([s, s >> 1, s >> 2].map(|b| (b & 1) as u8 * 255))
        })
        .into()
    }

    #[test]
    fn la_peor_foto_cabe_en_su_peso() {
        for (foto, lados) in [
            (ruido(700, 500), 512..=512),
            (confeti(512), 256..=384),
            (confeti(384), 256..=384),
        ] {
            let v = achicar(&en(&foto, ImageFormat::Png)).expect("ninguna calidad cupo");
            assert!(v.len() <= PESO_MIA);
            let lado = image::load_from_memory(&v).unwrap().width();
            assert!(lados.contains(&lado), "{lado}");
        }
        for malo in [&b""[..], b"GIF89a", b"<svg/>", &[0; 5000]] {
            assert!(achicar(malo).is_none());
        }
    }

    #[test]
    fn las_ajenas_con_limites() {
        let c = Carpeta::nueva("ajenas");
        let album = Album::abrir(c.ruta());
        let huella = |d: &[u8]| *blake3::hash(d).as_bytes();
        let buena = en(&ruido(200, 200), ImageFormat::Jpeg);
        assert!(
            !album.poner_ajena(&[0; 32], &buena),
            "no es la que se pidió"
        );
        assert!(album.poner_ajena(&huella(&buena), &buena));
        let (ancha, pesada) = (
            en(&ruido(513, 10), ImageFormat::Jpeg),
            en(&ruido(400, 400), ImageFormat::Png),
        );
        assert!(pesada.len() > PESO_AJENA);
        for mala in [&ancha[..], &pesada, b"MZ no soy una imagen", &buena[..100]] {
            assert!(!album.poner_ajena(&huella(mala), mala));
        }
        assert_eq!(fs::read_dir(c.ruta().join("imagenes")).unwrap().count(), 1);
    }
}
