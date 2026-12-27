use super::*;
use crate::pruebas::Pc;
use adaptador::{Programas, de_mentira};
use bytes::Bytes;
use comun::paquete::nuevo_udp;
use std::net::SocketAddrV4;

const RED: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 0);
fn ip(lugar: u8) -> Ipv4Addr {
    ip_en(RED, lugar)
}
fn udp(de: u8, puerto: u16, para: u8, su_puerto: u16) -> Vec<u8> {
    nuevo_udp(
        SocketAddrV4::new(ip(de), puerto),
        SocketAddrV4::new(ip(para), su_puerto),
        b"hola",
    )
}
fn de_red(para: u8, datos: Vec<u8>) -> Paquete {
    let difusion = es_difusion(Vista::leer(&datos).unwrap().para);
    Paquete {
        para,
        difusion,
        datos: Bytes::from(datos),
    }
}
fn cable(n: u8) -> Id {
    red::Llave::de_bytes(&[n; 32]).id()
}

/// Apunta lo que le mandan.
#[derive(Default)]
struct Anota(Mutex<Vec<(u8, bool)>>);
impl Boca for Anota {
    fn mandar(&self, para: u8, difusion: bool, _: &[u8]) -> bool {
        self.0.lock().unwrap().push((para, difusion));
        true
    }
}
impl Anota {
    fn ver(&self) -> Vec<(u8, bool)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

/// Yo en `yo`, con gente en `otros`; cada quien su enlace.
fn sala(
    yo: u8,
    otros: &[u8],
    por_anfitrion: &[u8],
) -> (Reparto, HashMap<u8, Arc<Anota>>, Programas) {
    let bocas: HashMap<u8, Arc<Anota>> = otros.iter().map(|l| (*l, Arc::default())).collect();
    let (tarjeta, programas) = de_mentira(ip(yo));
    let r = Reparto::nuevo();
    r.poner(Some(Tabla {
        mi_ip: ip(yo),
        soy_anfitrion: yo == 1,
        puestos: otros
            .iter()
            .map(|l| Puesto {
                lugar: *l,
                cable: cable(*l),
                enlace: Some(bocas[l].clone()),
                por_anfitrion: por_anfitrion.contains(l),
            })
            .collect(),
        puertos_del_cable: vec![5555],
        escudo: Arc::new(Pc::default().escudo_de(ip(yo))),
        tarjeta: Some(tarjeta),
    }));
    (r, bocas, programas)
}
const JUEGO: u16 = crate::pruebas::PUERTO_JUEGO;

#[test]
fn salir() {
    let (r, b, _p) = sala(2, &[1, 3, 4], &[4]);
    assert_eq!(r.sale(&udp(2, 1, 3, JUEGO)), Fin::Salio);
    assert_eq!((b[&3].ver(), b[&1].ver()), (vec![(0, false)], vec![]));
    assert_eq!(r.sale(&udp(2, 1, 4, JUEGO)), Fin::Salio);
    assert_eq!(
        (b[&4].ver(), b[&1].ver()),
        (vec![], vec![(4, false)]),
        "por el anfitrión, diciendo para quién"
    );
    assert_eq!(r.sale(&udp(2, JUEGO, 255, JUEGO)), Fin::Salio);
    assert_eq!(
        (b[&1].ver(), b[&3].ver(), b[&4].ver()),
        (vec![(0, true), (4, true)], vec![(0, true)], vec![])
    );

    assert_eq!(
        r.sale(&udp(2, 1, 9, JUEGO)),
        Fin::SinCamino,
        "ahí no hay nadie"
    );
    assert_eq!(
        r.sale(&udp(3, 1, 4, JUEGO)),
        Fin::Origen,
        "un programa no habla por otra PC"
    );
    assert_eq!(
        r.sale(&udp(2, 5555, 3, JUEGO)),
        Fin::Tunel,
        "el cable no viaja dentro de sí mismo"
    );
    assert_eq!(r.sale(b"basura"), Fin::Raro);
    r.poner(None);
    assert_eq!(r.sale(&udp(2, 1, 3, JUEGO)), Fin::SinTarjeta);
}

#[test]
fn entrar() {
    let (r, _b, _p) = sala(2, &[1, 3, 4], &[]);
    assert_eq!(
        r.llega(&cable(3), de_red(0, udp(3, 1, 2, JUEGO))),
        Fin::Entro
    );
    assert_eq!(
        r.llega(&cable(3), de_red(0, udp(3, 1, 255, JUEGO))),
        Fin::Entro
    );
    assert_eq!(
        r.llega(&cable(1), de_red(0, udp(4, 1, 2, JUEGO))),
        Fin::Entro,
        "el anfitrión puede traer lo de otro"
    );
    assert_eq!(
        r.llega(&cable(3), de_red(0, udp(4, 1, 2, JUEGO))),
        Fin::Origen,
        "los demás no"
    );
    assert_eq!(
        r.llega(&cable(1), de_red(0, udp(9, 1, 2, JUEGO))),
        Fin::Origen,
        "ni él de quien no está"
    );
    let ajena = nuevo_udp(
        "10.0.0.3:1".parse().unwrap(),
        SocketAddrV4::new(ip(2), JUEGO),
        b"x",
    );
    assert_eq!(r.llega(&cable(3), de_red(0, ajena)), Fin::Origen);
    assert_eq!(
        r.llega(&cable(7), de_red(0, udp(3, 1, 2, JUEGO))),
        Fin::Extrano
    );
    assert_eq!(
        r.llega(&cable(3), de_red(4, udp(3, 1, 4, JUEGO))),
        Fin::NoMeToca,
        "un invitado no reenvía"
    );
    let mentira = Paquete {
        para: 0,
        difusion: true,
        datos: udp(3, 1, 2, JUEGO).into(),
    };
    assert_eq!(
        r.llega(&cable(3), mentira),
        Fin::Raro,
        "dice ser para todos y no lo es"
    );
    assert_eq!(
        r.llega(&cable(3), de_red(0, udp(3, 1, 2, 445))),
        Fin::Escudo
    );
    assert_eq!(r.cuenta(Fin::Entro), 3);
}

#[test]
fn reenviar() {
    let (r, b, _p) = sala(1, &[2, 3], &[]);
    assert_eq!(
        r.llega(&cable(2), de_red(3, udp(2, 1, 3, JUEGO))),
        Fin::Reenviado
    );
    assert_eq!((b[&3].ver(), b[&2].ver()), (vec![(0, false)], vec![]));
    assert_eq!(
        r.llega(&cable(2), de_red(3, udp(2, JUEGO, 255, JUEGO))),
        Fin::Reenviado
    );
    assert_eq!(b[&3].ver(), vec![(0, true)]);
    assert_eq!(
        r.llega(&cable(2), de_red(3, udp(3, 1, 3, JUEGO))),
        Fin::Origen,
        "ni a través del anfitrión"
    );
    assert_eq!(
        r.llega(&cable(2), de_red(3, udp(2, 1, 4, JUEGO))),
        Fin::Raro,
        "la cabecera dice otra persona"
    );
    assert_eq!(
        r.llega(&cable(2), de_red(2, udp(2, 1, 2, JUEGO))),
        Fin::SinCamino,
        "no vuelve a quien lo mandó"
    );
    assert_eq!(
        r.llega(&cable(2), de_red(9, udp(2, 1, 9, JUEGO))),
        Fin::SinCamino
    );
}

#[test]
fn topes() {
    let (r, b, _p) = sala(2, &[1, 3], &[]);
    let fines: Vec<Fin> = (0..2000)
        .map(|_| r.sale(&udp(2, JUEGO, 255, JUEGO)))
        .collect();
    let salieron = fines.iter().filter(|f| **f == Fin::Salio).count();
    assert!((600..900).contains(&salieron), "{salieron} {}", r.resumen());
    assert_eq!(b[&3].ver().len(), salieron);
    // Lo que va a una sola persona no tiene tope.
    assert!((0..2000).all(|_| r.sale(&udp(2, 1, 3, JUEGO)) == Fin::Salio));
    // Cambiar la tabla no regala una ráfaga nueva.
    let t = Tabla {
        mi_ip: ip(2),
        soy_anfitrion: false,
        puestos: vec![],
        puertos_del_cable: vec![],
        escudo: Arc::new(Pc::default().escudo_de(ip(2))),
        tarjeta: None,
    };
    r.poner(Some(t));
    let seguidos = (0..100)
        .filter(|_| r.sale(&udp(2, JUEGO, 255, JUEGO)) == Fin::Tope)
        .count();
    assert!(seguidos > 50, "{seguidos}");
}
