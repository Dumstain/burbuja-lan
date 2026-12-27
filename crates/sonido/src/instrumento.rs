//! De qué está hecho cada sonido: vidrio, agua, aire y una membrana que se tensa.
use crate::{
    filtros::{Azar, Filtro, de_db, rampa, sonoridad},
    lugar::Lugar,
};
use std::f32::consts::{PI, TAU};

/// (múltiplo de la nota, fuerza, cuánto dura comparado con la nota)
type Modos = [(f32, f32, f32); 8];
/// Una copa: redonda, casi afinada abajo y de vidrio arriba. Para lo que avisa.
pub(crate) const COPA: &Modos = &[
    (1.0, 1.0, 1.0),
    (2.004, 0.24, 0.72),
    (3.012, 0.09, 0.55),
    (4.24, 0.24, 0.42),
    (5.39, 0.14, 0.33),
    (6.66, 0.13, 0.27),
    (9.38, 0.09, 0.2),
    (12.2, 0.05, 0.14),
];
/// Una barrita: los modos de una barra suelta, que no son múltiplos enteros. Para lo que se toca.
pub(crate) const BARRA: &Modos = &[
    (1.0, 1.0, 1.0),
    (2.01, 0.06, 0.6),
    (2.756, 0.30, 0.5),
    (4.1, 0.05, 0.38),
    (5.404, 0.20, 0.3),
    (7.2, 0.06, 0.24),
    (8.933, 0.10, 0.2),
    (13.34, 0.04, 0.13),
];

/// Cada cuántas muestras se mueve un filtro que viaja: menos de medio milisegundo.
const PASO: usize = 16;

/// Un golpe a un vidrio.
#[derive(Clone, Copy)]
pub(crate) struct Golpe {
    pub cuando: f32,
    pub hz: f32,
    pub fuerza: f32,
    /// Segundos en que la nota baja a un tercio.
    pub dura: f32,
    /// Qué tan blando es el mazo: cuánto toca al vidrio, en periodos de la nota. De 0.08 (uña) a 0.6 (fieltro).
    pub mazo: f32,
    pub lado: f32,
    /// De 0 (aquí) a 1 (al fondo del lugar: solo llega su eco).
    pub lejos: f32,
}

/// Cuándo, qué nota, qué tan fuerte y cuánto dura; lo demás se ajusta después.
pub(crate) fn golpe(cuando: f32, hz: f32, fuerza: f32, dura: f32) -> Golpe {
    Golpe {
        cuando,
        hz,
        fuerza,
        dura,
        mazo: 0.3,
        lado: 0.0,
        lejos: 0.0,
    }
}

impl Golpe {
    pub(crate) fn mazo(self, mazo: f32) -> Golpe {
        Golpe { mazo, ..self }
    }
    pub(crate) fn lado(self, lado: f32) -> Golpe {
        Golpe { lado, ..self }
    }
    pub(crate) fn lejos(self, lejos: f32) -> Golpe {
        Golpe { lejos, ..self }
    }
}

/// Aire que pasa: ruido con una banda que viaja de una frecuencia a otra.
#[derive(Clone, Copy)]
pub(crate) struct Soplo {
    pub cuando: f32,
    pub dura: f32,
    pub viaje: (f32, f32),
    pub fuerza: f32,
    pub q: f32,
    /// En qué parte de su vida sopla más.
    pub cima: f32,
}

/// Un seno que se apaga, girando un número complejo: sale barato y no se desafina.
pub(crate) struct Seno {
    c: f64,
    s: f64,
    giro: (f64, f64),
    pub reparto: [f32; 2],
}

impl Seno {
    pub(crate) fn nuevo(hz: f32, fuerza: f32, dura: f32, lado: f32, f: f32) -> Seno {
        let paso = f64::from(TAU * hz / f);
        let baja = (-1.0 / f64::from(dura * f)).exp();
        Seno {
            c: f64::from(fuerza),
            s: 0.0,
            giro: (paso.cos() * baja, paso.sin() * baja),
            reparto: lados(lado),
        }
    }

    #[inline(always)]
    pub(crate) fn sigue(&mut self) -> f32 {
        let v = self.s as f32;
        let (gc, gs) = self.giro;
        (self.c, self.s) = (self.c * gc - self.s * gs, self.c * gs + self.s * gc);
        v
    }
}

pub(crate) struct Lienzo {
    pub f: f32,
    pub azar: Azar,
    /// Cuánto se corren las alturas en esta variante.
    pub afina: f32,
    seco: Vec<[f32; 2]>,
    /// Lo que se manda al lugar.
    envio: Vec<[f32; 2]>,
}

/// Reparte entre los dos lados sin cambiar la fuerza total.
fn lados(lado: f32) -> [f32; 2] {
    let a = (lado.clamp(-1.0, 1.0) + 1.0) * PI / 4.0;
    [a.cos() * 1.414, a.sin() * 1.414]
}

/// Un pulso de medio seno enciende menos lo que vibra más rápido que él.
fn enciende(hz: f32, contacto: f32) -> f32 {
    let x = 2.0 * hz * contacto;
    let puro = if (x - 1.0).abs() < 0.01 {
        PI / 4.0
    } else {
        ((PI * x / 2.0).cos() / (1.0 - x * x)).abs()
    };
    // Un mazo de verdad no es perfecto: nunca apaga un modo del todo.
    puro.max(0.3 / (1.0 + x * x))
}

impl Lienzo {
    pub(crate) fn nuevo(segundos: f32, f: f32, semilla: u32, cents: f32) -> Lienzo {
        let n = (segundos * f) as usize;
        Lienzo {
            f,
            azar: Azar::nuevo(semilla),
            afina: 2f32.powf(cents / 1200.0),
            seco: vec![[0.0; 2]; n],
            envio: vec![[0.0; 2]; n],
        }
    }

    fn indice(&self, segundos: f32) -> usize {
        ((segundos.max(0.0) * self.f) as usize).min(self.seco.len())
    }

    fn poner(&mut self, i: usize, v: [f32; 2], lejos: f32) {
        for lado in 0..2 {
            self.seco[i][lado] += v[lado] * (1.0 - lejos);
            self.envio[i][lado] += v[lado];
        }
    }

    /// Un vidrio golpeado: cada modo es un par de senos casi iguales que se baten, y se apaga antes cuanto más agudo.
    pub(crate) fn vidrio(&mut self, modos: &Modos, g: Golpe) {
        let hz = g.hz * self.afina;
        let contacto = g.mazo / hz;
        let de_nota = enciende(hz, contacto);
        let subida = (contacto * 1.6).max(0.0014);
        for (i, &(multiplo, peso, dura)) in modos.iter().enumerate() {
            let modo = hz * multiplo;
            if modo > 15_000.0_f32.min(self.f * 0.45) {
                continue;
            }
            let peso = g.fuerza * peso * enciende(modo, contacto) / de_nota
                * self.azar.entre(0.88, 1.12)
                * de_db(-0.0002 * modo);
            let dura = g.dura * dura * self.azar.entre(0.92, 1.08);
            // Los gemelos se separan entre medio hercio y dos: el batido lento del cristal.
            let aparte = self.azar.entre(0.35, 0.7) + modo * 0.00012;
            // El gemelo fuerte se queda cerca de su sitio y el débil se va lejos: ancho, pero sin cargarse a un lado.
            let abre = if i % 2 == 0 { 1.0 } else { -1.0 };
            let gemelos = [
                Seno::nuevo(
                    modo - aparte,
                    peso * 0.68,
                    dura,
                    g.lado - abre * 0.22,
                    self.f,
                ),
                Seno::nuevo(
                    modo + aparte,
                    peso * 0.32,
                    dura * 0.94,
                    g.lado + abre * 0.8,
                    self.f,
                ),
            ];
            // Hasta que queda 100 dB por debajo de un golpe entero.
            let largo = dura * (peso.max(1e-6) * 1e5).ln().max(0.0);
            self.pareja(g, gemelos, subida, largo);
        }
        self.contacto(g, hz);
    }

    fn pareja(&mut self, g: Golpe, mut gemelos: [Seno; 2], subida: f32, largo: f32) {
        let (desde, hasta) = (self.indice(g.cuando), self.indice(g.cuando + largo));
        let sube = (subida * self.f) as usize;
        let cerca = 1.0 - g.lejos;
        let pares = self.seco[desde..hasta]
            .iter_mut()
            .zip(&mut self.envio[desde..hasta]);
        for (i, (seco, envio)) in pares.enumerate() {
            let [a, b] = [gemelos[0].sigue(), gemelos[1].sigue()];
            let k = if i < sube {
                rampa(i as f32, sube as f32)
            } else {
                1.0
            };
            for lado in 0..2 {
                let v = (a * gemelos[0].reparto[lado] + b * gemelos[1].reparto[lado]) * k;
                seco[lado] += v * cerca;
                envio[lado] += v;
            }
        }
    }

    /// Los primeros milisegundos del golpe: el roce, no la nota.
    fn contacto(&mut self, g: Golpe, hz: f32) {
        let desde = self.indice(g.cuando);
        let dura = self.azar.entre(0.003, 0.0055);
        let n = self.indice(g.cuando + dura * 3.0) - desde;
        let duro = (1.0 - g.mazo * 1.4).clamp(0.15, 1.0);
        let centro = (hz * 3.4).clamp(1_800.0, 5_200.0) * self.azar.entre(0.85, 1.15);
        let mut filtros = [Filtro::nuevo(centro, 0.8, self.f); 2];
        let mut tapa = [Filtro::nuevo(8_000.0, 0.7, self.f); 2];
        let fuerza = g.fuerza * 0.3 * duro * (self.f / 48_000.0).sqrt();
        let reparto = lados(g.lado);
        for i in 0..n {
            let t = i as f32 / self.f;
            let e = rampa(t, 0.0008) * (-t / (dura * 0.45)).exp() * rampa((n - i) as f32, 48.0);
            let junto = self.azar.ruido();
            let v = [0, 1].map(|l| {
                let x = 0.8 * junto + 0.6 * self.azar.ruido();
                tapa[l].bajos(filtros[l].banda(x)) * e * fuerza * reparto[l]
            });
            self.poner(desde + i, v, g.lejos);
        }
    }

    /// Una burbuja que resuena: sube de tono mientras se apaga. `sube` es de cuánto más abajo viene.
    pub(crate) fn burbuja(&mut self, g: Golpe, sube: f32) {
        let hz = g.hz * self.afina;
        let desde = self.indice(g.cuando);
        let largo = (self.seco.len() - desde).min((g.dura * self.f * 11.0) as usize);
        let reparto = [lados(g.lado - 0.12), lados(g.lado + 0.12)];
        let (mut fase, mut otra) = (0.0f32, 0.0f32);
        for i in 0..largo {
            let t = i as f32 / self.f;
            let e = g.fuerza * rampa(t, 0.0025) * (-t / g.dura).exp();
            let ahora = hz * (1.0 - sube * (-t / (g.dura * 0.75)).exp());
            // El doble de la nota, muy bajito, para que se encuentre en bocinas chicas.
            let (a, b) = (fase.sin(), 0.09 * (2.0 * otra).sin() * (-t / g.dura).exp());
            let v = [0, 1].map(|l| e * (a * reparto[0][l] + b * reparto[1][l]));
            self.poner(desde + i, v, g.lejos);
            fase = (fase + TAU * ahora / self.f) % TAU;
            otra = (otra + TAU * ahora * 1.0015 / self.f) % TAU;
        }
    }

    /// Una gota: el chasquido del impacto, la burbuja que deja y otra más chica detrás.
    pub(crate) fn gota(&mut self, g: Golpe) {
        let impacto = golpe(g.cuando, g.hz, g.fuerza * 0.5, g.dura)
            .mazo(0.2)
            .lado(g.lado);
        self.contacto(impacto, g.hz);
        let cae = g.cuando + 0.006;
        self.burbuja(Golpe { cuando: cae, ..g }, 0.3);
        let segunda = Golpe {
            cuando: cae + self.azar.entre(0.034, 0.055),
            hz: g.hz * 1.5,
            fuerza: g.fuerza * 0.26,
            dura: g.dura * 0.55,
            lado: g.lado + self.azar.entre(-0.35, 0.35),
            ..g
        };
        self.burbuja(segunda, 0.22);
    }

    /// Muchas burbujas sueltas, cada vez más separadas, en las notas dadas.
    pub(crate) fn estela(
        &mut self,
        cuando: f32,
        dura: f32,
        notas: &[f32],
        cuantas: u32,
        fuerza: f32,
    ) {
        for i in 0..cuantas {
            let parte = (i as f32 + self.azar.entre(0.0, 0.8)) / cuantas as f32;
            let cual = self.azar.entre(0.0, notas.len() as f32 - 0.01) as usize;
            let hz = notas[cual];
            let fuerza =
                fuerza * self.azar.entre(0.35, 1.0) * (1.0 - 0.7 * parte) * (500.0 / hz).sqrt();
            let g = golpe(
                cuando + dura * parte.powf(1.5),
                hz,
                fuerza,
                14.0 / hz + 0.012,
            )
            .lado(self.azar.entre(-0.8, 0.8));
            let sube = self.azar.entre(0.15, 0.35);
            self.burbuja(g, sube);
        }
    }

    pub(crate) fn aire(&mut self, s: Soplo) {
        let (desde, hasta) = (self.indice(s.cuando), self.indice(s.cuando + s.dura));
        let mut banda = [Filtro::default(); 2];
        let mut suave = [Filtro::default(); 2];
        let fuerza = s.fuerza * (self.f / 48_000.0).sqrt();
        let (de, a) = s.viaje;
        for i in desde..hasta {
            let parte = (i - desde) as f32 / (hasta - desde) as f32;
            let viaje = rampa(parte, 1.0);
            let hz = de * (a / de).powf(viaje);
            let e = if parte < s.cima {
                rampa(parte, s.cima)
            } else {
                rampa(1.0 - parte, 1.0 - s.cima).powf(1.5)
            };
            let junto = self.azar.ruido();
            let v = [0, 1].map(|l| {
                // Cada lado abre un poco antes o después, como cuando el aire cruza de verdad.
                if (i - desde) % PASO == 0 {
                    let hz = hz * if l == 0 { 0.93 } else { 1.07 };
                    banda[l].mover(hz, s.q, self.f);
                    suave[l].mover((hz * 1.8).min(9_000.0), 0.7, self.f);
                }
                let x = 0.62 * junto + 0.78 * self.azar.ruido();
                suave[l].bajos(banda[l].banda(x)) * e * fuerza
            });
            self.poner(i, v, 0.0);
        }
    }

    /// Una membrana mojada que se tensa: sube de tono, tiembla cada vez más rápido y se suelta al final.
    pub(crate) fn membrana(&mut self, cuando: f32, dura: f32, de: f32, a: f32, fuerza: f32) {
        let (desde, hasta) = (self.indice(cuando), self.indice(cuando + dura + 0.05));
        // Los modos de un tambor redondo, cada uno en su sitio.
        let modos = [
            (1.0, 1.0, 0.0),
            (1.593, 0.34, -0.5),
            (2.135, 0.2, 0.5),
            (2.653, 0.1, -0.2),
        ];
        let mut fases = [0.0f32; 4];
        let mut tiembla = 0.0f32;
        for i in desde..hasta {
            let t = (i - desde) as f32 / self.f;
            let parte = (t / dura).min(1.0);
            let hz = de * self.afina * (a / de).powf(parte.powf(1.4));
            let e = fuerza
                * rampa(t, dura * 0.8).powf(1.3)
                * rampa(dura + 0.05 - t, 0.055)
                * (1.0 - 0.22 * parte * (1.0 + tiembla.sin()));
            tiembla += TAU * (7.0 + 13.0 * parte) / self.f;
            let mut v = [0.0; 2];
            for (fase, &(multiplo, peso, lado)) in fases.iter_mut().zip(&modos) {
                let onda = fase.sin() * peso * (0.35 + 0.65 * parte).powf(multiplo);
                let reparto = lados(lado);
                v[0] += onda * reparto[0];
                v[1] += onda * reparto[1];
                *fase = (*fase + TAU * hz * multiplo / self.f) % TAU;
            }
            self.poner(i, v.map(|x| x * e), 0.0);
        }
    }

    /// Junta lo seco con lo que devuelve el lugar.
    pub(crate) fn lugar(&mut self, cuanto: f32) {
        let mut lugar = Lugar::nuevo(self.f);
        for (m, &x) in self.seco.iter_mut().zip(&self.envio) {
            let eco = lugar.paso(x);
            *m = [m[0] + eco[0] * cuanto, m[1] + eco[1] * cuanto];
        }
    }

    /// Un filtro sobre todo, que se abre o se cierra: la superficie del agua. Va de `de` a `a` entre `desde` y `hasta`.
    pub(crate) fn velo(&mut self, de: f32, a: f32, desde: f32, hasta: f32) {
        let mut pasos = [[Filtro::default(); 2]; 2];
        let f = self.f;
        for (i, m) in self.seco.iter_mut().enumerate() {
            let parte = rampa(i as f32 / f - desde, hasta - desde);
            let hz = de * (a / de).powf(parte);
            for (x, [uno, dos]) in m.iter_mut().zip(&mut pasos) {
                if i % PASO == 0 {
                    uno.mover(hz, 0.55, f);
                    dos.mover(hz, 0.95, f);
                }
                *x = dos.bajos(uno.bajos(*x));
            }
        }
    }

    /// Bordes en silencio, nada que no se oiga y la sonoridad justa, sin pasar del tope (en dBFS).
    pub(crate) fn rematar(mut self, lufs: f32, tope: f32) -> Vec<[f32; 2]> {
        let (f, n) = (self.f, self.seco.len());
        for lado in 0..2 {
            let mut graves = Filtro::nuevo(28.0, 0.7, f);
            let mut techo = [0.51, 0.6, 0.9, 2.56].map(|q| Filtro::nuevo(13_000.0, q, f));
            for m in &mut self.seco {
                let x = graves.altos(m[lado]);
                m[lado] = techo.iter_mut().fold(x, |x, t| t.bajos(x));
            }
        }
        let (entra, sale) = (0.0015 * f, 0.12 * f);
        for (i, m) in self.seco.iter_mut().enumerate() {
            let k = rampa(i as f32, entra) * rampa((n - 1 - i) as f32, sale);
            *m = m.map(|x| x * k);
        }
        let alto = self
            .seco
            .iter()
            .flatten()
            .fold(1e-9f32, |a, x| a.max(x.abs()));
        let k = de_db(lufs - sonoridad(&self.seco, f)).min(de_db(tope) / alto);
        for m in &mut self.seco {
            *m = m.map(|x| x * k);
        }
        self.seco
    }
}
