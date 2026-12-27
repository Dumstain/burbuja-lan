//! El campo donde se escribe.
use super::{Fingir, boton::bruma, fingido};
use crate::{
    letra::Peso,
    resorte::fundido,
    tema::{Estilo, letra, mezclar},
    vidrio::Vidrio,
};
use eframe::egui::{
    Align2, Color32, Frame, Id, Margin, Rect, Response, RichText, Role, Sense, TextEdit, Ui,
    UiBuilder, Widget, WidgetInfo, vec2,
};

pub struct Campo<'a> {
    texto: &'a mut String,
    nombre: &'a str,
    pista: &'a str,
    talla: f32,
    alto: f32,
    ancho: Option<f32>,
    /// Más letras que estas no entran.
    tope: usize,
    centrado: bool,
    flota: bool,
    id: Option<Id>,
}

impl<'a> Campo<'a> {
    /// `nombre` es para lectores de pantalla; `pista` se ve mientras está vacío.
    pub fn nuevo(texto: &'a mut String, nombre: &'a str, pista: &'a str) -> Self {
        Campo {
            texto,
            nombre,
            pista,
            talla: letra::TITULO,
            alto: 56.,
            ancho: None,
            tope: 512,
            centrado: false,
            flota: false,
            id: None,
        }
    }
    pub fn talla(self, talla: f32) -> Self {
        Campo { talla, ..self }
    }
    pub fn ancho(self, ancho: f32) -> Self {
        Campo {
            ancho: Some(ancho),
            ..self
        }
    }
    pub fn tope(self, tope: usize) -> Self {
        Campo { tope, ..self }
    }
    /// Suelto sobre la escena: porcelana con sombra, redondo y con el texto al centro.
    pub fn flota(self) -> Self {
        Campo {
            flota: true,
            centrado: true,
            alto: 60.,
            ..self
        }
    }
    pub fn id(self, id: Id) -> Self {
        Campo {
            id: Some(id),
            ..self
        }
    }
}

impl Widget for Campo<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let e = Estilo::de(ui.ctx());
        let ancho = self
            .ancho
            .unwrap_or(ui.available_width())
            .min(ui.available_width());
        let (caja, base) = ui.allocate_exact_size(vec2(ancho, self.alto), Sense::hover());
        let id = self.id.unwrap_or(base.id.with("campo"));
        let enfocado =
            ui.memory(|m| m.has_focus(id)) || fingido(ui.ctx(), id) == Some(Fingir::Foco);
        let foco = fundido(ui.ctx(), id.with("foco"), enfocado, 0.12);
        let radio = if self.flota { self.alto / 2. } else { 20. };
        let mut v = if self.flota {
            Vidrio {
                filo: (1.5, e.c.canto),
                sombras: crate::vidrio::sombras_de_hoja(e.c.sombra),
                ..Vidrio::liso(radio, e.c.porcelana)
            }
        } else {
            Vidrio {
                filo: (1.5, e.c.linea),
                ..bruma(&e.c, radio, 0.)
            }
        };
        v.filo = (
            v.filo.0 + (2.5 - v.filo.0) * foco,
            mezclar(v.filo.1, e.c.agua, foco),
        );
        v.pintar(ui.painter(), &e.vidriera, caja);

        // Todo el campo es zona de clic, no solo el renglón del texto.
        let fondo = ui.interact(caja, id.with("fondo"), Sense::CLICK);
        let margen = if self.flota { 30. } else { 20. };
        let dentro = Rect::from_center_size(
            caja.center(),
            vec2(caja.width() - 2. * margen, (self.talla * 1.4).round()),
        )
        .translate(vec2(0., crate::letra::ajuste_optico(self.talla).round()));
        let fuente = Peso::Normal.id(self.talla);
        let gris = mezclar(Color32::TRANSPARENT, e.c.suave, 0.85);
        // Vacío y centrado, el cursor va antes de la pista y no a la mitad de ella: se corre el renglón de edición.
        let mut dentro = dentro;
        let pista_suelta = self.centrado && self.texto.is_empty();
        if pista_suelta {
            let g = ui
                .painter()
                .layout_no_wrap(self.pista.into(), fuente.clone(), gris);
            let donde = Align2::CENTER_CENTER.anchor_size(dentro.center(), g.size());
            dentro = dentro.translate(vec2(-g.size().x / 2. - 3., 0.));
            ui.painter().galley(donde.min, g, gris);
        }
        let mut hijo = ui.new_child(UiBuilder::new().max_rect(dentro));
        let edita = TextEdit::singleline(self.texto)
            .id(id)
            .font(fuente.clone())
            .text_color(e.c.tinta)
            .hint_text(
                RichText::new(if pista_suelta { "" } else { self.pista })
                    .font(fuente)
                    .color(gris),
            )
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .desired_width(dentro.width())
            .char_limit(self.tope)
            .align(if self.centrado {
                Align2::CENTER_CENTER
            } else {
                Align2::LEFT_CENTER
            });
        let mut r = hijo.place(dentro, edita);
        // Después del texto: al tocar fuera de su renglón, él mismo suelta el foco.
        if fondo.clicked() {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let valor = self.texto.clone();
        r.widget_info(|| {
            let mut i = WidgetInfo::labeled(Role::TextInput, ui.is_enabled(), self.nombre);
            i.current_text_value = Some(valor.clone());
            i
        });
        r.rect = caja;
        r
    }
}
