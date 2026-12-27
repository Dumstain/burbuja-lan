//! El anillo del foco: con teclado siempre se ve dónde está uno; con el ratón no estorba.
use super::*;
use eframe::egui::Color32;

impl Mesa {
    /// Los rectángulos huecos con el filo de ese color.
    fn filos(&self, color: Color32) -> Vec<Rect> {
        let suyos = self.formas.iter().filter_map(|s| match s {
            Shape::Rect(r) if r.stroke.color == color && r.fill.a() == 0 => Some(r.rect),
            _ => None,
        });
        suyos.collect()
    }

    fn focos(&self) -> Vec<Rect> {
        self.filos(Colores::dia().honda)
    }

    /// El anillo que rodea a lo que se llama así.
    fn rodea(&self, nombre: &str) -> bool {
        let centro = self.caja(nombre).center();
        let focos = self.focos();
        focos.len() == 1 && focos[0].contains(centro)
    }
}

#[test]
fn el_anillo_sigue_a_las_flechas_por_la_repisa() {
    let mut m = Mesa::nueva("casa");
    m.tocar("Juegos");
    assert!(m.focos().is_empty(), "nadie ha usado el teclado");
    let juegos = m.motor.estado().juegos.clone();
    let es_juego = |n: &str| juegos.iter().any(|j| n.starts_with(&j.nombre));
    let portadas: Vec<String> = m
        .nombres()
        .into_iter()
        .filter(|n| es_juego(n))
        .map(str::to_owned)
        .collect();
    for _ in 0..12 {
        if m.rodea(&portadas[0]) {
            break;
        }
        m.tecla(Key::Tab);
    }
    assert!(m.rodea(&portadas[0]));
    m.tecla(Key::ArrowRight);
    assert!(m.rodea(&portadas[1]), "{:?}", m.focos());
    m.tecla(Key::ArrowLeft);
    assert!(m.rodea(&portadas[0]));
    // El ratón lo apaga.
    m.clic(pos2(590., 120.));
    m.pasar(0.3);
    assert!(m.focos().is_empty());
}

#[test]
fn al_cerrar_la_hoja_con_escape_se_ve_a_donde_volvio_el_foco() {
    let mut m = Mesa::nueva("casa");
    m.ctx
        .memory_mut(|x| x.request_focus(Id::unique("orilla-tu")));
    m.pasar(0.1);
    m.tecla(Key::Enter);
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::Tu));
    m.tecla(Key::Escape);
    m.pasar(0.5);
    assert!(m.hoja().is_none() && m.rodea("Tú"), "{:?}", m.focos());
}

#[test]
fn el_anillo_del_foco_no_se_pega_al_de_la_figura_elegida() {
    let mut m = Mesa::nueva("casa");
    m.tocar("Tú");
    m.ctx
        .memory_mut(|x| x.request_focus(Id::unique(("figura", "tortuga"))));
    m.tecla(Key::ArrowRight);
    m.pasar(0.8);
    let foco = *m.focos().first().expect("sin anillo de foco");
    let aros = m.filos(Colores::dia().agua);
    let aro = aros
        .iter()
        .find(|a| a.center().distance(foco.center()) < 1.);
    // Los dos miden 3 de ancho, contados desde su mitad.
    let entre = foco.left() - aro.expect("sin aro").left();
    assert!((entre.abs() - 7.).abs() < 0.1, "{entre}");
}
