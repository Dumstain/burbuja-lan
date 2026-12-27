//! Curvas de tirón mínimo: la velocidad y la aceleración empiezan y acaban sin golpe.

/// De 0 a 1 mientras `x` va de 0 a 1.
pub fn suave(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * x * (10. + x * (6. * x - 15.))
}

/// De 0 a 1 mientras `t` va de `a` a `b`.
pub fn tramo(t: f64, a: f64, b: f64) -> f64 {
    suave((t - a) / (b - a).max(1e-9))
}

/// Una curva que pasa por varios puntos sin detenerse en los de en medio: en cada uno lleva la velocidad que piden los tramos
/// de los dos lados. Antes del primero y después del último se queda quieta.
pub struct Curva {
    puntos: Vec<(f64, f64)>,
    velocidad: Vec<f64>,
}

impl Curva {
    /// `(segundo, valor)`, con los segundos en orden.
    pub fn nueva(puntos: Vec<(f64, f64)>) -> Self {
        let pendiente = |i: usize| {
            let ((t0, v0), (t1, v1)) = (puntos[i], puntos[i + 1]);
            ((v1 - v0) / (t1 - t0), t1 - t0)
        };
        let velocidad = (0..puntos.len())
            .map(|i| {
                if i == 0 || i + 1 == puntos.len() {
                    return 0.;
                }
                let ((a, ta), (b, tb)) = (pendiente(i - 1), pendiente(i));
                // La media armónica nunca pasa del doble de la menor: así no se sale de los puntos y vuelve.
                if a * b <= 0. {
                    0.
                } else {
                    let (p, q) = (2. * tb + ta, tb + 2. * ta);
                    (p + q) / (p / a + q / b)
                }
            })
            .collect();
        Curva { puntos, velocidad }
    }

    pub fn en(&self, t: f64) -> f64 {
        let i = self.puntos.partition_point(|p| p.0 <= t);
        let (Some(&(t0, v0)), Some(&(t1, v1))) =
            (self.puntos.get(i.wrapping_sub(1)), self.puntos.get(i))
        else {
            let orilla = if i == 0 {
                self.puntos.first()
            } else {
                self.puntos.last()
            };
            return orilla.map_or(0., |p| p.1);
        };
        // La quíntica de tirón mínimo con esas velocidades y sin aceleración en los extremos.
        let dura = t1 - t0;
        let x = (t - t0) / dura;
        let (a, b) = (self.velocidad[i - 1] * dura, self.velocidad[i] * dura);
        let d = v1 - v0;
        let c3 = 10. * d - 6. * a - 4. * b;
        let c4 = -15. * d + 8. * a + 7. * b;
        let c5 = 6. * d - 3. * a - 3. * b;
        v0 + x * (a + x * x * (c3 + x * (c4 + x * c5)))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pasa_por_los_puntos_sin_salirse_ni_parar() {
        let puntos = vec![(0., 1.), (2., 3.), (3., 6.), (5., 6.5), (6., 2.)];
        let c = Curva::nueva(puntos.clone());
        for (t, v) in &puntos {
            assert!((c.en(*t) - v).abs() < 1e-9);
        }
        assert_eq!((c.en(-4.), c.en(60.)), (1., 2.));
        const H: f64 = 1e-3;
        let vel = |t: f64| (c.en(t + H) - c.en(t - H)) / (2. * H);
        // No se detiene en un punto de paso, sí donde da la vuelta.
        assert!(vel(2.) > 0.5 && vel(5.).abs() < 0.02);
        for n in 1..5990 {
            let t = n as f64 * H;
            // Ni saltos de velocidad ni valores fuera de lo pedido.
            assert!((vel(t + H) - vel(t)).abs() < 0.05, "tirón en {t}");
            assert!((0.99..=6.51).contains(&c.en(t)), "{t}: {}", c.en(t));
        }
    }

    #[test]
    fn el_tramo_no_se_sale() {
        assert_eq!((tramo(-1., 0., 2.), tramo(9., 0., 2.)), (0., 1.));
        assert!((tramo(1., 0., 2.) - 0.5).abs() < 1e-12);
    }
}
