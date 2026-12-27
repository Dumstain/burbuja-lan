//! Fotos fijas de la escena para juzgar el dibujo.
//! Uso: cargo run -p escena --example foto -- carpeta [ancho] [alto] [filtro] [alta|media|baja]
use std::path::Path;

use escena::{AGUA, AMBAR, Calidad, Clave, Escena, Hilo, Poner, YO, Zona};
use lienzo::Lienzo;

const TOMAS: [&str; 14] = [
    "casa-dia",
    "casa-noche",
    "sala-dia",
    "sala-noche",
    "abriendo-1",
    "abriendo-2",
    "abriendo-3",
    "reventando-1",
    "reventando-2",
    "reventando-3",
    "reventando-noche",
    "con-anfitrion",
    "con-anfitrion-noche",
    "velada",
];

struct Toma<'a> {
    e: Escena,
    lienzo: &'a Lienzo,
}

impl Toma<'_> {
    fn pon(
        &mut self,
        c: Clave,
        figura: &str,
        lugar: (f32, f32),
        radio: f32,
        prof: f32,
        brillo: f32,
    ) {
        let p = Poner {
            lugar: Some(lugar),
            radio: Some(radio),
            prof: Some(prof),
            brillo: Some(brillo),
            ..Default::default()
        };
        self.e.poner(c, p);
        let ruta = format!(
            "{}/../app/recursos/figuras/{figura}.jpg",
            env!("CARGO_MANIFEST_DIR")
        );
        match image::open(&ruta) {
            Ok(i) => {
                let i = i.to_rgba8();
                self.e
                    .foto(self.lienzo.gl(), c, Some((i.as_raw(), i.width())));
            }
            Err(e) => eprintln!("{ruta}: {e}"),
        }
    }

    fn casa(&mut self) {
        self.pon(YO, "margarita", (0., 0.03), 0.120, 8., 1.);
        self.pon(1, "planeta", (-0.235, 0.085), 0.062, 10., 1.);
        self.pon(2, "pez", (0.240, 0.055), 0.062, 10., 1.);
        self.pon(3, "mariposa", (0.325, 0.185), 0.048, 12., 1.);
        self.pon(4, "hoja", (-0.205, -0.128), 0.033, 13., 0.);
        self.pon(5, "globo", (0.195, -0.124), 0.030, 14., 0.);
        self.e.poner(
            1,
            Poner {
                aro: Some((AGUA, 1.)),
                ..Default::default()
            },
        );
    }

    fn sala(&mut self) {
        self.e.anillo(1.);
        self.pon(YO, "margarita", (0., -0.025), 0.078, 7.6, 1.);
        self.pon(1, "planeta", (-0.150, 0.075), 0.058, 8., 1.);
        self.pon(2, "pez", (0.155, 0.060), 0.058, 8., 1.);
        self.pon(3, "mariposa", (0.010, 0.180), 0.052, 8.4, 1.);
        self.pon(4, "hoja", (-0.400, -0.140), 0.033, 12., 0.);
        self.pon(5, "globo", (0.395, -0.136), 0.030, 12.5, 0.);
        for c in [1, 2, 3] {
            // El pez va por puente.
            let color = if c == 2 { AMBAR } else { AGUA };
            self.e.hilo(
                c,
                YO,
                c,
                Hilo {
                    fuerza: 1.,
                    trafico: 0.8,
                    color,
                },
            );
        }
    }

    fn pasos(&mut self, segundos: f32) {
        for _ in 0..(segundos * 60.).round() as u32 {
            self.e.paso(1. / 60.);
        }
    }

    fn preparar(&mut self, nombre: &str) {
        let noche = nombre.contains("noche");
        self.e.noche(if noche { 1. } else { 0. });
        if nombre.starts_with("casa") {
            self.casa();
            self.pasos(8.);
        } else if nombre.starts_with("con-anfitrion") {
            self.casa();
            self.e.poner(
                1,
                Poner {
                    membrana: Some(true),
                    aro: Some((AGUA, 0.)),
                    ..Default::default()
                },
            );
            self.e.poner(
                3,
                Poner {
                    membrana: Some(true),
                    ..Default::default()
                },
            );
            self.pasos(8.);
        } else if nombre.starts_with("sala") {
            self.e.abrir();
            self.sala();
            self.pasos(7.6);
            if noche {
                self.e.golpear(-0.8, 0.5);
            }
            self.pasos(0.4);
        } else if let Some(n) = nombre.strip_prefix("abriendo-") {
            self.casa();
            self.pasos(6.);
            self.e.abrir();
            self.sala();
            self.pasos(match n {
                "1" => 0.12,
                "2" => 0.30,
                _ => 0.60,
            });
        } else if let Some(n) = nombre.strip_prefix("reventando-") {
            self.e.abrir();
            self.sala();
            self.pasos(7.);
            self.e.reventar();
            for c in [1, 2, 3] {
                self.e.soltar_hilo(c);
            }
            self.pasos(match n {
                "1" => 0.10,
                "2" => 0.45,
                "3" => 0.90,
                _ => 0.35,
            });
        } else {
            self.casa();
            self.e.velar(1.);
            self.pasos(8.);
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize, si_no: &str| args.get(i).cloned().unwrap_or(si_no.into());
    let (ancho, alto) = (arg(1, "1180").parse()?, arg(2, "760").parse()?);
    let filtro = arg(3, "");
    let calidad = match arg(4, "alta").as_str() {
        "baja" => Calidad::Baja,
        "media" => Calidad::Media,
        _ => Calidad::Alta,
    };
    let carpeta = arg(0, "fotos");
    std::fs::create_dir_all(&carpeta)?;
    let lienzo = Lienzo::nuevo(ancho, alto)?;
    println!("{}", lienzo.grafica());
    for nombre in TOMAS.into_iter().filter(|n| n.contains(&filtro)) {
        let mut e = Escena::nueva(lienzo.gl(), lienzo.cabecera())?;
        e.calidad(calidad);
        e.ventana(ancho as f32, alto as f32);
        let mut toma = Toma { e, lienzo: &lienzo };
        toma.preparar(nombre);
        lienzo.enlazar();
        toma.e.pintar(
            lienzo.gl(),
            Zona {
                x: 0,
                y: 0,
                ancho: ancho as i32,
                alto: alto as i32,
            },
        );
        // SAFETY: el contexto del lienzo está activo en este hilo.
        let error = unsafe { glow::HasContext::get_error(&**lienzo.gl()) };
        let ruta = Path::new(&carpeta).join(format!("{nombre}.png"));
        lienzo.leer().save(&ruta)?;
        println!(
            "{} {}",
            ruta.display(),
            if error == 0 {
                "sin errores"
            } else {
                "CON ERROR DE OPENGL"
            }
        );
        toma.e.destruir(lienzo.gl());
    }
    Ok(())
}
