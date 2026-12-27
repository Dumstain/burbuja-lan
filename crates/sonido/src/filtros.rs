//! Lo chico con lo que se arma lo demás: azar repetible, un filtro que se puede mover y la medida de sonoridad.
use std::f32::consts::PI;

/// Azar con semilla: el mismo sonido sale igual siempre.
#[derive(Clone)]
pub(crate) struct Azar(u32);

impl Azar {
    pub(crate) fn nuevo(semilla: u32) -> Azar {
        let mut a = Azar(semilla.wrapping_mul(0x9e37_79b9) ^ 0x2545_f491 | 1);
        // Las semillas vecinas empiezan pareciéndose.
        for _ in 0..8 {
            a.ruido();
        }
        a
    }

    /// Entre -1 y 1.
    #[inline(always)]
    pub(crate) fn ruido(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as i32) as f32 / 2_147_483_648.0
    }

    pub(crate) fn entre(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (0.5 + 0.5 * self.ruido())
    }
}

/// Filtro de estado variable de dos polos: se puede mover en cada muestra sin que truene.
#[derive(Clone, Copy, Default)]
pub(crate) struct Filtro {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    s1: f32,
    s2: f32,
}

impl Filtro {
    pub(crate) fn nuevo(hz: f32, q: f32, f: f32) -> Filtro {
        let mut nuevo = Filtro::default();
        nuevo.mover(hz, q, f);
        nuevo
    }

    #[inline(always)]
    pub(crate) fn mover(&mut self, hz: f32, q: f32, f: f32) {
        let g = (PI * (hz / f).min(0.49)).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline(always)]
    fn paso(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1;
        self.s2 = 2.0 * v2 - self.s2;
        (v1, v2)
    }

    #[inline(always)]
    pub(crate) fn bajos(&mut self, x: f32) -> f32 {
        self.paso(x).1
    }

    /// Solo lo de alrededor de la frecuencia del filtro, a la misma altura con cualquier `q`.
    #[inline(always)]
    pub(crate) fn banda(&mut self, x: f32) -> f32 {
        self.paso(x).0 * self.k
    }

    #[inline(always)]
    pub(crate) fn altos(&mut self, x: f32) -> f32 {
        let (v1, v2) = self.paso(x);
        x - self.k * v1 - v2
    }
}

/// Subida suave de 0 a 1.
pub(crate) fn rampa(t: f32, largo: f32) -> f32 {
    if t >= largo {
        1.0
    } else {
        0.5 - 0.5 * (PI * t.max(0.0) / largo).cos()
    }
}

pub(crate) fn de_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Sonoridad de la ventana de 400 ms más fuerte, en LUFS, con el filtro K de la norma ITU-R BS.1770.
pub(crate) fn sonoridad(datos: &[[f32; 2]], f: f32) -> f32 {
    let ventana = (0.4 * f) as usize;
    let mut potencia = vec![0.0f64; datos.len()];
    for lado in 0..2 {
        // Los agudos suben 4 dB: el filtro de la norma dicho como «todo, más un poco de lo de arriba».
        let mut repisa = Filtro::nuevo(1681.97, 0.7072, f);
        let mut grave = Filtro::nuevo(38.135, 0.5003, f);
        let (alto, medio) = (1.584_864_7f32, 1.584_864_7f32.powf(0.499_666_77));
        for (p, m) in potencia.iter_mut().zip(datos) {
            let (v1, v2) = repisa.paso(m[lado]);
            let arriba = m[lado] - repisa.k * v1 - v2;
            let y = grave.altos(alto * arriba + medio * repisa.k * v1 + v2);
            *p += f64::from(y * y);
        }
    }
    let (mut suma, mut mayor) = (0.0f64, 0.0f64);
    for i in 0..potencia.len() {
        suma += potencia[i];
        if i >= ventana {
            suma -= potencia[i - ventana];
        }
        mayor = mayor.max(suma);
    }
    -0.691 + 10.0 * (mayor / ventana as f64).max(1e-12).log10() as f32
}
