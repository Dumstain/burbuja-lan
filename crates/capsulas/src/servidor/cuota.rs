//! Cuánto puede gastar el servidor de una cápsula: mensajes, bytes, avisos a todos y procesador.
use std::time::Duration;
use tokio::time::Instant;

/// Mensajes por segundo de cualquier clase, y su ráfaga.
const MENSAJES: f64 = 5000.0;
/// Bytes por segundo que salen a la red, y su ráfaga. Un juego usa cien veces menos; más taparía la subida de una casa.
const BYTES: (f64, f64) = (2e6, 4e6);
/// Avisos «a todos» por segundo y su ráfaga: lo mismo que se le permite a una persona de la sala.
const AVISOS: (f64, f64) = (300.0, 600.0);
/// Parte de un núcleo que puede usar sin fin, y cuántos segundos de más se le aguantan: con un núcleo entero cae a los
/// siete. Contestarle a una sala llena gasta varias veces menos.
const PROCESADOR: (f64, f64) = (0.3, 5.0);

/// Procesador suyo que se le aguanta a una función.
const POR_FUNCION: Duration = Duration::from_secs(2);
/// Pulsos en total que puede tardar una función, le toque lo que le toque: 30 segundos.
const PULSOS_POR_FUNCION: u32 = 300;
/// Pulsos que puede tardar en arrancar, y los que se le espera sin que le toque nada: 15 segundos.
const PULSOS_PARADO: u32 = 150;

/// Se llena solo: permite una ráfaga y luego un ritmo parejo.
struct Balde {
    ritmo: f64,
    cabe: f64,
    quedan: f64,
    vista: Instant,
}
impl Balde {
    fn nuevo(ritmo: f64, cabe: f64) -> Self {
        Balde {
            ritmo,
            cabe,
            quedan: cabe,
            vista: Instant::now(),
        }
    }
    fn gastar(&mut self, cuanto: f64) -> bool {
        let ahora = Instant::now();
        let nuevo = (ahora - self.vista).as_secs_f64() * self.ritmo;
        self.quedan = (self.quedan + nuevo).min(self.cabe);
        self.vista = ahora;
        let alcanza = self.quedan >= cuanto;
        if alcanza {
            self.quedan -= cuanto;
        }
        alcanza
    }
}

/// Lo que puede salir hacia Burbuja y hacia la sala.
pub struct Cuota {
    mensajes: Balde,
    bytes: Balde,
    avisos: Balde,
}
impl Cuota {
    pub fn nueva() -> Self {
        Cuota {
            mensajes: Balde::nuevo(MENSAJES, MENSAJES),
            bytes: Balde::nuevo(BYTES.0, BYTES.1),
            avisos: Balde::nuevo(AVISOS.0, AVISOS.1),
        }
    }
    pub fn mensaje(&mut self) -> bool {
        self.mensajes.gastar(1.0)
    }
    pub fn bytes(&mut self, cuantos: usize) -> bool {
        self.bytes.gastar(cuantos as f64)
    }
    pub fn aviso(&mut self) -> bool {
        self.avisos.gastar(1.0)
    }
}

/// El tope de cada función empieza de nuevo con la siguiente; este no. Cuenta tiempo de procesador y no de reloj: con un
/// juego pesado abierto, el servidor puede tardar por esperar su turno.
pub struct Procesador {
    visto: Duration,
    vista: Instant,
    de_mas: f64,
}
impl Procesador {
    pub fn nuevo() -> Self {
        Procesador {
            visto: Duration::ZERO,
            vista: Instant::now(),
            de_mas: 0.0,
        }
    }
    /// `total`: lo que ha usado desde que nació. Dice cuánto usó desde la última vez y si todavía no se pasa.
    pub fn mirar(&mut self, total: Duration) -> (Duration, bool) {
        let ahora = Instant::now();
        let usado = total.saturating_sub(self.visto);
        let le_toca = (ahora - self.vista).as_secs_f64() * PROCESADOR.0;
        self.de_mas = (self.de_mas + usado.as_secs_f64() - le_toca).max(0.0);
        (self.visto, self.vista) = (total, ahora);
        (usado, self.de_mas <= PROCESADOR.1)
    }
}

/// Qué hace el encerrado en este pulso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haciendo {
    /// Todavía no dice que está encerrado.
    Arranca,
    /// Le toca contestar.
    Funcion,
    Nada,
}

/// Cuánto se le espera a que conteste. Se cuenta en pulsos y no con el reloj: si la PC se duerme a media función, ese rato no
/// se le cobra. Y se le cobra el procesador que usó, no los ratos en que le tocó algo: con un juego pesado abierto le tocan
/// pedacitos, y tardar no es culpa suya.
#[derive(Default)]
pub struct Espera {
    usado: Duration,
    /// Pulsos en que le tocó algo.
    corriendo: u32,
    /// Pulsos seguidos en que no le tocó nada; al arrancar, todos.
    parado: u32,
    total: u32,
}
impl Espera {
    /// Contestó: con lo que sigue se empieza de nuevo.
    pub fn contesto(&mut self) {
        *self = Self::default();
    }
    /// Pasó un pulso, y en él usó eso. Falso: ya no se le espera más.
    pub fn pulso(&mut self, haciendo: Haciendo, usado: Duration) -> bool {
        let corrio = usado > Duration::ZERO;
        self.usado += usado;
        self.total += 1;
        self.corriendo += corrio as u32;
        self.parado += !corrio as u32;
        match haciendo {
            Haciendo::Nada => {
                self.contesto();
                true
            }
            Haciendo::Arranca => self.corriendo <= PULSOS_PARADO && self.parado <= PULSOS_PARADO,
            Haciendo::Funcion => {
                if corrio {
                    self.parado = 0;
                }
                self.usado < POR_FUNCION
                    && self.parado <= PULSOS_PARADO
                    && self.total <= PULSOS_POR_FUNCION
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn la_cuota_frena_y_se_recupera() {
        let mut c = Cuota::nueva();
        assert_eq!((0..9000).filter(|_| c.mensaje()).count(), 5000);
        tokio::time::advance(Duration::from_millis(100)).await;
        assert_eq!((0..9000).filter(|_| c.mensaje()).count(), 500);

        assert_eq!((0..9000).filter(|_| c.bytes(8000)).count(), 500);
        assert!(!c.bytes(8000) && c.bytes(0));
        tokio::time::advance(Duration::from_secs(1)).await;
        assert_eq!((0..9000).filter(|_| c.bytes(8000)).count(), 250);
        // Lo que no cabe no se cobra, y por mucho que espere no guarda más de una ráfaga.
        tokio::time::advance(Duration::from_secs(3600)).await;
        assert!(!c.bytes(4_000_001) && c.bytes(4_000_000));
        assert_eq!((0..9000).filter(|_| c.aviso()).count(), 600);
    }

    #[tokio::test(start_paused = true)]
    async fn el_procesador_se_cuenta_entre_todas_las_funciones() {
        /// Cuántos segundos dura uno que usa esa parte de un núcleo.
        async fn dura(parte: f64) -> Option<u64> {
            let (mut p, mut total) = (Procesador::nuevo(), Duration::ZERO);
            for decimas in 0..36_000 {
                tokio::time::advance(Duration::from_millis(100)).await;
                total += Duration::from_secs_f64(0.1 * parte);
                if !p.mirar(total).1 {
                    return Some((decimas + 1) / 10);
                }
            }
            None
        }
        assert_eq!(dura(1.0).await, Some(7));
        assert_eq!(dura(4.0).await, Some(1));
        assert_eq!(dura(0.29).await, None);
        // Arrancar cuesta uno o dos segundos de golpe, y se perdonan.
        let mut p = Procesador::nuevo();
        let cuatro = Duration::from_secs(4);
        assert_eq!(p.mirar(cuatro), (cuatro, true));
        assert_eq!(p.mirar(cuatro), (Duration::ZERO, true));
    }

    /// Cuántos pulsos se le espera si en cada uno usa lo que diga `usa`, en milisegundos.
    fn aguanta(haciendo: Haciendo, usa: impl Fn(u32) -> u64) -> Option<u32> {
        let mut e = Espera::default();
        (1..=1000).find(|n| !e.pulso(haciendo, Duration::from_millis(usa(*n))))
    }

    #[test]
    fn a_una_funcion_se_le_cobra_lo_que_uso() {
        for (que, usa, pulsos) in [
            ("un núcleo entero", (|_| 100) as fn(u32) -> u64, 20),
            ("dos núcleos", |_| 200, 10),
            ("a pedacitos", |_| 3, 301),
            ("un pedacito cada segundo", |n| (n % 10 == 0) as u64, 301),
            ("nada", |_| 0, 151),
            ("nada desde los diez segundos", |n| (n <= 100) as u64, 251),
        ] {
            assert_eq!(aguanta(Haciendo::Funcion, usa), Some(pulsos), "{que}");
        }
        // Lo que ya contestó no cuenta para la que sigue.
        let mut e = Espera::default();
        for _ in 0..100 {
            assert!((0..19).all(|_| e.pulso(Haciendo::Funcion, Duration::from_millis(100))));
            e.contesto();
        }
        // Ni lo que usa sin tener nada que contestar.
        assert_eq!(aguanta(Haciendo::Nada, |_| 100), None);
    }

    /// Arrancar cuesta procesador y no se le cobra: solo el tiempo.
    #[test]
    fn al_arrancar_se_le_esperan_quince_segundos() {
        assert_eq!(aguanta(Haciendo::Arranca, |_| 100), Some(151));
        assert_eq!(aguanta(Haciendo::Arranca, |_| 0), Some(151));
        let a_medias = aguanta(Haciendo::Arranca, |n| (n % 2) as u64);
        assert_eq!(a_medias, Some(301));
    }
}
