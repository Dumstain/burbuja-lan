//! La cápsula sin verla: lo que mide, qué pedazo de vidrio le toca delante, y que quieta no gasta.
use super::*;
use crate::{interfaz::caras::Caras, letra, tema::Colores};
use eframe::egui::{Context, Rangef, RawInput, Shape, TextureId, epaint::Mesh};
use image::{RgbaImage, imageops::crop_imm};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

struct Mesa {
    ctx: Context,
    caras: Caras,
    reloj: f64,
}
impl Mesa {
    fn nueva() -> Mesa {
        let ctx = Context::default();
        letra::instalar(&ctx);
        let caras = Caras::inmediatas(&ctx);
        let mut m = Mesa {
            ctx,
            caras,
            reloj: 0.,
        };
        preparar(&m.ctx);
        for _ in 0..12 {
            m.cuadro(|_| {});
        }
        m
    }
    /// Las figuras que salieron en un cuadro, y si pidió otro.
    fn cuadro(&mut self, pinta: impl Fn(&Painter)) -> (Vec<Mesh>, bool) {
        self.reloj += 1. / 60.;
        Estilo::nuevo(Colores::dia(), Arc::default()).poner(&self.ctx);
        self.caras.recibir();
        let entrada = RawInput {
            time: Some(self.reloj),
            ..Default::default()
        };
        let mut sale = self.ctx.run_ui(entrada, |ui| pinta(ui.painter()));
        let pide = (sale.viewport_output.values()).any(|v| v.repaint_delay.is_zero());
        let formas = std::mem::take(&mut sale.shapes).into_iter();
        let mallas = formas.flat_map(|s| match s.shape {
            Shape::Mesh(m) => figuras(&m),
            _ => vec![],
        });
        let mallas = mallas.collect();
        sale.drop_without_applying_deltas();
        (mallas, pide)
    }
}

/// Las figuras de una malla: van juntas las que comparten textura. Cada una empieza por su primer punto.
fn figuras(malla: &Mesh) -> Vec<Mesh> {
    let mut v: Vec<Mesh> = vec![];
    let (mut primero, mut fin) = (0, 0);
    for t in malla.indices.chunks(3) {
        if t.iter().all(|i| *i >= fin) {
            primero = fin;
            v.push(Mesh::with_texture(malla.texture_id));
        }
        let hasta = fin.max(t.iter().max().unwrap() + 1);
        let f = v.last_mut().unwrap();
        f.vertices
            .extend(&malla.vertices[fin as usize..hasta as usize]);
        f.indices.extend(t.iter().map(|i| i - primero));
        fin = hasta;
    }
    v
}

/// La malla que lleva esa imagen.
fn la_de(mallas: &[Mesh], v: Vidrios, l: Lamina) -> Option<&Mesh> {
    let (textura, parte) = v.imagen(l);
    let suya = |m: &&Mesh| {
        let uv: Vec<Pos2> = m.vertices.iter().map(|v| v.uv).collect();
        m.texture_id == textura && parte.contains(Rect::from_points(&uv).center())
    };
    mallas.iter().find(suya)
}

fn blur() -> Adentro {
    Adentro::Juego {
        nombre: "Blur".into(),
        imagen: Some((TextureId::User(7), vec2(420., 630.))),
        tono: Tono::de("Blur"),
    }
}

#[test]
fn mide_lo_del_diseno() {
    assert!((alto(70.) - 115.8).abs() < 0.05, "{}", alto(70.));
    assert!((ancho(70.) - 72.).abs() < 0.05, "{}", ancho(70.));
    for (d, burbuja) in [(70., 126.), (68., 122.), (88., 158.), (98., 176.)] {
        assert_eq!(ancho_burbuja(d).round(), burbuja, "con {d}");
    }
    let piso = pos2(100., 200.);
    for (pose, sobra) in [(Pose::default(), 0.), (Pose::en_uso(), 1.3)] {
        let caja = caja(de_pie(piso, 70., &pose), 70., &pose);
        assert!((caja.bottom() - piso.y - sobra).abs() < 0.1, "{caja}");
        assert!((caja.center().x - piso.x).abs() < 1e-3, "{caja}");
    }
}

/// El anillo del foco rodea todo el vidrio: también la tapa levantada.
#[test]
fn la_caja_crece_con_la_tapa() {
    let centro = pos2(100., 200.);
    let cerrada = caja(centro, 70., &Pose::default());
    let asomada = caja(centro, 70., &Pose::asomada(1.));
    assert!((cerrada.top() - asomada.top() - 9.6).abs() < 0.1);
    assert!((cerrada.bottom() - asomada.bottom() - 4.).abs() < 0.01);
}

/// Lo que se pone delante de la portada es el mismo vidrio que ya estaba atrás, en el mismo lugar: también con la tapa levantada,
/// ladeada y la cápsula acostada.
#[test]
fn el_vidrio_de_enfrente_cae_sobre_el_de_atras() {
    let mut mesa = Mesa::nueva();
    let abierta = Pose::abierta();
    let acostada = Pose {
        acostada: 70.,
        alza: 9.,
        ..abierta
    };
    for pose in [Pose::default(), Pose::asomada(0.6), abierta, acostada] {
        let (mallas, _) = mesa.cuadro(|p| pintar(p, pos2(200., 200.), 98., &blur(), &pose));
        let v = Vidrios::de(&mesa.ctx).unwrap();
        for (atras, delante) in [
            (Lamina::Vaso, Lamina::VasoFrente),
            (Lamina::Tapa, Lamina::TapaFrente),
        ] {
            let de = |l| la_de(&mallas, v, l).unwrap();
            let en = |l, uv: Pos2| (uv - v.imagen(l).1.min) / v.imagen(l).1.size();
            let [a, b, c, ..] = de(atras).vertices[..] else {
                panic!("sin esquinas")
            };
            // De la imagen a la pantalla, según las esquinas de la de atrás.
            let esquinas = [a, b, c].map(|q| en(atras, q.uv));
            assert_eq!(esquinas, [Vec2::ZERO, Vec2::X, Vec2::Y]);
            for w in &de(delante).vertices {
                let uv = en(delante, w.uv);
                let donde = a.pos + (b.pos - a.pos) * uv.x + (c.pos - a.pos) * uv.y;
                let lejos = donde.distance(w.pos);
                assert!(lejos < 0.01, "{delante:?}: {donde} {}", w.pos);
            }
        }
    }
}

/// Con la tapa muy arriba, a la portada le toca un pedazo más allá de la imagen: ahí no se asoma nada de lo que va en la misma
/// textura.
#[test]
fn mas_alla_de_la_tapa_no_hay_nada() {
    let toda = armar().unwrap();
    let mide = vec2(toda.width() as f32, toda.height() as f32);
    let mut mesa = Mesa::nueva();
    for gira in [-14., 0., 14.] {
        let pose = Pose {
            tapa: 1.2,
            separa: 0.92,
            gira,
            ..Pose::default()
        };
        let (mallas, _) = mesa.cuadro(|p| pintar(p, pos2(200., 200.), 98., &blur(), &pose));
        let suya = Vidrios::de(&mesa.ctx).unwrap().imagen(Lamina::TapaFrente).1;
        let frente = mallas.last().unwrap();
        let mut afuera = 0;
        for t in frente.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| frente.vertices[t[i] as usize].uv);
            for (i, j) in (0..=8).flat_map(|i| (0..=8 - i).map(move |j| (i, j))) {
                let uv = a + (b - a) * i as f32 / 8. + (c - a) * j as f32 / 8.;
                if suya.contains(uv) {
                    continue;
                }
                let q = (uv.to_vec2() * mide).clamp(Vec2::ZERO, mide - Vec2::ONE);
                let [.., alfa] = toda.get_pixel(q.x as u32, q.y as u32).0;
                assert_eq!(alfa, 0, "ladeada {gira}, en {q}");
                afuera += 1;
            }
        }
        assert!(afuera > 100, "ladeada {gira}: {afuera}");
    }
}

/// La de la burbuja no lleva tapa, y la vacía no lleva nada delante.
#[test]
fn cada_una_lleva_solo_lo_suyo() {
    let mut mesa = Mesa::nueva();
    let mut lleva = |adentro: &Adentro, pose: &Pose| {
        let (mallas, _) = mesa.cuadro(|p| pintar(p, pos2(200., 200.), 98., adentro, pose));
        let v = Vidrios::de(&mesa.ctx).unwrap();
        let esta = |l: &Lamina| la_de(&mallas, v, *l).is_some();
        Lamina::TODAS.into_iter().filter(esta).collect::<Vec<_>>()
    };
    use Lamina::*;
    let quieta = Pose::default();
    let empanada = Pose { vaho: 1., ..quieta };
    assert_eq!(lleva(&Adentro::Nada, &quieta), [Vaso, Tapa]);
    let entera = [Vaso, Tapa, VasoFrente, TapaFrente];
    assert_eq!(lleva(&blur(), &quieta), entera);
    assert_eq!(lleva(&Adentro::Instrucciones, &quieta), entera);
    assert_eq!(lleva(&blur(), &empanada)[4..], [Vaho]);
    assert_eq!(lleva(&blur(), &Pose::en_uso()), [Vaso, VasoFrente, Pompa]);
    let servidor = lleva(&Adentro::Servidor, &quieta);
    assert_eq!(servidor, [Vaso, Tapa, VasoFrente, Servidor]);
    let ida = Pose { alfa: 0., ..quieta };
    assert_eq!(lleva(&blur(), &ida), []);
}

/// Se abre en el otro hilo, una sola vez, y no se cuenta con las portadas: por eso nunca se suelta.
#[test]
fn el_vidrio_se_abre_una_vez_y_se_queda() {
    let ctx = Context::default();
    let mut caras = Caras::nuevas(&ctx);
    caras.recibir();
    assert_eq!(caras.cuantas(), 0, "nadie lo ha pedido");
    preparar(&ctx);
    caras.recibir();
    assert_eq!(caras.cuantas(), 1);
    let desde = Instant::now();
    while Vidrios::de(&ctx).is_none() {
        assert!(desde.elapsed().as_secs() < 60, "no llega");
        std::thread::sleep(Duration::from_millis(10));
        caras.recibir();
    }
    preparar(&ctx);
    caras.recibir();
    assert_eq!(caras.cuantas(), 0);
}

#[test]
fn en_la_textura_nadie_pisa_a_nadie() {
    let toda = armar().unwrap();
    let alfa = |i: &RgbaImage| i.pixels().map(|p| p.0[3]).collect::<Vec<_>>();
    for l in Lamina::TODAS {
        let una = image::load_from_memory(l.datos()).unwrap().into_rgba8();
        let [x, y, ancho, alto] = l.lugar();
        assert_eq!(una.dimensions(), (ancho, alto), "{l:?}");
        let ahi = crop_imm(&toda, x, y, ancho, alto).to_image();
        assert!(alfa(&ahi) == alfa(&una), "{l:?}");
    }
}

/// Cada cambio de textura es otra orden de dibujo, y eso es lo que cuesta una repisa llena: el vidrio, la portada, y lo de
/// adelante ya sale junto con la que sigue.
#[test]
fn una_repisa_llena_sale_en_pocas_ordenes() {
    let mut mesa = Mesa::nueva();
    let (mallas, _) = mesa.cuadro(|p| {
        for fila in 0..3 {
            let piso = 200. + 200. * fila as f32;
            let centros = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| 80. + 130. * i as f32);
            tabla(p, Rangef::new(20., 1060.), piso, &centros, 70.);
            for (i, x) in centros.into_iter().enumerate() {
                let en_uso = fila + i == 0;
                let pose = if en_uso {
                    Pose::en_uso()
                } else {
                    Pose::default()
                };
                pintar(p, de_pie(pos2(x, piso), 70., &pose), 70., &blur(), &pose);
            }
        }
    });
    let cambia = |w: &&[Mesh]| w[0].texture_id != w[1].texture_id;
    assert_eq!(mallas.windows(2).filter(cambia).count(), 2 * 24);
}

/// Quieta no se dibuja sola otra vez. Mientras llega la luz de instalar, sí.
#[test]
fn en_reposo_no_pide_cuadros() {
    let mut mesa = Mesa::nueva();
    let columna = Rect::from_min_size(pos2(0., 0.), vec2(136., 300.));
    let puerta = pos2(160., 200.);
    let mut pide = |lleva: f32| {
        let (_, pide) = mesa.cuadro(|p| {
            tabla(p, Rangef::new(0., 552.), 200., &[70., 210.], 70.);
            pintar(p, pos2(70., 140.), 70., &blur(), &Pose::en_uso());
            pintar(p, pos2(210., 140.), 70., &Adentro::Nada, &Pose::abierta());
            let (centro, d) = cerrada(columna, 0.);
            encerrado(p, centro, d, Some(puerta), lleva);
            con_pasos(p, centro, d, Some(puerta), lleva);
            let (centro, d) = abierta(columna, 0.);
            suelto(p, centro, d, &[puerta], lleva);
            por_soltar(p, columna, 0.);
        });
        pide
    };
    assert!(pide(0.3), "la luz todavía va en camino");
    // egui da un cuadro más después del último que se le pidió.
    pide(1.);
    assert!(!pide(1.) && !pide(f32::MAX));
}

/// Ninguna orilla se corta en seco: el último punto de cada figura ya no pinta nada.
#[test]
fn las_orillas_se_difuminan() {
    let mut mesa = Mesa::nueva();
    let (mallas, _) = mesa.cuadro(|p| {
        archivo(p, pos2(100., 100.), 50.);
        candado(p, pos2(200., 100.), 31., 1.);
        chapa(
            p,
            Rect::from_min_size(pos2(280., 80.), vec2(44., 36.)),
            Chapa::Abierto,
        );
        hilo(p, pos2(20., 200.), pos2(90., 260.), Color32::RED, 1.);
        hilo(p, pos2(220., 260.), pos2(120., 210.), Color32::RED, 0.5);
        tabla(p, Rangef::new(20., 500.), 400., &[], 70.);
    });
    let blanco = mallas.last().unwrap().vertices[0].uv;
    let lisas: Vec<_> = (mallas.iter())
        .filter(|m| m.vertices.iter().all(|v| v.uv == blanco))
        .collect();
    assert!(lisas.len() > 20, "{}", lisas.len());
    for m in lisas {
        let centro = m.calc_bounds().center();
        let lejos = |v: &&eframe::egui::epaint::Vertex| (v.pos - centro).length();
        let ultimo = m
            .vertices
            .iter()
            .max_by(|a, b| lejos(a).total_cmp(&lejos(b)));
        assert_eq!(
            ultimo.unwrap().color,
            Color32::TRANSPARENT,
            "{:?}",
            m.calc_bounds()
        );
    }
}
