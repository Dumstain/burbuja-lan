//! Un juego que manda su dirección dentro de los datos, y manda la que no es: la de Radmin VPN, la de WSL o la de la casa. Así falló Blur la
//! primera vez que se jugó de verdad.
use super::{
    intruso::{Dentro, Intruso, SalaFalsa, a_tiempo, lee, manda, manda_en_sala},
    pc::{carga, udp},
    *,
};
use crate::mensajes::{Lista, MsjPuerta, MsjSala};
use comun::paquete::Vista;
use std::net::Ipv4Addr;

const RADMIN: &str = "26.224.160.59";
const WSL: &str = "172.29.240.1";
const RATO: Duration = Duration::from_millis(700);
const PLAZO: Duration = Duration::from_secs(4);

fn ip(n: &Nodo) -> Ipv4Addr {
    n.estado().sala.as_ref().unwrap().mi_ip.unwrap()
}
fn dir(s: &str) -> Ipv4Addr {
    s.parse().unwrap()
}
/// Lo siguiente que le llega a un programa de esa PC: de quién, para quién y qué dice.
#[track_caller]
fn oye(n: &Nodo) -> (Ipv4Addr, Ipv4Addr, Vec<u8>) {
    let (_, p) = n.pc.recibir(PLAZO).expect("no llegó nada");
    let v = Vista::leer(&p).unwrap();
    (v.de, v.para, carga(&p).to_vec())
}
/// Lo mismo, sin los avisos a todos: los de otras partidas también le llegan.
#[track_caller]
fn oye_lo_suyo(n: &Nodo) -> (Ipv4Addr, Ipv4Addr, Vec<u8>) {
    loop {
        let x = oye(n);
        if !x.1.is_broadcast() {
            return x;
        }
    }
}
#[track_caller]
fn pide_otras(n: &Nodo, esperadas: &[&str]) {
    let desde = Instant::now();
    let mut quiere: Vec<_> = esperadas.iter().map(|s| dir(s)).collect();
    quiere.sort();
    loop {
        let mut v = n.pc.programas().otras();
        v.sort();
        if v == quiere {
            return;
        }
        assert!(desde.elapsed() < PACIENCIA, "{}: {v:?}", n.nombre());
        thread::sleep(Duration::from_millis(50));
    }
}

/// `dice`: la dirección que manda el juego de quien crea la partida.
#[track_caller]
fn se_juega(crea: &Nodo, entra: &Nodo, dice: Ipv4Addr) {
    let (yo, su_ip) = (ip(entra), ip(crea));
    crea.pc.mandar(udp(
        su_ip,
        PUERTO_JUEGO,
        Ipv4Addr::BROADCAST,
        PUERTO_JUEGO,
        dice.to_string().as_bytes(),
    ));
    let anuncio = (su_ip, Ipv4Addr::BROADCAST, dice.to_string().into());
    while oye(entra) != anuncio {}
    // Entra a la partida en la dirección que leyó, y espera la respuesta de esa misma.
    for (va, viene) in [
        (
            udp(yo, 40_000, dice, PUERTO_JUEGO, b"quiero entrar"),
            udp(su_ip, PUERTO_JUEGO, yo, 40_000, b"pasa"),
        ),
        (
            tcp(yo, 40_001, dice, PUERTO_JUEGO, 2, b"quiero entrar"),
            tcp(su_ip, PUERTO_JUEGO, yo, 40_001, 0x12, b"pasa"),
        ),
    ] {
        assert!(entra.pc.mandar(va), "salió por otra tarjeta");
        assert_eq!(oye_lo_suyo(crea), (yo, su_ip, b"quiero entrar".into()));
        assert!(crea.pc.mandar(viene));
        assert_eq!(oye_lo_suyo(entra), (dice, yo, b"pasa".into()));
    }
}

#[test]
fn el_juego_manda_la_direccion_que_no_es() {
    let todos = ["Ana", "Beto", "Caro"].map(Nodo::nuevo);
    let [ana, beto, caro] = &todos;
    ana.pc.con_direccion(RADMIN, 8);
    ana.pc.con_direccion(WSL, 20);
    ana.pc.con_direccion("8.8.4.4", 24);
    beto.pc.con_direccion("26.1.2.3", 8);
    beto.pc.con_direccion("192.168.1.40", 24);
    // Caro y Beto tienen la misma en su casa.
    caro.pc.con_direccion("192.168.1.40", 24);
    sala_de(&[ana, beto, caro]);
    pide_otras(ana, &["26.1.2.3", "192.168.1.40"]);
    pide_otras(beto, &[RADMIN, WSL]);
    pide_otras(caro, &[RADMIN, WSL, "26.1.2.3"]);
    for dice in [RADMIN, WSL] {
        se_juega(ana, beto, dir(dice));
        se_juega(ana, caro, dir(dice));
    }
    // También entre dos que no abrieron la burbuja.
    se_juega(beto, caro, dir("26.1.2.3"));
    // La que dicen dos es de quien llegó antes: su lugar es menor.
    se_juega(beto, ana, dir("192.168.1.40"));

    // Lo que siempre está cerrado lo sigue estando, y las páginas de los aparatos de una casa tampoco se buscan ahí.
    for puerto in [445, 139, 3389, 80, 443] {
        assert!(
            beto.pc
                .mandar(tcp(ip(beto), 7, dir(RADMIN), puerto, 2, &[]))
        );
    }
    assert!(ana.pc.recibir(RATO).is_none());
    // Por la dirección de la burbuja todo sigue igual.
    se_juega(ana, beto, ip(ana));

    // Quien se va se lleva las suyas.
    beto.bien(Orden::Salir);
    pide_otras(caro, &[RADMIN, WSL]);
}

fn direccion_de_carga(d: &Dentro) -> Option<Ipv4Addr> {
    let p = a_tiempo(PLAZO, d.enlace.recibir_paquete())?.ok()?;
    Vista::leer(&p.datos).map(|v| v.para)
}

/// Un invitado con un programa cambiado: ni manda a los demás a donde no debe, ni se queda con lo que es de otros.
#[test]
fn quien_miente_sobre_sus_direcciones_no_gana_nada() {
    let ana = Nodo::nuevo("Ana");
    ana.pc.con_direccion("192.168.1.40", 24);
    let enlace = abrir(&ana);
    let x = Intruso::nuevo();
    let d = x.entrar(&ana, &enlace);
    let dice = |v: Vec<Ipv4Addr>| manda_en_sala(&d.enlace, &MsjSala::TambienSoy(v));
    dice(vec![dir("8.8.8.8")]);
    dice(vec![dir(RADMIN), dir("1.1.1.1")]);
    dice((0..300).map(|n| Ipv4Addr::from((10 << 24) + n)).collect());
    dice(vec![dir(RADMIN), dir(RADMIN)]);
    // Lo que solo puede contar quien abrió la burbuja.
    manda_en_sala(&d.enlace, &MsjSala::Tambien(vec![(2, vec![dir(RADMIN)])]));
    thread::sleep(Duration::from_secs(3));
    assert_eq!(ana.pc.programas().otras(), [Ipv4Addr::UNSPECIFIED; 0]);
    // La mía y una de la burbuja no son suyas, aunque lo diga; la que sí, vale.
    let [a, b, c, _] = ip(&ana).octets();
    dice(vec![
        dir("192.168.1.40"),
        Ipv4Addr::new(a, b, c, 9),
        dir(WSL),
    ]);
    pide_otras(&ana, &[WSL]);
    // Y lo que se le mande le llega por su dirección de la burbuja, como todo.
    assert!(
        ana.pc
            .mandar(udp(ip(&ana), 7, dir(WSL), PUERTO_JUEGO, b"x"))
    );
    let para = std::iter::from_fn(|| direccion_de_carga(&d)).next();
    assert_eq!(para, Some(Ipv4Addr::new(a, b, c, 2)));
}

/// Quien abrió la burbuja tiene una versión que no sabe nada de esto.
#[test]
fn con_un_anfitrion_de_antes_todo_sigue_igual() {
    let beto = Nodo::nuevo("Beto");
    beto.pc.con_direccion(RADMIN, 8);
    let x = Intruso::nuevo();
    let s = SalaFalsa::con_invitado(&x, &beto);
    let yo = x.ficha(&x.llave, x.id(), 1, &s.clave, s.senas.clone());
    manda(&s.hilo, &s.pasa(vec![yo.clone()]));
    let (senas, firma) = lee(&s.hilo, |m| match m {
        MsjPuerta::Aqui { senas, firma, .. } => Some((senas, firma)),
        _ => None,
    });
    s.cable.permitir(&senas);
    let enlace = MUNDO.0.block_on(s.cable.llamar(&senas)).unwrap();
    let mut el = x.ficha(&x.llave, beto.id(), 2, &s.clave, senas);
    el.firma = firma;
    let gente = vec![yo, el];
    manda_en_sala(&enlace, &MsjSala::Lista(Lista { version: 2, gente }));
    beto.espera("dentro", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
    // Beto cuenta las suyas, y nadie le hace caso.
    let dicho = a_tiempo(PACIENCIA, async {
        loop {
            if let Ok(MsjSala::TambienSoy(v)) = enlace.control().recibir().await {
                return v;
            }
        }
    });
    assert_eq!(dicho, Some(vec![dir(RADMIN)]));
    let (yo, su_ip) = (ip(&beto), crate::reparto::ip_en(ip(&beto), 1));
    assert!(beto.pc.mandar(udp(yo, 7, su_ip, PUERTO_JUEGO, b"va")));
    assert!(a_tiempo(PLAZO, enlace.recibir_paquete()).is_some());
    enlace.mandar_paquete(0, false, &udp(su_ip, PUERTO_JUEGO, yo, 7, b"viene"));
    assert_eq!(oye(&beto), (su_ip, yo, b"viene".into()));
    assert_eq!(beto.pc.programas().otras(), [Ipv4Addr::UNSPECIFIED; 0]);
}
