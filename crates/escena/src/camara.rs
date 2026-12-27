//! La cámara: casi al ras del agua, mirando un poco hacia arriba para que el horizonte quede abajo del centro.
use crate::TAN;
use crate::numeros::{V3, punto};

const INCLINA: f32 = 0.118;
const ALTURA: f32 = 0.36;

#[derive(Clone, Copy)]
pub struct Camara {
    pub pos: V3,
    pub der: V3,
    pub arr: V3,
    pub fre: V3,
}

impl Camara {
    /// `mirada` es el ratón suavizado, de -1 a 1; en (0, 0) la cámara está en su sitio.
    pub fn nueva(mirada: (f32, f32)) -> Self {
        let (sy, cy) = (mirada.0 * 0.006).sin_cos();
        let (sp, cp) = (INCLINA.atan() + mirada.1 * 0.004).sin_cos();
        Camara {
            pos: [mirada.0 * 0.05, ALTURA, 0.],
            der: [cy, 0., -sy],
            arr: [-sy * sp, cp, -cy * sp],
            fre: [sy * cp, sp, cy * cp],
        }
    }

    pub fn base(&self) -> [f32; 9] {
        let (d, a, f) = (self.der, self.arr, self.fre);
        [d[0], d[1], d[2], a[0], a[1], a[2], f[0], f[1], f[2]]
    }

    /// De la pantalla (tangentes y distancia) al mundo.
    pub fn al_mundo(&self, x: f32, y: f32, prof: f32) -> V3 {
        std::array::from_fn(|i| {
            self.pos[i] + (self.der[i] * x + self.arr[i] * y + self.fre[i]) * prof
        })
    }

    /// Del mundo a la pantalla: tangentes y distancia. `None` si queda detrás o pegado a la cámara.
    pub fn a_pantalla(&self, p: V3) -> Option<V3> {
        let d: V3 = std::array::from_fn(|i| p[i] - self.pos[i]);
        let prof = punto(d, self.fre);
        (prof > 0.2).then(|| [punto(d, self.der) / prof, punto(d, self.arr) / prof, prof])
    }
}

/// De tangentes a coordenadas de recorte.
pub fn a_recorte(x: f32, y: f32, aspecto: f32) -> [f32; 2] {
    [x / TAN / aspecto, y / TAN]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let c = Camara::nueva((0.7, -0.4));
        let p = c.a_pantalla(c.al_mundo(0.21, -0.13, 9.5)).unwrap();
        for (a, b) in p.iter().zip([0.21, -0.13, 9.5]) {
            assert!((a - b).abs() < 1e-4, "{p:?}");
        }
        assert!(c.a_pantalla([0., 0., -3.]).is_none());
    }
}
