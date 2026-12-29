//! Los cuadros de una toma, sueltos: `CARPETA/es/NOMBRE/00480.jpg` es el segundo 8 a 60 por segundo. Al terminar, un archivo vacío
//! `LISTA`, y en `CARPETA/toques.json` el centro de cada botón que se tocó, en píxeles de la secuencia.
use crate::rodaje::PASO;
use anyhow::{Context as _, anyhow};
use comun::api::Idioma;
use eframe::egui::Pos2;
use image::codecs::jpeg::JpegEncoder;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::JoinHandle,
};

const CALIDAD: u8 = 92;
const HILOS: usize = 4;

struct Tramo {
    nombre: &'static str,
    carpeta: PathBuf,
    de: i64,
    a: i64,
}

/// Un cuadro ya leído y en qué archivos va.
type Encargo = (Vec<PathBuf>, Vec<u8>);

pub struct Secuencias {
    raiz: PathBuf,
    marca: &'static str,
    tramos: Vec<Tramo>,
    /// Los números de los cuadros que vienen en camino.
    cola: VecDeque<i64>,
    manda: SyncSender<Encargo>,
    hilos: Vec<JoinHandle<anyhow::Result<()>>>,
}

fn numero(t: f64) -> i64 {
    (t / PASO).round() as i64
}

impl Secuencias {
    pub fn nuevas(
        raiz: &Path,
        idioma: Idioma,
        tramos: Vec<(&'static str, f64, f64)>,
        medida: [u32; 2],
    ) -> anyhow::Result<Self> {
        let marca = if idioma == Idioma::En { "en" } else { "es" };
        let tramos: Vec<Tramo> = tramos
            .into_iter()
            .map(|(nombre, de, a)| Tramo {
                nombre,
                carpeta: raiz.join(marca).join(nombre),
                de: numero(de),
                a: numero(a),
            })
            .collect();
        for t in &tramos {
            std::fs::create_dir_all(&t.carpeta)?;
            let _ = std::fs::remove_file(t.carpeta.join("LISTA"));
        }
        // Comprimir tarda más que dibujar: va en otros hilos, con pocos cuadros en espera.
        let (manda, llega) = sync_channel::<Encargo>(HILOS);
        let llega = Arc::new(Mutex::new(llega));
        let hilos = (0..HILOS).map(|_| {
            let llega = llega.clone();
            std::thread::spawn(move || comprimir(&llega, medida))
        });
        Ok(Secuencias {
            raiz: raiz.into(),
            marca,
            tramos,
            cola: VecDeque::new(),
            manda,
            hilos: hilos.collect(),
        })
    }

    pub fn viene(&mut self, n: i64) {
        self.cola.push_back(n);
    }

    pub fn poner(&mut self, rgba: &[u8]) -> anyhow::Result<()> {
        let n = self.cola.pop_front().context("llegó un cuadro de más")?;
        let suyos = self.tramos.iter().filter(|t| (t.de..=t.a).contains(&n));
        let rutas: Vec<_> = suyos
            .map(|t| t.carpeta.join(format!("{n:05}.jpg")))
            .collect();
        if rutas.is_empty() {
            return Ok(());
        }
        let rgb = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]]);
        let encargo = (rutas, rgb.collect());
        self.manda
            .send(encargo)
            .map_err(|_| anyhow!("ya nadie guarda los cuadros"))
    }

    /// `toques`: cuándo y dónde, en píxeles.
    pub fn terminar(self, toques: &[(f64, Pos2)]) -> anyhow::Result<()> {
        drop(self.manda);
        for h in self.hilos {
            h.join().map_err(|_| anyhow!("un hilo se cayó"))??;
        }
        let ruta = self.raiz.join("toques.json");
        let mut lista: Vec<Value> = match std::fs::read(&ruta) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(_) => vec![],
        };
        for s in &self.tramos {
            lista.retain(|v| v["secuencia"] != s.nombre || v["idioma"] != self.marca);
            for (t, p) in toques
                .iter()
                .filter(|(t, _)| (s.de..=s.a).contains(&numero(*t)))
            {
                lista.push(json!({
                    "secuencia": s.nombre, "idioma": self.marca, "segundo": (t * 1000.).round() / 1000.,
                    "x": p.x.round() as i32, "y": p.y.round() as i32,
                }));
            }
            std::fs::write(s.carpeta.join("LISTA"), "")?;
        }
        // Primero el español, y en el orden del video.
        lista.sort_by(|a, b| {
            let (de, segundo) = (
                |v: &Value| v["idioma"] == "en",
                |v: &Value| v["segundo"].as_f64(),
            );
            (de(a).cmp(&de(b))).then(
                segundo(a)
                    .unwrap_or(0.)
                    .total_cmp(&segundo(b).unwrap_or(0.)),
            )
        });
        Ok(std::fs::write(
            &ruta,
            serde_json::to_string_pretty(&lista)? + "\n",
        )?)
    }
}

fn comprimir(llega: &Mutex<Receiver<Encargo>>, [ancho, alto]: [u32; 2]) -> anyhow::Result<()> {
    loop {
        let sigue = llega.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok((rutas, rgb)) = sigue else {
            return Ok(());
        };
        let mut jpg = vec![];
        let tipo = image::ExtendedColorType::Rgb8;
        JpegEncoder::new_with_quality(&mut jpg, CALIDAD).encode(&rgb, ancho, alto, tipo)?;
        for r in rutas {
            std::fs::write(r, &jpg)?;
        }
    }
}
