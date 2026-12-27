//! Avisos de juegos que salen por otra tarjeta: cuáles interesan, cómo se reescriben y cómo no repetirlos. Son
//! funciones puras; quien captura está en `windows/captura.rs`.
use crate::MAX_PAQUETE;
use comun::paquete::{UDP, Vista, cambiar};
use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    net::Ipv4Addr,
    time::{Duration, Instant},
};

pub const SSDP: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
/// Ruido del sistema, que además cuenta cosas de la PC: DHCP, NetBIOS, SSDP, WS-Discovery, mDNS y LLMNR.
const RUIDO: [u16; 8] = [67, 68, 137, 138, 1900, 3702, 5353, 5355];

/// Una dirección de esta PC en una tarjeta que no es la nuestra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fisica {
    pub ip: Ipv4Addr,
    /// La última de su red; 255.255.255.255 si la red es tan chica que no tiene.
    pub difusion: Ipv4Addr,
}
impl Fisica {
    pub fn nueva(ip: Ipv4Addr, prefijo: u8) -> Self {
        let resto = if prefijo > 30 {
            u32::MAX
        } else {
            u32::MAX >> prefijo
        };
        Fisica {
            ip,
            difusion: (ip.to_bits() | resto).into(),
        }
    }
}

/// Si `p` es un aviso que nació en esta PC y salió por `f`, lo devuelve como si hubiera salido por la tarjeta virtual.
pub fn reescribir(
    p: &[u8],
    f: Fisica,
    virtual_ip: Ipv4Addr,
    grupos: &[Ipv4Addr],
) -> Option<Vec<u8>> {
    // Por aquí pasa todo el UDP de la PC: primero lo barato.
    if p.len() > MAX_PAQUETE || p.get(12..16)? != f.ip.octets() {
        return None;
    }
    let v = Vista::leer(p)?;
    let para = match v.para {
        Ipv4Addr::BROADCAST => v.para,
        x if x == f.difusion => {
            let [a, b, c, _] = virtual_ip.octets();
            Ipv4Addr::new(a, b, c, 255)
        }
        x if grupos.contains(&x) => x,
        _ => return None,
    };
    if v.proto != UDP || v.trozo || RUIDO.contains(&v.puerto_de) || RUIDO.contains(&v.puerto_para) {
        return None;
    }
    let mut p = p.to_vec();
    cambiar(&mut p, virtual_ip, para);
    Some(p)
}

/// Mientras una tarjeta siga mandando un aviso, las copias que salgan por otras se descartan.
const TITULAR: Duration = Duration::from_secs(1);
/// Windows enseña dos veces lo que sale: al mandarlo y al oírlo él mismo, con el mismo número de paquete.
const ECO: Duration = Duration::from_millis(200);
const MAX_VISTOS: usize = 256;

struct Visto {
    clave: u64,
    /// Por qué tarjeta salió primero (su IP).
    via: Ipv4Addr,
    ultimo: Instant,
    ids: [Option<(u16, Instant)>; 8],
    turno: usize,
}
/// Muchos juegos mandan el mismo aviso por todas las tarjetas de la PC, y Windows repite algunos. A la burbuja tiene que
/// llegar uno solo, pero sin callar al juego que manda siempre lo mismo una y otra vez.
#[derive(Default)]
pub struct Antirrepeticion {
    azar: RandomState,
    vistos: Vec<Visto>,
}
impl Antirrepeticion {
    /// `true` si hay que dejarlo pasar. `via` es la IP de la tarjeta por la que salió. Lo que no sea UDP entero pasa.
    pub fn pasa(&mut self, p: &[u8], via: Ipv4Addr, ahora: Instant) -> bool {
        let Some((v, datos)) = Vista::leer(p).and_then(|v| Some((v, v.datos_udp()?))) else {
            return true;
        };
        let hace = |t: Instant| ahora.saturating_duration_since(t);
        // El destino no cuenta: cada tarjeta tiene su propio «para todos».
        let clave = self.azar.hash_one((v.puerto_de, v.puerto_para, datos));
        self.vistos.retain(|x| hace(x.ultimo) < TITULAR);
        let Some(x) = self.vistos.iter_mut().find(|x| x.clave == clave) else {
            if self.vistos.len() == MAX_VISTOS {
                self.vistos.remove(0);
            }
            let mut ids = [None; 8];
            ids[0] = Some((v.id, ahora));
            self.vistos.push(Visto {
                clave,
                via,
                ultimo: ahora,
                ids,
                turno: 1,
            });
            return true;
        };
        if x.via != via
            || x.ids
                .iter()
                .flatten()
                .any(|(id, t)| *id == v.id && hace(*t) < ECO)
        {
            return false;
        }
        x.ultimo = ahora;
        x.ids[x.turno % 8] = Some((v.id, ahora));
        x.turno += 1;
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::{TCP, arreglar_sumas, nuevo_udp};
    use std::net::SocketAddrV4;

    const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
    const CASA: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 40);
    const GRUPO: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);

    fn udp(de: Ipv4Addr, pd: u16, para: [u8; 4], pp: u16, datos: &[u8]) -> Vec<u8> {
        nuevo_udp(
            SocketAddrV4::new(de, pd),
            SocketAddrV4::new(para.into(), pp),
            datos,
        )
    }
    fn con_id(mut p: Vec<u8>, id: u16) -> Vec<u8> {
        p[4..6].copy_from_slice(&id.to_be_bytes());
        arreglar_sumas(&mut p);
        p
    }

    #[test]
    fn final_de_cada_red() {
        for (prefijo, fin) in [
            (24, [192, 168, 1, 255]),
            (16, [192, 168, 255, 255]),
            (26, [192, 168, 1, 63]),
            (31, [255; 4]),
            (32, [255; 4]),
            (0, [255; 4]),
        ] {
            assert_eq!(
                Fisica::nueva(CASA, prefijo).difusion,
                Ipv4Addr::from(fin),
                "/{prefijo}"
            );
        }
    }

    #[test]
    fn reescribe_solo_avisos_propios() {
        let f = Fisica::nueva(CASA, 24);
        let r = |p: &[u8]| reescribir(p, f, YO, &[GRUPO]);
        for (para, queda) in [
            ([255; 4], [255; 4]),
            ([192, 168, 1, 255], [192, 168, 213, 255]),
            (GRUPO.octets(), GRUPO.octets()),
        ] {
            let nuevo = r(&udp(CASA, 50001, para, 50001, b"hay partida")).unwrap();
            // Idéntico a uno nacido en la tarjeta virtual, sumas incluidas.
            assert_eq!(nuevo, udp(YO, 50001, queda, 50001, b"hay partida"));
        }
        // Una suma sin calcular (la tarjeta física lo hace después) sale corregida.
        let mut sin_suma = udp(CASA, 1, [255; 4], 2, b"x");
        sin_suma[26..28].fill(0);
        assert_eq!(r(&sin_suma).unwrap(), udp(YO, 1, [255; 4], 2, b"x"));

        assert!(r(&udp(CASA, 1, [192, 168, 1, 7], 2, b"a una sola PC")).is_none());
        assert!(r(&udp(CASA, 1, [192, 168, 2, 255], 2, b"otra red")).is_none());
        assert!(r(&udp(CASA, 1, [239, 9, 9, 9], 2, b"grupo no pedido")).is_none());
        assert!(
            r(&udp(
                Ipv4Addr::new(192, 168, 1, 9),
                1,
                [255; 4],
                2,
                b"de otra PC"
            ))
            .is_none()
        );
        for ruido in RUIDO {
            assert!(
                r(&udp(CASA, ruido, [255; 4], 4000, b"x")).is_none()
                    && r(&udp(CASA, 4000, [255; 4], ruido, b"x")).is_none(),
                "{ruido}"
            );
        }
        assert!(r(&udp(CASA, 1, [255; 4], 2, &[0; MAX_PAQUETE - 28])).is_some());
        assert!(r(&udp(CASA, 1, [255; 4], 2, &[0; MAX_PAQUETE - 27])).is_none());
        let mut trozo = udp(CASA, 1, [255; 4], 2, b"partido");
        trozo[6] = 0x20;
        let mut tcp = udp(CASA, 1, [255; 4], 2, &[0x50; 40]);
        tcp[9] = TCP;
        for mala in [&trozo[..], &tcp, &trozo[..10], &[], &[0xff; 100]] {
            assert!(r(mala).is_none());
        }
    }

    #[test]
    fn uno_solo_por_aviso() {
        let (mut a, t0) = (Antirrepeticion::default(), Instant::now());
        let en = |ms| t0 + Duration::from_millis(ms);
        let otra = Ipv4Addr::new(10, 0, 0, 5);
        let aviso = |id| con_id(udp(YO, 50001, [255; 4], 50001, b"hay partida"), id);
        // Un juego que manda lo mismo cada 100 ms por tres tarjetas, con eco en cada una.
        for i in 0..50u16 {
            let t = i as u64 * 100;
            assert!(a.pasa(&aviso(i), CASA, en(t)), "vuelta {i}");
            for (via, id, ms) in [
                (CASA, i, 1),
                (otra, 900 + i, 2),
                (YO, 700 + i, 3),
                (otra, 900 + i, 4),
            ] {
                assert!(!a.pasa(&aviso(id), via, en(t + ms)), "vuelta {i} por {via}");
            }
        }
        // Si la primera deja de mandar, otra toma su lugar.
        assert!(!a.pasa(&aviso(1), otra, en(5000)));
        assert!(a.pasa(&aviso(2), otra, en(6100)));
        assert!(!a.pasa(&aviso(3), CASA, en(6150)));
        // Dos avisos seguidos y sus dos ecos después.
        let b = |id| con_id(udp(YO, 7, [255; 4], 7, b"b"), id);
        assert!(a.pasa(&b(10), CASA, en(7000)) && a.pasa(&b(11), CASA, en(7000)));
        assert!(!a.pasa(&b(10), CASA, en(7001)) && !a.pasa(&b(11), CASA, en(7001)));
        // Otro contenido u otro puerto es otro aviso.
        assert!(a.pasa(&con_id(udp(YO, 7, [255; 4], 7, b"c"), 10), otra, en(7001)));
        assert!(a.pasa(&con_id(udp(YO, 7, [255; 4], 8, b"b"), 10), otra, en(7001)));
    }

    #[test]
    fn la_memoria_no_crece() {
        let (mut a, t) = (Antirrepeticion::default(), Instant::now());
        for i in 0..5000u32 {
            assert!(a.pasa(&udp(YO, 1, [255; 4], 2, &i.to_be_bytes()), CASA, t));
        }
        assert_eq!(a.vistos.len(), MAX_VISTOS);
        assert!(a.pasa(b"basura", CASA, t));
    }
}
