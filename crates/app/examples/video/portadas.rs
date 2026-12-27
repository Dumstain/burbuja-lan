//! Las portadas de los juegos inventados, dibujadas aquí mismo.
use image::{Rgb, RgbImage};
use std::path::{Path, PathBuf};

const ANCHO: u32 = 384;
const ALTO: u32 = 512;
/// Muestras por lado en cada píxel, para que los filos salgan suaves.
const FINURA: u32 = if cfg!(test) { 2 } else { 3 };

type Color = [f32; 3];
/// De qué color es cada punto.
type Dibujo = fn(f32, f32) -> Color;

fn mezcla(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn azar(a: i32, b: i32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b9) ^ (b as u32).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 13)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65_535.
}

/// Deja las imágenes en la carpeta y dice cuál es de qué juego.
pub fn pintar(carpeta: &Path) -> anyhow::Result<Vec<(&'static str, PathBuf)>> {
    let donde = carpeta.join("portadas");
    std::fs::create_dir_all(&donde)?;
    let todas: [(&str, Dibujo); 3] = [
        ("Carrera Lunar", carrera),
        ("Isla de Cubos", cubos),
        ("Fortaleza Polar", fortaleza),
    ];
    let mut salen = vec![];
    for (nombre, dibujo) in todas {
        let imagen = RgbImage::from_fn(ANCHO, ALTO, |x, y| {
            let mut suma = [0f32; 3];
            for k in 0..FINURA * FINURA {
                let (i, j) = (k % FINURA, k / FINURA);
                let en =
                    |v: u32, m: u32| (v as f32 + (m as f32 + 0.5) / FINURA as f32) / ANCHO as f32;
                let c = dibujo(en(x, i) - 0.5, en(y, j) - 0.5 * ALTO as f32 / ANCHO as f32);
                suma = std::array::from_fn(|i| suma[i] + c[i].clamp(0., 255.));
            }
            Rgb(suma.map(|v| (v / (FINURA * FINURA) as f32).round() as u8))
        });
        let ruta = donde.join(format!("{nombre}.png"));
        imagen.save(&ruta)?;
        salen.push((nombre, ruta));
    }
    Ok(salen)
}

// Las tres miden 1 de ancho por 1.33 de alto, con el origen en el centro y la «y» hacia abajo.

/// Una pista encendida que se va por la luna hacia un planeta enorme.
fn carrera(x: f32, y: f32) -> Color {
    let mut c = mezcla([24., 18., 66.], [122., 74., 168.], (y + 0.66) / 0.9);
    c = mezcla(
        c,
        [255., 150., 140.],
        ((y + 0.02) * 2.6).clamp(0., 1.) * 0.75,
    );
    let (i, j) = ((x * 34.).floor() as i32, (y * 34.).floor() as i32);
    let centro = ((i as f32 + 0.5) / 34., (j as f32 + 0.5) / 34.);
    if azar(i, j) > 0.93 && (x - centro.0).hypot(y - centro.1) < 0.0045 {
        c = [255., 250., 235.];
    }
    let (px, py) = (x - 0.12, y + 0.24);
    let d = px.hypot(py);
    c = mezcla(
        c,
        [255., 196., 160.],
        (1. - (d - 0.27) / 0.16).clamp(0., 1.) * 0.5 * (d > 0.27) as u8 as f32,
    );
    if d < 0.27 {
        let luz = ((-px * 0.75 - py * 0.65) / 0.27 + 0.55).clamp(0., 1.);
        let banda = 0.5 + 0.5 * ((py + px * 0.25) * 46. + (px * 9.).sin()).sin();
        c = mezcla(
            [92., 40., 104.],
            mezcla([255., 176., 122.], [255., 224., 178.], banda),
            luz,
        );
    }
    let suelo = 0.17 + 0.9 * x * x * 0.22;
    if y > suelo {
        let hondo = ((y - suelo) / 0.5).clamp(0., 1.);
        c = mezcla([214., 206., 236.], [70., 62., 124.], hondo.powf(0.7));
        for k in 0..7 {
            let (cx, cy) = (azar(k, 3) - 0.5, 0.26 + 0.38 * azar(k, 8));
            let r = 0.03 + 0.05 * azar(k, 5) * (cy + 0.3);
            let e = ((x - cx) / r).hypot((y - cy) / (r * 0.42));
            if e < 1. {
                c = mezcla(c, [52., 46., 104.], 0.45);
            } else if e < 1.22 {
                c = mezcla(c, [240., 234., 255.], 0.35);
            }
        }
        // La pista se angosta hacia el horizonte y da una curva.
        let lejos = (y - suelo) / 0.5;
        let centro = 0.10 - 0.34 * (lejos * 2.4).sin() * (1. - lejos * 0.55);
        let medio = 0.006 + 0.26 * lejos.powf(1.35);
        let u = (x - centro) / medio;
        if u.abs() < 1. {
            c = mezcla([44., 36., 92.], [24., 18., 58.], lejos);
            if u.abs() < 0.05 && ((1. / (lejos + 0.05)) * 2.2).fract() < 0.5 {
                c = [255., 236., 190.];
            }
        }
        if (u.abs() - 1.).abs() < 0.10 {
            c = [96., 246., 255.];
        }
    }
    c
}

/// Una isla de cubos sobre el mar, vista en diagonal.
fn cubos(x: f32, y: f32) -> Color {
    let mut c = mezcla([88., 188., 240.], [214., 244., 252.], (y + 0.66) / 0.66);
    if (x + 0.26).hypot(y + 0.42) < 0.085 {
        c = [255., 246., 206.];
    }
    if y > 0.04 {
        c = mezcla([84., 208., 214.], [18., 108., 168.], (y - 0.04) / 0.6);
        if ((y * 90.).sin() + (x * 23. + y * 50.).sin()) > 1.55 {
            c = mezcla(c, [255.; 3], 0.4);
        }
    }
    const L: f32 = 0.092;
    let alturas = [
        [0, 1, 1, 1, 0],
        [1, 2, 3, 2, 1],
        [1, 3, 5, 3, 1],
        [1, 2, 3, 2, 1],
        [0, 1, 1, 1, 0],
    ];
    // De atrás hacia delante: el último que cubre el punto es el que se ve.
    for (f, renglon) in alturas.iter().enumerate() {
        for (k, alto) in renglon.iter().enumerate() {
            for h in 0..*alto {
                let (cx, cy) = (
                    (k as f32 - f as f32) * L * 0.866,
                    0.02 + (k as f32 + f as f32 - 4.) * L * 0.5 - h as f32 * L,
                );
                let (u, v) = ((x - cx) / L, (y - cy) / L);
                if u.abs() > 0.866 || v < -0.5 + u.abs() * 0.577 || v > 1.5 - u.abs() * 0.577 {
                    continue;
                }
                let cima = h + 1 == *alto;
                let (tierra, pasto): (Color, Color) = ([176., 122., 78.], [112., 200., 92.]);
                let nieve = [246., 252., 255.];
                let base = match (h, cima) {
                    (0, _) => [240., 214., 150.],
                    (4, _) => nieve,
                    (_, true) => pasto,
                    _ => tierra,
                };
                let luz = if v < 0.5 - u.abs() * 0.577 {
                    1.
                } else if u < 0. {
                    0.82
                } else {
                    0.62
                };
                c = base.map(|b| b * luz);
            }
        }
    }
    c
}

/// Un castillo de hielo entre picos nevados, de noche.
fn fortaleza(x: f32, y: f32) -> Color {
    let mut c = mezcla([10., 26., 66.], [58., 132., 176.], (y + 0.66) / 0.8);
    let ola = (x * 5. + 1.).sin() * 0.05 + (x * 11.).sin() * 0.018;
    let velo = 1. - ((y + 0.38 + ola) / 0.16).abs();
    c = mezcla(c, [92., 255., 196.], velo.max(0.).powf(1.6) * 0.6);
    let pico = |cx: f32, cy: f32, k: f32| y - cy - (x - cx).abs() * k;
    for (cx, cy, k, tono) in [
        (-0.32, -0.12, 1.25, 0.55),
        (0.36, -0.18, 1.1, 0.5),
        (0.05, -0.02, 0.9, 0.7),
    ] {
        if pico(cx, cy, k) > 0. {
            let lado = if x < cx { 1. } else { 0.72 };
            c = mezcla([48., 98., 150.], [226., 244., 255.], tono * lado);
        }
    }
    let torre = |cx: f32, medio: f32, techo: f32| (x - cx).abs() < medio && y > techo && y < 0.36;
    let almena = |cx: f32, medio: f32, techo: f32| {
        (x - cx).abs() < medio * 1.18
            && y > techo - 0.035
            && y < techo + 0.02
            && ((x - cx) / medio * 2.5 + 10.).fract() < 0.62
    };
    for (cx, medio, techo) in [
        (-0.21, 0.062, 0.02),
        (0.21, 0.062, 0.02),
        (0., 0.17, 0.12),
        (0., 0.075, -0.12),
    ] {
        if torre(cx, medio, techo) || almena(cx, medio, techo) {
            let u = (x - cx) / medio;
            c = mezcla([232., 250., 255.], [84., 158., 212.], 0.5 + 0.5 * u);
        }
        if (x - cx).abs() < 0.012 && (y - techo - 0.075).abs() < 0.026 {
            c = [255., 214., 120.];
        }
    }
    if x.abs() < 0.045 && y > 0.25 && y < 0.36 || x.hypot(y - 0.25) < 0.045 {
        c = [255., 206., 112.];
    }
    let suelo = 0.33 + 0.03 * (x * 7.).sin();
    if y > suelo {
        c = mezcla([238., 250., 255.], [140., 190., 226.], (y - suelo) / 0.34);
    }
    c
}
