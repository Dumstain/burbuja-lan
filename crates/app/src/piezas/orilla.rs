//! La orilla: la loma blanca de abajo, con sus tres sitios que nunca cambian de lugar.
use super::{Gel, Lado, Lateral, poner, renglon_de};
use crate::{
    letra::Peso,
    tema::{Estilo, con, letra, medida},
};
use eframe::egui::{
    Align2, Color32, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke, Ui,
    WidgetInfo, pos2, vec2,
};

/// Alto de la loma, en puntos desde el borde de arriba de la orilla, según el lugar de 0 a 1 a lo ancho. Es la curva del
/// dibujo original (en una caja de 1200 por 130), muestreada.
fn cumbre(x: f32) -> f32 {
    // Mitad izquierda de la curva; la derecha es su espejo.
    const TRAMOS: [[(f32, f32); 4]; 2] = [
        [(0., 52.), (190., 58.), (300., 62.), (420., 40.)],
        [(420., 40.), (500., 25.), (550., 18.), (600., 18.)],
    ];
    let x = (if x > 0.5 { 1. - x } else { x }).clamp(0., 0.5) * 1200.;
    let [a, b, c, d] = if x < 420. { TRAMOS[0] } else { TRAMOS[1] };
    let en = |p: f32, q: f32, r: f32, s: f32, t: f32| {
        let u = 1. - t;
        u * u * u * p + 3. * u * u * t * q + 3. * u * t * t * r + t * t * t * s
    };
    // La «x» de la curva crece siempre: se busca el parámetro por mitades.
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..18 {
        let m = (lo + hi) / 2.;
        if en(a.0, b.0, c.0, d.0, m) < x {
            lo = m
        } else {
            hi = m
        }
    }
    en(a.1, b.1, c.1, d.1, (lo + hi) / 2.) * medida::ORILLA / 130.
}

/// La altura de la ola en el centro, donde es más alta.
pub fn ola(ventana: Rect) -> f32 {
    ventana.bottom() - medida::ORILLA + cumbre(0.5)
}

/// Dibuja la loma en la parte de abajo de `ventana`.
pub fn loma(p: &Painter, ventana: Rect) {
    let c = Estilo::de(p.ctx()).c;
    let arriba = ventana.bottom() - medida::ORILLA;
    let n = ((ventana.width() / 5.).ceil() as usize).clamp(60, 900);
    let linea: Vec<Pos2> = (0..=n)
        .map(|i| i as f32 / n as f32)
        .map(|t| pos2(ventana.left() + t * ventana.width(), arriba + cumbre(t)))
        .collect();

    // El resplandor del filo: franjas que se apagan hacia arriba como una campana, y un poco hacia abajo.
    const FRANJAS: [f32; 9] = [-24., -19., -15., -11., -8., -5., -2., 1., 4.];
    let mut luz = Mesh::default();
    for (i, q) in linea.iter().enumerate() {
        for (j, dy) in FRANJAS.iter().enumerate() {
            let a = if j == 0 {
                0.
            } else {
                (-(dy * dy) / (2. * 8.5 * 8.5)).exp()
            };
            luz.colored_vertex(*q + vec2(0., *dy), c.luz_filo.gamma_multiply(a));
            if i > 0 && j > 0 {
                let f = FRANJAS.len() as u32;
                let k = i as u32 * f + j as u32;
                luz.add_triangle(k - f - 1, k - f, k - 1);
                luz.add_triangle(k - f, k - 1, k);
            }
        }
    }
    p.add(Shape::mesh(luz));

    // El cuerpo se aclara apenas hacia abajo, para que no sea una mancha plana.
    let abajo = crate::tema::mezclar(
        c.orilla,
        if c.noche > 0.5 {
            con(Color32::from_rgb(0x04, 0x12, 0x1f), 0.97)
        } else {
            con(Color32::from_rgb(0xea, 0xf6, 0xfb), 0.97)
        },
        0.8,
    );
    let mut cuerpo = Mesh::default();
    for (i, q) in linea.iter().enumerate() {
        cuerpo.colored_vertex(*q, c.orilla);
        cuerpo.colored_vertex(pos2(q.x, ventana.bottom() + 1.), abajo);
        if i > 0 {
            let k = 2 * i as u32;
            cuerpo.add_triangle(k - 2, k - 1, k);
            cuerpo.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(Shape::mesh(cuerpo));
    p.add(Shape::line(linea, Stroke::new(2.4, c.filo)));
}

/// Los tres sitios. Dibuja la loma al crearse.
pub struct Orilla {
    ventana: Rect,
}
impl Orilla {
    pub fn nueva(ui: &Ui) -> Self {
        let ventana = ui.ctx().viewport_rect();
        // La loma tapa la escena: lo que se toca en ella no llega al mar.
        let zona = Rect::from_min_max(
            pos2(ventana.left(), ventana.bottom() - medida::ORILLA + 54.),
            ventana.max,
        );
        ui.interact(
            zona,
            ui.scope_id().with("orilla"),
            eframe::egui::Sense::CLICK,
        );
        loma(ui.painter(), ventana);
        Orilla { ventana }
    }

    /// Cuánto puede medir el gel sin tocar los lados.
    fn ancho_centro(&self) -> f32 {
        (self.ventana.width() * 0.44).max(240.)
    }
    fn ancho_lado(&self) -> f32 {
        (self.ventana.width() - self.ancho_centro().min(330.)) / 2. - 40.
    }
    fn y_lado(&self) -> f32 {
        self.ventana.bottom() - 14. - Lateral::ALTO / 2.
    }

    pub fn izquierda(&self, ui: &mut Ui, b: Lateral) -> Response {
        b.en(
            ui,
            pos2(self.ventana.left() + 26., self.y_lado()),
            Lado::Izquierda,
            self.ancho_lado(),
        )
    }
    pub fn derecha(&self, ui: &mut Ui, b: Lateral) -> Response {
        b.en(
            ui,
            pos2(self.ventana.right() - 26., self.y_lado()),
            Lado::Derecha,
            self.ancho_lado(),
        )
    }
    /// La acción principal, con una nota chica debajo si hace falta.
    pub fn centro(&self, ui: &mut Ui, gel: Gel, nota: Option<&str>) -> Response {
        let ancho = self.ancho_centro();
        let x = self.ventana.center().x;
        let caja = Rect::from_min_max(
            pos2(x - ancho / 2., self.ventana.bottom() - 27. - 66.),
            pos2(x + ancho / 2., self.ventana.bottom() - 27.),
        );
        let r = ui.place(caja, gel.ancho(312f32.min(ancho), ancho));
        if let Some(n) = nota {
            let c = Estilo::de(ui.ctx()).c;
            let g = renglon_de(
                ui.painter(),
                n,
                Peso::Normal,
                letra::DETALLE,
                c.suave,
                ancho,
            );
            let caja = poner(
                ui.painter(),
                pos2(x, self.ventana.bottom() - 12.),
                Align2::CENTER_CENTER,
                g,
                letra::DETALLE,
                c.suave,
            );
            let id = ui.scope_id().with("nota");
            let lee = ui.interact(caja, id, Sense::hover());
            lee.widget_info(|| WidgetInfo::labeled(Role::Label, true, n));
        }
        r
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_loma_es_pareja_y_mas_alta_al_centro() {
        assert!(cumbre(0.5) < 19. && cumbre(0.) > 50. && cumbre(1.) > 50.);
        for i in 0..=100 {
            let t = i as f32 / 100.;
            assert!((cumbre(t) - cumbre(1. - t)).abs() < 0.01, "{t}");
            assert!(
                (cumbre(t) - cumbre((t + 0.002).min(1.))).abs() < 0.6,
                "salto en {t}"
            );
        }
    }
}
