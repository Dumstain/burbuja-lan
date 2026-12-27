use super::*;
use crate::pruebas::{Pc, tcp};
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
struct Anota(Mutex<Vec<(u8, bool)>>, Mutex<Vec<Vec<u8>>>);
impl Boca for Anota {
    fn mandar(&self, para: u8, difusion: bool, datos: &[u8]) -> bool {
        self.0.lock().unwrap().push((para, difusion));
        self.1.lock().unwrap().push(datos.to_vec());
        true
    }
}
impl Anota {
    fn ver(&self) -> Vec<(u8, bool)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
    fn datos(&self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.1.lock().unwrap())
    }
}

/// Yo en `yo`, con gente en `otros`; cada quien su enlace.
fn sala(
    yo: u8,
    otros: &[u8],
    por_anfitrion: &[u8],
) -> (Reparto, HashMap<u8, Arc<Anota>>, Programas) {
    sala_con(yo, otros, por_anfitrion, &[])
}
/// `otras`: direcciones de otras tarjetas, y el lugar de quien las tiene.
fn sala_con(
    yo: u8,
    otros: &[u8],
    por_anfitrion: &[u8],
    otras: &[(Ipv4Addr, u8)],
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
        otras: Arc::new(otras.iter().copied().collect()),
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
        otras: Arc::default(),
    };
    r.poner(Some(t));
    let seguidos = (0..100)
        .filter(|_| r.sale(&udp(2, JUEGO, 255, JUEGO)) == Fin::Tope)
        .count();
    assert!(seguidos > 50, "{seguidos}");
}

const RADMIN: Ipv4Addr = Ipv4Addr::new(26, 224, 160, 59);
const WSL: Ipv4Addr = Ipv4Addr::new(172, 29, 240, 1);
fn entre(de: Ipv4Addr, puerto: u16, para: Ipv4Addr, su_puerto: u16, datos: &[u8]) -> Vec<u8> {
    nuevo_udp(
        SocketAddrV4::new(de, puerto),
        SocketAddrV4::new(para, su_puerto),
        datos,
    )
}
/// Lo siguiente que le llegó a un programa de aquí.
fn oye(p: &Programas) -> Vec<u8> {
    let r = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let espera = async {
        let plazo = std::time::Duration::from_secs(5);
        tokio::time::timeout(plazo, p.recibir()).await
    };
    r.block_on(espera).unwrap().unwrap().to_vec()
}

#[test]
fn a_otra_direccion_y_de_vuelta() {
    let (r, b, p) = sala_con(2, &[1, 3, 4], &[4], &[(RADMIN, 3), (WSL, 4)]);
    // Sale como si el juego hubiera usado la dirección de la burbuja, y la respuesta entra como si viniera de la que usó.
    assert_eq!(r.sale(&entre(ip(2), 7, RADMIN, JUEGO, b"hola")), Fin::Salio);
    assert_eq!(b[&3].datos(), [udp(2, 7, 3, JUEGO)]);
    r.llega(&cable(3), de_red(0, udp(3, JUEGO, 2, 7)));
    assert_eq!(oye(&p), entre(RADMIN, JUEGO, ip(2), 7, b"hola"));
    // Lo mismo por TCP.
    let va = |para| tcp(ip(2), 7, para, JUEGO, 2, b"");
    let viene = |de| tcp(de, JUEGO, ip(2), 7, 0x12, b"si");
    assert_eq!(r.sale(&va(RADMIN)), Fin::Salio);
    let salio = &b[&3].datos()[0];
    let v = Vista::leer(salio).unwrap();
    assert_eq!((v.de, v.para, v.puerto_de), (ip(2), ip(3), 7));
    let mut bien = salio.clone();
    comun::paquete::arreglar_sumas(&mut bien);
    assert_eq!(*salio, bien, "las sumas");
    r.llega(&cable(3), de_red(0, viene(ip(3))));
    assert_eq!(oye(&p), viene(RADMIN));
    // Por el anfitrión, diciendo para quién.
    b[&1].ver();
    assert_eq!(r.sale(&entre(ip(2), 7, WSL, JUEGO, b"x")), Fin::Salio);
    assert_eq!((b[&1].ver(), b[&4].ver()), (vec![(4, false)], vec![]));
    r.llega(&cable(1), de_red(0, udp(4, JUEGO, 2, 7)));
    assert_eq!(oye(&p), entre(WSL, JUEGO, ip(2), 7, b"hola"));

    // Lo que no es respuesta a eso no cambia: otro puerto, un aviso a todos, otra persona.
    for normal in [udp(3, 9, 2, JUEGO), udp(3, JUEGO, 255, JUEGO)] {
        r.llega(&cable(3), de_red(0, normal.clone()));
        assert_eq!(oye(&p), normal);
    }
    // Si el juego vuelve a la dirección de la burbuja, la respuesta viene de ella.
    r.sale(&udp(2, 7, 3, JUEGO));
    r.llega(&cable(3), de_red(0, udp(3, JUEGO, 2, 7)));
    assert_eq!(oye(&p), udp(3, JUEGO, 2, 7));
}

#[test]
fn por_otra_direccion_tampoco_se_abre_nada() {
    let (r, b, _p) = sala_con(2, &[1, 3], &[], &[(RADMIN, 3), (WSL, 9)]);
    for cerrado in [445, 139, 3389] {
        let p = tcp(ip(2), 7, RADMIN, cerrado, 2, b"");
        assert_eq!(r.sale(&p), Fin::Escudo, "{cerrado}");
    }
    for pagina in [80, 443, 8080] {
        let p = tcp(ip(2), 7, RADMIN, pagina, 2, b"");
        assert_eq!(r.sale(&p), Fin::SinCamino, "{pagina}");
    }
    let mut eco = entre(ip(2), 0x0800, RADMIN, 0, b"eco");
    eco[9] = comun::paquete::ICMP;
    assert_eq!(r.sale(&eco), Fin::SinCamino);
    assert_eq!(
        r.sale(&entre(ip(2), 5555, RADMIN, JUEGO, b"x")),
        Fin::Tunel,
        "el cable no se mete por ahí"
    );
    assert_eq!(
        r.sale(&entre(ip(3), 7, RADMIN, JUEGO, b"x")),
        Fin::Origen,
        "nadie habla por otra PC"
    );
    assert_eq!(
        r.sale(&entre(ip(2), 7, WSL, JUEGO, b"x")),
        Fin::SinCamino,
        "su dueño ya no está"
    );
    let desconocida = Ipv4Addr::new(10, 1, 1, 1);
    assert_ne!(
        r.sale(&entre(ip(2), 7, desconocida, JUEGO, b"x")),
        Fin::Salio
    );
    // Nadie puede decir desde fuera que viene de una de ellas.
    let falsa = de_red(0, entre(RADMIN, 1, ip(2), JUEGO, b"x"));
    assert_eq!(r.llega(&cable(3), falsa), Fin::Origen);
    assert!(b[&3].ver().is_empty() && b[&1].ver().is_empty());
}

/// Como lo parte el sistema cuando no cabe en la tarjeta.
fn partir(p: &[u8], id: u16) -> Vec<Vec<u8>> {
    const CABEN: usize = 1376;
    let cuerpo = &p[20..];
    let trozos = cuerpo.chunks(CABEN).enumerate();
    trozos
        .map(|(i, c)| {
            let mut t = [&p[..20], c].concat();
            let sigue = (i + 1) * CABEN < cuerpo.len();
            let donde = (i * CABEN / 8) as u16 | if sigue { 0x2000 } else { 0 };
            t[2..4].copy_from_slice(&((20 + c.len()) as u16).to_be_bytes());
            t[4..6].copy_from_slice(&id.to_be_bytes());
            t[6..8].copy_from_slice(&donde.to_be_bytes());
            comun::paquete::arreglar_sumas(&mut t);
            t
        })
        .collect()
}
/// Lo que recibe el programa, si todas las sumas están bien.
fn juntar(trozos: &[Vec<u8>]) -> Vec<u8> {
    let mut p = trozos[0][..20].to_vec();
    for t in trozos {
        let mut bien = t.clone();
        comun::paquete::arreglar_sumas(&mut bien);
        assert_eq!(*t, bien);
        p.extend(&t[20..]);
    }
    let largo = p.len() as u16;
    p[2..4].copy_from_slice(&largo.to_be_bytes());
    p[4..8].fill(0);
    let como_llego = p.clone();
    comun::paquete::arreglar_sumas(&mut p);
    assert_eq!(p[20..], como_llego[20..], "la suma de UDP");
    p
}

#[test]
fn lo_partido_tambien_va_y_vuelve() {
    let (r, b, p) = sala_con(2, &[1, 3], &[], &[(RADMIN, 3)]);
    let datos: Vec<u8> = (0..4000).map(|n| n as u8).collect();
    let trozos = partir(&entre(ip(2), 7, RADMIN, JUEGO, &datos), 77);
    assert_eq!(trozos.len(), 3);
    for t in &trozos {
        assert_eq!(r.sale(t), Fin::Salio);
    }
    let salio = juntar(&b[&3].datos());
    assert_eq!(salio, entre(ip(2), 7, ip(3), JUEGO, &datos));

    let respuesta = partir(&entre(ip(3), JUEGO, ip(2), 7, &datos), 88);
    for t in &respuesta {
        r.llega(&cable(3), de_red(0, t.clone()));
    }
    let llego: Vec<_> = respuesta.iter().map(|_| oye(&p)).collect();
    assert_eq!(juntar(&llego), entre(RADMIN, JUEGO, ip(2), 7, &datos));

    // El mismo número en un paquete que no es de esa conversación.
    for t in partir(&entre(ip(3), 9, ip(2), JUEGO, &datos), 88) {
        r.llega(&cable(3), de_red(0, t.clone()));
        assert_eq!(oye(&p), t);
    }
}
