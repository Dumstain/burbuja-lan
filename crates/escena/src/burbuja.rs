//! Una burbuja: a dónde va, dónde está y cómo se mueve hasta ahí.
use glow::Texture;

use crate::camara::Camara;
use crate::numeros::{Dado, V3, hacia, sano, suave};
use crate::ruido::Ruido;
use crate::{AGUA, Clave, Poner};

/// Cuánto más grande que la burbuja es la membrana chica de quien tiene su burbuja abierta.
pub const MEMBRANA_CHICA: f32 = 1.42;
/// Tinte del reflejo de una burbuja sin foto.
pub const VIDRIO: V3 = [0.80, 0.93, 0.97];
/// Cuánto sube y baja una boya, en unidades del mundo por unidad de ola.
const VAIVEN: f32 = 0.62;

/// Un golpe en la piel: desde dónde (dirección unitaria) y hace cuánto.
#[derive(Clone, Copy)]
pub struct Golpe {
    pub desde: V3,
    pub edad: f32,
}

impl Golpe {
    pub fn desde(x: f32, y: f32) -> Self {
        let l = x.hypot(y).max(1e-6);
        let (x, y, z) = (x / l, y / l, -0.35_f32);
        let m = (x * x + y * y + z * z).sqrt();
        Golpe {
            desde: [x / m, y / m, z / m],
            edad: 0.,
        }
    }
}

/// Lo que se pidió: a esto tiende la burbuja.
#[derive(Clone, Copy)]
struct Meta {
    x: f32,
    y: f32,
    radio: f32,
    prof: f32,
    brillo: f32,
    alfa: f32,
    aro: f32,
    membrana: f32,
}

pub struct Burbuja {
    meta: Meta,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// Dónde se ve, ya con flotación y paralaje.
    pub px: f32,
    pub py: f32,
    pub prof: f32,
    pub r: f32,
    vr: f32,
    pub brillo: f32,
    pub alfa: f32,
    pub aro: V3,
    pub aro_fuerza: f32,
    pub resalte: f32,
    pub resaltada: bool,
    pub membrana: f32,
    vel_membrana: f32,
    pub estira: [f32; 2],
    /// De 0 a 1, qué tan metida está en el agua como boya.
    pub boya: f32,
    fase: f32,
    fija: bool,
    pub mano: Option<(f32, f32)>,
    pub foto: Option<Texture>,
    pub tinte: V3,
    /// Se está yendo: se encoge, se apaga y se borra.
    pub sale: bool,
}

/// Lo que cada paso necesita saber del mundo.
pub struct Entorno<'a> {
    pub t: f64,
    pub mirada: (f32, f32),
    pub ruido: &'a Ruido,
}

impl Burbuja {
    pub fn nueva(clave: Clave, p: &Poner) -> Self {
        let lugar = p.lugar.unwrap_or((0., 0.));
        let (x, y) = p.desde.unwrap_or(lugar);
        let (x, y) = (sano(x, 0.), sano(y, 0.));
        let prof = sano(p.prof.unwrap_or(9.), 9.).clamp(1., 60.);
        let meta = Meta {
            x,
            y,
            radio: 0.06,
            prof,
            brillo: 1.,
            alfa: 1.,
            aro: 0.,
            membrana: 0.,
        };
        Burbuja {
            meta,
            x,
            y,
            vx: 0.,
            vy: 0.,
            px: x,
            py: y,
            prof,
            r: 0.,
            vr: 0.,
            brillo: 0.,
            alfa: 0.,
            aro: AGUA,
            aro_fuerza: 0.,
            resalte: 0.,
            resaltada: false,
            membrana: 0.,
            vel_membrana: 0.,
            estira: [0., 0.],
            boya: 0.,
            // Cada quien flota a su aire, pero siempre igual para la misma persona.
            fase: Dado::nuevo(clave).tirar() * 50.,
            fija: false,
            mano: None,
            foto: None,
            tinte: VIDRIO,
            sale: false,
        }
    }

    pub fn poner(&mut self, p: &Poner) {
        let m = &mut self.meta;
        if let Some((x, y)) = p.lugar {
            (m.x, m.y) = (sano(x, m.x), sano(y, m.y));
        }
        if let Some(r) = p.radio {
            m.radio = sano(r, m.radio).clamp(0., 1.);
        }
        if let Some(v) = p.prof {
            m.prof = sano(v, m.prof).clamp(1., 60.);
        }
        if let Some(v) = p.brillo {
            m.brillo = sano(v, m.brillo).clamp(0., 1.);
        }
        if let Some(v) = p.alfa {
            m.alfa = sano(v, m.alfa).clamp(0., 1.);
        }
        if let Some((color, fuerza)) = p.aro {
            self.aro = color.map(|c| sano(c, 1.));
            m.aro = sano(fuerza, 0.).clamp(0., 4.);
        }
        if let Some(si) = p.membrana {
            m.membrana = f32::from(u8::from(si));
        }
        if let Some(si) = p.fija {
            self.fija = si;
        }
        self.sale = false;
    }

    /// Se puede tocar: no se está yendo ni es invisible.
    pub fn se_toca(&self) -> bool {
        !self.sale && self.meta.alfa >= 0.1
    }

    pub fn acabo(&self) -> bool {
        self.sale && self.alfa < 0.01
    }

    /// Radio con todo y membrana chica.
    pub fn radio_total(&self) -> f32 {
        self.r * (1. + (MEMBRANA_CHICA - 1.) * self.membrana.clamp(0., 1.))
    }

    pub fn paso(&mut self, e: &Entorno, dt: f32) {
        let m = self.meta;
        let (mx, my) = self.mano.unwrap_or((m.x, m.y));
        let (k, freno) = if self.mano.is_some() {
            (210., 24.)
        } else {
            (26., 8.6)
        };
        self.vx += ((mx - self.x) * k - self.vx * freno) * dt;
        self.vy += ((my - self.y) * k - self.vy * freno) * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
        let (radio, alfa) = if self.sale {
            (m.radio * 0.4, 0.)
        } else {
            (m.radio, m.alfa)
        };
        self.vr += ((radio * (1. + self.resalte * 0.07) - self.r) * 90. - self.vr * 13.) * dt;
        self.r = (self.r + self.vr * dt).max(0.);
        self.vel_membrana += ((m.membrana - self.membrana) * 40. - self.vel_membrana * 8.) * dt;
        self.membrana = (self.membrana + self.vel_membrana * dt).max(0.);
        self.brillo = hacia(self.brillo, m.brillo, 2.6, dt);
        self.alfa = hacia(self.alfa, alfa, if self.sale { 6. } else { 4. }, dt);
        self.prof = hacia(self.prof, m.prof, 2.4, dt);
        self.aro_fuerza = hacia(self.aro_fuerza, m.aro, 5., dt);
        self.resalte = hacia(self.resalte, f32::from(u8::from(self.resaltada)), 12., dt);
        self.estira[0] = hacia(self.estira[0], (self.vx * 0.55).clamp(-0.16, 0.16), 10., dt);
        self.estira[1] = hacia(self.estira[1], (self.vy * 0.55).clamp(-0.16, 0.16), 10., dt);
        self.flotar(e);
    }

    fn flotar(&mut self, e: &Entorno) {
        self.boya = self.que_tan_boya();
        let paralaje = 12. / self.prof;
        let base = (
            self.x - e.mirada.0 * 0.0035 * paralaje,
            self.y - e.mirada.1 * 0.0025 * paralaje,
        );
        if self.mano.is_some() {
            (self.px, self.py) = base;
            return;
        }
        let flota = if self.fija { 0.25 } else { 1. };
        let f = f64::from(self.fase);
        let onda = |vel: f64, fase: f64| (e.t * vel + fase).sin() as f32;
        let ox = (onda(0.43, f) * 0.0052 + onda(0.81, f * 2.3) * 0.0020) * flota;
        let aire = (onda(0.57, f * 1.7) * 0.0068 + onda(1.07, f) * 0.0022) * flota;
        let agua = if self.boya > 0. {
            let [x, _, z] = Camara::nueva((0., 0.)).al_mundo(self.x, self.y, self.prof);
            e.ruido.oleaje(x, z, e.t) * VAIVEN / self.prof
        } else {
            0.
        };
        self.px = base.0 + ox * (1. - self.boya * 0.7);
        self.py = base.1 + aire + (agua - aire) * self.boya;
    }

    /// Solo es boya quien duerme y está tocando el agua: quien se perdió dentro de la burbuja grande no.
    fn que_tan_boya(&self) -> f32 {
        let alto = Camara::nueva((0., 0.)).al_mundo(self.x, self.y, self.prof)[1];
        let radio = (self.r * self.prof).max(1e-3);
        (1. - self.brillo) * (1. - suave((alto / radio - 1.) / 0.6))
    }

    /// Todo a su sitio de una vez, sin flotar.
    pub fn asentar(&mut self) {
        let m = self.meta;
        (self.x, self.y) = self.mano.unwrap_or((m.x, m.y));
        (self.px, self.py) = (self.x, self.y);
        (self.vx, self.vy, self.vr, self.vel_membrana) = (0., 0., 0., 0.);
        self.resalte = f32::from(u8::from(self.resaltada));
        self.r = m.radio * (1. + self.resalte * 0.07);
        self.prof = m.prof;
        self.brillo = m.brillo;
        self.alfa = if self.sale { 0. } else { m.alfa };
        self.aro_fuerza = m.aro;
        self.membrana = m.membrana;
        self.estira = [0., 0.];
        self.boya = self.que_tan_boya();
    }
}
