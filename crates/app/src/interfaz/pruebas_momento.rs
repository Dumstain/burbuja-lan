//! Usar una cápsula: cuándo contesta el botón grande, qué queda al final, y cuándo no vuela nada.
use super::{respiro::MEDIDAS, tarjetas::ante_la_escena, *};
use crate::{
    interfaz::{momento, portada::sello, sala::centro_pastilla},
    piezas::capsula::{Adentro, Pose, Tono},
};
use eframe::{egui::TextureId, epaint::textures::TextureMeta};
use hojas::VidrioVisto;
use lienzo::Lienzo;
use mandados::Asunto;

const SUYA: &str = "left-4-dead-2";
const SE_LLAMA: &str = "Left 4 Dead 2";

/// En mi burbuja con ocho cápsulas, ninguna puesta, y la hoja abierta.
fn ante_la_hoja() -> Mesa {
    let mut m = Mesa::nueva("ocho-capsulas");
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(1.);
    m.sonidos.clear();
    m
}

impl Mesa {
    /// Lo mismo que hace su hoja: la usa, con su vidrio a la vista, y se cierra.
    fn usar(&mut self, id: &str) {
        self.usar_desde(id, pos2(406., 425.));
    }
    fn usar_desde(&mut self, id: &str, centro: Pos2) {
        self.i.memoria.vidrio = Some(VidrioVisto {
            id: id.into(),
            centro,
            d: 112.,
        });
        let orden = Orden::UsarCapsula {
            id: id.into(),
            programa: None,
        };
        let pedidos = vec![Pedido::Orden(orden, Asunto::UsarCapsula), Pedido::Cerrar];
        self.i.cumplir(&self.ctx.clone(), pedidos);
    }
    fn vuela(&self) -> bool {
        self.i.vuelo.as_ref().is_some_and(|v| v.en_el_aire())
    }
    /// La textura del vidrio de las cápsulas.
    pub fn vidrio(&self) -> TextureId {
        let texturas = self.ctx.tex_manager();
        let texturas = texturas.read();
        let suya =
            |(id, t): (&TextureId, &TextureMeta)| (t.resolution == [1760, 1200]).then_some(*id);
        let suya = texturas.allocated().find_map(suya);
        suya.expect("no se abrieron las imágenes")
    }
    /// Si la pastilla de ese juego se ve, y si se puede tocar. En la hoja hay botones que se llaman igual.
    fn la_pastilla(&self, nombre: &str) -> Option<bool> {
        let ventana = Rect::from_min_size(Pos2::ZERO, self.medida);
        let (centro, _) = centro_pastilla(ventana);
        let suya = |n: &&(accesskit::Role, String, Rect, bool)| {
            n.1 == nombre && n.2.center().distance(centro) < 1.
        };
        self.leido.iter().find(suya).map(|n| n.3)
    }
    fn pastilla(&self, nombre: &str) -> bool {
        self.la_pastilla(nombre) == Some(true)
    }
}

#[test]
fn el_boton_grande_contesta_a_los_16_centesimas_y_a_los_95_no_queda_nada() {
    let mut m = ante_la_hoja();
    m.usar(SUYA);
    // A 30 cuadros por segundo, el quinto es el primero que pasa de .16; antes sigue diciendo lo de antes, apagado.
    for _ in 0..4 {
        m.cuadro(vec![]);
        assert!(m.vuela() && !m.activo("Elegir juego") && !m.dice("Alojar"));
    }
    m.cuadro(vec![]);
    assert!(m.vuela() && m.activo("Alojar") && !m.dice("Elegir juego"));
    // La pastilla se puede tocar desde que se abre.
    for n in 6..29 {
        assert_eq!(m.pastilla(SE_LLAMA), n > 15, "{n}");
        m.cuadro(vec![]);
        assert!(m.vuela() && m.pide, "{n}");
    }
    m.cuadro(vec![]);
    assert!(m.i.vuelo.is_none() && m.pastilla(SE_LLAMA) && m.activo("Alojar"));
    // El renglón del botón grande, que se movió cuando cambió, es lo último en quedarse quieto.
    m.pasar(0.1);
    assert!(!m.pide);
}

/// Nadie tiene que esperar a que llegue.
#[test]
fn se_aloja_a_medio_vuelo() {
    let mut m = ante_la_hoja();
    m.usar(SUYA);
    m.pasar(0.17);
    let p = m.caja("Alojar").center();
    m.clic(p);
    m.cuadro(vec![]);
    assert!(m.vuela());
    let e = m.motor.estado();
    assert_eq!(e.sala.as_ref().unwrap().aloja.unwrap().quien, e.yo.id);
}

#[test]
fn con_menos_movimiento_no_vuela_nada() {
    let mut m = ante_la_hoja();
    m.quieto = true;
    m.cuadro(vec![]);
    m.usar(SUYA);
    m.cuadro(vec![]);
    assert!(!m.vuela() && m.activo("Alojar"));
    m.cuadro(vec![]);
    assert!(!m.vuela() && m.la_pastilla(SE_LLAMA).is_some());
    m.pasar(0.2);
    assert!(m.i.vuelo.is_none() && !m.pide);
    // Salió donde estaba la hoja: contesta después de un respiro.
    assert!(!m.pastilla(SE_LLAMA));
    m.pasar(0.4);
    assert!(m.pastilla(SE_LLAMA));
}

#[test]
fn con_otra_hoja_el_vuelo_se_acaba_ahi() {
    let mut m = ante_la_hoja();
    m.usar(SUYA);
    m.pasar(0.3);
    assert!(m.vuela());
    m.i.abrir(&m.ctx.clone(), Hoja::Escudo);
    m.cuadro(vec![]);
    assert!(m.i.vuelo.is_none());
    m.tecla(Key::Escape);
    m.pasar(0.6);
    assert!(m.pastilla(SE_LLAMA) && m.activo("Alojar"));
}

#[test]
fn la_que_no_se_pudo_usar_se_desvanece_donde_va() {
    let mut m = ante_la_hoja();
    m.usar("ya-no-esta");
    m.pasar(0.1);
    assert!(m.vuela() && m.sonidos == [Sonido::Error]);
    m.pasar(0.1);
    assert!(m.i.vuelo.is_none() && m.activo("Elegir juego"));
}

/// El motor puede tardar. Mientras, espera en el agua; y si no llega nunca, el botón vuelve a ser el de antes.
#[test]
fn si_el_motor_tarda_espera_en_el_agua() {
    for llega in [true, false] {
        let mut m = ante_la_hoja();
        let motor = m.con_estado((*m.motor.estado()).clone());
        m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
        m.pasar(1.);
        m.usar(SUYA);
        m.pasar(1.4);
        assert!(m.vuela() && !m.activo("Elegir juego") && !m.pastilla(SE_LLAMA));
        if llega {
            *motor.estado.lock().unwrap() = m.motor.estado();
            m.cuadro(vec![]);
            assert!(m.vuela() && m.activo("Alojar"));
            m.pasar(0.1);
            assert!(m.vuela() && m.pastilla(SE_LLAMA));
            m.pasar(0.5);
        } else {
            m.pasar(0.3);
        }
        assert!(m.i.vuelo.is_none(), "{llega}");
        assert!(m.activo(if llega { "Alojar" } else { "Elegir juego" }));
    }
}

/// La pastilla del juego que había no se queda debajo de la que llega.
#[test]
fn el_juego_de_antes_se_va_con_la_hoja() {
    let mut m = Mesa::nueva("ocho-en-uso");
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(1.);
    m.usar("blur");
    m.pasar(0.1);
    assert!(m.pastilla(SE_LLAMA) && !m.pastilla("Blur"));
    m.pasar(0.1);
    assert!(m.vuela() && !m.pastilla(SE_LLAMA) && !m.pastilla("Blur"));
    m.pasar(1.);
    assert!(m.i.vuelo.is_none() && m.pastilla("Blur") && !m.pastilla(SE_LLAMA));
}

/// La hoja se desvanece diciendo lo mismo que decía: no cambia de botones mientras se va.
#[test]
fn la_hoja_se_va_como_estaba() {
    let mut m = ante_la_hoja();
    m.i.memoria.juegos.en_capsulas(true);
    m.pasar(1.);
    let decia = m.pintado.clone();
    let veces = |v: &[(String, bool)], x: &(String, bool)| v.iter().filter(|y| *y == x).count();
    m.usar(SUYA);
    for _ in 0..3 {
        m.cuadro(vec![]);
        let falta = |x: &&(String, bool)| veces(&m.pintado, x) < veces(&decia, x);
        assert_eq!(decia.iter().find(falta), None);
    }
}

/// El disco llega con la inicial que tendrá la pastilla, aunque el juego se llame distinto que su cápsula.
#[test]
fn la_inicial_no_cambia_al_llegar() {
    let mut m = ante_la_hoja();
    m.usar("gamecube-dolphin");
    m.pasar(0.45);
    assert!(m.vuela() && !m.pastilla("Dolphin"));
    assert!(m.pintado.iter().any(|p| p.0 == "D"), "{:?}", m.pintado);
    m.pasar(0.1);
    assert!(m.vuela() && m.pastilla("Dolphin"));
}

/// Con el teclado, el foco regresa a la pastilla desde la que se abrió la hoja, aunque tarde en volver a verse.
#[test]
fn el_foco_espera_a_la_pastilla() {
    let mut m = Mesa::nueva("ocho-en-uso");
    m.pasar(1.);
    let pastilla = Id::unique("pastilla-juego");
    m.ctx.memory_mut(|x| x.request_focus(pastilla));
    m.tecla(Key::Enter);
    m.pasar(1.);
    assert!(m.hoja().is_some());
    m.usar("blur");
    m.pasar(0.3);
    assert!(m.vuela() && !m.pastilla("Blur"));
    // Todavía no hay qué abrir.
    m.tecla(Key::Enter);
    assert_eq!(m.hoja(), None);
    m.pasar(0.7);
    assert!(m.ctx.memory(|x| x.has_focus(pastilla)));
    m.tecla(Key::Enter);
    assert!(m.hoja().is_some());
}

/// «Volver a encender» manda lo mismo desde «Cómo jugar».
#[test]
fn la_que_ya_esta_puesta_no_vuela() {
    let mut m = Mesa::nueva("ocho-en-uso");
    m.pasar(1.);
    m.usar(SUYA);
    assert!(m.i.vuelo.is_none());
}

/// La que acepté: su juego ya estaba puesto y no se quita ni un momento.
#[test]
fn la_de_un_amigo_vuela_a_la_pastilla_que_ya_estaba() {
    let mut m = Mesa::nueva("oferta");
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(0.8);
    m.tocar("Ver");
    m.pasar(1.2);
    assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    let id =
        m.i.memoria
            .por_instalar
            .as_ref()
            .unwrap()
            .capsula
            .id
            .clone();
    m.i.memoria.vidrio = Some(VidrioVisto {
        id,
        centro: pos2(406., 390.),
        d: 116.,
    });
    m.clic(m.caja("Instalar").center());
    let mut espera = 30;
    while m.hoja().is_some() && espera > 0 {
        m.cuadro(vec![]);
        espera -= 1;
    }
    assert!(m.vuela(), "{:?}", m.hoja());
    let mut cuadros = 0;
    while m.vuela() {
        assert!(m.la_pastilla("Torneo de Canicas").is_some(), "{cuadros}");
        m.cuadro(vec![]);
        cuadros += 1;
    }
    assert!((26..=30).contains(&cuadros), "{cuadros}");
    assert!(m.activo("Alojar"));
}

/// El segundo toque de un doble clic puede caer en el botón grande, si la hoja llegaba hasta ahí.
#[test]
fn un_doble_clic_al_usarla_no_aloja() {
    for medida in MEDIDAS {
        for cuadros in 0..15 {
            let mut m = ante_la_hoja();
            m.medida = medida;
            m.pasar(0.5);
            let p = pos2(medida.x / 2., medida.y - 74.);
            m.cuadro(vec![Event::PointerMoved(p)]);
            m.usar(SUYA);
            m.pasar(cuadros as f32 / 30.);
            m.clic(p);
            m.cuadro(vec![]);
            let aloja = |m: &Mesa| m.motor.estado().sala.as_ref().unwrap().aloja.is_some();
            assert!(!aloja(&m), "{medida:?}, {cuadros} cuadros");
            // Leído, contesta.
            m.pasar(1.);
            m.clic(p);
            m.cuadro(vec![]);
            assert!(aloja(&m), "{medida:?}, {cuadros} cuadros");
        }
    }
}

/// Suena una sola vez, y es al tocar el agua: no también al tocar el botón.
#[test]
fn la_gota_suena_cuando_toca_el_agua() {
    let mut m = ante_la_hoja();
    m.i.memoria.de_cerca = Some(SUYA.into());
    m.i.abrir(&m.ctx.clone(), Hoja::UnaCapsula);
    m.pasar(1.);
    let p = m.caja("Usar en mi burbuja").center();
    m.sonidos.clear();
    m.clic(p);
    assert!(m.vuela());
    m.pasar(0.43);
    assert_eq!(m.sonidos, []);
    m.pasar(0.1);
    assert_eq!(m.sonidos, [Sonido::Gota]);
    m.pasar(1.);
    assert_eq!(m.sonidos, [Sonido::Gota]);
}

/// La hoja tapaba las caras. En cuanto se quita, el vidrio y su estela van por detrás de todas.
#[test]
fn nada_del_vuelo_se_pinta_encima_de_una_cara() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    let mut cruzo = 0;
    for medida in MEDIDAS {
        for sale in [0.35, 0.5, 0.65] {
            let mut m = ante_la_escena(&l, "ocho-capsulas", medida);
            m.pasar(1.);
            m.usar_desde(SUYA, (medida * vec2(sale, 0.5)).to_pos2());
            m.pasar(0.17);
            // Sin ninguna hoja, nada más la usa el vuelo.
            let vidrio = m.vidrio();
            while m.vuela() {
                let caras = momento::caras(&m.ctx, &m.fondo, &m.i.mundo);
                assert!(!caras.is_empty());
                for s in &m.formas {
                    let Shape::Mesh(malla) = s else { continue };
                    if malla.texture_id != vidrio {
                        continue;
                    }
                    let caja = malla.calc_bounds();
                    let pasa = |c: &&momento::Cara| caja.distance_to_pos(c.0) < 0.7 * c.1;
                    cruzo += caras.iter().filter(pasa).count();
                    for t in malla.triangles() {
                        let puntos = t.map(|i| malla.vertices[i as usize]);
                        let medio = Rect::from_points(&puntos.map(|v| v.pos)).center();
                        let tapa = caras.iter().any(|c| c.0.distance(medio) < 0.7 * c.1);
                        let ve = puntos.iter().any(|v| v.color.a() > 0);
                        assert!(!(tapa && ve), "{medida:?} {sale}: {medio:?}");
                    }
                }
                m.cuadro(vec![]);
            }
        }
    }
    assert!(cruzo > 20, "casi ningún camino pasa por una cara: {cruzo}");
}

/// El disco de un juego sin portada lleva el cielo y el agua de su cápsula. Sus luces no se salen de él.
#[test]
fn nada_se_sale_del_disco_de_un_juego_sin_portada() {
    let (ctx, centro, r) = (Context::default(), pos2(200., 100.), 21.);
    for colores in [Colores::dia(), Colores::noche()] {
        Estilo::nuevo(colores, Arc::default()).poner(&ctx);
        for nombre in ["Isla de Cubos", "Torneo de Canicas", "Ocho"] {
            let mut sale = ctx.run_ui(RawInput::default(), |ui| {
                sello(ui.painter(), centro, 2. * r, nombre, None, Tono::de(nombre));
            });
            sale.textures_delta.clear();
            let mut puntos = 0;
            for s in &sale.shapes {
                let Shape::Mesh(malla) = &s.shape else {
                    continue;
                };
                for v in malla.vertices.iter().filter(|v| v.color.a() > 0) {
                    let lejos = v.pos.distance(centro);
                    assert!(lejos < r + 0.51, "{nombre}: {:?} {lejos}", v.pos);
                    puntos += 1;
                }
            }
            assert!(puntos > 100, "{puntos}");
        }
    }
}

/// Al abrir su hoja, el vidrio que se tocó en la repisa es el mismo: sale de allá, pasa por delante de las letras y llega a su lugar.
#[test]
fn el_vidrio_viaja_de_la_repisa_a_su_hoja() {
    let ctx = Context::default();
    let (repisa, suyo) = ((pos2(260., 300.), 70.), (pos2(406., 425.), 112.));
    let visto = |id: &str| {
        Some(VidrioVisto {
            id: id.into(),
            centro: repisa.0,
            d: repisa.1,
        })
    };
    let mut hora = 0.;
    // Un cuadro de su hoja, que se ve `alfa`: dónde quedó el vidrio, si va por delante de lo que se lee y lo que él se ve.
    let mut cuadro = |quieto, alfa: f32, visto: &mut Option<VidrioVisto>| {
        hora += 1. / 60.;
        Estilo {
            dt: 1. / 60.,
            quieto,
            ..Estilo::nuevo(Colores::dia(), Arc::default())
        }
        .poner(&ctx);
        let entrada = RawInput {
            time: Some(hora),
            ..Default::default()
        };
        let mut sale = ctx.run_ui(entrada, |ui| {
            ui.set_opacity(alfa);
            momento::vidrio_de_hoja(
                ui,
                visto,
                SUYA,
                suyo,
                &Adentro::Instrucciones,
                &Pose::default(),
            );
            ui.label("lo que se lee");
        });
        sale.textures_delta.clear();
        let (mut letras, mut vidrio, mut ve) = (0, 0, 0);
        for (i, s) in sale.shapes.iter().enumerate() {
            match &s.shape {
                Shape::Text(_) => letras = i,
                Shape::Mesh(m) => {
                    vidrio = i;
                    ve = m.vertices.iter().map(|v| v.color.a()).fold(ve, u8::max);
                }
                _ => {}
            }
        }
        let v = visto.as_ref().unwrap();
        ((v.centro, v.d), vidrio > letras, ve)
    };
    // Con «menos movimiento», o si lo último que se vio fue otra, ya está en su lugar.
    for (quieto, id) in [(true, SUYA), (false, "blur")] {
        let (donde, delante, ve) = cuadro(quieto, 1., &mut visto(id));
        assert_eq!((donde, delante, ve), (suyo, false, 255));
        cuadro(false, 1., &mut None);
    }
    let deja_de_pintarse = |ctx: &Context| {
        let mut sale = ctx.run_ui(RawInput::default(), |_| ());
        sale.textures_delta.clear();
    };
    deja_de_pintarse(&ctx);
    let mut v = visto(SUYA);
    let mut antes = repisa;
    let mut cuadros = 0;
    while antes != suyo {
        // Su hoja aparece en .14 s; el vidrio ya se veía.
        let alfa = (cuadros as f32 / 60. / 0.14).min(1.);
        let (ahora, delante, ve) = cuadro(false, alfa, &mut v);
        assert!(antes.0.distance(ahora.0) < 25., "{antes:?} {ahora:?}");
        assert_eq!((delante, ve), (ahora != suyo, 255), "{cuadros}");
        antes = ahora;
        cuadros += 1;
    }
    assert!((20..70).contains(&cuadros), "{cuadros}");
    // Si la cierran a medio camino, se va con ella.
    deja_de_pintarse(&ctx);
    let mut v = visto(SUYA);
    let mut veia = 255;
    for alfa in [0., 0.5, 1., 0.6, 0.3, 0.1] {
        let (_, _, ve) = cuadro(false, alfa, &mut v);
        assert!(ve <= veia);
        veia = ve;
    }
    assert!(veia < 40, "{veia}");
}

/// Cerrada su hoja, ya no viene de ningún lado: al volver a abrirla no cruza la pantalla desde donde estuvo.
#[test]
fn el_vidrio_de_una_hoja_cerrada_no_viaja() {
    let mut m = Mesa::nueva("ocho-capsulas");
    m.i.memoria.de_cerca = Some(SUYA.into());
    m.i.abrir(&m.ctx.clone(), Hoja::UnaCapsula);
    m.pasar(1.);
    assert!(m.i.memoria.vidrio.is_some());
    m.tecla(Key::Escape);
    m.pasar(1.);
    assert_eq!(m.i.hojas.cual(), None);
    assert!(m.i.memoria.vidrio.is_none());
}
