//! Un renglón de lista: cara, nombre, detalle y una acción a la derecha.
use super::{Cara, Imagen, Toque, cara, estampa, parrafo, poner};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::{Peso, trabajo},
    tema::{Estilo, con, letra, mezclar},
    vidrio::{Sombra, Vidrio},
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
    /// La misma, dentro de una cápsula de vidrio.
    Capsula(Imagen),
}

pub struct Renglon<'a> {
    figura: Figura,
    nombre: &'a str,
    detalle: Option<(&'a str, Option<Color32>)>,
    /// El nombre o el detalle, el que lo necesite, ocupa hasta dos renglones.
    largo: bool,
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
            largo: false,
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
    /// Como [`Renglon::portada`], metida en una cápsula.
    pub fn en_capsula(self, imagen: Option<Imagen>) -> Self {
        Renglon {
            figura: imagen.map_or(self.figura, Figura::Capsula),
            ..self
        }
    }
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
    /// Para un nombre o un detalle que pasan de un renglón. Lo que ni así cabe del detalle se lee completo al pasar encima.
    pub fn largo(self) -> Self {
        Renglon {
            largo: true,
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
        let (renglones, crece) = if self.largo {
            (2, (letra::DETALLE * 1.35).round())
        } else {
            (1, 0.)
        };
        let mide = vec2(ui.available_width(), Self::ALTO + crece);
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
        let ancho = (fin - x).max(0.);
        let fuente = Peso::Normal.id(letra::NOMBRE);
        let nombre = p.layout_job(trabajo(self.nombre, fuente, e.c.tinta, ancho, renglones));
        // El nombre completo vale más que el segundo renglón del detalle.
        let (renglones, baja) = match nombre.rows.len() {
            0 | 1 => (renglones, 0.),
            _ => (1, nombre.size().y / 4.),
        };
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
                let fuente = Peso::Normal.id(letra::DETALLE);
                let g = p.layout_job(trabajo(d, fuente, color, ancho, renglones));
                cortado = g.elided.then_some(d);
                let sube = if g.rows.len() > 1 { crece / 2. } else { 0. };
                poner(
                    p,
                    pos2(x, hueco.center().y - 10.5 - sube),
                    Align2::LEFT_CENTER,
                    nombre,
                    letra::NOMBRE,
                    e.c.tinta,
                );
                poner(
                    p,
                    pos2(x, hueco.center().y + 13.5 + baja),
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
        Figura::Capsula(imagen) => capsula(p, e, centro, imagen),
    }
}

fn disco(e: &Estilo) -> Vidrio {
    Vidrio {
        filo: (1., e.c.linea),
        ..Vidrio::liso(26., e.c.bruma)
    }
}

/// Una cápsula de vidrio con la portada adentro: se ve el canto alrededor y la luz de arriba por encima.
fn capsula(p: &Painter, e: &Estilo, centro: Pos2, imagen: Imagen) {
    const MIDE: Vec2 = vec2(42., 58.);
    let caja = Rect::from_center_size(centro, MIDE);
    let blanco = |a| con(Color32::WHITE, a);
    let radio = MIDE.x / 2.;
    Vidrio {
        linea: (0., 1., con(e.c.honda, 0.35)),
        sombras: [
            Sombra::nueva(con(e.c.honda, 0.28), 2., 7.),
            Sombra::NO,
            Sombra::NO,
        ],
        ..Vidrio::liso(radio, mezclar(e.c.clara, Color32::WHITE, 0.5))
    }
    .pintar(p, &e.vidriera, caja);
    estampa(p, caja.shrink(4.), radio - 4., imagen);
    Vidrio {
        paradas: [
            (0., blanco(0.55)),
            (0.30, blanco(0.10)),
            (0.60, blanco(0.)),
            (1., blanco(0.30)),
        ],
        filo: (1.5, blanco(0.8)),
        reflejo: 0.7,
        ..Vidrio::liso(radio, Color32::TRANSPARENT)
    }
    .pintar(p, &e.vidriera, caja);
}
