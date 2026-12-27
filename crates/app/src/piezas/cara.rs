//! La foto redonda de una persona.
use crate::{
    iconos::{self, Icono, TRAZO},
    tema::{Estilo, con},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Shape, TextureId, Vec2, epaint::RectShape, pos2,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Cara {
    /// Sin textura (la imagen viene en camino) se dibuja una silueta.
    pub textura: Option<TextureId>,
    /// Dormida: la foto se apaga.
    pub apagada: bool,
}

impl Cara {
    pub fn nueva(textura: TextureId) -> Self {
        Cara {
            textura: Some(textura),
            apagada: false,
        }
    }
    pub fn apagada(self, apagada: bool) -> Self {
        Cara { apagada, ..self }
    }

    /// Solo la imagen, recortada en círculo dentro de `caja`.
    pub(super) fn imagen(&self, p: &Painter, caja: Rect) {
        let e = Estilo::de(p.ctx());
        let radio = CornerRadius::same((caja.width() / 2.).round().clamp(0., 255.) as u8);
        let Some(t) = self.textura else {
            p.circle_filled(caja.center(), caja.width() / 2., e.c.clara);
            iconos::pintar(
                p,
                Icono::Persona,
                caja.center(),
                caja.width() * 0.6,
                TRAZO,
                e.c.honda,
            );
            return;
        };
        let tinte = if self.apagada {
            con(Color32::WHITE, 0.5)
        } else {
            Color32::WHITE
        };
        if self.apagada {
            p.circle_filled(
                caja.center(),
                caja.width() / 2.,
                crate::tema::mezclar(e.c.bruma, e.c.linea, 0.6),
            );
        }
        let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
        p.add(Shape::Rect(
            RectShape::filled(caja, radio, tinte).with_texture(t, uv),
        ));
    }
}

/// La cara con su aro blanco y su sombra, de `lado` puntos.
pub fn cara(p: &Painter, centro: Pos2, lado: f32, cara: Cara) {
    let e = Estilo::de(p.ctx());
    let caja = Rect::from_center_size(centro, Vec2::splat(lado));
    let sombra = if e.c.noche > 0.5 {
        con(Color32::from_rgb(0, 8, 20), 0.45)
    } else {
        con(Color32::from_rgb(10, 80, 120), 0.30)
    };
    let v = Vidrio {
        linea: (-0.5, 2.5, Color32::WHITE),
        sombras: [Sombra::nueva(sombra, 2., 8.), Sombra::NO, Sombra::NO],
        ..Vidrio::liso(lado / 2., Color32::TRANSPARENT)
    };
    cara.imagen(p, caja);
    v.pintar(p, &e.vidriera, caja);
}
