//! La cámara: qué pedazo de la ventana se ve en cada instante.
use crate::curva::Curva;
use anyhow::ensure;
use eframe::egui::{Rect, Vec2, pos2, vec2};

/// Un encuadre: `(segundo, centro x, centro y, ancho)`, en puntos. La `x` se cuenta desde el centro de la ventana, para que valga
/// igual si la ventana cambia de ancho; la `y`, desde arriba.
pub type Encuadre = (f64, f64, f64, f64);

pub struct Camara {
    x: Curva,
    y: Curva,
    /// El logaritmo del ancho: acercarse al doble se siente igual desde lejos que desde cerca.
    ancho: Curva,
}

impl Camara {
    pub fn nueva(encuadres: &[Encuadre]) -> Self {
        let de =
            |f: fn(&Encuadre) -> f64| Curva::nueva(encuadres.iter().map(|e| (e.0, f(e))).collect());
        Camara {
            x: de(|e| e.1),
            y: de(|e| e.2),
            ancho: de(|e| e.3.ln()),
        }
    }

    /// Lo que se ve en ese segundo. Es un error salirse de la ventana o acercarse más que un píxel por píxel.
    pub fn en(&self, t: f64, ventana: Vec2, densidad: f32, salida: Vec2) -> anyhow::Result<Rect> {
        let ancho = self.ancho.en(t).exp() as f32;
        let medida = vec2(ancho, ancho * salida.y / salida.x);
        let centro = pos2(ventana.x / 2. + self.x.en(t) as f32, self.y.en(t) as f32);
        let mut r = Rect::from_center_size(centro, medida);
        let sobra = 0.02;
        ensure!(
            r.min.x >= -sobra
                && r.min.y >= -sobra
                && r.max.x <= ventana.x + sobra
                && r.max.y <= ventana.y + sobra,
            "en {t:.2} la cámara se sale: {r:?} de {ventana:?}"
        );
        r = r.intersect(Rect::from_min_size(pos2(0., 0.), ventana));
        ensure!(
            ancho * densidad >= salida.x,
            "en {t:.2} la cámara se acerca más de un píxel por píxel: {ancho:.0} puntos"
        );
        Ok(r)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn no_deja_salirse_ni_ampliar() {
        let (ventana, salida) = (vec2(2000., 900.), vec2(1920., 1080.));
        let c = Camara::nueva(&[
            (0., 0., 450., 1600.),
            (1., 0., 450., 700.),
            (2., 300., 450., 1600.),
        ]);
        let r = c.en(0., ventana, 2.5, salida).unwrap();
        assert!((r.left() - 200.).abs() < 0.01 && (r.height() - 900.).abs() < 0.05);
        assert!(c.en(1., ventana, 2.5, salida).is_err());
        assert!(c.en(1., ventana, 3., salida).is_ok());
        assert!(c.en(2., ventana, 3., salida).is_err());
        // La misma cámara sigue viendo lo mismo si la ventana se angosta alrededor de su centro.
        assert!((c.en(0., vec2(1700., 900.), 2.5, salida).unwrap().left() - 50.).abs() < 0.01);
    }
}
