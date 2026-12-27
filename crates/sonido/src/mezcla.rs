//! La mezcla que corre en el hilo de audio: no reserva ni suelta memoria, ni toma candados.
use crate::{
    ambiente::{Ambiente, Mar},
    filtros::rampa,
};

pub(crate) type Onda = Vec<[f32; 2]>;

/// Sonidos a la vez. El siguiente no entra: cortar uno a medias se oiría como un chasquido.
pub(crate) const VOCES: usize = 16;
/// De aquí no pasan los sonidos juntos: -4 dBFS. El mar va aparte y no se entera cuando se bajan.
pub(crate) const TOPE: f32 = 0.630_957;

/// Lo que tarda en bajar o en volver el volumen de todo, en segundos.
pub(crate) const CALLA: f32 = 0.06;

struct Voz {
    onda: Onda,
    pos: usize,
    gana: [f32; 2],
}

/// Baja antes de que llegue el pico y vuelve despacio: no recorta la onda ni se oye bombear.
struct Limitador {
    atraso: Vec<[f32; 2]>,
    /// Las ganancias que hicieron falta; se promedian para que no haya escalones.
    ganancias: Vec<f32>,
    suma: f64,
    pos: usize,
    baja: f32,
    espera: usize,
    vuelve: f32,
}

impl Limitador {
    fn nuevo(f: f32) -> Limitador {
        let n = ((0.0025 * f) as usize).max(1);
        Limitador {
            atraso: vec![[0.0; 2]; n],
            ganancias: vec![1.0; n],
            suma: n as f64,
            pos: 0,
            baja: 1.0,
            espera: 0,
            vuelve: (1.0 / (0.12 * f)).min(1.0),
        }
    }

    fn paso(&mut self, x: [f32; 2]) -> [f32; 2] {
        let n = self.atraso.len();
        let hace_falta = (TOPE / x[0].abs().max(x[1].abs()).max(TOPE)).min(1.0);
        if hace_falta <= self.baja {
            self.baja = hace_falta;
            self.espera = n;
        } else if self.espera > 0 {
            self.espera -= 1;
        } else {
            self.baja += (hace_falta - self.baja) * self.vuelve;
        }
        self.suma += f64::from(self.baja) - f64::from(self.ganancias[self.pos]);
        self.ganancias[self.pos] = self.baja;
        let k = (self.suma / n as f64) as f32;
        let sale = std::mem::replace(&mut self.atraso[self.pos], x);
        self.pos = if self.pos + 1 == n { 0 } else { self.pos + 1 };
        sale.map(|v| (v * k).clamp(-TOPE, TOPE))
    }
}

pub(crate) struct Mezclador {
    voces: [Option<Voz>; VOCES],
    limitador: Limitador,
    mar: Mar,
    callado: bool,
    /// De 0 (callado) a 1, y cuánto se mueve en cada muestra.
    volumen: f32,
    paso: f32,
}

impl Mezclador {
    pub(crate) fn nuevo(frecuencia: u32, semilla: u32) -> Self {
        Mezclador {
            voces: Default::default(),
            limitador: Limitador::nuevo(frecuencia as f32),
            mar: Mar::nuevo(frecuencia, semilla),
            callado: false,
            volumen: 1.0,
            paso: 1.0 / (CALLA * frecuencia.max(1) as f32),
        }
    }

    /// Toca una onda de un lado (-1 izquierda, 1 derecha). Si ya no caben más, la devuelve.
    pub(crate) fn pedir(&mut self, onda: Onda, lado: f32) -> Result<(), Onda> {
        let Some(libre) = self.voces.iter_mut().find(|v| v.is_none()) else {
            return Err(onda);
        };
        let lado = lado.clamp(-1.0, 1.0);
        *libre = Some(Voz {
            onda,
            pos: 0,
            gana: [1.0 - 0.45 * lado.max(0.0), 1.0 + 0.45 * lado.min(0.0)],
        });
        Ok(())
    }

    pub(crate) fn ambiente(&mut self, donde: Option<Ambiente>) {
        self.mar.poner(donde);
    }

    /// Baja todo despacio hasta cero, o lo devuelve. Lo que sonaba sigue corriendo por debajo.
    pub(crate) fn callar(&mut self, si: bool) {
        self.callado = si;
    }

    /// Llena `datos`. Las ondas que acaban se entregan a `suelta`, para que otro hilo libere su memoria.
    pub(crate) fn llenar(&mut self, datos: &mut [[f32; 2]], mut suelta: impl FnMut(Onda)) {
        datos.fill([0.0; 2]);
        for voz in &mut self.voces {
            let Some(v) = voz else { continue };
            for (m, x) in datos.iter_mut().zip(&v.onda[v.pos..]) {
                m[0] += x[0] * v.gana[0];
                m[1] += x[1] * v.gana[1];
            }
            v.pos += datos.len();
            if v.pos >= v.onda.len()
                && let Some(v) = voz.take()
            {
                suelta(v.onda);
            }
        }
        for m in datos.iter_mut() {
            *m = self.limitador.paso(*m);
        }
        self.mar.sumar(datos);
        if self.callado || self.volumen < 1.0 {
            let paso = if self.callado { -self.paso } else { self.paso };
            for m in datos {
                self.volumen = (self.volumen + paso).clamp(0.0, 1.0);
                *m = m.map(|x| x * rampa(self.volumen, 1.0));
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn sonando(&self) -> usize {
        self.voces.iter().flatten().count()
    }
}
