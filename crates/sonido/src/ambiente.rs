//! El mar que se oye de fondo. Se hace al vuelo en el hilo de audio: no reserva memoria ni se repite.
use crate::{
    filtros::{Azar, Filtro, de_db, rampa},
    instrumento::{COPA, Seno},
    lugar::Lugar,
    recetas::{BURBUJAS, COLCHON, ESCALA},
};
use std::f32::consts::TAU;

/// Dónde estamos: de día (`noche` 0) o de noche (1), arriba (`hondo` 0) o debajo del agua (1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambiente {
    pub noche: f32,
    pub hondo: f32,
}

/// Lo que tarda en entrar y en salir, en segundos.
const ENTRA: f32 = 3.0;
pub(crate) const SALE: f32 = 1.0;
/// Decibeles que lleva cada sitio a -40 LUFS.
const DIA_DB: f32 = -3.0;
const NOCHE_DB: f32 = 0.0;
const HONDO_DB: f32 = 5.6;
/// Cada cuántas muestras se mueven los filtros.
const PASO: usize = 64;
/// Hasta dónde llegan los agudos: arriba, los del cuarto de al lado; debajo del agua, casi nada.
const LEJOS: f32 = 5_500.0;
const HONDO: f32 = 560.0;
const CRISTALES: usize = 3;
const GOTITAS: usize = 5;

/// Una ola que sube, rompe y se retira. La siguiente es otra: cambian su largo y su tamaño.
struct Ola {
    parte: f32,
    paso: f32,
    alto: f32,
}

impl Ola {
    fn altura(&self) -> f32 {
        const CRESTA: f32 = 0.4;
        let e = if self.parte < CRESTA {
            rampa(self.parte, CRESTA)
        } else {
            rampa(1.0 - self.parte, 1.0 - CRESTA).powf(1.4)
        };
        e * self.alto
    }

    fn avanza(&mut self, segundos: f32, noche: f32, azar: &mut Azar) {
        self.parte += self.paso * segundos;
        if self.parte >= 1.0 {
            self.parte = 0.0;
            let dura = azar.entre(7.0, 11.0) + noche * azar.entre(4.0, 7.0);
            self.paso = 1.0 / dura;
            self.alto = azar.entre(0.7, 1.0);
        }
    }
}

/// Un vidrio lejano.
struct Cristal {
    modos: [Seno; 5],
    edad: u32,
    vive: u32,
}

/// Una burbuja que sube, para debajo del agua.
#[derive(Clone, Copy, Default)]
struct Gotita {
    hz: f32,
    fase: f32,
    edad: f32,
    dura: f32,
    fuerza: f32,
    lado: f32,
}

/// Los filtros de un lado.
#[derive(Clone, Copy, Default)]
struct Lado {
    ola: Filtro,
    retumbo: Filtro,
    espuma: Filtro,
    brisa: Filtro,
    zumbido: Filtro,
    agua: [Filtro; 2],
    // Cuánto suena cada cosa ahora, y cuánto cambia en cada muestra.
    fuerza: [f32; 4],
    cambia: [f32; 4],
}

pub(crate) struct Mar {
    f: f32,
    /// El ruido trae más fuerza por debajo del filtro cuantas menos muestras hay.
    ruido: f32,
    azar: Azar,
    meta: Ambiente,
    ahora: Ambiente,
    quiere: bool,
    /// De 0 (callado) a 1 (entero).
    presente: f32,
    /// En `f64`: con `f32` se queda parado a las pocas horas.
    reloj: f64,
    cuenta: usize,
    olas: [Ola; 2],
    lados: [Lado; 2],
    colchon: [[Seno; 2]; 4],
    pesos: [f32; 4],
    /// Iguala lo que se oye en cada sitio.
    nivel: f32,
    cristales: [Cristal; CRISTALES],
    /// Segundos para el siguiente cristal y para la siguiente burbuja.
    falta_cristal: f32,
    falta_gotita: f32,
    /// La segunda nota de una pareja, si le toca.
    pareja: Option<f32>,
    gotitas: [Gotita; GOTITAS],
    lugar: Lugar,
}

impl Mar {
    pub(crate) fn nuevo(frecuencia: u32, semilla: u32) -> Mar {
        let f = frecuencia.clamp(8_000, 384_000) as f32;
        let mut azar = Azar::nuevo(semilla);
        let olas = [0.15, 0.55].map(|parte| Ola {
            parte,
            paso: 1.0 / azar.entre(7.0, 11.0),
            alto: azar.entre(0.7, 1.0),
        });
        let nada = || Seno::nuevo(440.0, 0.0, 1.0, 0.0, f);
        Mar {
            f,
            ruido: (f / 48_000.0).sqrt(),
            olas,
            falta_cristal: azar.entre(3.0, 8.0),
            falta_gotita: 0.5,
            meta: Ambiente::default(),
            ahora: Ambiente::default(),
            quiere: false,
            presente: 0.0,
            reloj: 0.0,
            cuenta: 0,
            lados: [Lado::default(); 2],
            // Dos senos casi iguales por nota: el vaivén sale solo.
            colchon: COLCHON.map(|hz| {
                [-0.5f32, 0.5].map(|lado| {
                    let aparte = lado * azar.entre(0.03, 0.09);
                    Seno::nuevo(hz + aparte, 1.0, 1e9, lado, f)
                })
            }),
            pesos: [0.0; 4],
            nivel: 1.0,
            cristales: std::array::from_fn(|_| Cristal {
                modos: std::array::from_fn(|_| nada()),
                edad: 0,
                vive: 0,
            }),
            pareja: None,
            gotitas: [Gotita::default(); GOTITAS],
            lugar: Lugar::nuevo(f),
            azar,
        }
    }

    /// `None` lo apaga despacio.
    pub(crate) fn poner(&mut self, donde: Option<Ambiente>) {
        self.quiere = donde.is_some();
        if let Some(a) = donde {
            self.meta = Ambiente {
                noche: a.noche.clamp(0.0, 1.0),
                hondo: a.hondo.clamp(0.0, 1.0),
            };
            if self.presente == 0.0 {
                self.ahora = self.meta;
                self.cuenta = 0;
            }
        }
    }

    /// Suma el mar a lo que ya hay en `datos`.
    pub(crate) fn sumar(&mut self, datos: &mut [[f32; 2]]) {
        if !self.quiere && self.presente == 0.0 {
            return;
        }
        for m in datos {
            if self.cuenta == 0 {
                self.mover();
                self.cuenta = PASO;
            }
            self.cuenta -= 1;
            let paso = if self.quiere {
                1.0 / (ENTRA * self.f)
            } else {
                -1.0 / (SALE * self.f)
            };
            self.presente = (self.presente + paso).clamp(0.0, 1.0);
            let k = self.presente * self.presente * (3.0 - 2.0 * self.presente);
            let v = self.muestra();
            m[0] += v[0] * k;
            m[1] += v[1] * k;
        }
    }

    /// Lo que cambia despacio: olas, brisa, filtros y quién suena después.
    fn mover(&mut self) {
        let t = PASO as f32 / self.f;
        self.reloj += f64::from(t);
        for (ahora, meta) in [
            (&mut self.ahora.noche, self.meta.noche),
            (&mut self.ahora.hondo, self.meta.hondo),
        ] {
            *ahora += (meta - *ahora) * (t / 0.8).min(1.0);
        }
        let Ambiente { noche, hondo } = self.ahora;
        let vaiven = |periodo: f64, desde: f64| {
            let vuelta = (self.reloj / periodo + desde).fract() as f32;
            0.5 + 0.5 * (TAU * vuelta).sin()
        };
        let brisa = [vaiven(13.0, 0.0), vaiven(17.0, 0.3)];
        let pesos = [19.0, 23.0, 29.0, 31.0].map(|p| vaiven(p, p * 0.13));
        for (peso, (v, fuerza)) in self
            .pesos
            .iter_mut()
            .zip(pesos.into_iter().zip([0.0014, 0.0013, 0.0015, 0.0012]))
        {
            *peso = fuerza * (0.35 + 0.65 * v) * noche.max(0.5 * hondo);
        }
        self.nivel = de_db(DIA_DB + (NOCHE_DB - DIA_DB) * noche + (HONDO_DB - DIA_DB) * hondo);
        for ola in &mut self.olas {
            ola.avanza(t, noche, &mut self.azar);
        }
        let olas = [0, 1].map(|i| self.olas[i].altura());
        for (i, l) in self.lados.iter_mut().enumerate() {
            // La ola de un lado también se oye del otro.
            let ola = 0.65 * olas[i] + 0.35 * olas[1 - i];
            l.ola
                .mover((300.0 + 620.0 * ola) * (1.0 - 0.45 * noche), 0.5, self.f);
            l.retumbo.mover(150.0, 0.6, self.f);
            l.espuma.mover(1_900.0 + 900.0 * ola, 0.5, self.f);
            l.brisa.mover(520.0 + 560.0 * brisa[i], 0.7, self.f);
            l.zumbido.mover(118.0, 1.4, self.f);
            for (filtro, q) in l.agua.iter_mut().zip([0.55, 1.0]) {
                filtro.mover(LEJOS * (HONDO / LEJOS).powf(hondo), q, self.f);
            }
            let arriba = 1.0 - 0.5 * hondo;
            let metas = [
                (0.013 + 0.040 * ola) * arriba * (1.0 + 0.25 * noche),
                0.020 * (1.0 + 0.6 * noche),
                0.0095 * ola * ola * (1.0 - 0.75 * noche) * arriba,
                0.0075 * brisa[i] * (1.0 - 0.6 * noche) * arriba,
            ];
            for (cambia, (fuerza, meta)) in l.cambia.iter_mut().zip(l.fuerza.iter().zip(metas)) {
                *cambia = (meta - fuerza) / PASO as f32;
            }
        }
        self.falta_cristal -= t;
        if self.falta_cristal <= 0.0 {
            self.cristal(noche, hondo);
        }
        self.falta_gotita -= t;
        if self.falta_gotita <= 0.0 {
            self.falta_gotita = self.azar.entre(0.25, 2.2);
            if hondo > 0.05 {
                self.gotita(hondo);
            }
        }
    }

    /// Una nota lejana; a veces trae pareja.
    fn cristal(&mut self, noche: f32, hondo: f32) {
        // De noche, una octava más abajo.
        let octava = if self.azar.entre(0.0, 1.0) < noche {
            0.5
        } else {
            1.0
        };
        let hz = match self.pareja.take() {
            // La vecina de dos pasos más arriba.
            Some(hz) => hz,
            None => {
                let cual = self.azar.entre(0.0, 5.99) as usize;
                if self.azar.ruido() > 0.1 {
                    self.pareja = Some(ESCALA[cual + 2] * octava);
                }
                ESCALA[cual] * octava
            }
        };
        self.falta_cristal = if self.pareja.is_some() {
            self.azar.entre(0.28, 0.7)
        } else {
            self.azar.entre(9.0, 20.0) + noche * self.azar.entre(5.0, 10.0)
        };
        let Some(libre) = self.cristales.iter_mut().find(|c| c.edad >= c.vive) else {
            return;
        };
        let lado = self.azar.entre(-0.7, 0.7);
        let fuerza =
            0.0125 * self.azar.entre(0.6, 1.0) * (659.0 / hz).powf(0.3) * (1.0 - 0.5 * hondo);
        let dura = 0.62 + 0.4 * noche;
        for (i, seno) in libre.modos.iter_mut().enumerate() {
            let (multiplo, peso, resta) = COPA[[0, 0, 1, 3, 4][i]];
            // El primero va doble y casi igual, para que se bata.
            let aparte = if i == 1 { 0.9 } else { 0.0 };
            let peso = if i == 1 {
                0.4
            } else {
                peso * de_db(-7.0 * i as f32 / 4.0)
            };
            let abre = lado + [-0.3, 0.3, -0.5, 0.5, 0.0][i];
            *seno = Seno::nuevo(
                hz * multiplo + aparte,
                fuerza * peso,
                dura * resta,
                abre,
                self.f,
            );
        }
        libre.edad = 0;
        libre.vive = (dura * 9.0 * self.f) as u32;
    }

    fn gotita(&mut self, hondo: f32) {
        let hz = BURBUJAS[self.azar.entre(0.0, BURBUJAS.len() as f32 - 1.01) as usize];
        let nueva = Gotita {
            hz,
            fase: 0.0,
            edad: 0.0,
            dura: 20.0 / hz + 0.02,
            fuerza: 0.011 * hondo * self.azar.entre(0.35, 1.0) * (500.0 / hz).sqrt(),
            lado: self.azar.entre(-0.8, 0.8),
        };
        if let Some(libre) = self.gotitas.iter_mut().find(|g| g.fuerza == 0.0) {
            *libre = nueva;
        }
    }

    #[inline(always)]
    fn muestra(&mut self) -> [f32; 2] {
        let junto = self.azar.ruido() * 0.72 * self.ruido;
        let hondo = self.ahora.hondo;
        let mut lejos = [0.0f32; 2];
        for c in &mut self.cristales {
            if c.edad < c.vive {
                let sube = (c.edad as f32 / (0.006 * self.f)).min(1.0);
                c.edad += 1;
                for seno in &mut c.modos {
                    let v = seno.sigue() * sube;
                    lejos[0] += v * seno.reparto[0];
                    lejos[1] += v * seno.reparto[1];
                }
            }
        }
        let mut suelto = [0.0f32; 2];
        for g in self.gotitas.iter_mut().filter(|g| g.fuerza > 0.0) {
            let e = g.fuerza * (g.edad / 0.004).min(1.0) * (-g.edad / g.dura).exp();
            let v = e * g.fase.sin();
            suelto[0] += v * (1.0 - g.lado);
            suelto[1] += v * (1.0 + g.lado);
            let hz = g.hz * (1.0 - 0.3 * (-g.edad / (g.dura * 0.8)).exp());
            g.fase = (g.fase + TAU * hz / self.f) % TAU;
            g.edad += 1.0 / self.f;
            if g.edad > g.dura * 9.0 {
                g.fuerza = 0.0;
            }
        }
        let mut calido = [0.0f32; 2];
        if self.pesos[0] > 1e-6 {
            for (par, peso) in self.colchon.iter_mut().zip(self.pesos) {
                for seno in par {
                    let v = seno.sigue() * peso;
                    calido[0] += v * seno.reparto[0];
                    calido[1] += v * seno.reparto[1];
                }
            }
        }
        let eco = self
            .lugar
            .paso([lejos[0] + suelto[0] * 0.5, lejos[1] + suelto[1] * 0.5]);
        let mut sale = [0.0; 2];
        for (i, l) in self.lados.iter_mut().enumerate() {
            let x = junto + 0.69 * self.azar.ruido() * self.ruido;
            for (fuerza, cambia) in l.fuerza.iter_mut().zip(l.cambia) {
                *fuerza += cambia;
            }
            let mut v = l.ola.banda(x) * l.fuerza[0]
                + l.retumbo.bajos(x) * l.fuerza[1]
                + l.espuma.banda(x) * l.fuerza[2]
                + l.brisa.banda(x) * l.fuerza[3]
                + lejos[i] * 0.25
                + eco[i] * 0.8;
            if hondo > 1e-3 {
                v += l.zumbido.banda(x) * 0.05 * hondo;
            }
            v = l.agua.iter_mut().fold(v, |v, agua| agua.bajos(v));
            sale[i] = (v + calido[i] + suelto[i]) * self.nivel;
        }
        sale
    }
}
