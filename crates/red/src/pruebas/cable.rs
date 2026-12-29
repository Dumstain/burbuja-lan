use super::*;
use crate::cierre::Motivo;
use comun::api::Camino;
use iroh::endpoint::{ConnectError, ConnectingError, ConnectionError, TransportErrorCode};
use std::{net::Ipv6Addr, time::Instant};

async fn abrir(e: &Escenario, ocultar_ip: bool) -> Cable {
    Cable::abrir(OpcionesCable {
        puentes: e.puentes(),
        ocultar_ip,
        ..OpcionesCable::default()
    })
    .await
    .unwrap()
}

/// Dos cables que ya se permiten y su enlace, visto desde cada lado.
pub(super) async fn enlazar(a: &Cable, b: &Cable) -> (Enlace, Enlace) {
    let (sa, sb) = (a.senas().await.unwrap(), b.senas().await.unwrap());
    a.permitir(&sb);
    b.permitir(&sa);
    let (ea, eb) = pronto(async { tokio::join!(a.llamar(&sb), b.contestar()) }).await;
    (ea.unwrap(), eb.unwrap())
}

pub(super) async fn directo(e: &Enlace) {
    let mut a = e.avisos();
    pronto(a.wait_for(|s| s.camino == Camino::Directo))
        .await
        .unwrap();
}

/// Espera a que los dos lados vayan directo. Con la PC llena, quien contesta puede no enterarse (ver [`Enlace::directo_sin_ver`]): `false`.
async fn directos(ea: &Enlace, eb: &Enlace) -> bool {
    directo(ea).await;
    let mut b = eb.avisos();
    pronto(async {
        loop {
            tokio::select! {
                r = b.wait_for(|s| s.camino == Camino::Directo) => return r.is_ok(),
                () = tokio::time::sleep(Duration::from_secs(1)) => if eb.directo_sin_ver() {
                    return false;
                }
            }
        }
    })
    .await
}

/// Llama otra vez cuando un lado no se enteró del camino directo. Pasa de vez en cuando; tantas seguidas ya es que no sale.
pub(super) async fn hasta_ir_directos(
    mut llamar: impl AsyncFnMut() -> (Enlace, Enlace),
) -> (Enlace, Enlace) {
    const INTENTOS: u32 = 8;
    for _ in 0..INTENTOS {
        let (ea, eb) = llamar().await;
        if directos(&ea, &eb).await {
            return (ea, eb);
        }
    }
    panic!("en {INTENTOS} intentos, el camino directo nunca salió de los dos lados");
}

pub(super) async fn par_directo() -> (Escenario, Cable, Cable, Enlace, Enlace) {
    let e = Escenario::nuevo().await;
    let (a, b) = (abrir(&e, false).await, abrir(&e, false).await);
    let (ea, eb) = hasta_ir_directos(async || enlazar(&a, &b).await).await;
    (e, a, b, ea, eb)
}

#[tokio::test(flavor = "multi_thread")]
async fn solo_entran_las_llaves_permitidas() {
    let e = Escenario::nuevo().await;
    let (a, b) = (abrir(&e, false).await, abrir(&e, false).await);
    assert_ne!(a.id(), b.id());
    assert!(a.me_toca_llamar(b.id()) != b.me_toca_llamar(a.id()));
    let (sa, sb) = (a.senas().await.unwrap(), b.senas().await.unwrap());
    assert!(!sb.sin_ip());
    assert_eq!(
        a.llamar(&sb).await.err(),
        Some(Error::NoPermitido),
        "ni siquiera llama a quien no permitió"
    );
    a.permitir(&sb);
    // B todavía no permite a A. Por el puente se le niega antes de cifrar nada.
    assert_eq!(pronto(a.llamar(&sb)).await.err(), Some(Error::NoPermitido));

    // Por IP directa, desde una dirección que no es de nadie: ni contesta.
    let secreto = sb.protocolo();
    let malo = intruso(&e, &secreto, true).await;
    let r = tokio::time::timeout(Duration::from_secs(2), malo.connect(por_ip(&b), &secreto)).await;
    assert!(r.is_err(), "contestó a un extraño");

    // Permitido A, los dos se enlazan.
    b.permitir(&sa);
    let (ea, eb) = pronto(async { tokio::join!(a.llamar(&sb), b.contestar()) }).await;
    let (ea, eb) = (ea.unwrap(), eb.unwrap());
    assert_eq!((ea.id(), eb.id()), (b.id(), a.id()));
    ea.control().mandar("hola").await.unwrap();
    assert_eq!(
        pronto(eb.control().recibir::<String>()).await.unwrap(),
        "hola"
    );

    // Ahora esa IP sí es conocida (es la misma PC que A). Quien no sabe el secreto no llega a terminar el saludo, que
    // es cuando iroh cuenta las demás direcciones de B.
    for malo in [&b"burbuja/cable/1"[..], &sa.protocolo()] {
        let ep = intruso(&e, malo, true).await;
        let r = pronto(ep.connect(por_ip(&b), malo)).await;
        let Err(ConnectError::Connecting {
            source:
                ConnectingError::ConnectionError {
                    source: ConnectionError::ConnectionClosed(c),
                    ..
                },
            ..
        }) = r
        else {
            panic!("terminó el saludo: {r:?}")
        };
        assert_eq!(
            c.error_code,
            TransportErrorCode::crypto(SIN_PROTOCOLO_COMUN)
        );
    }
    // Y quien lo sabe, porque estuvo en la sala, sigue necesitando una llave permitida.
    let malo = intruso(&e, &secreto, true).await;
    match pronto(malo.connect(por_ip(&b), &secreto)).await {
        Ok(c) => {
            let fin = Cierre::de(&pronto(c.closed()).await, None);
            assert_eq!(
                fin,
                Cierre {
                    motivo: Motivo::NoPermitido,
                    de_este_lado: false
                }
            );
        }
        Err(x) => assert_eq!(Error::al_llamar(&x), Error::NoPermitido),
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(300), b.contestar())
            .await
            .is_err()
    );
}

/// Quien abrió la burbuja enciende una VPN.
#[tokio::test]
async fn se_nota_si_la_ip_es_otra() {
    let e = Escenario::nuevo().await;
    let c = abrir(&e, false).await;
    let antes = c.senas().await.unwrap();
    assert!(c.senas_si_cambio(&antes).is_none());
    let otra = "127.0.0.9:5000".parse().unwrap();
    c.extremo().add_external_addr(otra).await;
    let ahora = pronto(async {
        loop {
            if let Some(s) = c.senas_si_cambio(&antes) {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    let ahora = ahora.await;
    assert!(ahora.id() == antes.id() && ahora.directas(true).any(|a| a == otra));
    assert!(c.senas_si_cambio(&ahora).is_none(), "ya se contó");
}

/// Alerta 120 de TLS, `no_application_protocol`.
const SIN_PROTOCOLO_COMUN: u8 = 120;

fn por_ip(c: &Cable) -> EndpointAddr {
    let a = c.extremo().addr();
    EndpointAddr::from_parts(a.id, a.ip_addrs().copied().map(TransportAddr::Ip))
}

/// Alguien que estuvo en la sala, o que finge venir de la IP de uno de ellos, empieza saludos que nunca termina.
#[tokio::test(flavor = "multi_thread")]
async fn los_saludos_a_medias_no_cierran_el_paso() {
    let e = Escenario::nuevo().await;
    let (a, b) = (abrir(&e, false).await, abrir(&e, false).await);
    let (sa, sb) = (a.senas().await.unwrap(), b.senas().await.unwrap());
    a.permitir(&sb);
    b.permitir(&sa);
    let victima = *b.extremo().addr().ip_addrs().next().unwrap();
    let sin_vuelta = tramo(["127.0.0.1:0", "127.0.0.1:0"], victima, false).await;
    let falsa = EndpointAddr::from_parts(b.extremo().id(), [TransportAddr::Ip(sin_vuelta.dir)]);
    let secreto = sb.protocolo();
    let mut malos = tokio::task::JoinSet::new();
    for _ in 0..4 {
        let ep = intruso(&e, &secreto, true).await;
        for _ in 0..12 {
            let (ep, falsa, secreto) = (ep.clone(), falsa.clone(), secreto.clone());
            malos.spawn(async move { drop(ep.connect(falsa, &secreto).await) });
        }
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    // Cada uno por donde puede: con todas las señas, y solo por el puente.
    let c = abrir(&e, true).await;
    let sc = c.senas().await.unwrap();
    b.permitir(&sc);
    c.permitir(&sb);
    for quien in [&a, &c] {
        let ahora = Instant::now();
        let (suyo, mio) = pronto(async { tokio::join!(quien.llamar(&sb), b.contestar()) }).await;
        let tardo = ahora.elapsed();
        println!("con el cable lleno de saludos a medias, entró en {tardo:?}");
        assert!(tardo < Duration::from_secs(2), "{tardo:?}");
        assert_eq!(
            (suyo.unwrap().id(), mio.unwrap().id()),
            (b.id(), quien.id())
        );
    }
}

/// Un enlace directo de A con B que pasa entero por un tramo: B solo tiene IPv6 y A solo IPv4, así que no hay otro.
async fn enlace_por_tramo(
    e: &Escenario,
    con_puente: bool,
) -> (Cable, Cable, Enlace, Enlace, Tramo) {
    let a = abrir(e, false).await;
    let o = OpcionesCable {
        puentes: e.puentes(),
        ..OpcionesCable::default()
    };
    let b = Cable::abrir_en(o, Ipv6Addr::LOCALHOST.into())
        .await
        .unwrap();
    let (sa, sb) = (a.senas().await.unwrap(), b.senas().await.unwrap());
    let a_real = *a.extremo().addr().ip_addrs().next().unwrap();
    let medio = tramo(["[::1]:0", "127.0.0.1:0"], a_real, true).await;
    // Como cualquier dirección de verdad: va en las señas y A la ofrece también dentro de la conexión.
    a.extremo().add_external_addr(medio.dir).await;
    let sa = sa.en(con_puente, vec![medio.dir]);
    a.permitir(&sb.en(con_puente, vec!["127.0.0.1:9".parse().unwrap()]));
    b.permitir(&sa);
    let (eb, ea) = pronto(async { tokio::join!(b.llamar(&sa), a.contestar()) }).await;
    let (ea, eb) = (ea.unwrap(), eb.unwrap());
    directo(&ea).await;
    directo(&eb).await;
    (a, b, ea, eb, medio)
}

/// El camino directo muere sin avisar a media partida: se sigue por el puente antes de que el juego eche a nadie.
#[tokio::test(flavor = "multi_thread")]
async fn si_muere_el_directo_sigue_por_el_puente() {
    let e = Escenario::nuevo().await;
    let (_a, _b, ea, eb, medio) = enlace_por_tramo(&e, true).await;
    let fin = Instant::now() + Duration::from_secs(8);
    let manda = async {
        let mut cada = tokio::time::interval(Duration::from_millis(20));
        while Instant::now() < fin {
            cada.tick().await;
            assert!(ea.mandar_paquete(0, false, b"a") && eb.mandar_paquete(0, false, b"b"));
        }
    };
    let hueco = async |x: &Enlace| {
        let (mut antes, mut peor) = (Instant::now(), Duration::ZERO);
        while let Ok(p) = tokio::time::timeout_at(fin.into(), x.recibir_paquete()).await {
            p.unwrap();
            peor = peor.max(antes.elapsed());
            antes = Instant::now();
        }
        peor.max(antes.elapsed())
    };
    let corta = async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        medio.cortado.store(true, Relaxed);
    };
    let (_, _, ha, hb) = tokio::join!(manda, corta, hueco(&ea), hueco(&eb));
    println!("silencio al morir el camino directo: {ha:?} y {hb:?}");
    assert!(ha.max(hb) < Duration::from_millis(4500), "{ha:?} {hb:?}");
    for x in [&ea, &eb] {
        assert_eq!(x.vista().camino, Camino::Puente);
    }
}

/// Si no hay puente al que pasar, un corte más largo que el aguante de un camino no rompe el enlace.
#[tokio::test(flavor = "multi_thread")]
async fn sin_otro_camino_espera_a_que_vuelva() {
    let e = Escenario::nuevo().await;
    let (_a, _b, ea, eb, medio) = enlace_por_tramo(&e, false).await;
    for x in [&ea, &eb] {
        assert!(x.control().conexion().paths().iter().all(|p| p.is_ip()));
    }
    // Sin que nadie mande nada, se nota que la otra punta está.
    for _ in 0..3 {
        let antes = [&ea, &eb].map(|x| x.vista().oidos);
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(ea.vista().oidos > antes[0] && eb.vista().oidos > antes[1]);
    }
    medio.cortado.store(true, Relaxed);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let callados = [&ea, &eb].map(|x| x.vista().oidos);
    tokio::time::sleep(Duration::from_millis(5700)).await;
    assert_eq!([&ea, &eb].map(|x| x.vista().oidos), callados);
    medio.cortado.store(false, Relaxed);
    let ahora = Instant::now();
    ea.control().mandar("sigo aquí").await.unwrap();
    let llego = pronto(eb.control().recibir::<String>()).await;
    assert_eq!(llego.unwrap(), "sigo aquí");
    println!("tras 6 s de corte, vuelve en {:?}", ahora.elapsed());
}

#[tokio::test(flavor = "multi_thread")]
async fn terminan_directo_y_siguen_sin_puente() {
    let (e, a, b, ea, eb) = par_directo().await;
    assert_eq!(a.puertos().len(), 1);
    assert_ne!(a.puertos(), b.puertos());
    let v = ea.vista();
    assert_eq!(v.camino, Camino::Directo);
    assert!(v.ida_y_vuelta.unwrap() < Duration::from_millis(300));
    // Se cae el puente: la partida no se entera.
    pronto(e.apagar()).await;
    for i in 0..40u8 {
        assert!(ea.mandar_paquete(0, false, &[i; 200]));
        assert_eq!(
            pronto(eb.recibir_paquete()).await.unwrap().datos[..],
            [i; 200]
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        (ea.vista().salida, eb.vista().entrada, ea.vista().entrada),
        (8000, 8000, 0)
    );
    assert_eq!(eb.vista().camino, Camino::Directo);
}

#[tokio::test(flavor = "multi_thread")]
async fn con_la_ip_oculta_nunca_hay_camino_directo() {
    let e = Escenario::nuevo().await;
    // Basta con que uno la oculte.
    let (a, b) = (abrir(&e, true).await, abrir(&e, false).await);
    let sa = a.senas().await.unwrap();
    assert!(sa.sin_ip() && a.puertos().is_empty() && a.extremo().bound_sockets().is_empty());
    let (ea, eb) = enlazar(&a, &b).await;
    let fin = tokio::time::Instant::now() + Duration::from_secs(4);
    let mut n = 0u16;
    while tokio::time::Instant::now() < fin {
        for x in [&ea, &eb] {
            assert_ne!(x.vista().camino, Camino::Directo);
            assert!(x.control().conexion().paths().iter().all(|p| p.is_relay()));
        }
        // Un paquete de tamaño completo, que por puente va en trozos.
        let d: Vec<u8> = (0..1400u16).map(|i| (i ^ n) as u8).collect();
        assert!(ea.mandar_paquete(3, true, &d));
        let p = pronto(eb.recibir_paquete()).await.unwrap();
        assert!(p.para == 3 && p.difusion && p.datos == d);
        n = n.wrapping_add(1);
    }
    // Lo que iroh le ofrece al otro dentro de la conexión sale de esta lista: que siga vacía es lo que cuenta.
    // `remote_info` solo enseña los caminos usados, no las direcciones ofrecidas.
    assert_eq!(a.extremo().addr().ip_addrs().count(), 0);
    let sabe = b.extremo().remote_info(a.extremo().id()).await.unwrap();
    assert!(
        sabe.addrs().all(|x| x.addr().is_relay()),
        "B usó una IP de A"
    );

    // Con la IP oculta no se acepta un puente escogido por otro.
    let trampa = Senas::inventadas(Llave::nueva().id(), Some("https://malo.org/"), vec![]);
    a.permitir(&trampa);
    assert_eq!(a.llamar(&trampa).await.err(), Some(Error::PuenteAjeno));
}

#[tokio::test(flavor = "multi_thread")]
async fn todos_los_tamanos_cruzan_el_cable() {
    let (_e, _a, _b, ea, eb) = par_directo().await;
    for n in 1..=PAQUETE_MAXIMO {
        let d: Vec<u8> = (0..n).map(|i| (i * 7 + n) as u8).collect();
        assert!(ea.mandar_paquete((n % 256) as u8, n % 3 == 0, &d), "{n}");
        let p = pronto(eb.recibir_paquete()).await.unwrap();
        assert!(
            p.datos == d && p.para == (n % 256) as u8 && p.difusion == (n % 3 == 0),
            "{n}"
        );
    }
    assert!(!ea.mandar_paquete(0, false, &[]));
    assert!(!ea.mandar_paquete(0, false, &[0; PAQUETE_MAXIMO + 1]));
    // Basura en crudo: se ignora y el enlace sigue.
    for basura in [
        &b""[..],
        b"\x11",
        b"\xff\xff\xff",
        b"\x21\x00\x00\x01\x09\x02x",
        b"\x12\x00viejo",
    ] {
        ea.control()
            .conexion()
            .send_datagram(bytes::Bytes::copy_from_slice(basura))
            .unwrap();
    }
    assert!(ea.mandar_paquete(0, false, b"sigo"));
    assert_eq!(
        pronto(eb.recibir_paquete()).await.unwrap().datos[..],
        b"sigo"[..]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn quitar_a_alguien_corta_su_enlace() {
    let (e, a, b, ea, eb) = par_directo().await;
    let c = abrir(&e, false).await;
    let (ec, _ea2) = enlazar(&c, &a).await;
    let mut aviso = ea.avisos();
    b.quitar(a.id());
    let motivo = Motivo::NoPermitido;
    let s = *pronto(aviso.wait_for(|s| s.cierre.is_some()))
        .await
        .unwrap();
    assert_eq!(
        s,
        EstadoEnlace {
            camino: Camino::Perdido,
            cierre: Some(Cierre {
                motivo,
                de_este_lado: false
            })
        }
    );
    assert_eq!(
        pronto(eb.terminado()).await,
        Cierre {
            motivo,
            de_este_lado: true
        }
    );
    assert_eq!(
        pronto(eb.recibir_paquete()).await,
        Err(Cierre {
            motivo,
            de_este_lado: true
        })
    );
    assert!(!ea.mandar_paquete(0, false, b"x"));
    assert_eq!(ea.vista().camino, Camino::Perdido);
    // No puede volver, y al otro miembro no le pasó nada.
    assert_eq!(
        pronto(a.llamar(&b.senas().await.unwrap())).await.err(),
        Some(Error::NoPermitido)
    );
    assert!(ec.avisos().borrow().cierre.is_none());
    a.dejar_solo(&Conocidos::new());
    assert_eq!(
        pronto(ec.terminado()).await,
        Cierre {
            motivo,
            de_este_lado: false
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn vuelve_a_enlazarse_enseguida() {
    let (_e, a, b, ea, eb) = par_directo().await;
    let sb = b.senas().await.unwrap();
    let ahora = std::time::Instant::now();
    drop(ea);
    assert_eq!(
        pronto(eb.terminado()).await,
        Cierre {
            motivo: Motivo::Adios,
            de_este_lado: false
        }
    );
    for _ in 0..3 {
        let (ea, eb) = pronto(async { tokio::join!(a.llamar(&sb), b.contestar()) }).await;
        let (ea, eb) = (ea.unwrap(), eb.unwrap());
        directo(&ea).await;
        ea.control().mandar(&7u8).await.unwrap();
        assert_eq!(pronto(eb.control().recibir::<u8>()).await, Ok(7));
        pronto(async { tokio::join!(ea.cerrar(), eb.control().recibir::<u8>()) })
            .await
            .1
            .unwrap_err();
    }
    assert!(
        ahora.elapsed() < Duration::from_secs(8),
        "tardó {:?}",
        ahora.elapsed()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn mandar_no_espera_ni_acumula() {
    let (_e, _a, _b, ea, eb) = par_directo().await;
    let (ea, n) = (Arc::new(ea), 20_000u32);
    let ahora = std::time::Instant::now();
    for i in 0..n {
        let mut d = [0u8; 1400];
        d[..4].copy_from_slice(&i.to_le_bytes());
        assert!(ea.mandar_paquete(0, false, &d));
    }
    let tardo = ahora.elapsed();
    assert!(tardo < Duration::from_secs(5), "{tardo:?}");
    // Nadie estaba leyendo: al volver solo quedan los más nuevos, no segundos de atraso.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut llegan = Vec::new();
    while let Ok(p) = tokio::time::timeout(Duration::from_millis(300), eb.recibir_paquete()).await {
        llegan.push(u32::from_le_bytes(
            p.unwrap().datos[..4].try_into().unwrap(),
        ));
    }
    assert!(
        llegan.len() * 1400 <= 256 * 1024,
        "se acumularon {}",
        llegan.len()
    );
    assert!(
        *llegan.last().unwrap() > n - 50,
        "el último en llegar fue {:?}",
        llegan.last()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn puerto_fijo() {
    let e = Escenario::nuevo().await;
    // Un puerto que ahora mismo está libre.
    let libre = std::net::UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let con = |p| OpcionesCable {
        puentes: e.puentes(),
        puerto: Some(p),
        ..OpcionesCable::default()
    };
    let a = Cable::abrir(con(libre)).await.unwrap();
    assert_eq!((a.puertos(), a.puerto_ocupado()), (vec![libre], false));
    let b = Cable::abrir(con(libre)).await.unwrap();
    assert!(b.puerto_ocupado() && b.puertos().len() == 1 && b.puertos() != a.puertos());
    pronto(a.cerrar()).await;
    assert_eq!(a.senas().await, Err(Error::Cerrada));
    assert!(a.contestar().await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn cada_uno_con_su_puente() {
    let (e1, e2) = (Escenario::nuevo().await, Escenario::nuevo().await);
    let (a, b) = (abrir(&e1, false).await, abrir(&e2, true).await);
    let (sa, sb) = (a.senas().await.unwrap(), b.senas().await.unwrap());
    a.permitir(&sb);
    b.permitir(&sa);
    // B oculta su IP y no conoce el puente de A: no lo llama, espera a que A lo llame a él.
    assert_eq!(b.llamar(&sa).await.err(), Some(Error::PuenteAjeno));
    let (ea, eb) = pronto(async { tokio::join!(a.llamar(&sb), b.contestar()) }).await;
    let (ea, eb) = (ea.unwrap(), eb.unwrap());
    assert!(eb.mandar_paquete(0, false, b"por tu puente"));
    assert_eq!(
        pronto(ea.recibir_paquete()).await.unwrap().datos[..],
        b"por tu puente"[..]
    );
    assert_eq!(ea.vista().camino, Camino::Puente);
}

#[tokio::test(flavor = "multi_thread")]
async fn entra_por_el_puente_y_pasa_a_directo() {
    let e = Escenario::nuevo().await;
    let (a, b) = (abrir(&e, false).await, abrir(&e, false).await);
    // Señas que solo dicen el puente: como quien llega desde una dirección que nadie conocía.
    let sin_ip = async |c: &Cable| c.senas().await.unwrap().en(true, vec![]);
    let (sa, sb) = (sin_ip(&a).await, sin_ip(&b).await);
    a.permitir(&sb);
    b.permitir(&sa);
    hasta_ir_directos(async || {
        let (ea, eb) = pronto(async { tokio::join!(a.llamar(&sb), b.contestar()) }).await;
        (ea.unwrap(), eb.unwrap())
    })
    .await;
    // Ya se aprendió su dirección: si se corta y vuelve a llamar por ella, se le abre.
    let (ea, eb) = pronto(async { tokio::join!(a.llamar(&sb), b.contestar()) }).await;
    directo(&ea.unwrap()).await;
    eb.unwrap();
}

/// A llama, y B atiende tan tarde que de su lado no ve el camino directo.
async fn par_a_medias() -> (Escenario, Cable, Cable, Enlace, Enlace) {
    let e = Escenario::nuevo().await;
    let (a, b) = (abrir(&e, false).await, abrir(&e, false).await);
    b.atender_tarde(Duration::from_secs(1));
    let (ea, eb) = enlazar(&a, &b).await;
    directo(&ea).await;
    hasta("se nota", async || eb.directo_sin_ver()).await;
    (e, a, b, ea, eb)
}

/// Con la PC llena, el camino directo se abre antes de que quien contesta esté apuntado, y de su lado se queda en el puente para siempre. Se nota, y
/// se arregla si es él quien llama.
#[tokio::test(flavor = "multi_thread")]
async fn quien_no_vio_el_camino_directo_lo_nota_y_llama() {
    let (_e, a, b, ea, eb) = par_a_medias().await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(eb.vista().camino, Camino::Puente);
    assert!(eb.directo_sin_ver() && !ea.directo_sin_ver());

    let sa = a.senas().await.unwrap();
    let (eb, ea) = pronto(async { tokio::join!(b.llamar(&sa), a.contestar()) }).await;
    let (eb, ea) = (eb.unwrap(), ea.unwrap());
    directo(&eb).await;
    assert!(!eb.directo_sin_ver());
    drop(ea);
}

/// Quien iba directo contesta tarde a la llamada siguiente: iroh le da por elegido el camino de la conexión vieja, que en la nueva no ha visto. El
/// enlace sirve, así que no nace «Buscando»: para la sala eso es haber perdido a la otra persona, y de ahí ya no salía.
#[tokio::test(flavor = "multi_thread")]
async fn un_enlace_nuevo_no_nace_sin_camino() {
    let (_e, a, b, _ea, _eb) = par_a_medias().await;
    a.atender_tarde(Duration::from_secs(1));
    let sa = a.senas().await.unwrap();
    let (eb, ea) = pronto(async { tokio::join!(b.llamar(&sa), a.contestar()) }).await;
    let (eb, ea) = (eb.unwrap(), ea.unwrap());
    assert_eq!(ea.vista().camino, Camino::Puente);
    directo(&eb).await;
    assert!(ea.directo_sin_ver() && !eb.directo_sin_ver());
}
