//! Estados que las escenas de mentira no traen, y las imágenes de muestra.
use comun::{
    Id as Persona,
    api::{Aloja, Amigo, Camino, Estado, Foto, JuegoEnSala, Presencia, Sala},
};
use image::{Rgba, RgbaImage};
use std::{collections::HashMap, path::PathBuf, sync::LazyLock};

pub fn en_sala(e: &mut Estado, f: impl FnOnce(&mut Sala)) {
    if let Some(s) = &mut e.sala {
        f(s);
    }
}
pub fn juego_en_sala(e: &mut Estado, f: impl FnOnce(&mut JuegoEnSala)) {
    en_sala(e, |s| {
        if let Some(j) = &mut s.juego {
            f(j);
        }
    });
}
/// La partida ya es de alguien, y su juego contesta.
pub fn aloja(e: &mut Estado, quien: fn(&Sala) -> Persona) {
    juego_en_sala(e, |j| j.en_marcha = true);
    en_sala(e, |s| {
        let quien = quien(s);
        s.aloja = Some(Aloja { quien, lista: true });
        s.puedo_alojar = false;
    });
}
/// La misma sala vista por quien no la abrió: la abrió Marisol.
pub fn invitado(e: &mut Estado) {
    portadas(e);
    en_sala(e, |s| {
        s.soy_anfitrion = false;
        s.enlace = None;
        s.invitados.clear();
        if let Some(m) = s.gente.first_mut() {
            m.anfitrion = true;
            (s.anfitrion, s.nombre_anfitrion) = (m.id, m.nombre.clone());
        }
        if let Some(m) = s.gente.last_mut() {
            m.camino = Camino::Anfitrion;
        }
    });
}
/// A Diego le falta decir que sí al permiso.
pub fn sin_red(e: &mut Estado) {
    portadas(e);
    en_sala(e, |s| {
        for m in s.gente.iter_mut().filter(|m| m.nombre == "Diego") {
            m.con_tarjeta = false;
        }
    });
}
const NOMBRES: [&str; 14] = [
    "Regina", "Emiliano", "Sofía", "Leo", "Fernanda", "Santiago", "Renata", "Iker", "Ximena",
    "Mateo", "Natalia", "Andrés", "Paola", "Tomás",
];
fn figura(n: usize) -> Foto {
    let f = comun::api::Figura::TODAS;
    Foto::Figura(f[n % f.len()])
}
fn otro(n: usize) -> Persona {
    Persona([n as u8 + 100; 32])
}
fn numero(n: usize) -> String {
    format!("{:016}", 4_821_773_019_562_048 + n as u64 * 73_150_402_917)
}
pub fn multitud(e: &mut Estado) {
    portadas(e);
    for (n, nombre) in NOMBRES.iter().enumerate() {
        e.amigos.push(Amigo {
            id: otro(n),
            nombre: (*nombre).into(),
            numero: numero(n),
            foto: figura(n + 2),
            presencia: match n % 3 {
                0 => Presencia::Dormido,
                1 => Presencia::Jugando {
                    juego: Some("Isla de Cubos".into()),
                },
                _ => Presencia::Despierto,
            },
            visto: None,
        });
    }
}
pub fn del_mundo(e: &mut Estado) {
    let nombres = ["さくら", "Дмитрий", "김민준", "محمد", "小明 🎮"];
    for (a, n) in e.amigos.iter_mut().zip(nombres) {
        a.nombre = n.into();
    }
}
pub fn muchos_juegos(e: &mut Estado) {
    for n in [
        "Ajedrez de Hielo",
        "Batalla de Globos",
        "Circuito del Sol",
        "Dragones y Drones",
        "El Último Tren a Ninguna Parte",
        "Fábrica de Nubes",
        "Guerra de Almohadas II",
        "Hangar 9",
    ] {
        let mut j = e.juegos[0].clone();
        (j.id, j.nombre) = (n.to_lowercase(), n.into());
        (j.imagen, j.usado, j.capsula) = (None, None, None);
        e.juegos.push(j);
    }
}

pub fn carpeta_de_muestras() -> PathBuf {
    let p = std::env::temp_dir().join("burbuja-muestras");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Las de los juegos que existen, por su identificador.
static DE_VERDAD: LazyLock<HashMap<String, PathBuf>> = LazyLock::new(|| {
    let nuestras = concat!(env!("CARGO_MANIFEST_DIR"), "/../../pagina/src/caratulas");
    let carpeta = std::env::var_os("BURBUJA_PORTADAS").unwrap_or(nuestras.into());
    let archivos = std::fs::read_dir(carpeta).expect("no se pudo leer la carpeta de portadas");
    let de_quien = |ruta: PathBuf| Some((ruta.file_stem()?.to_str()?.to_owned(), ruta));
    (archivos.flatten())
        .filter_map(|a| de_quien(a.path()))
        .collect()
});

/// Las demás, dibujadas aquí mismo: una vertical, un encabezado ancho y un icono, como las que dan las tiendas.
pub fn portadas(e: &mut Estado) {
    for j in &mut e.juegos {
        if let Some(ruta) = DE_VERDAD.get(&j.id) {
            j.imagen = Some(ruta.clone());
            continue;
        }
        let (ancho, alto) = match j.nombre.as_str() {
            "Carrera Lunar" | "Aldea de Arena II: Edición Completa del Décimo Aniversario" => {
                (600, 900)
            }
            "Fortaleza Polar" | "Paper Tanks" => (460, 215),
            "Isla de Cubos" | "Hangar 9" => (128, 128),
            "Cometa" | "Bosque de Faroles" => (300, 450),
            _ => continue,
        };
        let ruta = carpeta_de_muestras().join(format!("{}.png", j.id));
        if !ruta.exists() {
            let _ = dibujo(ancho, alto, j.nombre.len() as f32).save(&ruta);
        }
        j.imagen = Some(ruta);
    }
}
pub fn dibujo(ancho: u32, alto: u32, semilla: f32) -> RgbaImage {
    let icono = ancho == alto;
    RgbaImage::from_fn(ancho, alto, |x, y| {
        let (u, v) = (x as f32 / ancho as f32, y as f32 / alto as f32);
        let k = ancho as f32 / alto as f32;
        let luna = ((u - 0.66) * k).hypot(v - 0.3) < 0.16;
        let loma = v > 0.72 + 0.07 * (u * 7. + semilla).sin();
        let otra = v > 0.62 + 0.09 * (u * 4. + semilla * 2.).sin();
        let tono = (semilla * 0.7).sin() * 0.5 + 0.5;
        let (r, g, b) = if luna {
            (250., 240., 214.)
        } else if loma {
            (20. + 40. * tono, 52., 84.)
        } else if otra {
            (52. + 60. * tono, 96., 140.)
        } else {
            (60. + 150. * v * tono, 90. + 100. * v, 170. + 60. * (1. - v))
        };
        let dentro = !icono || (u - 0.5).hypot(v - 0.5) < 0.48;
        Rgba([r as u8, g as u8, b as u8, if dentro { 255 } else { 0 }])
    })
}
