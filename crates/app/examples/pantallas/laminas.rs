//! Las láminas del vidrio, para compararlo de cerca: la cápsula en cada estado, y su repisa con lo que la rodea. Sin motor: solo las
//! piezas. Las portadas oficiales no van en el repositorio: salen de la carpeta que diga `BURBUJA_PORTADAS`, por el nombre de su
//! archivo (`blur.webp`, `left-4-dead-2.webp`). Sin ella, el pedazo de mundo.
use app::{
    estudio::Estudio,
    interfaz::caras::Caras,
    letra::Peso,
    piezas::{
        capsula::{self, Adentro, Chapa, Objeto, Pose, Tono, tonos},
        poner, renglon_de,
    },
    tema::Estilo,
};
use eframe::egui::{Align2, Painter, Rangef, Rect, pos2, vec2};
use std::path::{Path, PathBuf};

pub fn fotos(carpeta: &Path, filtro: &str) -> anyhow::Result<()> {
    let laminas = [
        ("lamina-estados", estados as fn(&Painter, &mut Muestras)),
        ("lamina-repisa", repisa),
    ];
    for (nombre, pinta) in laminas {
        for (marca, densidad) in [("1x", 1.), ("1.5x", 1.5), ("2x", 2.)] {
            for (noche, luz) in [(0., "dia"), (1., "noche")] {
                let archivo = format!("{nombre}-{marca}-{luz}.png");
                if !filtro.split(',').any(|x| archivo.contains(x)) {
                    continue;
                }
                let mut e = Estudio::nuevo(vec2(1180., 760.), densidad)?;
                e.noche = noche;
                let mut m = Muestras::nuevas(Caras::inmediatas(e.ctx()));
                e.asentar(0.3, |ui, _| {
                    m.caras.recibir();
                    let p = ui.painter();
                    p.rect_filled(ui.max_rect(), 0., Estilo::de(ui.ctx()).c.porcelana);
                    pinta(p, &mut m);
                });
                e.foto().save(carpeta.join(&archivo))?;
                println!("{archivo}");
            }
        }
    }
    Ok(())
}

/// Los juegos de las láminas, y cómo se llama el archivo de su portada.
const JUEGOS: [(&str, &str); 8] = [
    (
        "God of War: Ascension (Ascension-R)",
        "god-of-war-ascension",
    ),
    ("GameCube y Wii con Dolphin", "dolphin"),
    ("N64 con gopher64", "gopher64"),
    ("Blur", "blur"),
    ("Call of Duty 4: Modern Warfare", "call-of-duty-4"),
    ("Left 4 Dead 2", "left-4-dead-2"),
    ("Minecraft: Java Edition", "minecraft"),
    ("Warcraft III", "warcraft-iii"),
];
const ASCENSION: usize = 0;
const BLUR: usize = 3;
const COD: usize = 4;

struct Muestras {
    caras: Caras,
    portadas: Vec<PathBuf>,
    tonos: Vec<Tono>,
}
impl Muestras {
    fn nuevas(caras: Caras) -> Muestras {
        let portadas = std::env::var_os("BURBUJA_PORTADAS")
            .and_then(|c| std::fs::read_dir(c).ok())
            .map(|a| a.flatten().map(|a| a.path()).collect());
        Muestras {
            caras,
            portadas: portadas.unwrap_or_default(),
            tonos: tonos(JUEGOS.iter().map(|j| j.0)),
        }
    }
    fn juego(&mut self, cual: usize) -> Adentro {
        let (nombre, archivo) = JUEGOS[cual];
        let suya = |r: &&PathBuf| r.file_stem().is_some_and(|n| n == archivo);
        let ruta = self.portadas.iter().find(suya).cloned();
        Adentro::Juego {
            nombre: nombre.into(),
            imagen: ruta.and_then(|r| self.caras.portada(&r)),
            tono: self.tonos[cual],
        }
    }
}

/// La cápsula en cada estado.
fn estados(p: &Painter, m: &mut Muestras) {
    const D: f32 = 112.;
    let (blur, sin_portada, no_esta) = (m.juego(BLUR), m.juego(ASCENSION), m.juego(COD));
    let quieta = Pose::default();
    let sin_juego = Pose {
        vaho: 0.5,
        ..quieta
    };
    let encendida = Pose { luz: 0.8, ..quieta };
    let todos = [
        ("Cerrada", &blur, quieta),
        ("Sin portada", &sin_portada, quieta),
        ("Con el ratón o el teclado", &blur, Pose::asomada(1.)),
        ("En uso", &blur, Pose::en_uso()),
        ("Falta el juego", &no_esta, sin_juego),
        ("Vacía", &Adentro::Nada, Pose::abierta()),
        ("Servidor", &Adentro::Servidor, encendida),
        ("Instrucciones", &Adentro::Instrucciones, quieta),
    ];
    let tinta = Estilo::de(p.ctx()).c.tinta;
    for (i, (dice, adentro, pose)) in todos.into_iter().enumerate() {
        let (columna, fila) = ((i % 4) as f32, (i / 4) as f32);
        let piso = pos2(170. + 280. * columna, 318. + 366. * fila);
        let centro = capsula::de_pie(piso, D, &pose);
        capsula::pintar(p, centro, D, adentro, &pose);
        let g = renglon_de(p, dice, Peso::Media, 17., tinta, 280.);
        let punto = piso + vec2(0., 28.);
        poner(p, punto, Align2::CENTER_CENTER, g, 17., tinta);
    }
}

/// Cuatro en su tabla, la primera en uso; una de cerca; y los dibujos de instalar y de soltar.
fn repisa(p: &Painter, m: &mut Muestras) {
    let (piso, d) = (200., 70.);
    let centros = [99., 237., 375., 513.];
    capsula::tabla(p, Rangef::new(30., 582.), piso, &centros, d);
    for (x, cual) in centros.into_iter().zip([5, 0, 1, 2]) {
        let en_uso = cual == 5;
        let pose = if en_uso {
            Pose::en_uso()
        } else {
            Pose::default()
        };
        let centro = capsula::de_pie(pos2(x, piso), d, &pose);
        capsula::pintar(p, centro, d, &m.juego(cual), &pose);
    }

    let pose = Pose::en_uso();
    let centro = capsula::de_pie(pos2(720., 220.), 98., &pose);
    capsula::pintar(p, centro, 98., &m.juego(ASCENSION), &pose);
    let columna =
        |x: f32, y: f32, ancho: f32, alto: f32| Rect::from_min_size(pos2(x, y), vec2(ancho, alto));
    capsula::por_soltar(p, columna(860., 20., 184., 293.), 0.);
    capsula::archivo(p, pos2(1110., 60.), 33.);

    // Como en la hoja de instalar: el vidrio y sus hilos, y encima cada cosa que puede tocar o que no.
    let caja = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(44., 36.));
    let todo = f32::MAX;
    let mias = [387., 429., 476.].map(|y| caja(200., y));
    let puerta = Some(mias[2].left_center());
    let (centro, d) = capsula::cerrada(columna(40., 350., 136., 300.), 0.);
    capsula::encerrado(p, centro, d, puerta, todo);
    let suyas = [436., 478., 525.].map(|y| caja(960., y));
    let toca = suyas.map(|c| c.left_center());
    let (centro, d) = capsula::abierta(columna(800., 350.5, 136., 300.), 0.);
    capsula::suelto(p, centro, d, &toca, todo);
    let sola = caja(580., 476.);
    let puerta = Some(sola.left_center());
    let (centro, d) = capsula::cerrada(columna(420., 350., 136., 300.), 0.);
    capsula::con_pasos(p, centro, d, puerta, todo);
    for (cajas, sello) in [(mias, Chapa::Cerrado), (suyas, Chapa::Abierto)] {
        capsula::objeto(p, cajas[0], Objeto::Carpeta);
        capsula::objeto(p, cajas[1], Objeto::Globo);
        capsula::objeto(p, cajas[2], Objeto::Burbuja);
        capsula::chapa(p, cajas[0], sello);
        capsula::chapa(p, cajas[1], sello);
    }
    capsula::objeto(p, sola, Objeto::Burbuja);
}
