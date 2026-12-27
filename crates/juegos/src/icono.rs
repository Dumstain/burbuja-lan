//! Sacar el icono de un juego y guardarlo como PNG de hasta 256 píxeles de lado.
use crate::{
    acceso, leer_acotado,
    recursos::{self, Pe, u16_en, u32_en},
};
use image::{ImageFormat, RgbaImage, imageops};
use std::{
    io,
    path::{Path, PathBuf},
};

const LADO: u32 = 256;
/// Ningún icono es mayor; una imagen que diga serlo no se abre.
const LADO_MAXIMO: u32 = 1024;
const FIRMA_PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Escribe en `destino` el icono más grande de `programa`: un `.exe`, un `.ico`, un `.png` o, en Linux, un `.desktop`
/// o un programa que algún `.desktop` abra. `Ok(false)` si no tiene ninguno que se entienda.
pub fn icono(programa: &Path, destino: &Path) -> io::Result<bool> {
    let Some(mut imagen) = imagen_de(programa) else {
        return Ok(false);
    };
    let mayor = imagen.width().max(imagen.height());
    if mayor > LADO {
        let medida = |n: u32| (n * LADO / mayor).max(1);
        imagen = imageops::resize(
            &imagen,
            medida(imagen.width()),
            medida(imagen.height()),
            imageops::FilterType::Lanczos3,
        );
    }
    if let Some(carpeta) = destino.parent() {
        std::fs::create_dir_all(carpeta)?;
    }
    // Se escribe aparte y se renombra: quien lo esté mirando nunca ve media imagen.
    let medio = destino.with_extension("a-medias");
    imagen
        .save_with_format(&medio, ImageFormat::Png)
        .map_err(io::Error::other)?;
    std::fs::rename(&medio, destino)?;
    Ok(true)
}

fn imagen_de(programa: &Path) -> Option<RgbaImage> {
    use std::io::Read;
    let mut inicio = Vec::new();
    std::fs::File::open(programa)
        .ok()?
        .take(8)
        .read_to_end(&mut inicio)
        .ok()?;
    if inicio.starts_with(b"MZ") {
        de_ejecutable(programa)
    } else if inicio.starts_with(&[0, 0, 1, 0]) {
        de_ico(&leer_acotado(programa, 16 << 20)?)
    } else if inicio.starts_with(FIRMA_PNG) {
        png(&leer_acotado(programa, 16 << 20)?)
    } else if programa.extension().is_some_and(|e| e == "desktop") {
        del_tema(&acceso::desktop(programa)?.icono?, &carpetas_de_datos())
    } else if inicio.starts_with(b"\x7fELF") || inicio.starts_with(b"#!") {
        let carpetas = carpetas_de_datos();
        del_tema(&icono_de_su_desktop(programa, &carpetas)?, &carpetas)
    } else {
        None
    }
}

/// Prueba las imágenes de un grupo de la más grande (y con más color) a la menor, hasta que una se entienda.
fn la_mejor<T>(
    mut entradas: Vec<((u32, u16), T)>,
    mut abrir: impl FnMut(T) -> Option<RgbaImage>,
) -> Option<RgbaImage> {
    entradas.sort_by_key(|e| std::cmp::Reverse(e.0));
    entradas.into_iter().find_map(|e| abrir(e.1))
}

/// Ancho y bits de color de una entrada de grupo; un ancho 0 quiere decir 256.
fn medidas(e: &[u8]) -> Option<(u32, u16)> {
    let ancho = u32::from(*e.first()?);
    Some((if ancho == 0 { 256 } else { ancho }, u16_en(e, 6)?))
}

fn de_ejecutable(ruta: &Path) -> Option<RgbaImage> {
    let mut pe = Pe::abrir(ruta)?;
    let grupo = pe.recurso(recursos::GRUPO_DE_ICONOS, None)?;
    let cuantas = usize::from(u16_en(&grupo, 4)?);
    let entradas = grupo
        .get(6..)?
        .as_chunks::<14>()
        .0
        .iter()
        .take(cuantas.min(64));
    let entradas = entradas
        .filter_map(|e| Some((medidas(e)?, u32::from(u16_en(e, 12)?))))
        .collect();
    la_mejor(entradas, |numero| {
        decodificar(&pe.recurso(recursos::ICONO, Some(numero))?)
    })
}

fn de_ico(datos: &[u8]) -> Option<RgbaImage> {
    let cuantas = usize::from(u16_en(datos, 4)?);
    let entradas = datos
        .get(6..)?
        .as_chunks::<16>()
        .0
        .iter()
        .take(cuantas.min(64));
    let entradas = entradas.filter_map(|e| {
        let largo = u32_en(e, 8)? as usize;
        let desde = u32_en(e, 12)? as usize;
        Some((medidas(e)?, datos.get(desde..desde.checked_add(largo)?)?))
    });
    la_mejor(entradas.collect(), decodificar)
}

fn png(datos: &[u8]) -> Option<RgbaImage> {
    let mut lector = image::ImageReader::with_format(io::Cursor::new(datos), ImageFormat::Png);
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(LADO_MAXIMO);
    limites.max_image_height = Some(LADO_MAXIMO);
    lector.limits(limites);
    Some(lector.decode().ok()?.to_rgba8())
}

fn decodificar(datos: &[u8]) -> Option<RgbaImage> {
    if datos.starts_with(FIRMA_PNG) {
        png(datos)
    } else {
        dib(datos)
    }
}

/// Un mapa de bits de icono: cabecera, paleta, colores de abajo arriba y una máscara de 1 bit por píxel.
fn dib(datos: &[u8]) -> Option<RgbaImage> {
    let cabecera = u32_en(datos, 0)? as usize;
    let ancho = u32_en(datos, 4)?;
    // La altura cuenta los colores y la máscara.
    let alto = u32_en(datos, 8)? / 2;
    let bits = u16_en(datos, 14)?;
    let medidas_bien = (1..=LADO_MAXIMO).contains(&ancho) && (1..=LADO_MAXIMO).contains(&alto);
    if !(40..=200).contains(&cabecera)
        || !medidas_bien
        || !matches!(bits, 1 | 4 | 8 | 24 | 32)
        || u32_en(datos, 16)? != 0
    {
        return None;
    }
    let colores = match (bits, u32_en(datos, 32)? as usize) {
        (24 | 32, _) => 0,
        (_, 0) => 1 << bits,
        (_, n) => n.min(1 << bits),
    };
    let (w, h) = (ancho as usize, alto as usize);
    let paleta = datos.get(cabecera..cabecera + colores * 4)?;
    let fila = (w * bits as usize).div_ceil(32) * 4;
    let fila_mascara = w.div_ceil(32) * 4;
    let pintura = datos.get(cabecera + colores * 4..)?.get(..fila * h)?;
    // Algunos iconos de 32 bits vienen sin máscara: su transparencia ya está en cada píxel.
    let mascara = datos
        .get(cabecera + colores * 4 + fila * h..)
        .and_then(|m| m.get(..fila_mascara * h));
    let con_alfa = bits == 32 && pintura.as_chunks::<4>().0.iter().any(|p| p[3] != 0);

    let mut imagen = RgbaImage::new(ancho, alto);
    for (x, y, pixel) in imagen.enumerate_pixels_mut() {
        let (x, y) = (x as usize, h - 1 - y as usize);
        let linea = &pintura[y * fila..(y + 1) * fila];
        let [b, g, r, a] = match bits {
            32 => [
                linea[x * 4],
                linea[x * 4 + 1],
                linea[x * 4 + 2],
                linea[x * 4 + 3],
            ],
            24 => [linea[x * 3], linea[x * 3 + 1], linea[x * 3 + 2], 255],
            _ => {
                let por_byte = 8 / bits as usize;
                let resto = 8 - bits as usize * (x % por_byte + 1);
                let indice = usize::from(linea[x / por_byte] >> resto) & ((1 << bits) - 1);
                let c = paleta.get(indice * 4..indice * 4 + 4).unwrap_or(&[0; 4]);
                [c[0], c[1], c[2], 255]
            }
        };
        let tapado = mascara.is_some_and(|m| m[y * fila_mascara + x / 8] & (0x80 >> (x % 8)) != 0);
        let alfa = match (con_alfa, tapado) {
            (true, _) => a,
            (false, true) => 0,
            (false, false) => 255,
        };
        *pixel = image::Rgba([r, g, b, alfa]);
    }
    Some(imagen)
}

/// Las carpetas `share` del escritorio de Linux, la de la persona primero.
pub fn carpetas_de_datos() -> Vec<PathBuf> {
    let casa = std::env::var_os("HOME").map(PathBuf::from);
    let propia = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| casa.map(|c| c.join(".local/share")));
    let demas =
        std::env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut todas: Vec<PathBuf> = propia.into_iter().collect();
    todas.extend(std::env::split_paths(&demas));
    todas.push("/var/lib/flatpak/exports/share".into());
    todas
}

/// El PNG de un icono nombrado en un `.desktop`: una ruta o un nombre del tema. Los SVG no se dibujan.
fn del_tema(nombre: &str, carpetas: &[PathBuf]) -> Option<RgbaImage> {
    let directa = Path::new(nombre);
    let candidatas: Vec<PathBuf> = if directa.is_absolute() {
        vec![directa.to_path_buf()]
    } else if nombre.contains(['/', '\\']) {
        return None;
    } else {
        let medidas = [256, 512, 128, 96, 64, 48, 32];
        let del_tema = carpetas.iter().flat_map(|c| {
            medidas.map(|m| c.join(format!("icons/hicolor/{m}x{m}/apps/{nombre}.png")))
        });
        del_tema
            .chain(
                carpetas
                    .iter()
                    .map(|c| c.join(format!("pixmaps/{nombre}.png"))),
            )
            .collect()
    };
    candidatas
        .iter()
        .filter_map(|r| leer_acotado(r, 16 << 20))
        .find_map(|d| png(&d))
}

/// El nombre de icono del `.desktop` que abre ese programa.
fn icono_de_su_desktop(programa: &Path, carpetas: &[PathBuf]) -> Option<String> {
    let entradas = carpetas.iter().flat_map(|c| {
        std::fs::read_dir(c.join("applications"))
            .into_iter()
            .flatten()
            .flatten()
    });
    entradas
        .take(4000)
        .filter(|e| e.path().extension().is_some_and(|x| x == "desktop"))
        .find_map(|e| {
            let d = acceso::desktop(&e.path())?;
            let orden = acceso::partir(&d.orden?);
            (Path::new(orden.first()?) == programa
                || orden.first().map(String::as_str) == programa.file_name()?.to_str())
            .then_some(d.icono)?
        })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::{self, Carpeta};

    fn leer(ruta: &Path) -> RgbaImage {
        image::open(ruta).unwrap().to_rgba8()
    }

    fn png_de(lado: u32) -> Vec<u8> {
        let mut v = io::Cursor::new(Vec::new());
        RgbaImage::from_pixel(lado, lado, image::Rgba([1, 2, 3, 200]))
            .write_to(&mut v, ImageFormat::Png)
            .unwrap();
        v.into_inner()
    }

    fn grupo(entradas: &[(u32, u16, u16)]) -> Vec<u8> {
        let mut v = vec![0, 0, 1, 0, entradas.len() as u8, 0];
        for (lado, bits, numero) in entradas {
            v.extend([*lado as u8, *lado as u8, 0, 0, 1, 0]);
            v.extend(bits.to_le_bytes());
            v.extend([0; 4]);
            v.extend(numero.to_le_bytes());
        }
        v
    }

    #[test]
    fn saca_el_mayor_de_un_ejecutable_con_su_transparencia() {
        let c = Carpeta::nueva("icono-exe");
        let chico = apoyo::dib32(16, |_, _| [255, 0, 0, 255]);
        // Arriba opaco y verde, abajo transparente: comprueba de paso que no salga cabeza abajo.
        let grande = apoyo::dib32(48, |_, y| {
            if y < 24 {
                [0, 255, 0, 255]
            } else {
                [0, 0, 255, 0]
            }
        });
        let g = grupo(&[(16, 32, 1), (48, 32, 2)]);
        let pe = apoyo::pe(
            true,
            &[
                (recursos::ICONO, 1, &chico),
                (recursos::ICONO, 2, &grande),
                (recursos::GRUPO_DE_ICONOS, 1, &g),
            ],
        );
        let salida = c.ruta.join("dentro/i.png");
        assert!(icono(&c.escribir("j.exe", &pe), &salida).unwrap());
        let imagen = leer(&salida);
        assert_eq!((imagen.width(), imagen.height()), (48, 48));
        assert_eq!(imagen.get_pixel(5, 0).0, [0, 255, 0, 255]);
        assert_eq!(imagen.get_pixel(5, 47).0[3], 0);
    }

    #[test]
    fn prefiere_el_png_de_256_y_si_esta_roto_toma_el_siguiente() {
        let c = Carpeta::nueva("icono-png");
        let chico = (32, 32, apoyo::dib32(32, |_, _| [9, 9, 9, 255]));
        let salida = c.ruta.join("i.png");

        let ruta = c.escribir(
            "a.ico",
            &apoyo::ico(&[chico.clone(), (256, 32, png_de(256))]),
        );
        assert!(icono(&ruta, &salida).unwrap());
        assert_eq!(leer(&salida).dimensions(), (256, 256));
        assert_eq!(leer(&salida).get_pixel(0, 0).0, [1, 2, 3, 200]);

        let roto = png_de(256)[..20].to_vec();
        let ruta = c.escribir("b.ico", &apoyo::ico(&[chico, (256, 32, roto)]));
        assert!(icono(&ruta, &salida).unwrap());
        assert_eq!(leer(&salida).dimensions(), (32, 32));
    }

    #[test]
    fn encoge_lo_que_pase_de_256() {
        let c = Carpeta::nueva("icono-gordo");
        let salida = c.ruta.join("i.png");
        assert!(icono(&c.escribir("a.png", &png_de(512)), &salida).unwrap());
        assert_eq!(leer(&salida).dimensions(), (256, 256));
        assert!(!icono(&c.escribir("b.png", &png_de(2000)), &salida).unwrap());
    }

    #[test]
    fn colores_viejos_usan_la_mascara() {
        // 2×2 con paleta de 16 colores: rojo y verde arriba, azul y tapado abajo.
        let mut d = apoyo::cabecera_dib(2, 4);
        let mut paleta = vec![0; 64];
        paleta[4..16].copy_from_slice(&[0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0]);
        d.extend(paleta);
        d.extend([0x30, 0, 0, 0, 0x12, 0, 0, 0]);
        d.extend([0x40, 0, 0, 0, 0, 0, 0, 0]);
        let i = dib(&d).unwrap();
        assert_eq!(i.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(i.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(i.get_pixel(0, 1).0, [0, 0, 255, 255]);
        assert_eq!(i.get_pixel(1, 1).0[3], 0);

        // 32 bits sin nada de alfa: es opaco salvo lo que diga la máscara.
        let sin_alfa = apoyo::dib32(4, |_, _| [10, 20, 30, 0]);
        assert_eq!(dib(&sin_alfa).unwrap().get_pixel(3, 3).0, [10, 20, 30, 255]);
    }

    #[test]
    fn la_basura_no_rompe() {
        let c = Carpeta::nueva("icono-basura");
        let salida = c.ruta.join("i.png");
        for (i, inicio) in [&b"MZ"[..], &[0, 0, 1, 0], FIRMA_PNG, b"#!", b""]
            .iter()
            .enumerate()
        {
            let mut datos = inicio.to_vec();
            datos.extend(apoyo::basura(i as u64, 500));
            assert!(!icono(&c.escribir("x.bin", &datos), &salida).unwrap());
        }
        let bueno = apoyo::dib32(8, |_, _| [1, 1, 1, 1]);
        for corte in 0..bueno.len() {
            dib(&bueno[..corte]);
        }
        for semilla in 0..300 {
            let mut d = apoyo::cabecera_dib(8, [1, 4, 8, 24, 32][semilla % 5]);
            d.extend(apoyo::basura(semilla as u64, semilla));
            dib(&d);
        }
        let mut enorme = apoyo::cabecera_dib(8, 32);
        enorme[4..12].fill(0xff);
        assert!(dib(&enorme).is_none());
        assert!(!icono(&c.ruta.join("no-existe"), &salida).unwrap());
        assert!(!salida.exists());
    }

    #[test]
    fn icono_del_escritorio_de_linux() {
        let c = Carpeta::nueva("icono-desktop");
        c.escribir("icons/hicolor/128x128/apps/mijuego.png", &png_de(128));
        c.escribir(
            "applications/mi.desktop",
            b"[Desktop Entry]\nExec=\"/opt/mi juego/bin\" %f\nIcon=mijuego\n",
        );
        let carpetas = [c.ruta.clone()];
        let nombre = icono_de_su_desktop(Path::new("/opt/mi juego/bin"), &carpetas).unwrap();
        assert_eq!(del_tema(&nombre, &carpetas).unwrap().width(), 128);
        assert_eq!(icono_de_su_desktop(Path::new("/opt/otro"), &carpetas), None);
        assert!(del_tema("../x", &carpetas).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn saca_el_icono_de_un_programa_de_windows() {
        let c = Carpeta::nueva("icono-real");
        let salida = c.ruta.join("i.png");
        let explorador =
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("explorer.exe");
        assert!(icono(&explorador, &salida).unwrap());
        let imagen = leer(&salida);
        println!(
            "icono de explorer.exe: {}x{}",
            imagen.width(),
            imagen.height()
        );
        assert_eq!(imagen.dimensions(), (256, 256));
        assert!(imagen.pixels().any(|p| p.0[3] == 0) && imagen.pixels().any(|p| p.0[3] == 255));
    }
}
