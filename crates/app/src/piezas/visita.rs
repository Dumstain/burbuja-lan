//! La tarjeta de quien toca, invita o quiere agregarme. Cuelga de su burbuja; dónde cabe lo decide quien la pone.
use super::{Blanco, Gel, alrededor, poner, renglon_de, respiro::en_calma, rotulo::cola};
use crate::{
    letra::{self as tipo, Peso},
    resorte::{Resorte, resorte_desde},
    tema::{Estilo, letra},
    vidrio::{Vidrio, sombras_de_hoja},
};
use eframe::egui::{
    Align, Align2, Area, Color32, Galley, Id, Layout, Order, Pos2, Rect, Role, Sense, Ui,
    UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RespuestaVisita {
    Si,
    No,
}

pub struct Visita<'a> {
    pub id: Id,
    /// «Ana quiere entrar».
    pub frase: &'a str,
    /// De quién es, si el nombre no basta.
    pub numero: Option<&'a str>,
    /// Algo que conviene saber antes de contestar.
    pub nota: Option<&'a str>,
    pub si: &'a str,
    pub no: &'a str,
    /// Con los botones uno sobre otro, para ventanas chicas.
    pub angosta: bool,
    /// Lleva un momento a la vista. Antes no contesta: pudo salir justo debajo del puntero.
    pub leida: bool,
}

const BOTONES: f32 = 50.;
/// El renglón del número, con su aire.
const NUMERO: f32 = 26.;
const AIRE_NOTA: f32 = 6.;
/// Lo que mide el pico; la burbuja queda un poco más allá.
pub const PICO: f32 = 12.;

impl Visita<'_> {
    fn ancho(&self) -> f32 {
        if self.angosta { 206. } else { 300. }
    }

    fn armar(&self, ui: &Ui) -> Arc<Galley> {
        let color = Estilo::de(ui.ctx()).c.tinta;
        self.centrado(ui, self.frase, letra::NOMBRE, color)
    }
    fn armar_nota(&self, ui: &Ui) -> Option<Arc<Galley>> {
        let color = Estilo::de(ui.ctx()).c.ojo;
        Some(self.centrado(ui, self.nota?, letra::DETALLE, color))
    }
    fn centrado(&self, ui: &Ui, que: &str, talla: f32, color: Color32) -> Arc<Galley> {
        let fuente = Peso::Normal.id(talla);
        let mut trabajo = tipo::trabajo(que, fuente, color, self.ancho() - 36., 3);
        trabajo.halign = Align::Center;
        ui.painter().layout_job(trabajo)
    }

    pub fn medida(&self, ui: &Ui) -> Vec2 {
        let botones = if self.angosta {
            2. * BOTONES + 6.
        } else {
            BOTONES
        };
        let texto = self.armar(ui).size().y;
        let numero = self.numero.map_or(0., |_| NUMERO);
        let nota = self.armar_nota(ui).map_or(0., |g| g.size().y + AIRE_NOTA);
        let alto = 18. + texto + numero + nota + 14. + botones + 18.;
        vec2(self.ancho(), alto)
    }

    /// `punta`: a dónde apunta el pico, si la tarjeta quedó junto a su burbuja.
    pub fn mostrar(self, ui: &mut Ui, caja: Rect, punta: Option<Pos2>) -> Option<RespuestaVisita> {
        let ctx = ui.ctx().clone();
        let e = Estilo::de(&ctx);
        let s = resorte_desde(&ctx, self.id, 0., 1., Resorte::VISITA);
        let partes = [Some(self.frase), self.numero, self.nota];
        let dice = partes.into_iter().flatten().collect::<Vec<_>>().join(", ");
        let mut r = None;
        let area = Area::new(self.id)
            .order(Order::Middle)
            .fixed_pos(caja.min)
            .constrain(false)
            .fade_in(false)
            .role(Role::AlertDialog)
            .accessible_name(&dice);
        let capa = area.layer();
        area.show(&ctx, |ui| {
            ui.set_clip_rect(ctx.viewport_rect());
            ui.set_opacity((s * 1.6).clamp(0., 1.));
            let fondo = ui.allocate_rect(caja, Sense::hover());
            fondo.widget_info(|| WidgetInfo::labeled(Role::Label, true, &dice));
            let p = ui.painter();
            Vidrio {
                filo: (1.5, e.c.canto),
                sombras: sombras_de_hoja(e.c.sombra),
                ..Vidrio::liso(28., e.c.porcelana)
            }
            .pintar(p, &e.vidriera, caja);
            if let Some((base, hacia)) = punta.and_then(|q| pico(caja, q)) {
                cola(p, base, hacia * PICO, e.c.porcelana);
            }
            let texto = self.armar(ui);
            ui.painter().galley(
                pos2(caja.center().x, caja.top() + 18.),
                texto.clone(),
                e.c.tinta,
            );
            let mut abajo = caja.top() + 18. + texto.size().y;
            if let Some(n) = self.numero {
                abajo += NUMERO;
                let (peso, talla) = (Peso::Media, letra::DETALLE);
                let g = renglon_de(ui.painter(), n, peso, talla, e.c.suave, self.ancho() - 28.);
                let donde = pos2(caja.center().x, abajo - NUMERO / 2. + 1.);
                poner(
                    ui.painter(),
                    donde,
                    Align2::CENTER_CENTER,
                    g,
                    talla,
                    e.c.suave,
                );
            }
            if let Some(g) = self.armar_nota(ui) {
                let donde = pos2(caja.center().x, abajo + AIRE_NOTA);
                abajo += g.size().y + AIRE_NOTA;
                ui.painter().galley(donde, g, e.c.ojo);
            }
            let fila = Rect::from_min_max(
                pos2(caja.left() + 14., abajo + 14.),
                pos2(caja.right() - 14., caja.bottom() - 18.),
            );
            r = en_calma(&ctx, !self.leida, || {
                if self.angosta {
                    self.apilados(ui, fila)
                } else {
                    self.en_fila(ui, fila)
                }
            });
        });
        if s != 1. {
            let desde = punta.unwrap_or(caja.center());
            ctx.transform_layer_shapes_after_rounding(capa, alrededor(desde, 0.8 + 0.2 * s));
        }
        r
    }

    fn gel(&self) -> Gel<'_> {
        Gel::chico(self.si).id(self.id.with("si"))
    }
    fn blanco(&self) -> Blanco<'_> {
        Blanco::nuevo(self.no).id(self.id.with("no"))
    }

    fn apilados(&self, ui: &mut Ui, fila: Rect) -> Option<RespuestaVisita> {
        let alto = vec2(fila.width(), BOTONES);
        let gel = self.gel().relleno(14.).ancho(fila.width(), fila.width());
        let si = ui.place(Rect::from_min_size(fila.min, alto), gel);
        let abajo = Rect::from_min_size(fila.min + vec2(0., BOTONES + 6.), alto);
        let no = ui.place(abajo, self.blanco());
        respuesta(si.clicked(), no.clicked())
    }

    /// Los dos juntos, centrados: se miden primero porque las palabras cambian con el idioma.
    fn en_fila(&self, ui: &mut Ui, fila: Rect) -> Option<RespuestaVisita> {
        let color = Estilo::de(ui.ctx()).c.tinta;
        let ancho = |t: &str, peso, talla| {
            let g = renglon_de(ui.painter(), t, peso, talla, color, 200.);
            g.size().x
        };
        let si = ancho(self.si, Peso::Normal, letra::NOMBRE);
        let no = ancho(self.no, Peso::Media, letra::TEXTO) + 44.;
        let relleno = ((fila.width() - 10. - no - si) / 2. - 1.).clamp(14., 26.);
        let total = si + 2. * relleno + 10. + no;
        let inicio = (fila.center().x - total / 2.).max(fila.left()).round();
        let donde = Rect::from_min_max(pos2(inicio, fila.top()), fila.max);
        let orden = Layout::left_to_right(Align::Center);
        let mut hijo = ui.new_child(UiBuilder::new().max_rect(donde).layout(orden));
        hijo.spacing_mut().item_spacing.x = 10.;
        let si = hijo.add(self.gel().relleno(relleno)).clicked();
        respuesta(si, hijo.add(self.blanco()).clicked())
    }
}

fn respuesta(si: bool, no: bool) -> Option<RespuestaVisita> {
    match (si, no) {
        (true, _) => Some(RespuestaVisita::Si),
        (_, true) => Some(RespuestaVisita::No),
        _ => None,
    }
}

/// De qué borde de la tarjeta sale el pico para apuntar a `q`, y hacia dónde. Nada si `q` queda en diagonal.
fn pico(caja: Rect, q: Pos2) -> Option<(Pos2, Vec2)> {
    const ESQUINA: f32 = 34.;
    let x = q.x.clamp(caja.left() + ESQUINA, caja.right() - ESQUINA);
    let y = q.y.clamp(caja.top() + ESQUINA, caja.bottom() - ESQUINA);
    let cerca_x = (x - q.x).abs() < 40.;
    if q.y <= caja.top() && cerca_x {
        Some((pos2(x, caja.top()), vec2(0., -1.)))
    } else if q.y >= caja.bottom() && cerca_x {
        Some((pos2(x, caja.bottom()), vec2(0., 1.)))
    } else if q.x <= caja.left() && (y - q.y).abs() < 40. {
        Some((pos2(caja.left(), y), vec2(-1., 0.)))
    } else if q.x >= caja.right() && (y - q.y).abs() < 40. {
        Some((pos2(caja.right(), y), vec2(1., 0.)))
    } else {
        None
    }
}
