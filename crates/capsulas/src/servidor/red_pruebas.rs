use super::*;
use tokio::time::timeout as plazo;

const YO: Ipv4Addr = Ipv4Addr::LOCALHOST;
const OTRO: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);
/// Solo se agota si algo no llega nunca: con la PC llena, lo que sí llega puede tardar segundos.
const PLAZO: Duration = Duration::from_secs(20);

/// Un puerto que estaba libre hace un momento. Ya no es de nadie: otra prueba u otro programa puede tomarlo antes que quien lo pidió.
fn libre(udp: bool) -> Puerto {
    let numero = if udp {
        std::net::UdpSocket::bind((YO, 0)).unwrap().local_addr()
    } else {
        std::net::TcpListener::bind((YO, 0)).unwrap().local_addr()
    };
    Puerto {
        udp,
        numero: numero.unwrap().port(),
    }
}

/// Una red en un puerto libre; si se lo ganan, en otro. `del_juego` dice cuáles son del juego según el que tocó.
async fn en_uno_libre(udp: bool, del_juego: impl Fn(Puerto) -> Vec<Puerto>) -> (Puerto, Red) {
    for _ in 0..50 {
        let p = libre(udp);
        if let Ok(red) = Red::abrir(YO, &[p], &del_juego(p)).await {
            return (p, red);
        }
    }
    panic!("ningún puerto libre se dejó abrir");
}

/// El mismo puerto en esta PC y en la de otro, sin soltarlo desde que se encontró.
async fn de_los_dos() -> (u16, UdpSocket, UdpSocket) {
    for _ in 0..50 {
        let local = UdpSocket::bind((YO, 0)).await.unwrap();
        let puerto = local.local_addr().unwrap().port();
        if let Ok(suyo) = UdpSocket::bind((OTRO, puerto)).await {
            return (puerto, local, suyo);
        }
    }
    panic!("ningún puerto estaba libre en las dos");
}

async fn oye(s: &UdpSocket) -> (Vec<u8>, SocketAddr) {
    let mut lugar = [0; 16];
    let (n, de) = plazo(PLAZO, s.recv_from(&mut lugar))
        .await
        .expect("no llegó nada")
        .unwrap();
    (lugar[..n].to_vec(), de)
}

#[track_caller]
fn mandar(red: &Red, puerto: u16, a: Senas, datos: &[u8]) {
    let destinos = red.destinos(puerto, a).expect("sí le toca");
    red.mandar_udp(puerto, &destinos, datos);
}

#[tokio::test]
async fn a_esta_pc_solo_se_le_contesta() {
    let (p, mut red) = en_uno_libre(true, |_| vec![]).await;
    let vecino = UdpSocket::bind((YO, 0)).await.unwrap();
    let suyo = vecino.local_addr().unwrap().port();
    assert!(
        red.destinos(p.numero, (YO, suyo)).is_none(),
        "nadie ha hablado todavía"
    );
    vecino.send_to(b"yo primero", (YO, p.numero)).await.unwrap();
    assert!(matches!(red.llegada().await, Llegada::Udp { de, .. } if de == (YO, suyo)));
    mandar(&red, p.numero, (YO, suyo), b"hola");
    assert_eq!(oye(&vecino).await.0, b"hola");
}

#[tokio::test]
async fn el_padre_no_deja_salir_aunque_el_hijo_mienta() {
    let (p, red) = en_uno_libre(true, |_| vec![]).await;
    for (ip, puerto) in [
        ([8, 8, 8, 8], 53),
        ([192, 168, 0, 1], 80),
        ([224, 0, 2, 60], 4445),
        ([127, 0, 1, 1], 9),
        ([127, 0, 0, 2], 0),
        ([127, 0, 0, 2], 445),
        ([127, 0, 0, 255], 1900),
    ] {
        assert!(
            red.destinos(p.numero, (ip.into(), puerto)).is_none(),
            "{ip:?}:{puerto}"
        );
    }
    assert!(
        red.destinos(p.numero ^ 1, (OTRO, 9999)).is_none(),
        "puerto que no es suyo"
    );
    assert_eq!(
        red.destinos(p.numero, (OTRO, 9999)),
        Some(vec![SocketAddrV4::new(OTRO, 9999)])
    );
}

/// Un programa de esta PC oye «en todas las direcciones», como casi todos, y no habló primero.
#[tokio::test]
async fn un_aviso_llega_a_la_sala_y_no_a_los_programas_de_esta_pc() {
    let (ajeno, juego) = (de_los_dos().await, de_los_dos().await);
    let del_juego = Puerto {
        udp: true,
        numero: juego.0,
    };
    let (p, mut red) = en_uno_libre(true, |_| vec![del_juego]).await;
    let otro = UdpSocket::bind((YO, 0)).await.unwrap();
    let persona = |ip: Ipv4Addr| Persona {
        nombre: "x".into(),
        ip,
        anfitrion: false,
    };
    red.udp[&p.numero].writable().await.unwrap();
    // Yo mismo, alguien, y dos direcciones que no son de nadie.
    red.poner_gente(&[
        persona(YO),
        persona(OTRO),
        persona(Ipv4Addr::new(8, 8, 8, 8)),
        persona(Ipv4Addr::new(127, 0, 0, 255)),
    ]);
    for ((puerto, local, suyo), aqui) in [(ajeno, false), (juego, true)] {
        for todos in [Ipv4Addr::BROADCAST, Ipv4Addr::new(127, 0, 0, 255)] {
            mandar(&red, p.numero, (todos, puerto), b"aviso");
            // Sale después: si es lo primero que oye el programa de esta PC, el aviso no le llegó.
            otro.send_to(b"despues", (YO, puerto)).await.unwrap();
            let aviso = (b"aviso".to_vec(), SocketAddr::from((YO, p.numero)));
            assert_eq!(oye(&suyo).await, aviso, "a la sala sí");
            if aqui {
                assert_eq!(oye(&local).await, aviso, "el juego de esta PC sí");
            }
            assert_eq!(oye(&local).await.0, b"despues", "declarado: {aqui}");
        }
    }
    // Ni a sí mismo, aunque su puerto esté entre los del juego.
    let (juego, red) = en_uno_libre(true, |p| vec![p]).await;
    assert_eq!(
        red.destinos(juego.numero, (Ipv4Addr::BROADCAST, juego.numero)),
        Some(vec![])
    );
}

#[tokio::test]
async fn puerto_ocupado_dice_cual() {
    let ocupa = std::net::TcpListener::bind((YO, 0)).unwrap();
    let p = Puerto {
        udp: false,
        numero: ocupa.local_addr().unwrap().port(),
    };
    let e = Red::abrir(YO, &[p], &[]).await.err().unwrap();
    assert_eq!(
        (e.campo, e.es.as_str()),
        (p.to_string(), "ya lo usa otro programa")
    );
}

#[tokio::test]
async fn tope_por_persona_y_cola_llena() {
    let (p, mut red) = en_uno_libre(false, |_| vec![]).await;
    let mut tubos = Vec::new();
    for _ in 0..TOPE_POR_PERSONA + 1 {
        tubos.push(TcpStream::connect((YO, p.numero)).await.unwrap());
    }
    let mut ids = Vec::new();
    while ids.len() < TOPE_POR_PERSONA {
        let llegada = plazo(PLAZO, red.llegada()).await.expect("faltan");
        let Llegada::Conecto { conexion, .. } = llegada else {
            panic!("todavía nadie habla ni cuelga")
        };
        ids.push(conexion);
    }
    // Al que sobra se le cuelga, y de él no se sabe nada.
    let mut lugar = [0; 4];
    let sobra = tubos.last_mut().unwrap().read(&mut lugar);
    let colgado = tokio::select! {
        r = plazo(PLAZO, sobra) => r.expect("sigue conectado"),
        _ = red.llegada() => panic!("se atendió al que sobra"),
    };
    assert!(matches!(colgado, Ok(0) | Err(_)));
    // Uno que no lee nunca: se le corta en vez de guardar memoria sin fin.
    for _ in 0..200 {
        red.mandar_tcp(ids[0], vec![0; 64 << 10]);
    }
    assert!(!red.conexiones.contains_key(&ids[0]));
    // Lo último que se mandó antes de colgar sí llega.
    red.mandar_tcp(ids[1], b"adios".to_vec());
    red.colgar(ids[1]);
    let mut todo = Vec::new();
    plazo(PLAZO, tubos[1].read_to_end(&mut todo))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(todo, b"adios");
}
