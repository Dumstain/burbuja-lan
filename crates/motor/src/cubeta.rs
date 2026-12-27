use std::time::{Duration, Instant};

/// Tope de cosas por rato, con ráfaga.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cubeta {
    por_segundo: f64,
    rafaga: f64,
    quedan: f64,
    antes: Option<Instant>,
}
impl Cubeta {
    pub fn nueva(por_segundo: u32, rafaga: u32) -> Self {
        Cubeta {
            por_segundo: por_segundo.into(),
            rafaga: rafaga.into(),
            quedan: rafaga.into(),
            antes: None,
        }
    }
    /// Una cada `rato`, para lo que debe pasar pocas veces.
    pub fn cada(rato: Duration, rafaga: u32) -> Self {
        Cubeta {
            por_segundo: 1.0 / rato.as_secs_f64(),
            ..Self::nueva(1, rafaga)
        }
    }
    /// Toma una si hay.
    pub fn cabe(&mut self, ahora: Instant) -> bool {
        if let Some(antes) = self.antes {
            let paso = ahora.saturating_duration_since(antes).as_secs_f64();
            self.quedan = (self.quedan + paso * self.por_segundo).min(self.rafaga);
        }
        self.antes = Some(ahora);
        let hay = self.quedan >= 1.0;
        if hay {
            self.quedan -= 1.0;
        }
        hay
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rafaga_y_ritmo() {
        let (mut c, t) = (Cubeta::nueva(300, 600), Instant::now());
        assert_eq!((0..1000).filter(|_| c.cabe(t)).count(), 600);
        assert_eq!(
            (0..1000)
                .filter(|_| c.cabe(t + Duration::from_secs(1)))
                .count(),
            300
        );
        assert_eq!(
            (0..1000)
                .filter(|_| c.cabe(t + Duration::from_secs(60)))
                .count(),
            600,
            "no se acumula sin fin"
        );
        assert!(!c.cabe(t), "un reloj que retrocede no regala nada");
    }

    #[test]
    fn una_cada_tanto() {
        let s = Duration::from_secs;
        let (mut c, t) = (Cubeta::cada(s(60), 2), Instant::now());
        let cuantas = |c: &mut Cubeta, a| (0..9).filter(|_| c.cabe(t + s(a))).count();
        assert_eq!([0, 59, 61, 300].map(|a| cuantas(&mut c, a)), [2, 0, 1, 2]);
    }
}
