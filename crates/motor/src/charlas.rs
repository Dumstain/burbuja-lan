//! Con quién habla cada programa de aquí usando una de las otras direcciones de esa persona. La respuesta sale de su dirección en la
//! burbuja, y el juego espera que venga de la que él usó.
use comun::paquete::{TCP, UDP, Vista};
use std::{
    collections::HashMap,
    hash::Hash,
    net::Ipv4Addr,
    time::{Duration, Instant},
};

const TOPE: usize = 1024;
const VIDA_UDP: Duration = Duration::from_secs(5 * 60);
const VIDA_TCP: Duration = Duration::from_secs(2 * 60 * 60);
/// Paquetes partidos que están llegando, y lo que se espera a sus trozos.
const TOPE_PARTIDOS: usize = 64;
const VIDA_PARTIDO: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Charla {
    proto: u8,
    mio: u16,
    suyo: u16,
    lugar: u8,
}
/// A quién buscó el juego, y hasta cuándo se recuerda.
type Recuerdo = (Ipv4Addr, Instant);

#[derive(Default)]
pub(crate) struct Charlas {
    vivas: HashMap<Charla, Recuerdo>,
    /// Los trozos que siguen al primero no traen puertos: se reconocen por el número del paquete.
    partidos: HashMap<(u8, u16), Recuerdo>,
}

fn vida(proto: u8) -> Duration {
    if proto == TCP { VIDA_TCP } else { VIDA_UDP }
}

/// Con el tope lleno salen los vencidos, y si no hay, al que le queda menos.
fn recordar<C: Copy + Eq + Hash>(
    en: &mut HashMap<C, Recuerdo>,
    tope: usize,
    c: C,
    r: Recuerdo,
    ahora: Instant,
) {
    if en.len() >= tope && !en.contains_key(&c) {
        en.retain(|_, (_, fin)| *fin > ahora);
        let primero = en.iter().min_by_key(|(_, r)| r.1).map(|(c, _)| *c);
        if let Some(c) = primero.filter(|_| en.len() >= tope) {
            en.remove(&c);
        }
    }
    en.insert(c, r);
}

impl Charlas {
    /// Un programa le habló a alguien: por una de sus otras direcciones, o (`None`) por la de la burbuja. Vale la última que usó.
    pub fn salio(&mut self, v: &Vista, lugar: u8, otra: Option<Ipv4Addr>, ahora: Instant) {
        if !matches!(v.proto, TCP | UDP) || (v.trozo && !v.primer_trozo) {
            return;
        }
        let c = Charla {
            proto: v.proto,
            mio: v.puerto_de,
            suyo: v.puerto_para,
            lugar,
        };
        match otra {
            Some(ip) => {
                let r = (ip, ahora + vida(v.proto));
                recordar(&mut self.vivas, TOPE, c, r, ahora);
            }
            None => _ = self.vivas.remove(&c),
        }
    }

    /// Algo que llegó de alguien y ya se aceptó: de qué dirección lo espera el juego, si no es la de la burbuja.
    pub fn entra(&mut self, v: &Vista, lugar: u8, ahora: Instant) -> Option<Ipv4Addr> {
        let de_partido = v.trozo.then_some((lugar, v.id));
        if v.trozo && !v.primer_trozo {
            let (ip, fin) = self.partidos.get(&(lugar, v.id))?;
            return (v.proto == UDP && *fin > ahora).then_some(*ip);
        }
        let c = Charla {
            proto: v.proto,
            mio: v.puerto_para,
            suyo: v.puerto_de,
            lugar,
        };
        let viva = self.vivas.get_mut(&c).filter(|r| r.1 > ahora);
        let ip = viva.map(|r| {
            r.1 = ahora + vida(v.proto);
            r.0
        });
        if let Some(p) = de_partido {
            match ip {
                Some(ip) => {
                    let r = (ip, ahora + VIDA_PARTIDO);
                    recordar(&mut self.partidos, TOPE_PARTIDOS, p, r, ahora);
                }
                None => _ = self.partidos.remove(&p),
            }
        }
        ip
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::nuevo_udp;
    use std::net::SocketAddrV4;

    const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
    const OTRO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 3);
    const RADMIN: Ipv4Addr = Ipv4Addr::new(26, 224, 160, 59);

    fn va(mio: u16, suyo: u16) -> Vec<u8> {
        nuevo_udp(
            SocketAddrV4::new(YO, mio),
            SocketAddrV4::new(OTRO, suyo),
            b"x",
        )
    }
    fn viene(suyo: u16, mio: u16) -> Vec<u8> {
        nuevo_udp(
            SocketAddrV4::new(OTRO, suyo),
            SocketAddrV4::new(YO, mio),
            b"x",
        )
    }

    #[test]
    fn vale_la_ultima_que_uso_y_caduca() {
        let (mut c, t) = (Charlas::default(), Instant::now());
        let s = Duration::from_secs;
        let sale = |c: &mut Charlas, otra, t| c.salio(&Vista::leer(&va(7, 9)).unwrap(), 3, otra, t);
        let entra = |c: &mut Charlas, suyo, lugar, t| {
            c.entra(&Vista::leer(&viene(suyo, 7)).unwrap(), lugar, t)
        };
        assert_eq!(entra(&mut c, 9, 3, t), None);
        sale(&mut c, Some(RADMIN), t);
        assert_eq!(entra(&mut c, 9, 3, t), Some(RADMIN));
        assert_eq!(entra(&mut c, 8, 3, t), None, "otro puerto");
        assert_eq!(entra(&mut c, 9, 4, t), None, "otra persona");
        // Mientras se hablen sigue viva.
        assert_eq!(entra(&mut c, 9, 3, t + s(299)), Some(RADMIN));
        assert_eq!(entra(&mut c, 9, 3, t + s(598)), Some(RADMIN));
        assert_eq!(entra(&mut c, 9, 3, t + s(899)), None);
        sale(&mut c, Some(RADMIN), t);
        sale(&mut c, None, t);
        assert_eq!(entra(&mut c, 9, 3, t), None);
    }

    #[test]
    fn no_crece_sin_tope() {
        let (mut c, t) = (Charlas::default(), Instant::now());
        for n in 0..5000u16 {
            let p = va(n + 1, 9);
            let t = t + Duration::from_millis(n.into());
            c.salio(&Vista::leer(&p).unwrap(), 3, Some(RADMIN), t);
            let mut p = viene(9, n + 1);
            (p[4], p[5], p[6]) = ((n >> 8) as u8, n as u8, 0x20);
            assert_eq!(c.entra(&Vista::leer(&p).unwrap(), 3, t), Some(RADMIN));
        }
        assert_eq!((c.vivas.len(), c.partidos.len()), (TOPE, TOPE_PARTIDOS));
        let ultima = viene(9, 5000);
        assert!(c.entra(&Vista::leer(&ultima).unwrap(), 3, t).is_some());
    }
}
