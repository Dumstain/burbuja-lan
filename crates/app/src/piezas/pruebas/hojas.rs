//! La hoja: abrir, usar por dentro, desplazar y cerrar de todas las formas.
use super::*;

struct Sala {
    hojas: Hojas<u8>,
    dentro: i32,
    salida: Option<Salida>,
    boton: Rect,
    boton_hoja: Rect,
    renglones: usize,
}
impl Sala {
    fn nueva(renglones: usize) -> Self {
        Sala {
            hojas: Hojas::default(),
            dentro: 0,
            salida: None,
            boton: Rect::NOTHING,
            boton_hoja: Rect::NOTHING,
            renglones,
        }
    }
    fn pinta(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let r = ui.place(
            Rect::from_min_size(pos2(20., 690.), vec2(140., 48.)),
            Blanco::nuevo("Abrir").id(Id::unique("abre")),
        );
        self.boton = r.rect;
        if r.clicked() {
            self.hojas.abrir(&ctx, 7, r.rect);
        }
        let (dentro, boton, n) = (&mut self.dentro, &mut self.boton_hoja, self.renglones);
        let salida = self.hojas.mostrar(
            &ctx,
            |_| Pagina {
                titulo: "Invitar".into(),
                cerrar: "Cerrar".into(),
                ..Pagina::default()
            },
            |ui, _, _| {
                for i in 0..n {
                    entrada(ui, i, |ui| {
                        Renglon::persona(Cara::default(), "Lucía")
                            .detalle("Durmiendo")
                            .ver(ui)
                    });
                }
                let r = ui.add(Blanco::nuevo("Dentro"));
                *boton = r.rect;
                *dentro += r.clicked() as i32;
            },
        );
        self.salida = salida.or(self.salida);
    }
}

#[test]
fn la_hoja_se_abre_se_usa_y_se_cierra_de_las_tres_formas() {
    let mut m = Mesa::nueva();
    let mut s = Sala::nueva(1);
    m.pasar(0.05, |ui| s.pinta(ui));
    for (como, espera) in [
        ("fuera", Salida::Fuera),
        ("tecla", Salida::Tecla),
        ("boton", Salida::Boton),
    ] {
        (s.salida, s.dentro) = (None, 0);
        m.tocar(s.boton.center(), |ui| s.pinta(ui));
        m.pasar(0.8, |ui| s.pinta(ui));
        assert_eq!(s.hojas.cual(), Some(&7), "{como}");
        m.tocar(s.boton_hoja.center(), |ui| s.pinta(ui));
        assert_eq!(
            (s.dentro, s.salida),
            (1, None),
            "{como}: el botón de adentro no contestó o la cerró"
        );
        match como {
            "fuera" => m.tocar(pos2(1100., 200.), |ui| s.pinta(ui)),
            "tecla" => m.tecla(Key::Escape, |ui| s.pinta(ui)),
            _ => {
                let arriba = 760. - 146. - (28. + 35. + 10. + 68. + 10. + 48. + 30.);
                m.tocar(pos2(590. + 310. - 42., arriba + 42.), |ui| s.pinta(ui));
            }
        }
        assert_eq!(s.salida, Some(espera));
        assert_eq!(s.hojas.cual(), None);
        m.pasar(0.5, |ui| s.pinta(ui));
    }
}

#[test]
fn el_boton_que_abre_la_hoja_tambien_la_guarda() {
    let mut m = Mesa::nueva();
    let mut s = Sala::nueva(1);
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    m.pasar(0.6, |ui| s.pinta(ui));
    assert!(s.hojas.cual().is_some());
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    m.pasar(0.4, |ui| s.pinta(ui));
    assert_eq!(
        s.hojas.cual(),
        None,
        "el mismo toque la cerró y la volvió a abrir"
    );
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    assert!(s.hojas.cual().is_some());
}

#[test]
fn con_muchos_renglones_la_hoja_no_se_sale_y_se_desplaza() {
    let mut m = Mesa::nueva();
    let mut s = Sala::nueva(40);
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    m.pasar(0.8, |ui| s.pinta(ui));
    assert!(
        s.boton_hoja.top() > 760.,
        "el último botón debería quedar muy abajo: {:?}",
        s.boton_hoja
    );
    m.cuadro(vec![Event::PointerMoved(pos2(590., 400.))], 0.01, |ui| {
        s.pinta(ui)
    });
    for _ in 0..80 {
        let rueda = Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: vec2(0., -400.),
            modifiers: Modifiers::NONE,
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
        };
        m.cuadro(vec![rueda], 1. / 60., |ui| s.pinta(ui));
    }
    m.pasar(0.5, |ui| s.pinta(ui));
    // Al fondo del desplazamiento, el botón queda entero dentro de la hoja.
    assert!(
        s.boton_hoja.bottom() <= 760. - 146. - 20. && s.boton_hoja.top() > 80.,
        "{:?}",
        s.boton_hoja
    );
}

#[test]
fn cerrar_con_el_teclado_devuelve_el_foco() {
    let mut m = Mesa::nueva();
    let mut s = Sala::nueva(1);
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tecla(Key::Tab, |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    m.pasar(0.5, |ui| s.pinta(ui));
    // Desde el título, el tabulador entra a la hoja y no al resto de la ventana.
    m.tecla(Key::Tab, |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    assert_eq!(s.dentro, 1);
    m.tecla(Key::Escape, |ui| s.pinta(ui));
    m.pasar(0.3, |ui| s.pinta(ui));
    assert_eq!(m.ctx.memory(|x| x.focused()), Some(Id::unique("abre")));

    // Con su propio botón de cerrar, también.
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    m.pasar(0.5, |ui| s.pinta(ui));
    m.tecla(Key::Tab, |ui| s.pinta(ui));
    m.tecla(Key::Tab, |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    assert_eq!((s.dentro, s.salida), (1, Some(Salida::Boton)));
    m.pasar(0.3, |ui| s.pinta(ui));
    assert_eq!(m.ctx.memory(|x| x.focused()), Some(Id::unique("abre")));
}

#[test]
fn al_relevarse_la_hoja_su_foco_pasa_al_titulo() {
    let mut m = Mesa::nueva();
    let mut s = Sala::nueva(1);
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    m.pasar(0.5, |ui| s.pinta(ui));
    m.tecla(Key::Tab, |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    assert_eq!(s.dentro, 1);
    // La otra página tiene un botón en el mismo lugar: otro `Enter` no lo aprieta.
    s.hojas.pasar(&m.ctx.clone(), 8);
    m.cuadro(vec![], 1. / 60., |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    assert_eq!(s.dentro, 1);
    // Se puede llegar a él desde ya, pero contesta cuando se alcanzó a ver.
    m.tecla(Key::Tab, |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    assert_eq!(s.dentro, 1);
    m.pasar(0.6, |ui| s.pinta(ui));
    m.tecla(Key::Enter, |ui| s.pinta(ui));
    assert_eq!(s.dentro, 2);
}

#[test]
fn al_relevarse_la_hoja_no_se_trasluce() {
    let mut m = Mesa::nueva();
    let mut s = Sala::nueva(1);
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    m.pasar(0.8, |ui| s.pinta(ui));
    // Qué tan opaca se pinta la hoja.
    let fondo = |sale: FullOutput| {
        let suyos = sale.shapes.iter().filter_map(|x| match &x.shape {
            epaint::Shape::Rect(r) if r.blur_width == 0. => Some(r),
            _ => None,
        });
        suyos
            .filter(|r| (r.rect.width() - crate::tema::medida::HOJA_ANCHO).abs() < 1.)
            .map(|r| r.fill.a())
            .max()
    };
    let antes = fondo(m.cuadro(vec![], 1. / 60., |ui| s.pinta(ui)));
    assert_eq!(antes, Some(255));
    s.hojas.pasar(&m.ctx, 8);
    for n in 0..20 {
        let ahora = fondo(m.cuadro(vec![], 1. / 60., |ui| s.pinta(ui)));
        assert_eq!(ahora, antes, "cuadro {n}");
    }
}

#[test]
fn quieto_no_hay_animacion_pero_todo_funciona() {
    let mut m = Mesa::nueva();
    m.quieto = true;
    let mut s = Sala::nueva(2);
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tocar(s.boton.center(), |ui| s.pinta(ui));
    m.pasar(0.05, |ui| s.pinta(ui));
    m.tocar(s.boton_hoja.center(), |ui| s.pinta(ui));
    assert_eq!(s.dentro, 1);
    m.tecla(Key::Escape, |ui| s.pinta(ui));
    m.cuadro(vec![], 0.01, |ui| s.pinta(ui));
    let sale = m.cuadro(vec![], 0.01, |ui| s.pinta(ui));
    assert!(
        !leido(&sale).iter().any(|n| n.1 == "Invitar"),
        "la hoja sigue ahí"
    );
}
