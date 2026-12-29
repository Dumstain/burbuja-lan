//! El botón chico que sale en la esquina de una portada o de una cápsula de la repisa. Mientras nadie lo busca, no estorba.
use super::{Toque, con_teclado, tocar};
use crate::{
    iconos::{self, Icono},
    resorte::fundido,
    tema::{Estilo, con},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, accesskit};

const LADO: f32 = 30.;
const AZUL: Color32 = Color32::from_rgb(0x0f, 0x5f, 0x88);

/// Se ve con el ratón encima de su pieza, o con el foco del teclado en cualquiera de los dos.
pub struct Esquina {
    t: Toque,
    centro: Pos2,
    icono: Icono,
    /// De 0 a 1: qué tanto se ve.
    pub asoma: f32,
    /// Lo tocaron, o le dieron clic derecho a su pieza.
    pub tocada: bool,
}

impl Esquina {
    /// Va enseguida de su pieza, para que el tabulador pase de una al otro. Con el ratón en él, la pieza sigue como si lo tuviera
    /// encima.
    pub fn nueva(ui: &Ui, pieza: &mut Toque, centro: Pos2, icono: Icono, dice: &str) -> Esquina {
        let (ctx, id) = (ui.ctx(), pieza.r.id.with("esquina"));
        let caja = Rect::from_center_size(centro, Vec2::splat(LADO));
        // Puede salirse de su pieza, y con el ratón en él se queda. Cuenta el disco que se ve: su zona de 44 pisa la pieza de arriba.
        let raton = ctx.read_response(id).and_then(|r| r.hover_pos());
        let cerca = pieza.r.contains_pointer() || raton.is_some_and(|p| caja.contains(p));
        let cerca = fundido(ctx, id.with("cerca"), cerca, 0.16);
        pieza.encima = pieza.encima.max(cerca);
        let suyo = ctx.memory(|m| m.has_focus(id));
        let enfocado = suyo || con_teclado(ctx) && pieza.r.has_focus();
        let foco = fundido(ctx, id.with("se-ve"), enfocado, 0.12);
        let asoma = pieza.encima.max(pieza.foco).max(foco);
        // Con el dedo, lo que todavía no se ve no se toca. A un lector de pantalla le basta con su nombre.
        let clic = accesskit::Action::Click;
        let pide = ui.input(|i| i.has_accesskit_action_request(id, clic));
        let sentido = if suyo || pide || asoma > 0.5 {
            Sense::click()
        } else {
            Sense::focusable_noninteractive()
        };
        let t = Toque::con_sentido(ui, caja, id, true, sentido, || {
            WidgetInfo::labeled(Role::Button, ui.is_enabled(), dice)
        });
        ctx.accesskit_node_builder(id, |n| n.add_action(clic));
        let derecho = pieza.r.secondary_clicked() || t.r.secondary_clicked();
        if derecho {
            tocar(ctx);
        }
        Esquina {
            tocada: derecho || t.r.clicked(),
            t,
            centro,
            icono,
            asoma,
        }
    }

    /// `corre`: cuánto se movió su pieza.
    pub fn pintar(&self, p: &Painter, e: &Estilo, corre: Vec2) {
        if self.asoma <= 0. {
            return;
        }
        let mut p = p.clone();
        p.multiply_opacity(self.asoma);
        let caja = Rect::from_center_size(self.centro + corre, Vec2::splat(LADO));
        let brillo = con(Color32::from_rgb(0x46, 0xc8, 0xfa), 0.8 * self.t.encima);
        Vidrio {
            sombras: [Sombra::nueva(brillo, 0., 14.), Sombra::NO, Sombra::NO],
            ..blanco(LADO)
        }
        .pintar(&p, &e.vidriera, self.t.encogida(caja, 0.94));
        iconos::pintar(&p, self.icono, caja.center(), 20., 2.1, AZUL);
        self.t.anillo(&p, e, caja, LADO / 2.);
    }
}

/// El disco blanco de lo que va encima de una portada.
fn blanco(lado: f32) -> Vidrio {
    Vidrio {
        linea: (0., 1., con(Color32::from_rgb(12, 78, 112), 0.3)),
        ..Vidrio::liso(lado / 2., con(Color32::WHITE, 0.94))
    }
}

/// La marca de la que tiene cápsula. No se toca.
pub fn marca(p: &Painter, e: &Estilo, centro: Pos2, icono: Icono) {
    const LADO: f32 = 24.;
    let caja = Rect::from_center_size(centro, Vec2::splat(LADO));
    blanco(LADO).pintar(p, &e.vidriera, caja);
    iconos::pintar(p, icono, centro, 17., 2.1, AZUL);
}
