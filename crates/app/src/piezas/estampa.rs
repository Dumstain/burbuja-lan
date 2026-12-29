//! Una imagen dentro de una figura redondeada, sin estirarla.
use eframe::egui::{
    Color32, CornerRadius, Painter, Rect, Shape, TextureId, Vec2, epaint::RectShape, pos2, vec2,
};

/// Una imagen que ya está en la gráfica, con lo que mide de verdad.
pub type Imagen = (TextureId, Vec2);

/// Llena `caja` con la imagen; lo que sobre se recorta parejo.
pub fn estampa(p: &Painter, caja: Rect, radio: f32, (textura, mide): Imagen) {
    let r = RectShape::filled(caja, CornerRadius::same(radio as u8), Color32::WHITE);
    let parte = recorte(mide, caja.size());
    p.add(Shape::Rect(r.with_texture(textura, parte)));
}

/// Qué parte de una imagen de medida `m` llena una caja de medida `c` sin estirarse.
pub(super) fn recorte(m: Vec2, c: Vec2) -> Rect {
    let k = (c.x / m.x).max(c.y / m.y);
    Rect::from_center_size(pos2(0.5, 0.5), vec2(c.x / (m.x * k), c.y / (m.y * k)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_recorte_conserva_la_proporcion() {
        let caja = vec2(126., 168.);
        for m in [vec2(600., 900.), vec2(460., 215.), vec2(32., 32.)] {
            let r = recorte(m, caja);
            assert!(r.min.x >= -1e-4 && r.max.x <= 1.0001 && r.min.y >= -1e-4 && r.max.y <= 1.0001);
            // Un píxel de la imagen mide lo mismo a lo ancho que a lo alto.
            let (x, y) = (caja.x / (r.width() * m.x), caja.y / (r.height() * m.y));
            assert!((x - y).abs() < 1e-3, "{m:?}: {x} {y}");
        }
    }
}
