//! Los sonidos listos para tocarse: cuál variante toca, qué paso sigue en la melodía y qué se adelanta.
use crate::{Sonido, mezcla::Onda, muestras};
use std::time::{Duration, Instant};

/// Entre dos toques de la misma melodía no pasa más que esto.
pub(crate) const MELODIA: Duration = Duration::from_millis(1_600);
/// Lo que pueden ocupar los que se adelantan.
pub(crate) const MEMORIA: usize = 13_000_000;

/// Los que tardan en hacerse se tienen listos; primero los más largos. Los demás salen en unos milisegundos.
pub(crate) const ADELANTAR: [Sonido; 11] = [
    Sonido::Inflar,
    Sonido::Jugar,
    Sonido::Invitacion,
    Sonido::Toque,
    Sonido::Listo,
    Sonido::Entrar,
    Sonido::Salir,
    Sonido::Reventar,
    Sonido::Error,
    Sonido::Despertar,
    Sonido::Mensaje,
];

pub(crate) struct Repertorio {
    frecuencia: u32,
    /// Cuántas veces ha salido cada uno: la siguiente siempre es otra variante.
    veces: [u32; Sonido::TODOS.len()],
    listos: [Option<Onda>; ADELANTAR.len()],
    ultimo_toque: Option<Instant>,
    paso: u32,
}

impl Repertorio {
    pub(crate) fn nuevo(frecuencia: u32) -> Repertorio {
        Repertorio {
            frecuencia,
            veces: [0; Sonido::TODOS.len()],
            listos: Default::default(),
            ultimo_toque: None,
            paso: 0,
        }
    }

    pub(crate) fn frecuencia(&self) -> u32 {
        self.frecuencia
    }

    pub(crate) fn tomar(&mut self, sonido: Sonido, ahora: Instant) -> Onda {
        if sonido == Sonido::Gota {
            let sigue = self
                .ultimo_toque
                .is_some_and(|t| ahora.saturating_duration_since(t) < MELODIA);
            self.paso = if sigue { self.paso + 1 } else { 0 };
            self.ultimo_toque = Some(ahora);
        }
        let listo = ADELANTAR
            .iter()
            .position(|s| *s == sonido)
            .and_then(|i| self.listos[i].take());
        listo.unwrap_or_else(|| self.hacer(sonido))
    }

    fn hacer(&mut self, sonido: Sonido) -> Onda {
        let veces = &mut self.veces[sonido.indice()];
        let variante = if sonido == Sonido::Gota {
            escalon(self.paso) + 8 * *veces
        } else {
            *veces
        };
        *veces = (*veces + 1) % 4;
        muestras(sonido, variante, self.frecuencia)
    }

    /// Hace uno de los que faltan. `false` si ya no hay nada que adelantar.
    pub(crate) fn adelantar(&mut self) -> bool {
        let cabe = MEMORIA.saturating_sub(self.ocupa());
        let toca = ADELANTAR
            .iter()
            .zip(&self.listos)
            .position(|(s, listo)| listo.is_none() && self.bytes(*s) <= cabe);
        if let Some(i) = toca {
            self.listos[i] = Some(self.hacer(ADELANTAR[i]));
        }
        toca.is_some()
    }

    fn bytes(&self, sonido: Sonido) -> usize {
        (sonido.segundos() * self.frecuencia as f32) as usize * size_of::<[f32; 2]>()
    }

    pub(crate) fn ocupa(&self) -> usize {
        let cuadros: usize = self.listos.iter().flatten().map(Vec::capacity).sum();
        cuadros * size_of::<[f32; 2]>()
    }
}

/// Sube los ocho pasos de la escala y regresa: 0 1 2 … 7 6 … 1 0 1 …
pub(crate) fn escalon(paso: u32) -> u32 {
    let p = paso % 14;
    p.min(14 - p)
}
