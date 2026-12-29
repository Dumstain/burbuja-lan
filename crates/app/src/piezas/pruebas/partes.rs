//! Lo que una hoja lleva además de su título y lo que se desplaza: cabeza y botones fijos, flecha para volver, y el final que hay que
//! ver antes de aceptar.
use super::*;
use eframe::egui::{MouseWheelSource, MouseWheelUnit, TouchPhase};
use std::collections::HashMap;

const LISTA: u8 = 1;
/// Una de la lista, de cerca.
const COSA: u8 = 2;
/// Si se quita.
const PREGUNTA: u8 = 3;
/// Hay que verla entera.
const LARGA: u8 = 4;

struct Sala {
    hojas: Hojas<u8>,
    renglones: usize,
    titulo: &'static str,
    /// Dónde quedó cada botón y cuántas veces contestó.
    botones: HashMap<&'static str, (Rect, u32)>,
    salida: Option<Salida>,
}

impl Sala {
    fn nueva(renglones: usize) -> Self {
        Sala {
            hojas: Hojas::default(),
            renglones,
            titulo: "Una",
            botones: HashMap::new(),
            salida: None,
        }
    }

    fn boton(&mut self, ui: &mut Ui, dice: &'static str, activo: bool) -> bool {
        let r = ui.add(Blanco::nuevo(dice).activo(activo).id(Id::unique(dice)));
        let suyo = self.botones.entry(dice).or_insert((r.rect, 0));
        *suyo = (r.rect, suyo.1 + r.clicked() as u32);
        r.clicked()
    }

    fn pinta(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if self.boton(ui, "Abrir", true) {
            self.hojas.abrir(&ctx, LISTA, self.caja("Abrir"));
        }
        let mut hojas = std::mem::take(&mut self.hojas);
        let (titulo, mut sigue) = (self.titulo, None);
        self.salida = hojas.mostrar(
            &ctx,
            |p| Pagina {
                titulo: titulo.into(),
                cerrar: "Cerrar".into(),
                cabeza: (*p == LARGA).then_some(64.),
                pie: [COSA, LARGA].contains(p).then_some(BOTONES),
                volver: (*p == COSA).then(|| "Volver".into()),
                hasta_el_final: (*p == LARGA).then(|| "Ver todo".into()),
                ..Pagina::default()
            },
            |ui, p, parte| match (*p, parte) {
                (_, Parte::Cabeza) => {
                    self.boton(ui, "Arriba", true);
                }
                (_, Parte::Pie { visto }) => {
                    self.boton(ui, "Aceptar", visto);
                }
                (p, Parte::Cuerpo) => {
                    if p != PREGUNTA {
                        ui.allocate_space(vec2(100., 50. * self.renglones as f32));
                    }
                    let (dice, lleva) = match p {
                        LISTA => ("Ver una", COSA),
                        COSA => ("Quitar", PREGUNTA),
                        _ => ("Adentro", p),
                    };
                    if self.boton(ui, dice, true) && lleva != p {
                        sigue = Some(lleva);
                    }
                }
            },
        );
        if let Some(p) = sigue {
            hojas.preguntar(&ctx, p);
        }
        self.hojas = hojas;
    }

    fn caja(&self, dice: &str) -> Rect {
        self.botones[dice].0
    }
    fn veces(&self, dice: &str) -> u32 {
        self.botones[dice].1
    }
    fn cual(&self) -> Option<u8> {
        self.hojas.cual().copied()
    }
}

impl Mesa {
    fn abrir(&mut self, s: &mut Sala, pagina: u8) {
        s.hojas.abrir(&self.ctx, pagina, Rect::ZERO);
        self.pasar(1., |ui| s.pinta(ui));
    }
    /// Toca ese botón y espera a que lo que salga conteste.
    fn toca(&mut self, s: &mut Sala, dice: &str) {
        self.tocar(s.caja(dice).center(), |ui| s.pinta(ui));
        self.pasar(1., |ui| s.pinta(ui));
    }
    fn teclea(&mut self, s: &mut Sala, key: Key) {
        self.tecla(key, |ui| s.pinta(ui));
        self.pasar(1., |ui| s.pinta(ui));
    }
    fn rueda(&mut self, s: &mut Sala, y: f32) {
        let centro = self.medida.to_pos2() / 2.;
        for _ in 0..40 {
            let rueda = Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., y / 40.),
                modifiers: Modifiers::NONE,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Wheel,
            };
            let eventos = vec![Event::PointerMoved(centro), rueda];
            self.cuadro(eventos, 1. / 60., |ui| s.pinta(ui));
        }
        self.pasar(0.5, |ui| s.pinta(ui));
    }
    fn enfoca(&self) -> Option<Id> {
        self.ctx.memory(|m| m.focused())
    }
    /// Todo lo que se lee en este cuadro, con si contesta.
    fn lee(&mut self, s: &mut Sala) -> Vec<(String, bool)> {
        let sale = self.cuadro(vec![], 1. / 60., |ui| s.pinta(ui));
        leido(&sale).into_iter().map(|n| (n.1, n.2)).collect()
    }
}

/// De la lista a una, de ahí a la pregunta, y `Escape` tres veces: regresa de una en una, con el foco donde estaba.
#[test]
fn escape_regresa_de_una_en_una() {
    let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(2));
    m.pasar(0.1, |ui| s.pinta(ui));
    let hasta = |m: &mut Mesa, s: &mut Sala, dice: &str| {
        for _ in 0..8 {
            if m.enfoca() == Some(Id::unique(dice)) {
                return m.teclea(s, Key::Enter);
            }
            m.tecla(Key::Tab, |ui| s.pinta(ui));
        }
        panic!("el tabulador no llegó a «{dice}»");
    };
    hasta(&mut m, &mut s, "Abrir");
    hasta(&mut m, &mut s, "Ver una");
    hasta(&mut m, &mut s, "Quitar");
    assert_eq!(s.cual(), Some(PREGUNTA));
    for (queda, foco, salida) in [
        (Some(COSA), "Quitar", Salida::Tecla),
        (Some(LISTA), "Ver una", Salida::Volver),
        (None, "Abrir", Salida::Tecla),
    ] {
        let mut sale = None;
        m.tecla(Key::Escape, |ui| {
            s.pinta(ui);
            sale = sale.or(s.salida);
        });
        assert_eq!(sale, Some(salida));
        m.pasar(1., |ui| s.pinta(ui));
        assert_eq!((s.cual(), m.enfoca()), (queda, Some(Id::unique(foco))));
    }
}

/// Donde hay flecha, el botón de cerrar y tocar fuera cierran todo. En la pregunta, las cuatro regresan.
#[test]
fn la_flecha_regresa_una_y_cerrar_se_lleva_todas() {
    let fuera = pos2(1100., 200.);
    for (desde, como, queda) in [
        (COSA, "Volver", Some(LISTA)),
        (COSA, "Escape", Some(LISTA)),
        (COSA, "Cerrar", None),
        (COSA, "fuera", None),
        (PREGUNTA, "Escape", Some(COSA)),
        (PREGUNTA, "Cerrar", Some(COSA)),
        (PREGUNTA, "fuera", Some(COSA)),
    ] {
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(2));
        m.abrir(&mut s, LISTA);
        m.toca(&mut s, "Ver una");
        if desde == PREGUNTA {
            m.toca(&mut s, "Quitar");
        }
        assert_eq!(s.cual(), Some(desde));
        let hay = m.lee(&mut s).iter().any(|n| n.0 == "Volver");
        assert_eq!(hay, desde == COSA);
        let suelo = 760. - 146.;
        let techo = match desde {
            // Título, dos renglones con su botón, y los botones de abajo.
            COSA => suelo - (73. + 100. + 10. + 48. + 86.),
            _ => suelo - (73. + 48. + 30.),
        };
        match como {
            "Escape" => m.teclea(&mut s, Key::Escape),
            _ => {
                let donde = match como {
                    "Volver" => pos2(280. + 34. + 22., techo + 42.),
                    "Cerrar" => pos2(280. + 556. + 22., techo + 42.),
                    _ => fuera,
                };
                m.tocar(donde, |ui| s.pinta(ui));
                m.pasar(1., |ui| s.pinta(ui));
            }
        }
        assert_eq!(s.cual(), queda, "{desde} {como}");
    }
}

#[test]
fn sin_de_donde_volver_no_hay_flecha() {
    for como in [Key::Escape, Key::Enter] {
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(2));
        m.abrir(&mut s, COSA);
        assert!(!m.lee(&mut s).iter().any(|n| n.0 == "Volver"));
        // La que la releva tampoco regresa a ella.
        if como == Key::Enter {
            s.hojas.pasar(&m.ctx, COSA);
            m.pasar(1., |ui| s.pinta(ui));
        }
        m.teclea(&mut s, Key::Escape);
        assert_eq!(s.cual(), None);
    }
}

/// Se quitó aquello de lo que hablaba la de en medio: se regresa a la lista, con el foco donde se diga.
#[test]
fn lo_que_ya_no_esta_se_salta_al_volver() {
    let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(2));
    m.abrir(&mut s, LISTA);
    m.toca(&mut s, "Ver una");
    m.toca(&mut s, "Quitar");
    s.hojas.podar(|p| *p != COSA);
    assert_eq!(s.cual(), Some(PREGUNTA));
    let vecina = Id::unique("Ver una");
    assert!(s.hojas.regresar(&m.ctx, Some(vecina)));
    m.pasar(1., |ui| s.pinta(ui));
    assert_eq!((s.cual(), m.enfoca()), (Some(LISTA), Some(vecina)));
    assert!(!s.hojas.regresar(&m.ctx, None));
}

#[test]
fn la_cabeza_y_los_botones_no_se_desplazan() {
    for (medida, fondo, alto, arriba) in [
        (vec2(1180., 760.), 614., 534., 86. - 14.),
        (vec2(900., 600.), 484., 412., 74. - 10.),
    ] {
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(30));
        m.medida = medida;
        m.abrir(&mut s, LARGA);
        let x = (medida.x - 620.) / 2. + 34.;
        let fijos = |s: &Sala| (s.caja("Arriba"), s.caja("Aceptar"));
        let antes = fijos(&s);
        assert_eq!(antes.0.min, pos2(x, fondo - alto));
        // En una fila de 50, el blanco de 48 queda en medio.
        assert_eq!(antes.1.min, pos2(x, fondo - arriba + 1.));
        assert!(s.caja("Adentro").top() > fondo);
        m.rueda(&mut s, -3000.);
        assert_eq!(fijos(&s), antes);
        // Lo último queda justo arriba de los botones.
        let ultimo = s.caja("Adentro").bottom();
        let suelo = fondo - if medida.y > 700. { 86. } else { 74. };
        assert!((ultimo - suelo).abs() < 1., "{ultimo} {suelo}");
    }
}

/// Donde ya no caben fijos, los botones van al final de lo que se desplaza, y contestan igual.
#[test]
fn en_una_ventana_muy_baja_los_botones_van_al_final() {
    let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(10));
    m.medida = vec2(853., 420.);
    m.abrir(&mut s, LARGA);
    assert!(s.caja("Aceptar").top() > m.medida.y);
    m.rueda(&mut s, -3000.);
    let caja = s.caja("Aceptar");
    assert!(caja.top() > s.caja("Adentro").bottom() && caja.bottom() < 420. - 116.);
    m.toca(&mut s, "Aceptar");
    assert_eq!(s.veces("Aceptar"), 1);
}

#[test]
fn no_se_acepta_sin_llegar_al_final() {
    let mira = |m: &mut Mesa, s: &mut Sala| {
        let todo = m.lee(s);
        let hay = todo.iter().any(|n| n.0 == "Ver todo");
        (hay, todo.iter().any(|n| n.0 == "Aceptar" && n.1))
    };
    for quieto in [false, true] {
        // Con la rueda.
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(30));
        m.quieto = quieto;
        m.abrir(&mut s, LARGA);
        assert_eq!(mira(&mut m, &mut s), (true, false));
        m.toca(&mut s, "Aceptar");
        m.rueda(&mut s, -500.);
        assert_eq!(mira(&mut m, &mut s), (true, false));
        m.toca(&mut s, "Aceptar");
        m.rueda(&mut s, -3000.);
        assert_eq!(mira(&mut m, &mut s), (false, true));
        assert_eq!(s.veces("Aceptar"), 0);
        // Ya vista, se puede volver a subir.
        m.rueda(&mut s, 3000.);
        m.toca(&mut s, "Aceptar");
        assert_eq!(s.veces("Aceptar"), 1);

        // Con su botón, que baja en lo que dura un parpadeo y en el final se quita.
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(10));
        m.quieto = quieto;
        m.abrir(&mut s, LARGA);
        let suelo = 760. - 146. - 86.;
        m.tocar(pos2(590., suelo - 17.), |ui| s.pinta(ui));
        m.pasar(if quieto { 0.05 } else { 0.2 }, |ui| s.pinta(ui));
        assert_eq!(mira(&mut m, &mut s), (!quieto, quieto));
        m.pasar(0.3, |ui| s.pinta(ui));
        assert_eq!(mira(&mut m, &mut s), (false, true));

        // Con el teclado: hasta no verla no hay cómo llegar a «Aceptar».
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(30));
        m.quieto = quieto;
        m.abrir(&mut s, LARGA);
        for _ in 0..12 {
            m.tecla(Key::Tab, |ui| s.pinta(ui));
            assert_ne!(m.enfoca(), Some(Id::unique("Aceptar")));
        }
        let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(10));
        m.quieto = quieto;
        m.abrir(&mut s, LARGA);
        // Título, lo de arriba, lo de adentro y ese botón.
        for _ in 0..3 {
            m.tecla(Key::Tab, |ui| s.pinta(ui));
        }
        m.teclea(&mut s, Key::Enter);
        assert_eq!(mira(&mut m, &mut s), (false, true));
        m.teclea(&mut s, Key::Enter);
        assert_eq!(s.veces("Aceptar"), 0, "el segundo Enter aceptó");
        for _ in 0..3 {
            m.tecla(Key::Tab, |ui| s.pinta(ui));
        }
        m.teclea(&mut s, Key::Enter);
        assert_eq!(s.veces("Aceptar"), 1);
    }
    // Si cabe entera, no hay nada que bajar.
    let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(2));
    m.abrir(&mut s, LARGA);
    assert_eq!(mira(&mut m, &mut s), (false, true));
}

/// Cada toque baja una pantalla, y dos seguidos también: lo que estaba en la orilla se vuelve a ver, sin nada encima.
#[test]
fn su_boton_baja_de_pantalla_en_pantalla() {
    // En la más baja quedan 144 entre la cabeza y los botones: el desvanecido de abajo se lleva poco más de un tercio.
    for (medida, sin_ver) in [(vec2(1180., 760.), 66.), (vec2(853., 470.), 50.4)] {
        for (quieto, veces) in [(false, 1), (false, 2), (true, 1), (true, 2)] {
            let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(30));
            (m.medida, m.quieto) = (medida, quieto);
            m.abrir(&mut s, LARGA);
            let (arriba, suelo) = (s.caja("Arriba").top() + 64., s.caja("Aceptar").top() - 15.);
            let suelo = if medida.y < 700. { suelo + 4. } else { suelo };
            let mut antes = s.caja("Adentro").top();
            let mut baja = vec![];
            while m.lee(&mut s).iter().any(|n| n.0 == "Ver todo") {
                for _ in 0..veces {
                    m.tocar(pos2(medida.x / 2., suelo - 17.), |ui| s.pinta(ui));
                }
                m.pasar(1., |ui| s.pinta(ui));
                let ahora = s.caja("Adentro").top();
                baja.push((antes - ahora).round());
                antes = ahora;
            }
            // El último toque baja lo que falte.
            let ultimo = baja.pop().unwrap();
            // Entre los dos desvanecidos, menos un renglón de 27.
            let una = (suelo - sin_ver) - (arriba - 4. + 18.) - 27.;
            assert!(baja.len() > 2, "{baja:?}");
            assert!(baja.iter().all(|b| (b - una).abs() <= 1.), "{baja:?} {una}");
            assert!(ultimo > 0. && ultimo <= una + 1., "{ultimo} {una}");
        }
    }
}

/// Con el teclado se baja hasta el final, y se puede volver a subir.
#[test]
fn con_el_teclado_se_sube_y_se_baja() {
    let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(30));
    m.abrir(&mut s, LARGA);
    let empieza = s.caja("Adentro").top();
    for _ in 0..12 {
        m.tecla(Key::PageDown, |ui| s.pinta(ui));
        m.pasar(1., |ui| s.pinta(ui));
    }
    let abajo = s.caja("Adentro").top();
    assert!(abajo < empieza - 300., "{abajo} {empieza}");
    let acepta = |n: &(accesskit::Role, String, bool, Option<bool>)| n.1 == "Aceptar" && n.2;
    let sale = m.cuadro(vec![], 1. / 60., |ui| s.pinta(ui));
    assert!(leido(&sale).iter().any(acepta), "ya se vio entera");
    for _ in 0..12 {
        m.tecla(Key::PageUp, |ui| s.pinta(ui));
        m.pasar(1., |ui| s.pinta(ui));
    }
    assert_eq!(s.caja("Adentro").top(), empieza);
}

/// Vista una, la que toma su lugar empieza arriba y sin ver; y si la misma crece, falta lo nuevo.
#[test]
fn lo_que_no_se_ha_visto_se_tiene_que_ver() {
    let (mut m, mut s) = (Mesa::nueva(), Sala::nueva(30));
    let acepta = |m: &mut Mesa, s: &mut Sala| m.lee(s).iter().any(|n| n.0 == "Aceptar" && n.1);
    m.abrir(&mut s, LARGA);
    m.rueda(&mut s, -3000.);
    assert!(acepta(&mut m, &mut s));
    s.hojas.pasar(&m.ctx, LARGA);
    m.pasar(1., |ui| s.pinta(ui));
    assert!(!acepta(&mut m, &mut s) && s.caja("Adentro").top() > 760.);
    m.rueda(&mut s, -3000.);
    assert!(acepta(&mut m, &mut s));
    s.renglones = 50;
    m.pasar(0.1, |ui| s.pinta(ui));
    assert!(!acepta(&mut m, &mut s));
}

#[test]
fn se_puede_pintar_por_fuera_de_lo_que_se_desplaza() {
    let mut m = Mesa::nueva();
    let mut hojas = Hojas::default();
    hojas.abrir(&m.ctx, 0u8, Rect::ZERO);
    let color = Color32::from_rgb(1, 2, 3);
    let mut pinta = |ui: &mut Ui| {
        let lleno = |ui: &mut Ui, _: &u8, _| {
            let caja = Rect::from_min_size(pos2(5., 5.), vec2(9., 9.));
            sin_recorte(ui).rect_filled(caja, 0., color);
        };
        hojas.mostrar(&ui.ctx().clone(), |_| Pagina::default(), lleno);
    };
    m.pasar(1., &mut pinta);
    let sale = m.cuadro(vec![], 1. / 60., pinta);
    let suya = sale.shapes.iter().find(|s| match &s.shape {
        epaint::Shape::Rect(r) => r.fill == color,
        _ => false,
    });
    assert!(suya.unwrap().clip_rect.contains(pos2(5., 5.)));
}
