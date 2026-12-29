//! El botón que dice más de lo que se lee, los que van pegados y el que cambia de oficio.
use super::*;

/// Uno bajo otro, con 6 entre ellos: dónde se toca cada uno y cuántas veces contestó.
struct Pila {
    zonas: Cell<[Rect; 2]>,
    veces: Cell<[u32; 2]>,
}
impl Pila {
    fn nueva() -> Self {
        Pila {
            zonas: Cell::new([Rect::NOTHING; 2]),
            veces: Cell::default(),
        }
    }

    fn pinta(&self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 6.;
        ui.add_space(20.);
        let blanco = Blanco::chico("Quitar")
            .dice("Quitar de la burbuja")
            .zona(13., 3.);
        let blanco = ui.add(blanco);
        let abajo = Blanco::chico("Quitar de esta PC").icono(Icono::Basura);
        let abajo = ui.add(abajo.zona(3., 13.));
        self.zonas.set([blanco.interact_rect, abajo.interact_rect]);
        let [a, b] = self.veces.get();
        let mas = [blanco.clicked() as u32, abajo.clicked() as u32];
        self.veces.set([a + mas[0], b + mas[1]]);
    }
}

/// Dos botones chicos pegados se reparten el hueco a la mitad, y a cada uno le quedan 44 que tocar.
#[test]
fn dos_botones_pegados_no_se_quitan_el_toque() {
    let (mut m, p) = (Mesa::nueva(), Pila::nueva());
    m.pasar(0.1, |ui| p.pinta(ui));
    let [arriba, abajo] = p.zonas.get();
    assert_eq!((arriba.height(), abajo.height()), (44., 44.));
    assert_eq!(arriba.bottom(), abajo.top());
    let x = abajo.left() + 40.;
    for (y, contesta) in [
        (arriba.top() + 1., [1, 0]),
        (arriba.bottom() - 1., [2, 0]),
        (abajo.top() + 1., [2, 1]),
        (abajo.bottom() - 1., [2, 2]),
        (abajo.bottom() + 9., [2, 2]),
    ] {
        m.tocar(pos2(x, y), |ui| p.pinta(ui));
        assert_eq!(p.veces.get(), contesta, "{y}");
    }
}

#[test]
fn se_llega_con_el_teclado_y_dicen_su_nombre_completo() {
    let (mut m, p) = (Mesa::nueva(), Pila::nueva());
    m.pasar(0.1, |ui| p.pinta(ui));
    for contesta in [[1, 0], [1, 1]] {
        m.tecla(Key::Tab, |ui| p.pinta(ui));
        m.tecla(Key::Enter, |ui| p.pinta(ui));
        assert_eq!(p.veces.get(), contesta);
    }
    let sale = m.cuadro(vec![], 0.01, |ui| p.pinta(ui));
    let boton = |dice: &str| (accesskit::Role::Button, dice.to_owned(), true, None);
    let dicen = leido(&sale);
    assert!(dicen.contains(&boton("Quitar de la burbuja")), "{dicen:?}");
    assert!(dicen.contains(&boton("Quitar de esta PC")), "{dicen:?}");
    // Lo que se ve sigue siendo lo corto.
    let se_ve = |que: &str| {
        let mut letras = sale.shapes.iter().filter_map(|s| match &s.shape {
            epaint::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        });
        letras.any(|t| t == que)
    };
    assert!(se_ve("Quitar") && !se_ve("Quitar de la burbuja"));
}

/// El segundo toque de un doble clic era para lo que decía antes.
#[test]
fn el_que_cambia_de_oficio_no_contesta_enseguida() {
    let mut m = Mesa::nueva();
    let (dice, centro) = (Cell::new("Compartir con todos"), Cell::new(Pos2::ZERO));
    let veces = Cell::new(0);
    let pinta = |ui: &mut Ui| {
        let r = ui.add(Gel::chico(dice.get()).cambiante(Id::unique("lugar")));
        centro.set(r.rect.center());
        if r.clicked() {
            veces.set(veces.get() + 1);
            dice.set("Alojar");
        }
    };
    m.pasar(0.1, pinta);
    m.tocar(centro.get(), pinta);
    m.tocar(centro.get(), pinta);
    assert_eq!((veces.get(), dice.get()), (1, "Alojar"));
    m.pasar(0.6, pinta);
    m.tocar(centro.get(), pinta);
    assert_eq!(veces.get(), 2);
}
