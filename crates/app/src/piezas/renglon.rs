//! Un renglón de lista: cara, nombre, detalle y una acción a la derecha.
use super::{Cara, Imagen, Toque, cara, estampa, parrafo, poner, renglon_de};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::Peso,
    tema::{Estilo, con, letra},
    vidrio::Vidrio,
};
use eframe::egui::{
    Align, Align2, Color32, Id, Layout, Painter, Pos2, Rect, Response, Role, Sense, Ui, UiBuilder,
    Vec2, pos2, vec2,
};

/// Lo que va a la izquierda del renglón.
#[derive(Clone, Copy)]
enum Figura {
    Cara(Cara),
    Icono(Icono),
    /// La portada de un juego, en redondo.
    Portada(Imagen),
}

pub struct Renglon<'a> {
    figura: Figura,
    nombre: &'a str,
    detalle: Option<(&'a str, Option<Color32>)>,
    tocable: bool,
    id: Option<Id>,
}

impl<'a> Renglon<'a> {
    pub const ALTO: f32 = 68.;

    fn con_figura(figura: Figura, nombre: &'a str) -> Self {
        Renglon {
            figura,
            nombre,
            detalle: None,
            tocable: false,
            id: None,
        }
    }
    pub fn persona(cara: Cara, nombre: &'a str) -> Self {
        Self::con_figura(Figura::Cara(cara), nombre)
    }
    pub fn icono(icono: Icono, nombre: &'a str) -> Self {
        Self::con_figura(Figura::Icono(icono), nombre)
    }
    /// Si el juego del que se habla está en esta PC, su portada en vez del icono.
    pub fn portada(self, imagen: Option<Imagen>) -> Self {
        Renglon {
            figura: imagen.map_or(self.figura, Figura::Portada),
            ..self
        }
    }
    /// Lo que no cabe se lee completo al pasar encima.
    pub fn detalle(self, texto: &'a str) -> Self {
        Renglon {
            detalle: Some((texto, None)),
            ..self
        }
    }
    pub fn detalle_de(self, texto: &'a str, color: Color32) -> Self {
        Renglon {
            detalle: Some((texto, Some(color))),
            ..self
        }
    }
    /// Todo el renglón se puede tocar.
    pub fn tocable(self) -> Self {
        Renglon {
            tocable: true,
            ..self
        }
    }
    pub fn id(self, id: Id) -> Self {
        Renglon {
            id: Some(id),
            ..self
        }
    }

    pub fn ver(self, ui: &mut Ui) -> Response {
        self.con(ui, |_| {})
    }

    /// Con algo a la derecha: un botón, un interruptor, una palabra.
    pub fn con(self, ui: &mut Ui, accion: impl FnOnce(&mut Ui)) -> Response {
        let e = Estilo::de(ui.ctx());
        let mide = vec2(ui.available_width(), Self::ALTO);
        let (hueco, base) = ui.allocate_exact_size(mide, Sense::hover());
        // El resalte sale 10 a cada lado para que la cara quede alineada con el título de la hoja.
        let caja = hueco.expand2(vec2(10., 0.));
        let id = self.id.unwrap_or(base.id.with("renglon"));
        let t = Toque::con_sentido(ui, caja, id, self.tocable, Sense::click(), || {
            let papel = if self.tocable {
                Role::Button
            } else {
                Role::Row
            };
            let dice = self.detalle.map_or(self.nombre.to_owned(), |(d, _)| {
                format!("{}, {d}", self.nombre)
            });
            eframe::egui::WidgetInfo::labeled(papel, true, dice)
        });
        if t.encima > 0. {
            Vidrio::liso(20., con(e.c.bruma, t.encima)).pintar(ui.painter(), &e.vidriera, caja);
        }
        let mut derecha = ui.new_child(
            UiBuilder::new()
                .max_rect(hueco)
                .layout(Layout::right_to_left(Align::Center)),
        );
        derecha.spacing_mut().item_spacing.x = 8.;
        accion(&mut derecha);
        let usado = derecha.min_rect();
        let fin = if usado.width() > 0.5 {
            usado.left() - 14.
        } else {
            hueco.right()
        };

        let p = ui.painter();
        pintar_figura(
            p,
            &e,
            self.figura,
            pos2(hueco.left() + 26., hueco.center().y),
        );
        let x = hueco.left() + 52. + 14.;
        let renglon = |dice, talla, color| renglon_de(p, dice, Peso::Normal, talla, color, fin - x);
        let nombre = renglon(self.nombre, letra::NOMBRE, e.c.tinta);
        let mut cortado = None;
        match self.detalle {
            None => {
                poner(
                    p,
                    pos2(x, hueco.center().y),
                    Align2::LEFT_CENTER,
                    nombre,
                    letra::NOMBRE,
                    e.c.tinta,
                );
            }
            Some((d, color)) => {
                let color = color.unwrap_or(e.c.suave);
                let g = renglon(d, letra::DETALLE, color);
                cortado = g.elided.then_some(d);
                poner(
                    p,
                    pos2(x, hueco.center().y - 10.5),
                    Align2::LEFT_CENTER,
                    nombre,
                    letra::NOMBRE,
                    e.c.tinta,
                );
                poner(
                    p,
                    pos2(x, hueco.center().y + 13.5),
                    Align2::LEFT_CENTER,
                    g,
                    letra::DETALLE,
                    color,
                );
            }
        }
        t.anillo(ui.painter(), &e, caja.shrink(3.), 18.);
        match cortado {
            Some(d) => t.r.on_hover_ui(|ui| {
                ui.set_max_width(320.);
                parrafo(ui, d, Peso::Normal, letra::DETALLE, e.c.tinta);
            }),
            None => t.r,
        }
    }
}

fn pintar_figura(p: &Painter, e: &Estilo, figura: Figura, centro: Pos2) {
    let caja = Rect::from_center_size(centro, Vec2::splat(52.));
    match figura {
        Figura::Cara(c) => cara(p, centro, 48., c),
        Figura::Icono(i) => {
            disco(e).pintar(p, &e.vidriera, caja);
            iconos::pintar(p, i, centro, 26., TRAZO, e.c.honda);
        }
        Figura::Portada(imagen) => {
            // Un icono de programa tiene partes transparentes.
            disco(e).pintar(p, &e.vidriera, caja);
            estampa(p, caja, 26., imagen);
            Vidrio {
                filo: (1., con(Color32::WHITE, 0.35)),
                linea: (0., 1., con(e.c.linea, 0.8)),
                ..Vidrio::liso(26., Color32::TRANSPARENT)
            }
            .pintar(p, &e.vidriera, caja);
        }
    }
}

fn disco(e: &Estilo) -> Vidrio {
    Vidrio {
        filo: (1., e.c.linea),
        ..Vidrio::liso(26., e.c.bruma)
    }
}
