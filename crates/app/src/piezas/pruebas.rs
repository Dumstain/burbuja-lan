//! Se tocan las piezas como las tocaría una persona: con ratón, con teclado y a través de un lector de pantalla.
use super::*;
use crate::{iconos::Icono, letra as tipo, tema::Colores};
use eframe::egui::{
    Event, FullOutput, Key, Modifiers, PointerButton, RawInput, accesskit, epaint, pos2,
};
use std::{cell::Cell, sync::Arc};

mod botones;
mod esquina;
mod hojas;
mod partes;

/// Una ventana sin gráficos.
struct Mesa {
    ctx: Context,
    t: f64,
    medida: Vec2,
    quieto: bool,
}

impl Mesa {
    fn nueva() -> Self {
        let ctx = Context::default();
        tipo::instalar(&ctx);
        ctx.enable_accesskit();
        Mesa {
            ctx,
            t: 0.,
            medida: vec2(1180., 760.),
            quieto: false,
        }
    }

    fn cuadro(
        &mut self,
        eventos: Vec<Event>,
        dt: f64,
        mut pinta: impl FnMut(&mut Ui),
    ) -> FullOutput {
        self.t += dt;
        Estilo {
            quieto: self.quieto,
            dt: dt as f32,
            ..Estilo::nuevo(Colores::dia(), Arc::default())
        }
        .poner(&self.ctx);
        let entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), self.medida)),
            time: Some(self.t),
            events: eventos,
            focused: true,
            ..Default::default()
        };
        let mut sale = self.ctx.run_ui(entrada, |ui| pinta(ui));
        sale.textures_delta.clear();
        sale
    }

    fn pasar(&mut self, segundos: f64, mut pinta: impl FnMut(&mut Ui)) {
        for _ in 0..(segundos * 60.).ceil() as u32 {
            self.cuadro(vec![], 1. / 60., &mut pinta);
        }
    }

    fn tocar(&mut self, donde: Pos2, mut pinta: impl FnMut(&mut Ui)) {
        let boton = |pressed| Event::PointerButton {
            pos: donde,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![Event::PointerMoved(donde)], 1. / 60., &mut pinta);
        self.cuadro(vec![boton(true)], 1. / 60., &mut pinta);
        self.cuadro(vec![boton(false)], 1. / 60., &mut pinta);
    }

    fn tecla(&mut self, key: Key, mut pinta: impl FnMut(&mut Ui)) {
        let e = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![e(true)], 1. / 60., &mut pinta);
        self.cuadro(vec![e(false)], 1. / 60., &mut pinta);
    }
}

/// Lo que leería un lector de pantalla: papel, nombre, si se puede tocar y si está encendido.
fn leido(sale: &FullOutput) -> Vec<(accesskit::Role, String, bool, Option<bool>)> {
    let nodos = &sale
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("sin árbol de accesibilidad")
        .nodes;
    let nombre = |n: &accesskit::Node| n.label().or(n.value()).unwrap_or_default().to_owned();
    nodos
        .iter()
        .map(|(_, n)| {
            (
                n.role(),
                nombre(n),
                !n.is_disabled(),
                n.toggled().map(|t| t == accesskit::Toggled::True),
            )
        })
        .filter(|n| !n.1.is_empty())
        .collect()
}

#[test]
fn un_gel_se_toca_con_raton_y_teclado_y_apagado_no() {
    let mut m = Mesa::nueva();
    let (veces, activo) = (Cell::new(0), Cell::new(true));
    let caja = Cell::new(Rect::NOTHING);
    let pinta = |ui: &mut Ui| {
        let r = ui.add(Gel::nuevo("Abrir mi burbuja").activo(activo.get()));
        caja.set(r.rect);
        veces.set(veces.get() + r.clicked() as i32);
    };
    m.pasar(0.1, pinta);
    assert_eq!(caja.get().height(), 66.);
    assert!(caja.get().width() >= 312., "{:?}", caja.get());
    m.tocar(caja.get().center(), pinta);
    assert_eq!(veces.get(), 1);
    m.tecla(Key::Tab, pinta);
    m.tecla(Key::Enter, pinta);
    m.tecla(Key::Space, pinta);
    assert_eq!(veces.get(), 3);
    activo.set(false);
    m.pasar(0.1, pinta);
    m.tocar(caja.get().center(), pinta);
    m.tecla(Key::Enter, pinta);
    assert_eq!(veces.get(), 3, "apagado y aun así contestó");
}

#[test]
fn las_zonas_de_toque_miden_al_menos_44() {
    let mut m = Mesa::nueva();
    let zonas = Cell::new([Vec2::ZERO; 5]);
    let pinta = |ui: &mut Ui| {
        let mut si = true;
        let mut i = 0;
        zonas.set([
            ui.add(Interruptor::nuevo(&mut si, "a")).rect.size(),
            ui.add(Opciones::nuevas(&mut i, &["A", "B"])).rect.size(),
            ui.add(Redondo::nuevo("c", Icono::Cerrar)).rect.size(),
            ui.add(Blanco::nuevo("B")).rect.size(),
            ui.add(Gema::nueva("g", Adorno::Icono(Icono::Mas)))
                .rect
                .size(),
        ]);
    };
    m.pasar(0.05, pinta);
    for (i, z) in zonas.get().into_iter().enumerate() {
        assert!(z.min_elem() >= 44., "la pieza {i} mide {z:?}");
    }
}

#[test]
fn el_interruptor_cambia_y_lo_dice() {
    let mut m = Mesa::nueva();
    let (valor, cambios, centro) = (Cell::new(false), Cell::new(0), Cell::new(Pos2::ZERO));
    let pinta = |ui: &mut Ui| {
        let mut v = valor.get();
        let r = ui.add(Interruptor::nuevo(&mut v, "Sonidos"));
        cambios.set(cambios.get() + r.changed() as i32);
        centro.set(r.rect.center());
        valor.set(v);
    };
    m.pasar(0.05, pinta);
    m.tocar(centro.get(), pinta);
    assert!(valor.get());
    m.tecla(Key::Tab, pinta);
    m.tecla(Key::Space, pinta);
    assert!(!valor.get());
    assert_eq!(cambios.get(), 2);
    let sale = m.cuadro(vec![], 0.01, pinta);
    assert!(
        leido(&sale).contains(&(accesskit::Role::Switch, "Sonidos".into(), true, Some(false))),
        "{:?}",
        leido(&sale)
    );
}

#[test]
fn las_flechas_mueven_las_opciones_y_dan_la_vuelta() {
    let mut m = Mesa::nueva();
    let (elegida, otro) = (Cell::new(0usize), Cell::new(0));
    let pinta = |ui: &mut Ui| {
        let mut i = elegida.get();
        ui.add(Opciones::nuevas(&mut i, &["Auto", "Día", "Noche"]).id(Id::unique("luz")));
        elegida.set(i);
        otro.set(otro.get() + ui.add(Blanco::nuevo("Otro")).clicked() as i32);
    };
    m.pasar(0.05, pinta);
    m.tecla(Key::Tab, pinta);
    let mut vistas = vec![];
    for k in [
        Key::ArrowRight,
        Key::ArrowDown,
        Key::ArrowRight,
        Key::ArrowLeft,
        Key::ArrowUp,
    ] {
        m.tecla(k, pinta);
        vistas.push(elegida.get());
    }
    assert_eq!(vistas, [1, 2, 0, 2, 1]);
    // El grupo es una sola parada: el siguiente tabulador ya está en el botón.
    m.tecla(Key::Tab, pinta);
    m.tecla(Key::Enter, pinta);
    assert_eq!((elegida.get(), otro.get()), (1, 1));
}

#[test]
fn el_campo_escribe_respeta_el_tope_y_tiene_nombre() {
    let mut m = Mesa::nueva();
    let mut texto = String::new();
    let centro = Cell::new(Pos2::ZERO);
    let mut pinta = |ui: &mut Ui| {
        let r = ui.add(
            Campo::nuevo(&mut texto, "Tu nombre", "Tu nombre")
                .tope(5)
                .ancho(300.),
        );
        centro.set(r.rect.left_center() + vec2(6., 0.));
    };
    m.pasar(0.05, &mut pinta);
    // Tocar el margen, no el renglón, también enfoca.
    m.tocar(centro.get(), &mut pinta);
    m.cuadro(vec![Event::Text("Ándrea".into())], 0.01, &mut pinta);
    m.cuadro(vec![Event::Text("x".into())], 0.01, &mut pinta);
    let sale = m.cuadro(vec![], 0.01, &mut pinta);
    assert_eq!(texto, "Ándre");
    assert!(
        leido(&sale)
            .iter()
            .any(|n| n.0 == accesskit::Role::TextInput),
        "{:?}",
        leido(&sale)
    );
}

#[test]
fn los_avisos_duran_lo_suyo_y_no_se_amontonan() {
    let mut m = Mesa::nueva();
    let mut a = Avisos::default();
    let ctx = m.ctx.clone();
    m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
    a.decir(&ctx, "Copiado", Clase::Bien);
    a.decir(&ctx, "Copiado", Clase::Bien);
    a.decir(&ctx, "No hay internet.", Clase::Mal);
    m.pasar(0.5, |ui| _ = a.mostrar(ui.ctx(), false));
    let sale = m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
    let leidos = leido(&sale);
    assert_eq!(
        leidos.iter().filter(|n| n.1 == "Copiado").count(),
        1,
        "{leidos:?}"
    );
    assert!(
        leidos
            .iter()
            .any(|n| n.0 == accesskit::Role::Alert && n.1 == "No hay internet.")
    );
    m.pasar(4., |ui| _ = a.mostrar(ui.ctx(), false));
    let sale = m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
    assert!(
        !leido(&sale).iter().any(|n| n.1 == "Copiado")
            && leido(&sale).iter().any(|n| n.1 == "No hay internet.")
    );
    m.pasar(3., |ui| _ = a.mostrar(ui.ctx(), false));
    assert!(!a.hay());
    for i in 0..10 {
        a.decir(&ctx, format!("aviso {i}"), Clase::Normal);
    }
    m.pasar(0.4, |ui| _ = a.mostrar(ui.ctx(), false));
    let sale = m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
    let vistos: Vec<_> = leido(&sale)
        .into_iter()
        .map(|n| n.1)
        .filter(|n| n.starts_with("aviso"))
        .collect();
    assert_eq!(vistos.len(), 3, "{vistos:?}");
    assert!(vistos.contains(&"aviso 9".to_string()));
}

#[test]
fn un_aviso_con_accion_espera_la_respuesta() {
    let oferta = Oferta {
        icono: Icono::Atencion,
        texto: "Quedó algo puesto y hace falta que alguien diga qué hacer con ello.".into(),
        boton: Some("Quitarla".into()),
        cerrar: "Cerrar",
    };
    for (toca, espera) in [("Quitarla", true), ("Cerrar", false)] {
        let mut m = Mesa::nueva();
        let (mut a, r) = (Avisos::default(), Cell::new(None));
        let ctx = m.ctx.clone();
        // Ofrecerlo en cada cuadro no lo apila, y ni el tiempo ni otros avisos se lo llevan.
        for i in 0..5 {
            a.preguntar(&ctx, Some(oferta.clone()));
            a.decir(&ctx, format!("aviso {i}"), Clase::Normal);
        }
        m.pasar(20., |ui| _ = a.mostrar(ui.ctx(), false));
        // Sobre el agua, a 8 de la ola y centrado.
        let v = ctx.viewport_rect();
        let caja = a.ocupa().expect("espera");
        assert!((ola(v) - caja.bottom() - 8.).abs() < 0.5, "{caja:?}");
        assert!((caja.center().x - v.center().x).abs() < 0.5);
        let sale = m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
        let nodos = leido(&sale);
        assert_eq!(nodos.iter().filter(|n| n.1 == oferta.texto).count(), 1);
        assert!(nodos.iter().any(|n| n.1 == toca && n.2), "{nodos:?}");
        let id = Id::unique(("aviso", 1u64)).with(if espera { "si" } else { "no" });
        let caja = m.ctx.read_response(id).expect("falta un botón").rect;
        assert!(caja.width() >= 44. && caja.height() >= 44., "{caja:?}");
        m.tocar(caja.center(), |ui| {
            r.set(a.mostrar(ui.ctx(), false).or(r.get()))
        });
        assert_eq!(r.get(), Some(espera));
        m.pasar(1., |ui| _ = a.mostrar(ui.ctx(), false));
        assert!(!a.hay());
        // Si deja de tocar se va, y otro no aparece hasta que este se fue.
        a.preguntar(&ctx, Some(oferta.clone()));
        m.pasar(0.5, |ui| _ = a.mostrar(ui.ctx(), false));
        let otra = Oferta {
            texto: "Otra cosa".into(),
            ..oferta.clone()
        };
        let mut vistos = vec![];
        for _ in 0..40 {
            a.preguntar(&ctx, Some(otra.clone()));
            let sale = m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
            let nodos = leido(&sale);
            vistos.push((
                nodos.iter().any(|n| n.1 == oferta.texto),
                nodos.iter().any(|n| n.1 == otra.texto),
            ));
        }
        assert!(vistos.iter().all(|v| *v != (true, true)), "{vistos:?}");
        assert_eq!(vistos.last(), Some(&(false, true)));
        a.preguntar(&ctx, None);
        m.pasar(1., |ui| _ = a.mostrar(ui.ctx(), false));
        assert!(!a.hay());
    }
}

/// Lo que va contando cómo va algo cambia de texto en su lugar: no sale y entra otra vez con cada paso.
#[test]
fn un_aviso_que_cuenta_como_va_no_se_mueve() {
    let mut m = Mesa::nueva();
    let (mut a, ctx) = (Avisos::default(), m.ctx.clone());
    let va = |n: u32| Oferta {
        icono: Icono::Girar,
        texto: format!("Va en {n}"),
        boton: None,
        cerrar: "Cerrar",
    };
    a.preguntar(&ctx, Some(va(0)));
    m.pasar(1., |ui| _ = a.mostrar(ui.ctx(), false));
    let arriba = a.ocupa().unwrap().top();
    for n in 1..20 {
        a.preguntar(&ctx, Some(va(n)));
        let sale = m.cuadro(vec![], 0.01, |ui| _ = a.mostrar(ui.ctx(), false));
        let nodos = leido(&sale);
        assert!(nodos.iter().any(|x| x.1 == va(n).texto), "{n}: {nodos:?}");
        assert_eq!(a.ocupa().unwrap().top(), arriba);
    }
    // Solo tiene la equis.
    let id = Id::unique(("aviso", 1u64));
    assert!(m.ctx.read_response(id.with("si")).is_none());
    let r = Cell::new(None);
    let equis = m.ctx.read_response(id.with("no")).unwrap().rect.center();
    m.tocar(equis, |ui| r.set(a.mostrar(ui.ctx(), false).or(r.get())));
    assert_eq!(r.get(), Some(false));
}

#[test]
fn la_visita_contesta_y_sus_botones_caben_en_la_tarjeta() {
    let suyo = Some("4539 1488 0343 6467");
    let nota = Some("Ya tienes a otra persona con ese nombre.");
    let comparte = "Lucía te comparte la cápsula de «Torneo de Canicas».";
    let confianza = Some("Solo acéptala de alguien de confianza.");
    for (angosta, frase, numero, nota) in [
        (false, "Lucía quiere entrar", None, None),
        (false, comparte, None, confianza),
        (true, comparte, None, confianza),
        (
            false,
            "Alguien con un nombre muy largo quiere entrar",
            suyo,
            None,
        ),
        (false, "Lucía quiere agregarte", suyo, nota),
        (
            true,
            "Alguien con un nombre muy largo quiere entrar",
            None,
            None,
        ),
        (
            true,
            "Alguien con un nombre muy largo quiere entrar",
            suyo,
            nota,
        ),
    ] {
        let mut m = Mesa::nueva();
        let r = Cell::new(None);
        let tarjeta = Cell::new(Rect::NOTHING);
        let pinta = |ui: &mut Ui| {
            let v = Visita {
                id: Id::unique("visita"),
                frase,
                numero,
                nota,
                encima: (frase == comparte).then_some(&capsula::Adentro::Nada),
                si: "Dejar pasar",
                no: "Ahora no",
                angosta,
                leida: true,
            };
            tarjeta.set(Rect::from_min_size(pos2(300., 200.), v.medida(ui)));
            let punta = Some(pos2(400., 190.));
            r.set(v.mostrar(ui, tarjeta.get(), punta).or(r.get()));
        };
        m.pasar(0.8, pinta);
        let caja = |m: &Mesa, x: &str| {
            m.ctx
                .read_response(Id::unique("visita").with(x))
                .expect("falta un botón")
                .rect
        };
        let (si, no) = (caja(&m, "si"), caja(&m, "no"));
        let t = tarjeta.get();
        assert!(
            t.contains_rect(si) && t.contains_rect(no) && !si.intersects(no),
            "{t:?} {si:?} {no:?}"
        );
        m.tocar(si.center(), pinta);
        assert_eq!(r.take(), Some(RespuestaVisita::Si));
        m.tocar(no.center(), pinta);
        assert_eq!(r.take(), Some(RespuestaVisita::No));
    }
}

/// Lo que se asoma cuenta en lo que mide, para que quien la acomoda no la ponga encima de nadie. En la angosta no cabe.
#[test]
fn la_capsula_que_se_asoma_cuenta_en_la_medida_de_la_visita() {
    let mut m = Mesa::nueva();
    for (angosta, espera) in [(false, 44. + 35. - 18.), (true, 0.)] {
        m.pasar(0.1, |ui| {
            let mide = |encima| {
                let v = Visita {
                    id: Id::unique("visita"),
                    frase: "Lucía comparte la cápsula Torneo de Canicas",
                    numero: None,
                    nota: None,
                    encima,
                    si: "Ver",
                    no: "Ahora no",
                    angosta,
                    leida: true,
                };
                v.medida(ui)
            };
            let crece = mide(Some(&capsula::Adentro::Nada)) - mide(None);
            assert_eq!(crece, vec2(0., espera), "{angosta}");
        });
    }
}

#[test]
fn el_dicho_dura_seis_segundos_o_lo_que_se_tarde_en_leer() {
    let mut m = Mesa::nueva();
    let vive = Cell::new(true);
    // De 200 letras: 140 después de las primeras 60.
    let largo = "palabras ".repeat(23)[..200].to_owned();
    for (texto, dura) in [("hola", 6.), (&largo, 11.6)] {
        for (edad, espera) in [(0., true), (dura + 0.1, true), (dura + 0.5, false)] {
            m.cuadro(vec![], 0.01, |ui| {
                vive.set(dicho(ui, pos2(300., 300.), texto, edad, None))
            });
            assert_eq!(vive.get(), espera, "{edad}");
        }
    }
}

#[test]
fn un_dicho_que_cuelga_no_pasa_del_piso() {
    let de = |veces| "palabras y más palabras ".repeat(veces);
    // Con lo más largo que se puede decir no se corta nada.
    let (cabe, no_cabe) = (de(8), de(20));
    for (texto, renglones, corta) in [("hola", 1, false), (&cabe, 6, false), (&no_cabe, 7, true)] {
        let mut m = Mesa::nueva();
        let sale = m.cuadro(vec![], 0.01, |ui| {
            dicho(ui, pos2(300., 380.), texto, 1., Some(412.));
        });
        let letras = sale.shapes.iter().find_map(|s| match &s.shape {
            epaint::Shape::Text(t) => Some((&t.galley, t.visual_bounding_rect())),
            _ => None,
        });
        let (g, caja) = letras.unwrap();
        assert_eq!((g.rows.len(), g.elided), (renglones, corta));
        // Entre las letras y la orilla del globo hay 10.
        assert!(caja.bottom() + 6. < 412., "{texto}: {caja}");
    }
}

/// Lo que se puede decir cabe entero aunque sea con las letras más anchas, y la letra solo baja si hace falta.
#[test]
fn doscientas_letras_caben_en_un_dicho() {
    let gritos = "NO SE VAYAN TODAVÍA QUE ME FALTA MUY POCO PARA TERMINAR DE BAJAR LA ACTUALIZACIÓN Y LUEGO \
                  TENGO QUE REINICIAR LA COMPUTADORA PORQUE WINDOWS QUIERE INSTALAR OTRA COSA MÁS ANTES DE \
                  PODER JUGAR CON USTEDES HOY";
    let gritos: String = gritos.chars().cycle().take(200).collect();
    let casos = [
        ("palabras y más ".repeat(14)[..200].to_owned(), 17.),
        (gritos, 15.),
        ("m".repeat(200), 13.),
        ("M".repeat(200), 13.),
        ("W".repeat(200), 13.),
        ("WWWWWWWWWWWWWWWW ".repeat(12)[..200].to_owned(), 13.),
    ];
    for (texto, talla) in casos {
        let mut m = Mesa::nueva();
        let sale = m.cuadro(vec![], 0.01, |ui| {
            dicho(ui, pos2(300., 380.), &texto, 1., Some(412.));
        });
        let letras = sale.shapes.iter().find_map(|s| match &s.shape {
            epaint::Shape::Text(t) => Some((t.galley.clone(), t.visual_bounding_rect())),
            _ => None,
        });
        let (g, caja) = letras.unwrap();
        let suya = g.job.sections[0].format.font_id.size;
        assert!(!g.elided && g.rows.len() <= 7, "{texto}: {}", g.rows.len());
        assert_eq!(suya, talla, "{texto}");
        assert!(caja.left() > 0. && caja.top() > 64., "{texto}: {caja}");
    }
}

#[test]
fn un_detalle_largo_se_corta_y_completo_se_lee_encima() {
    let largo = "palabras y más palabras ".repeat(20);
    let mut m = Mesa::nueva();
    let pinta = |ui: &mut Ui| {
        Renglon::icono(Icono::Mando, "Juego")
            .detalle(&largo)
            .ver(ui);
    };
    let textos = |sale: &FullOutput| -> Vec<(usize, bool)> {
        let de = |s: &epaint::ClippedShape| match &s.shape {
            epaint::Shape::Text(t) => Some((t.galley.rows.len(), t.galley.elided)),
            _ => None,
        };
        sale.shapes.iter().filter_map(de).collect()
    };
    let sale = m.cuadro(vec![], 0.01, pinta);
    assert!(textos(&sale).contains(&(1, true)));
    m.cuadro(vec![Event::PointerMoved(pos2(200., 30.))], 0.1, pinta);
    m.pasar(1.5, pinta);
    let sale = m.cuadro(vec![], 0.01, pinta);
    let entero = textos(&sale).into_iter().find(|t| t.0 > 1);
    assert_eq!(entero.map(|t| t.1), Some(false));
}

#[test]
fn el_techo_dice_que_le_pidieron() {
    use crate::ventana::Accion;
    let mut m = Mesa::nueva();
    let pedido = Cell::new(None);
    let t = Techo {
        frase: "Conectando…",
        minimizar: "Minimizar",
        agrandar: "Agrandar",
        cerrar: "Cerrar",
        agrandada: false,
    };
    let pinta = |ui: &mut Ui| pedido.set(techo(ui, t).or(pedido.get()));
    m.pasar(0.05, pinta);
    for (x, que) in [
        (1144., Accion::Cerrar),
        (1100., Accion::Agrandar(true)),
        (1056., Accion::Minimizar),
    ] {
        m.tocar(pos2(x, 32.), pinta);
        assert_eq!(pedido.take(), Some(que));
        m.pasar(0.5, pinta);
    }
    // Doble clic en el techo agranda.
    m.tocar(pos2(300., 32.), pinta);
    m.tocar(pos2(300., 32.), pinta);
    assert_eq!(pedido.take(), Some(Accion::Agrandar(true)));
    m.pasar(0.8, pinta);
    // Y arrastrarlo mueve la ventana.
    let p = |x: f32| Event::PointerMoved(pos2(x, 32.));
    m.cuadro(
        vec![
            p(300.),
            Event::PointerButton {
                pos: pos2(300., 32.),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        0.016,
        pinta,
    );
    m.cuadro(vec![p(320.)], 0.016, pinta);
    m.cuadro(vec![p(340.)], 0.016, pinta);
    assert_eq!(pedido.take(), Some(Accion::Arrastrar));
    let sale = m.cuadro(vec![], 0.01, pinta);
    let leidos = leido(&sale);
    for n in ["Minimizar", "Agrandar", "Cerrar"] {
        assert!(
            leidos
                .iter()
                .any(|x| x.0 == accesskit::Role::Button && x.1 == n),
            "{n}: {leidos:?}"
        );
    }
    assert!(
        leidos
            .iter()
            .any(|x| x.0 == accesskit::Role::Status && x.1 == "Conectando…")
    );
}

/// Debajo de la burbuja solo cabe el nombre: lo que hay que hacer se dice a un lado, del que tenga más lugar.
#[test]
fn un_detalle_que_importa_no_se_suelta() {
    let mut m = Mesa::nueva();
    let punto = pos2(300., 300.);
    let mut pinta = |clase: Rotulo, importa: bool, lados: (f32, f32), abajo: (f32, f32)| {
        let mut caja = Rect::NOTHING;
        m.pasar(0.02, |ui| {
            let libre = |y0: f32, _| if y0 > 300. { abajo } else { lados };
            let junto = Junto {
                radio: 40.,
                libre: &libre,
                importa,
            };
            let (nombre, detalle) = ("Diego", Some("Le falta activar la red"));
            caja = clase.pintar_en(ui.painter(), punto, nombre, detalle, false, &junto);
        });
        caja
    };
    let (amigo, cabe, nada) = (Rotulo::Amigo, (270., 330.), (288., 312.));
    let izq = pinta(amigo, true, (50., 520.), cabe);
    assert!(izq.right() < 260. && izq.width() > 100., "{izq}");
    let der = pinta(amigo, true, (80., 560.), cabe);
    assert!(der.left() > 340. && der.width() > 100., "{der}");
    let solo = pinta(amigo, false, (50., 520.), cabe);
    assert!(solo.top() > 300. && solo.width() < 60., "{solo}");
    // Sin lugar en ningún lado, el de quien duerme no se encima en lo demás.
    assert!(!pinta(Rotulo::Dormido, false, nada, nada).is_positive());
    assert!(pinta(amigo, false, nada, nada).is_positive());
}

#[test]
fn nombres_rarisimos_no_rompen_nada() {
    let mut m = Mesa::nueva();
    for n in [
        "",
        " ",
        "\u{202e}abc",
        "🫧🫧🫧",
        "日本語の名前",
        "a\nb\tc",
        &"W".repeat(5000),
    ] {
        m.pasar(0.02, |ui| {
            Rotulo::Amigo.pintar(ui.painter(), pos2(300., 300.), n, Some(n));
            Renglon::icono(Icono::Mando, n).detalle(n).tocable().ver(ui);
            ui.add(Gel::nuevo(n));
            ui.add(Blanco::nuevo(n));
            dicho(ui, pos2(500., 400.), n, 1., None);
            numero(ui, n);
        });
    }
}
