//! Lo que cuesta un cuadro con 8 cápsulas y con 24, y con las mismas portadas en la repisa de juegos. No comprueba nada, lo dice:
//! `cargo test --release -p app --all-features cuanto_cuesta -- --ignored --nocapture`.
use super::*;
use crate::{estudio::Estudio, gasto::Cronometro, interfaz::caras::Caras};
use eframe::{
    egui::{ColorImage, Rangef, TextureFilter, TextureOptions, Ui},
    glow::{self, HasContext as _},
};
use std::time::Instant;

#[test]
#[ignore = "solo mide"]
fn cuanto_cuesta() {
    if lienzo::se_salta() {
        return;
    }
    let mut e = Estudio::nuevo(vec2(1180., 760.), 1.5).unwrap();
    let mut caras = Caras::inmediatas(e.ctx());
    let foto = ColorImage::filled([420, 630], Color32::GRAY);
    let suave = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
    let foto = e.ctx().load_texture("portada", foto, suave);
    // Una con su portada y otra sin ella, que se dibuja entera.
    let imagen = |i: usize| (i % 2 == 0).then(|| (foto.id(), foto.resolution_vec2()));
    let sitio = |i: usize| pos2(80. + 138. * (i % 8) as f32, 180. + 227. * (i / 8) as f32);
    let tono = Tono::de("Blur");
    let portadas = |ui: &mut Ui, cuantas: usize| {
        for i in 0..cuantas {
            let caja = Rect::from_center_size(sitio(i), vec2(126., 168.));
            portada::pintar(ui, caja, "Blur", imagen(i), tono, (0., 0.));
        }
    };
    let capsulas = |ui: &mut Ui, cuantas: usize| {
        let p = ui.painter();
        for i in 0..cuantas {
            if i % 8 == 0 {
                let centros = [0, 1, 2, 3, 4, 5, 6, 7].map(|k| sitio(i + k).x);
                tabla(p, Rangef::new(20., 1160.), sitio(i).y, &centros, 70.);
            }
            let adentro = Adentro::Juego {
                nombre: "Blur".into(),
                imagen: imagen(i),
                tono,
            };
            let en_uso = (i == 0) as u8 as f32;
            let pose = Pose {
                burbuja: en_uso,
                ..Pose::default()
            };
            pintar(p, de_pie(sitio(i), 70., &pose), 70., &adentro, &pose);
        }
    };
    let gl = e.lienzo().gl().clone();
    let estorbo = Estorbo::nuevo(&gl);
    println!("{}", e.lienzo().grafica());
    for cuantas in [0, 8, 24] {
        for (que, pinta) in [
            ("portadas", &portadas as &dyn Fn(&mut Ui, usize)),
            ("cápsulas", &capsulas),
        ] {
            let (procesador, grafica) = estorbo.medir(&gl, || {
                e.cuadro(1. / 60., |ui, _| {
                    caras.recibir();
                    pinta(ui, cuantas);
                })
            });
            println!("{cuantas} {que}: procesador {procesador:.2} ms, gráfica {grafica:.3} ms");
        }
    }
}

/// La gráfica empieza en cuanto le llega algo, y entonces el cronómetro cuenta también lo que espera al procesador. Ocupada con
/// otra cosa, lo recibe todo junto.
pub(crate) struct Estorbo(glow::Texture);
impl Estorbo {
    pub(crate) fn nuevo(gl: &glow::Context) -> Estorbo {
        let (objetivo, lado) = (glow::TEXTURE_2D, 4096);
        // SAFETY: contexto activo, y una textura propia sin datos que leer.
        unsafe {
            let t = gl.create_texture().unwrap();
            gl.bind_texture(objetivo, Some(t));
            let nada = glow::PixelUnpackData::Slice(None);
            let (dentro, formato, tipo) = (glow::RGBA8 as i32, glow::RGBA, glow::UNSIGNED_BYTE);
            gl.tex_image_2d(objetivo, 0, dentro, lado, lado, 0, formato, tipo, nada);
            Estorbo(t)
        }
    }
    /// Lo que tarda ese cuadro, en milisegundos: el procesador y la gráfica.
    pub(crate) fn medir(&self, gl: &glow::Context, mut cuadro: impl FnMut()) -> (f32, f32) {
        let procesador = (0..240).map(|_| {
            let desde = Instant::now();
            cuadro();
            desde.elapsed().as_secs_f32() * 1e3
        });
        let procesador = medio(procesador.collect());
        let mut cronometro = Cronometro::nuevo(gl);
        let grafica = (0..60).filter_map(|_| {
            self.ocupar(gl);
            cronometro.medir(gl, &mut cuadro);
            cronometro.ultima
        });
        let grafica = medio(grafica.collect());
        cronometro.destruir(gl);
        (procesador, grafica)
    }
    fn ocupar(&self, gl: &glow::Context) {
        // SAFETY: contexto activo; la textura vive tanto como la prueba.
        unsafe {
            gl.finish();
            gl.bind_texture(glow::TEXTURE_2D, Some(self.0));
            for _ in 0..40 {
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
        }
    }
}

fn medio(mut v: Vec<f32>) -> f32 {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or_default()
}
