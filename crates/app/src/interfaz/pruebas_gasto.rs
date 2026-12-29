//! Lo que cuesta un cuadro de la pantalla de cápsulas, con toda la ventana. No comprueba nada, lo dice:
//! `cargo test --release -p app --all-features cuanto_cuesta -- --ignored --nocapture`.
use super::*;
use crate::{
    piezas::capsula::pruebas_gasto::Estorbo,
    toma::{Plan, Retoque, Toma},
};
use hojas::VidrioVisto;
use mandados::Asunto;
use std::path::PathBuf;

struct Mide {
    t: Toma,
    estorbo: Estorbo,
}
impl Mide {
    fn en(escena: &str, retoque: Retoque) -> Mide {
        let mut t = Toma::nueva(Plan {
            escena,
            medida: vec2(1180., 760.),
            densidad: 1.5,
            idioma: Idioma::Es,
            retoque,
            servicios: Box::<Falsos>::default(),
        })
        .unwrap();
        t.correr(2.);
        let estorbo = Estorbo::nuevo(t.estudio.lienzo().gl());
        println!("{}", t.estudio.lienzo().grafica());
        Mide { t, estorbo }
    }
    /// Con el reloj detenido, el mismo cuadro muchas veces.
    fn dice(&mut self, que: &str) {
        let gl = self.t.estudio.lienzo().gl().clone();
        let (procesador, grafica) = self.estorbo.medir(&gl, || self.t.cuadro(0.));
        println!("{que}: procesador {procesador:.2} ms, gráfica {grafica:.3} ms");
    }
    fn abre(&mut self, hoja: Hoja) {
        let ctx = self.t.estudio.ctx().clone();
        self.t.interfaz.abrir(&ctx, hoja);
        self.t.correr(1.);
    }
}

fn portada(i: usize) -> PathBuf {
    std::env::temp_dir().join(format!("burbuja-gasto-{i}.png"))
}
/// Cada juego con la suya.
fn portadas(e: &mut comun::api::Estado) {
    for (i, j) in e.juegos.iter_mut().enumerate() {
        j.imagen = Some(portada(i));
    }
}

/// La pestaña con 24 y la hoja de instalar no deben costar más que la repisa de portadas.
#[test]
#[ignore = "solo mide"]
fn cuanto_cuestan_las_hojas() {
    if lienzo::se_salta() {
        return;
    }
    for i in 0..24 {
        let pinta = |x: u32, y: u32| image::Rgb([x as u8, y as u8, 10 * i as u8]);
        let imagen = image::RgbImage::from_fn(600, 900, pinta);
        imagen.save(portada(i)).unwrap();
    }
    let mut m = Mide::en("muchas-capsulas", portadas);
    m.dice("sin hoja");
    m.abre(Hoja::Juegos);
    m.dice("la repisa de portadas");
    m.t.interfaz.memoria.juegos.en_capsulas(true);
    m.t.correr(1.);
    m.dice("24 cápsulas");
    let centro = m.t.estudio.ctx().viewport_rect().center();
    m.t.estudio.raton(centro.x, centro.y);
    m.t.cuadro(1. / 60.);
    m.t.estudio.evento(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0., -300.),
        source: MouseWheelSource::Trackpad,
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
    });
    m.t.estudio.raton(5., 400.);
    m.t.correr(1.);
    m.dice("24 cápsulas, a la mitad");
    for (que, escena) in [
        ("instalar un servidor", "oferta-servidor"),
        ("instalar la más larga", "oferta-tramposa"),
    ] {
        let mut m = Mide::en(escena, portadas);
        let mirar = vec![Pedido::Orden(Orden::MirarOferta, Asunto::MirarOferta)];
        m.t.interfaz.cumplir(&m.t.estudio.ctx().clone(), mirar);
        m.t.correr(2.);
        assert_eq!(m.t.interfaz.hojas.cual(), Some(&Hoja::InstalarCapsula));
        m.dice(que);
    }
}

#[test]
#[ignore = "solo mide"]
fn cuanto_cuesta_cada_cuadro_del_vuelo() {
    if lienzo::se_salta() {
        return;
    }
    let mut m = Mide::en("ocho-capsulas", |_| ());
    m.dice("antes");
    let id = "left-4-dead-2".to_owned();
    m.t.interfaz.memoria.vidrio = Some(VidrioVisto {
        id: id.clone(),
        centro: pos2(406., 425.),
        d: 112.,
    });
    let orden = Orden::UsarCapsula { id, programa: None };
    let pedidos = vec![Pedido::Orden(orden, Asunto::UsarCapsula)];
    m.t.interfaz.cumplir(&m.t.estudio.ctx().clone(), pedidos);
    let mut hora = 0.;
    for momento in [0.08, 0.22, 0.34, 0.48, 0.58, 0.72, 0.94] {
        m.t.cuadro(momento - hora);
        hora = momento;
        m.dice(&format!("a los {momento:.2} s"));
    }
    m.t.correr(1.);
    m.dice("ya puesta");
}
