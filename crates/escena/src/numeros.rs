//! Cuentas chicas que usan todos los módulos.

pub type V3 = [f32; 3];

pub fn mezcla(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn suave(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Acerca `v` a su meta con freno exponencial: no depende de cuántos cuadros haya.
pub fn hacia(v: f32, meta: f32, vel: f32, dt: f32) -> f32 {
    mezcla(v, meta, 1. - (-vel * dt).exp())
}

/// Un número que se puede dibujar: lo que no sea finito se vuelve `si_no`.
pub fn sano(v: f32, si_no: f32) -> f32 {
    if v.is_finite() { v } else { si_no }
}

pub fn punto(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn largo(a: V3) -> f32 {
    punto(a, a).sqrt()
}

/// Azar con semilla: la misma semilla da siempre la misma serie.
#[derive(Clone, Copy)]
pub struct Dado(u64);

impl Dado {
    pub fn nuevo(semilla: u64) -> Self {
        Dado(semilla)
    }

    /// De 0 a 1 (splitmix64).
    pub fn tirar(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}
