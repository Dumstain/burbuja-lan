//! La tabla de ruido de la que salen nubes, agua e irisado. La misma tabla vive en la gráfica (como textura) y aquí, para
//! que las boyas suban y bajen con la misma ola que se ve.

pub const LADO: usize = 256;

pub struct Ruido {
    /// RGBA, `LADO`×`LADO`.
    pub datos: Vec<u8>,
}

impl Ruido {
    pub fn nuevo() -> Self {
        // Es la serie de `web/escena.js`, redondeo de JavaScript incluido: con otra, el mar y las nubes serían otros.
        let mut s = 90210_i64;
        let datos = (0..LADO * LADO * 4)
            .map(|_| {
                s = (s as f64 * 1_103_515_245. + 12_345.) as i64 & 0x7fff_ffff;
                (s >> 16 & 255) as u8
            })
            .collect();
        Ruido { datos }
    }

    /// Lo mismo que `azar()` en los sombreadores.
    pub fn azar(&self, x: f64, y: f64) -> f32 {
        let (ix, iy) = (x.floor(), y.floor());
        let curva = |f: f64| (f * f * f * (f * (f * 6. - 15.) + 10.)) as f32;
        let (fx, fy) = (curva(x - ix), curva(y - iy));
        let en = |dx: i64, dy: i64| {
            let n = LADO as i64;
            let (a, b) = (
                (ix as i64 + dx).rem_euclid(n) as usize,
                (iy as i64 + dy).rem_euclid(n) as usize,
            );
            self.datos[(b * LADO + a) * 4] as f32 / 255.
        };
        let arriba = en(0, 0) * (1. - fx) + en(1, 0) * fx;
        let abajo = en(0, 1) * (1. - fx) + en(1, 1) * fx;
        arriba * (1. - fy) + abajo * fy
    }

    /// Las dos olas grandes de `altura()` en `mundo.frag`, alrededor de cero.
    pub fn oleaje(&self, x: f32, z: f32, t: f64) -> f32 {
        let (x, z) = (f64::from(x), f64::from(z));
        let grande = self.azar(x * 0.55 + t * 0.10, z * 0.55 + t * 0.16) - 0.5;
        let chica = self.azar(x * 1.35 - t * 0.22 + 40., z * 1.35 + t * 0.18 + 40.) - 0.5;
        grande * 0.56 + chica * 0.25
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn es_la_misma_tabla_que_la_pagina() {
        // Valores sacados de correr la serie de `web/escena.js` en Node.
        let r = Ruido::nuevo();
        assert_eq!(r.datos[..8], [192, 107, 73, 167, 79, 42, 12, 204]);
        assert_eq!(r.datos[r.datos.len() - 4..], [239, 8, 93, 16]);
        let suma = r
            .datos
            .iter()
            .fold(0u32, |h, v| h.wrapping_mul(31).wrapping_add(u32::from(*v)));
        assert_eq!(suma, 1_700_071_603);
    }

    #[test]
    fn es_continuo_y_da_la_vuelta() {
        let r = Ruido::nuevo();
        assert_eq!(r.azar(0., 0.), 192. / 255.);
        assert_eq!(r.azar(-255., 256.), r.azar(1., 0.));
        let (mut x, mut antes) = (-3., r.azar(-3., 0.4));
        while x < 3. {
            x += 0.01;
            let v = r.azar(x, 0.4);
            assert!((v - antes).abs() < 0.03, "brinco en {x}");
            antes = v;
        }
    }
}
