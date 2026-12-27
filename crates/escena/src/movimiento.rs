//! El paso del tiempo: puro y repetible. Ni reloj ni azar sin semilla.
use crate::burbuja::Entorno;
use crate::camara::Camara;
use crate::gotas::{ROTURA, Rotura};
use crate::numeros::hacia;
use crate::{Escena, PROF_MEMBRANA, Perilla, YO};

/// Los resortes se calculan a lo más de este tamaño: así se mueven igual a 144 cuadros por segundo que a 15.
const PASO_MAX: f32 = 1. / 60.;
/// Tras una pausa larga (ventana minimizada) no hace falta simular todo lo que pasó.
const SALTO_MAX: f32 = 0.5;

impl Perilla {
    fn seguir(&mut self, vel: f32, dt: f32) {
        self.v = hacia(self.v, self.meta, vel, dt);
    }
}

impl Escena {
    pub(crate) fn avanzar(&mut self, dt: f32) {
        // Un `dt` negativo o no numérico cuenta como cero.
        let dt = if dt > 0. { dt.min(SALTO_MAX) } else { return };
        let partes = (dt / PASO_MAX).ceil().max(1.);
        for _ in 0..partes as u32 {
            self.pasito(dt / partes);
        }
    }

    fn pasito(&mut self, dt: f32) {
        self.t += f64::from(dt);
        self.salpica.1 += dt;
        for g in &mut self.golpes {
            g.edad += dt;
        }
        self.golpes.retain(|g| g.edad < 3.);
        if self.quieta {
            self.asentar_si_quieta();
            return;
        }
        self.mirada.0 = hacia(self.mirada.0, self.raton.0, 2.2, dt);
        self.mirada.1 = hacia(self.mirada.1, self.raton.1, 2.2, dt);
        self.noche.seguir(1.1, dt);
        self.anillo.seguir(1.7, dt);
        self.velo.seguir(6., dt);
        self.aviso.seguir(4., dt);
        // Inflar: un resorte con poco rebote, como una burbuja de verdad.
        let (k, freno) = if self.abierta.meta > 0. {
            (34., 7.6)
        } else {
            (60., 14.)
        };
        self.vel_abierta +=
            ((self.abierta.meta - self.abierta.v) * k - self.vel_abierta * freno) * dt;
        self.abierta.v = (self.abierta.v + self.vel_abierta * dt).max(0.);
        self.mover_gotas(dt);
        let entorno = Entorno {
            t: self.t,
            mirada: self.mirada,
            ruido: &self.ruido,
        };
        for b in self.burbujas.values_mut() {
            b.paso(&entorno, dt);
        }
        for h in self.hilos.values_mut() {
            h.fuerza = hacia(h.fuerza, h.meta_fuerza, 3., dt);
            h.trafico = hacia(h.trafico, h.meta_trafico, 3., dt);
        }
        self.recoger();
    }

    /// La membrana, tal como está ahora, empieza a abrirse; lo que sigue es cosa de las gotas.
    pub(crate) fn romper(&mut self) {
        let radio = self.radio_abierta() * self.abierta.v;
        let centro_y = self.centro_y();
        // El agujero empieza donde la golpearon, si fue hace poco; si no, arriba y un poco hacia quien mira.
        let desde = self
            .golpes
            .first()
            .filter(|g| g.edad < 1.)
            .map_or([0.36, 0.80, -0.48], |g| g.desde);
        self.rotura = Some(Rotura {
            edad: 0.,
            desde,
            centro_y,
            radio,
            abierta: self.abierta.v,
        });
        let centro = Camara::nueva((0., 0.)).al_mundo(0., centro_y, PROF_MEMBRANA);
        self.gotas
            .soltar(&mut self.dado, centro, radio * PROF_MEMBRANA, desde);
        self.abierta.v = 0.;
        self.vel_abierta = 0.;
        self.golpes.clear();
    }

    fn mover_gotas(&mut self, dt: f32) {
        if let Some(r) = &mut self.rotura {
            r.edad += dt;
            if r.edad >= ROTURA {
                self.rotura = None;
            }
        }
        // Con la primera gota que cae, una ola se abre desde el centro.
        if self.gotas.hay() && self.gotas.paso(&mut self.dado, dt) > 0 && self.salpica.1 > 1.2 {
            self.salpica = (0.7, 0.);
        }
    }

    /// Borra lo que ya se fue.
    fn recoger(&mut self) {
        let pintor = &mut self.pintor;
        self.burbujas.retain(|_, b| {
            let sigue = !b.acabo();
            if !sigue {
                pintor.tirar(b.foto.take());
            }
            sigue
        });
        self.hilos
            .retain(|_, h| h.meta_fuerza > 0. || h.fuerza >= 0.01);
    }

    pub(crate) fn asentar_si_quieta(&mut self) {
        if !self.quieta {
            return;
        }
        for p in [
            &mut self.noche,
            &mut self.anillo,
            &mut self.velo,
            &mut self.aviso,
            &mut self.abierta,
        ] {
            p.v = p.meta;
        }
        self.vel_abierta = 0.;
        self.mirada = (0., 0.);
        self.rotura = None;
        self.gotas.limpiar();
        for b in self.burbujas.values_mut() {
            b.asentar();
        }
        for h in self.hilos.values_mut() {
            (h.fuerza, h.trafico) = (h.meta_fuerza, h.meta_trafico);
        }
        self.recoger();
    }

    /// De dónde salen las ondas del agua: debajo de mí, o del centro si no estoy.
    pub(crate) fn origen_ondas(&self, camara: &Camara) -> (f32, f32) {
        let p = match self.burbujas.get(&YO) {
            Some(b) => camara.al_mundo(b.px, b.py, b.prof),
            None => camara.al_mundo(0., self.centro_y(), PROF_MEMBRANA),
        };
        (p[0], p[2])
    }
}
