//! La orilla: la loma blanca de abajo, con sus tres sitios que nunca cambian de lugar.
use super::{Blanco, Gel, Lado, Lateral, poner, renglon_de, respiro::sin_respiro};
use crate::{
    letra::Peso,
    resorte::{Resorte, resorte},
    tema::{Colores, Estilo, con, letra, medida, mezclar},
};
use eframe::egui::{
    Align2, Color32, Context, Id, Mesh, Painter, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    Ui, WidgetInfo, accesskit, pos2, vec2,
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

/// El cuerpo de la loma se aclara apenas hacia abajo, para que no sea una mancha plana. Al caer la noche cambia poco a poco, como lo demás.
fn abajo(c: &Colores) -> Color32 {
    let (dia, noche) = (
        Color32::from_rgb(0xea, 0xf6, 0xfb),
        Color32::from_rgb(0x04, 0x12, 0x1f),
    );
    let fondo = mezclar(con(dia, 0.97), con(noche, 0.97), c.noche);
    mezclar(c.orilla, fondo, 0.8)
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

    let abajo = abajo(&c);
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
    /// Si el gel dice su texto entero, aunque sea en letra más chica.
    pub fn cabe(&self, ui: &Ui, gel: &Gel) -> bool {
        gel.entero(ui, self.ancho_centro()).is_some()
    }

    /// Lo que el gel va a decir en este cuadro es lo que la persona pidió, y estaba apagado: contesta de una vez. Menos si tiene el
    /// ratón encima: ahí puede caer el segundo toque de un doble clic.
    pub fn contesta_ya(&self, ctx: &Context) {
        let abajo = self.ventana.center_bottom();
        let zona = vec2(self.ancho_centro() / 2., 110.);
        let zona = Rect::from_min_max(abajo - zona, abajo + vec2(zona.x, 0.));
        let encima = |q: Pos2| zona.contains(q);
        if !ctx.input(|i| i.pointer.latest_pos()).is_some_and(encima) {
            sin_respiro(ctx, id_gel());
        }
    }

    /// Las que quepan seguidas en el renglón de la nota, junto a ese botón. La primera va siempre.
    pub fn las_que_caben(&self, ui: &Ui, notas: &[String], chico: Option<&Blanco>) -> String {
        let (peso, talla) = (Peso::Normal, letra::DETALLE);
        let tope = self.tope_nota(chico.map_or(0., |b| b.ancho(ui) + AIRE));
        let cabe = |que: &str| {
            let g = renglon_de(ui.painter(), que, peso, talla, Color32::PLACEHOLDER, tope);
            !g.elided
        };
        let mut dice = String::new();
        for n in notas {
            let mas = format!("{dice} {n}");
            if dice.is_empty() || cabe(mas.trim_start()) {
                dice = mas.trim_start().to_owned();
            }
        }
        dice
    }
    fn tope_nota(&self, junto: f32) -> f32 {
        self.ventana.width() - 2. * GEMA - junto
    }

    /// La acción principal. Debajo, en un solo renglón, su nota y un botón chico, si hacen falta: el gel sube un poco para
    /// dejarle lugar al botón, o se achica si la ventana es muy baja. Mientras se lee que ya hace otra cosa, el gel no contesta.
    /// `avisa`: un lector de pantalla dice la nota cada vez que cambia.
    pub fn centro(
        &self,
        ui: &mut Ui,
        gel: Gel,
        nota: Option<&str>,
        avisa: bool,
        chico: Option<Blanco>,
    ) -> (Response, Option<Response>) {
        let ctx = ui.ctx().clone();
        let (ancho, x) = (self.ancho_centro(), self.ventana.center().x);
        let bajo = if chico.is_some() { 41. } else { 27. };
        let bajo = resorte(&ctx, Id::unique("orilla-renglon"), bajo, Resorte::AVISO);
        // Más arriba taparía la pastilla del juego.
        let baja = self.ventana.height() < 500.;
        let alto = if baja { 93. - bajo } else { 66. };
        let caja = Rect::from_min_max(
            pos2(x - ancho / 2., self.ventana.bottom() - bajo - alto),
            pos2(x + ancho / 2., self.ventana.bottom() - bajo),
        );
        let gel = gel.alto(alto).ancho(312f32.min(ancho), ancho);
        let r = ui.place(caja, gel.cambiante(id_gel()));

        let mide = chico.as_ref().map_or(0., |b| b.ancho(ui));
        let junto = if chico.is_some() { mide + AIRE } else { 0. };
        let c = Estilo::de(&ctx).c;
        let (peso, talla) = (Peso::Normal, letra::DETALLE);
        let g =
            nota.map(|n| renglon_de(ui.painter(), n, peso, talla, c.suave, self.tope_nota(junto)));
        let largo = g.as_ref().map_or(0., |g| g.size().x) + junto;
        // El botón necesita más aire abajo que la pura nota, para que quepa su anillo.
        let y = self.ventana.bottom() - if chico.is_some() { 21. } else { 12. };
        let izquierda = x - largo / 2.;
        if let (Some(g), Some(n)) = (g, nota) {
            let caja = poner(
                ui.painter(),
                pos2(izquierda, y),
                Align2::LEFT_CENTER,
                g,
                talla,
                c.suave,
            );
            // Si avisa, al cambiar estrena nodo, para que un lector de pantalla la diga.
            let id = ui.scope_id().with(("nota", avisa.then_some(n)));
            let lee = ui.interact(caja, id, Sense::hover());
            lee.widget_info(|| WidgetInfo::labeled(Role::Label, true, n));
            if avisa {
                ctx.accesskit_node_builder(id, |n| n.set_live(accesskit::Live::Polite));
            }
        }
        let chico = chico.map(|b| {
            let centro = pos2(izquierda + largo - mide / 2., y);
            ui.place(Rect::from_center_size(centro, vec2(mide, b.alto())), b)
        });
        (r, chico)
    }
}

/// Entre la nota y su botón.
const AIRE: f32 = 12.;

fn id_gel() -> Id {
    Id::unique("orilla-gel")
}

/// Lo que ocupa la gema de cada lado, con su aire. Sus palabras quedan más arriba que el renglón de la nota.
const GEMA: f32 = 92.;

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

    #[test]
    fn la_loma_anochece_sin_brincar() {
        let mut antes = abajo(&Colores::entre(0.));
        for i in 1..=60 {
            let ahora = abajo(&Colores::entre(i as f32 / 60.));
            let mas = (0..4).map(|k| antes[k].abs_diff(ahora[k])).max();
            assert!(mas < Some(9), "{i}: {antes:?} {ahora:?}");
            antes = ahora;
        }
    }
}
