//! Una hoja que solo enseña.
use super::{
    alrededor,
    hoja::{CABEZA, PIE, SALE, orilla, panel, poner_titular, titular, tope, vuelo},
};
use crate::{
    resorte::olvidar,
    tema::{Estilo, medida},
};
use eframe::egui::{
    Area, Context, Id, Order, Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, accesskit,
    emath::TSTransform, pos2, vec2,
};

/// Lo que mide mientras se ve. La hoja que toma su lugar empieza de ahí, y lo borra en cuanto ya se ve.
pub(super) fn alto_del_letrero() -> Id {
    Id::unique("letrero-alto")
}

/// Va encima de lo que haya: no tiene botones, no contesta ni le quita el foco a nadie. Un lector de pantalla dice su título en cuanto sale.
#[derive(Default)]
pub struct Letrero {
    desde: Option<f64>,
    cerrando: Option<f64>,
}
impl Letrero {
    /// `esta`: todavía le toca estar. `alto`, lo que quiere medir `contenido`; en una ventana baja le toca menos. Dice si todavía se ve,
    /// aunque ya se esté yendo.
    pub fn mostrar(
        &mut self,
        ctx: &Context,
        esta: bool,
        titulo: &str,
        alto: f32,
        contenido: impl FnOnce(&mut Ui),
    ) -> bool {
        let (e, ahora, id) = (Estilo::de(ctx), ctx.time(), Id::unique("letrero"));
        if esta {
            if self.desde.is_none() {
                olvidar(ctx, id);
            }
            self.cerrando = None;
        } else if self.desde.is_some() {
            let t = *self.cerrando.get_or_insert(ahora);
            let alto = ctx.data(|d| d.get_temp::<f32>(alto_del_letrero()));
            if e.quieto || alto.is_none() || (ahora - t) as f32 >= SALE {
                *self = Letrero::default();
                ctx.data_mut(|d| d.remove::<f32>(alto_del_letrero()));
            }
        }
        if !esta && self.desde.is_none() {
            return false;
        }
        let desde = *self.desde.get_or_insert(ahora);
        let (s, opacidad, cae) = vuelo(ctx, id, desde, self.cerrando);

        let ventana = ctx.viewport_rect();
        let ancho = medida::HOJA_ANCHO.min(ventana.width() - 48.);
        let area = Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(ventana.min)
            .constrain(false)
            .fade_in(false)
            .interactable(false);
        let capa = area.layer();
        let mut abajo = pos2(ventana.center().x, orilla(ventana));
        area.show(ctx, |ui| {
            ui.set_opacity(opacidad);
            ui.set_clip_rect(ventana);
            let dentro = ancho - 2. * medida::HOJA_MARGEN;
            let g = titular(ui.painter(), titulo, e.c.tinta, dentro);
            let arriba = CABEZA + g.size().y + 10.;
            let alto = alto.min(tope(ventana) - arriba - PIE);
            let mide = vec2(ancho, arriba + alto + PIE);
            ctx.data_mut(|d| d.insert_temp(alto_del_letrero(), mide.y));
            let esquina = pos2(abajo.x - ancho / 2., abajo.y - mide.y);
            let caja = Rect::from_min_size(esquina, mide);
            abajo = caja.center_bottom();
            panel(ui, &e, caja);
            let x = caja.left() + medida::HOJA_MARGEN;
            let lugar = poner_titular(ui.painter(), caja, x, g, e.c.tinta);
            let r = ui.interact(lugar, id.with("titulo"), Sense::hover());
            r.widget_info(|| WidgetInfo::labeled(Role::Status, true, titulo));
            ctx.accesskit_node_builder(r.id, |n| n.set_live(accesskit::Live::Polite));
            let cuerpo = Rect::from_min_size(pos2(x, caja.top() + arriba), vec2(dentro, alto));
            contenido(&mut ui.new_child(UiBuilder::new().max_rect(cuerpo)));
        });
        if s != 1. || cae != 0. {
            let corre = TSTransform::from_translation(vec2(0., cae)) * alrededor(abajo, s);
            ctx.transform_layer_shapes_after_rounding(capa, corre);
        }
        true
    }
}
