//! El botón chico de la esquina: sale cuando se busca, y mientras no se ve no se toca.
use super::*;

const PIEZA: Rect = Rect::from_min_max(pos2(100., 100.), pos2(230., 300.));
const ESQUINA: Pos2 = pos2(120., 120.);

/// Una pieza con su esquina. Cuántas veces contestó cada una, y cómo se ven: la pieza encendida y la esquina asomada.
struct Portada {
    esquina: Pos2,
    veces: Cell<[u32; 2]>,
    se_ven: Cell<[f32; 2]>,
}
impl Portada {
    fn con(esquina: Pos2) -> Self {
        Portada {
            esquina,
            veces: Cell::default(),
            se_ven: Cell::default(),
        }
    }
    fn pinta(&self, ui: &mut Ui) {
        let id = Id::unique("portada");
        let mut t = Toque::nuevo(ui, PIEZA, id, true, "Dolphin", Role::Button);
        let e = Esquina::nueva(ui, &mut t, self.esquina, Icono::Puntos, "Más de Dolphin");
        e.pintar(ui.painter(), &Estilo::de(ui.ctx()), Vec2::ZERO);
        let [a, b] = self.veces.get();
        let mas = [t.r.clicked() as u32, e.tocada as u32];
        self.veces.set([a + mas[0], b + mas[1]]);
        self.se_ven.set([t.encima, e.asoma]);
    }
}

fn boton(donde: Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos: donde,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn sale_con_el_raton_y_su_pieza_no_se_apaga() {
    let (mut m, p) = (Mesa::nueva(), Portada::con(ESQUINA));
    m.pasar(0.1, |ui| p.pinta(ui));
    assert_eq!(p.se_ven.get(), [0., 0.]);
    for donde in [PIEZA.center(), ESQUINA] {
        m.cuadro(vec![Event::PointerMoved(donde)], 0.01, |ui| p.pinta(ui));
        m.pasar(0.3, |ui| p.pinta(ui));
        assert_eq!(p.se_ven.get(), [1., 1.], "{donde}");
    }
    m.tocar(ESQUINA, |ui| p.pinta(ui));
    assert_eq!(p.veces.get(), [0, 1]);
    m.tocar(PIEZA.center(), |ui| p.pinta(ui));
    assert_eq!(p.veces.get(), [1, 1]);
    // Con el derecho, donde sea.
    for donde in [PIEZA.center(), ESQUINA] {
        let derecho = PointerButton::Secondary;
        m.cuadro(vec![Event::PointerMoved(donde)], 0.01, |ui| p.pinta(ui));
        m.cuadro(vec![boton(donde, derecho, true)], 0.01, |ui| p.pinta(ui));
        m.cuadro(vec![boton(donde, derecho, false)], 0.01, |ui| p.pinta(ui));
    }
    assert_eq!(p.veces.get(), [1, 3]);
    m.cuadro(vec![Event::PointerGone], 0.01, |ui| p.pinta(ui));
    m.pasar(0.3, |ui| p.pinta(ui));
    assert_eq!(p.se_ven.get(), [0., 0.]);
}

/// En una cápsula, la mitad de arriba le queda fuera: ahí también sigue y contesta. Lo de más arriba ya es de otra.
#[test]
fn el_que_se_sale_de_su_pieza_contesta_entero() {
    let centro = PIEZA.left_top() + vec2(20., 0.);
    let (mut m, p) = (Mesa::nueva(), Portada::con(centro));
    let como_se_ven = |m: &mut Mesa, donde: Pos2| {
        m.cuadro(vec![Event::PointerMoved(donde)], 0.01, |ui| p.pinta(ui));
        m.pasar(0.3, |ui| p.pinta(ui));
        p.se_ven.get()
    };
    for n in 0..8 {
        let orilla = centro + Vec2::angled(n as f32 * std::f32::consts::FRAC_PI_4) * 14.;
        assert_eq!(como_se_ven(&mut m, PIEZA.center()), [1., 1.]);
        assert_eq!(como_se_ven(&mut m, orilla), [1., 1.], "{orilla}");
        m.tocar(orilla, |ui| p.pinta(ui));
        assert_eq!(p.veces.get(), [0, n + 1], "{orilla}");
    }
    assert_eq!(como_se_ven(&mut m, centro - vec2(0., 18.)), [0., 0.]);
}

/// Un dedo cae ahí sin haber pasado antes por la pieza: quería la pieza.
#[test]
fn lo_que_no_se_ve_no_se_toca() {
    let (mut m, p) = (Mesa::nueva(), Portada::con(ESQUINA));
    m.pasar(0.1, |ui| p.pinta(ui));
    let baja = boton(ESQUINA, PointerButton::Primary, true);
    m.cuadro(vec![Event::PointerMoved(ESQUINA), baja], 0.01, |ui| {
        p.pinta(ui)
    });
    // Aunque lo deje puesto y para entonces ya se vea.
    m.pasar(0.4, |ui| p.pinta(ui));
    let sube = boton(ESQUINA, PointerButton::Primary, false);
    m.cuadro(vec![sube, Event::PointerGone], 0.01, |ui| p.pinta(ui));
    assert_eq!(p.veces.get(), [1, 0]);
}

#[test]
fn con_el_teclado_va_enseguida_de_su_pieza() {
    let (mut m, p) = (Mesa::nueva(), Portada::con(ESQUINA));
    m.pasar(0.1, |ui| p.pinta(ui));
    m.tecla(Key::Tab, |ui| p.pinta(ui));
    m.pasar(0.3, |ui| p.pinta(ui));
    assert_eq!(p.se_ven.get()[1], 1.);
    m.tecla(Key::Enter, |ui| p.pinta(ui));
    assert_eq!(p.veces.get(), [1, 0]);
    m.tecla(Key::Tab, |ui| p.pinta(ui));
    m.tecla(Key::Enter, |ui| p.pinta(ui));
    assert_eq!(p.veces.get(), [1, 1]);
    m.pasar(0.3, |ui| p.pinta(ui));
    assert_eq!(p.se_ven.get()[1], 1.);
}

/// Quien lee la pantalla lo encuentra y lo toca, se vea o no.
#[test]
fn un_lector_de_pantalla_lo_nombra_y_lo_toca() {
    let (mut m, p) = (Mesa::nueva(), Portada::con(ESQUINA));
    let sale = m.cuadro(vec![], 0.01, |ui| p.pinta(ui));
    let boton = (accesskit::Role::Button, "Más de Dolphin".into(), true, None);
    assert!(leido(&sale).contains(&boton));
    let nodos = sale.platform_output.accesskit_update.unwrap().nodes;
    let (suyo, nodo) = nodos
        .iter()
        .find(|(_, n)| n.label() == Some("Más de Dolphin"))
        .unwrap();
    assert!(nodo.supports_action(accesskit::Action::Click));
    let pide = accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: *suyo,
        data: None,
    };
    m.cuadro(vec![Event::AccessKitActionRequest(pide)], 0.01, |ui| {
        p.pinta(ui)
    });
    assert_eq!(p.veces.get(), [0, 1]);
}
