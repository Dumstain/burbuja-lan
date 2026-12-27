//! Reventar: la película se abre desde un punto, la orilla que se retira suelta gotas, caen con su peso y salpican.
//! Son pocas y con tope; todo sale de una semilla, así que dos corridas iguales dan las mismas gotas.
use std::f32::consts::PI;

use crate::camara::{Camara, a_recorte};
use crate::numeros::{Dado, V3, largo, punto};

/// Lo que tarda la película en desaparecer, en segundos.
pub const ROTURA: f32 = 0.26;
const GOTAS: usize = 72;
/// Contando las chiquitas que levanta cada salpicadura.
const TOPE_GOTAS: usize = 160;
const TOPE_ANILLOS: usize = 64;
const PESO: f32 = 8.5;
/// Números por vértice: x, y de recorte; u, v dentro de la pieza; tipo (0 gota, 1 anillo); fuerza.
pub const POR_VERTICE: usize = 6;

/// La película mientras se rompe.
#[derive(Clone, Copy)]
pub struct Rotura {
    pub edad: f32,
    /// De dónde empieza el agujero (dirección unitaria).
    pub desde: V3,
    /// Centro (en pantalla), radio y apertura que tenía al romperse.
    pub centro_y: f32,
    pub radio: f32,
    pub abierta: f32,
}

impl Rotura {
    /// Ángulo hasta el que ya no hay película.
    pub fn frente(&self) -> f32 {
        // Pasa de media vuelta para que también se vaya la orilla deshilachada.
        (self.edad / ROTURA).clamp(0., 1.) * PI * 1.18
    }
}

struct Gota {
    pos: V3,
    vel: V3,
    radio: f32,
    /// Segundos que faltan para que la orilla llegue a donde nace.
    espera: f32,
    /// Las que levanta una salpicadura ya no salpican.
    hija: bool,
}

struct Anillo {
    x: f32,
    z: f32,
    ancho: f32,
    edad: f32,
}

const VIDA_ANILLO: f32 = 0.9;

#[derive(Default)]
pub struct Gotas {
    gotas: Vec<Gota>,
    anillos: Vec<Anillo>,
}

impl Gotas {
    pub fn hay(&self) -> bool {
        !self.gotas.is_empty() || !self.anillos.is_empty()
    }

    pub fn limpiar(&mut self) {
        self.gotas.clear();
        self.anillos.clear();
    }

    /// Suelta las gotas de una esfera de centro `c` y radio `r` (en el mundo) que se abre desde la dirección `desde`.
    pub fn soltar(&mut self, dado: &mut Dado, c: V3, r: f32, desde: V3) {
        self.limpiar();
        for i in 0..GOTAS {
            // Reparto parejo sobre la esfera (espiral de Fibonacci) con un poco de desorden.
            let y = 1. - 2. * (i as f32 + dado.tirar()) / GOTAS as f32;
            let giro = i as f32 * 2.399_963 + dado.tirar() * 0.5;
            let plano = (1. - y * y).max(0.).sqrt();
            let dir = [giro.cos() * plano, y, giro.sin() * plano];
            let pos: V3 = std::array::from_fn(|k| c[k] + dir[k] * r);
            let azar = [dado.tirar(), dado.tirar(), dado.tirar(), dado.tirar()];
            if pos[1] < 0.12 {
                continue;
            }
            let cos = punto(dir, desde).clamp(-1., 1.);
            // La orilla se retira alejándose del agujero y se lleva las gotas por delante.
            let huye: V3 = std::array::from_fn(|k| dir[k] * cos - desde[k]);
            let m = largo(huye).max(1e-3);
            let (fuera, lado) = (0.5 + azar[0] * 1.1, 0.5 + azar[1] * 1.5);
            let mut vel: V3 = std::array::from_fn(|k| dir[k] * fuera + huye[k] / m * lado);
            vel[1] += 0.3 + azar[2] * 0.9;
            let radio = r * (0.0085 + 0.026 * azar[3].powi(3));
            self.gotas.push(Gota {
                pos,
                vel,
                radio,
                espera: cos.acos() / PI * ROTURA,
                hija: false,
            });
        }
    }

    /// Avanza y devuelve cuántas gotas tocaron el agua en este paso.
    pub fn paso(&mut self, dado: &mut Dado, dt: f32) -> usize {
        let mut hijas = Vec::new();
        let mut tocaron = 0;
        let anillos = &mut self.anillos;
        for a in anillos.iter_mut() {
            a.edad += dt;
        }
        anillos.retain(|a| a.edad < VIDA_ANILLO);
        self.gotas.retain_mut(|g| {
            if g.espera > 0. {
                g.espera -= dt;
                return true;
            }
            g.vel[1] -= PESO * dt;
            for k in 0..3 {
                g.pos[k] += g.vel[k] * dt;
            }
            if g.pos[1] > 0. {
                return true;
            }
            tocaron += usize::from(!g.hija);
            if anillos.len() < TOPE_ANILLOS && !g.hija {
                anillos.push(Anillo {
                    x: g.pos[0],
                    z: g.pos[2],
                    ancho: 0.10 + g.radio * 7.,
                    edad: 0.,
                });
            }
            if !g.hija {
                for _ in 0..3 {
                    let (a, b, c) = (dado.tirar(), dado.tirar(), dado.tirar());
                    let giro = a * PI * 2.;
                    hijas.push(Gota {
                        pos: [g.pos[0], 0.01, g.pos[2]],
                        vel: [giro.cos() * 0.5 * b, 0.9 + 1.3 * c, giro.sin() * 0.5 * b],
                        radio: g.radio * (0.30 + 0.25 * b),
                        espera: 0.,
                        hija: true,
                    });
                }
            }
            false
        });
        let caben = TOPE_GOTAS.saturating_sub(self.gotas.len());
        self.gotas.extend(hijas.into_iter().take(caben));
        tocaron
    }

    /// Triángulos listos para la gráfica.
    pub fn vertices(&self, camara: &Camara, aspecto: f32, salida: &mut Vec<f32>) {
        salida.clear();
        for a in &self.anillos {
            let v = a.edad / VIDA_ANILLO;
            let ancho = a.ancho * (0.35 + 1.65 * v.sqrt());
            let esquinas = [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].map(|(u, w)| {
                camara
                    .a_pantalla([a.x + u * ancho, 0., a.z + w * ancho])
                    .map(|p| (p, u, w))
            });
            if let [Some(a), Some(b), Some(c), Some(d)] = esquinas {
                pieza(
                    salida,
                    [a, b, c, d].map(|(p, u, w)| (a_recorte(p[0], p[1], aspecto), [u, w])),
                    1.,
                    1. - v,
                );
            }
        }
        for g in self.gotas.iter().filter(|g| g.espera <= 0.) {
            let Some([x, y, prof]) = camara.a_pantalla(g.pos) else {
                continue;
            };
            // Se alarga en la dirección en que cae.
            let adelante: V3 = std::array::from_fn(|k| g.pos[k] + g.vel[k] * 0.01);
            let Some([x2, y2, _]) = camara.a_pantalla(adelante) else {
                continue;
            };
            let (dx, dy) = (x2 - x, y2 - y);
            let l = dx.hypot(dy);
            let (dx, dy) = if l > 1e-6 { (dx / l, dy / l) } else { (0., 1.) };
            let estira = 1. + (largo(g.vel) * 0.07).min(0.6);
            let (rl, rt) = (g.radio / prof * estira, g.radio / prof / estira.sqrt());
            let esquinas =
                [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].map(|(u, w): (f32, f32)| {
                    let (px, py) = (dx * w * rl - dy * u * rt, dy * w * rl + dx * u * rt);
                    // (u, w) va en ejes de pantalla para que el brillo quede siempre arriba.
                    (
                        a_recorte(x + px, y + py, aspecto),
                        [dx * w - dy * u, dy * w + dx * u],
                    )
                });
            pieza(salida, esquinas, 0., 1.);
        }
    }
}

fn pieza(salida: &mut Vec<f32>, e: [([f32; 2], [f32; 2]); 4], tipo: f32, fuerza: f32) {
    for i in [0, 1, 2, 2, 1, 3] {
        let (p, u) = e[i];
        salida.extend_from_slice(&[p[0], p[1], u[0], u[1], tipo, fuerza]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CENTRO: V3 = [0., 1.48, 8.];
    const DESDE: V3 = [0.36, 0.80, -0.48];

    fn reventada(semilla: u64) -> (Gotas, Dado) {
        let mut g = Gotas::default();
        let mut dado = Dado::nuevo(semilla);
        g.soltar(&mut dado, CENTRO, 2.4, DESDE);
        (g, dado)
    }

    #[test]
    fn caen_salpican_y_se_acaban() {
        let (mut g, mut dado) = reventada(1);
        assert!(g.gotas.len() > 30 && g.gotas.len() <= GOTAS);
        assert!(
            g.gotas.iter().all(|g| g.pos[1] > 0.),
            "ninguna nace bajo el agua"
        );
        let (mut tocaron, mut cuadros) = (0, 0);
        while g.hay() {
            tocaron += g.paso(&mut dado, 1. / 60.);
            cuadros += 1;
            assert!(cuadros < 60 * 4, "a los cuatro segundos ya no queda nada");
            assert!(g.gotas.len() <= TOPE_GOTAS && g.anillos.len() <= TOPE_ANILLOS);
            assert!(g.gotas.iter().all(|g| g.pos[1] > 0. || g.espera > 0.));
        }
        assert!(
            tocaron > 30,
            "cada gota grande toca el agua una vez: {tocaron}"
        );
    }

    #[test]
    fn la_misma_semilla_da_las_mismas_gotas() {
        let camara = Camara::nueva((0., 0.));
        let correr = |semilla| {
            let (mut g, mut dado) = reventada(semilla);
            for _ in 0..40 {
                g.paso(&mut dado, 1. / 60.);
            }
            let mut v = Vec::new();
            g.vertices(&camara, 1.5, &mut v);
            v
        };
        let a = correr(7);
        assert!(
            !a.is_empty() && a.len() % (POR_VERTICE * 6) == 0 && a.iter().all(|v| v.is_finite())
        );
        assert_eq!(a, correr(7));
        assert_ne!(a, correr(8));
    }

    #[test]
    fn el_agujero_recorre_toda_la_esfera() {
        let r = |edad| {
            Rotura {
                edad,
                desde: DESDE,
                centro_y: 0.,
                radio: 0.3,
                abierta: 1.,
            }
            .frente()
        };
        assert_eq!(r(0.), 0.);
        // Media vuelta más lo que se deshilacha la orilla en `esfera.frag` (0.30) y su suavizado (0.06).
        assert!(r(ROTURA) > PI + 0.36);
        assert_eq!(r(9.), r(ROTURA));
    }
}
