//! Lo que depende de lo que pasó antes, y quien intenta aprovecharse de ello.
mod ayuda;
use ayuda::*;
use comun::{
    api::Motivo,
    paquete::{TCP, UDP, bandera::*},
};
use escudo::{Causa::*, Dueno, Marca};

#[test]
fn tcp_que_empieza_esta_pc() {
    let mut b = pc();
    b.sale(&tcp(YO, 40000, ANA, 80, SYN)).unwrap();
    b.entra(&tcp(ANA, 80, YO, 40000, SYN | ACK)).unwrap();
    b.sale(&tcp(YO, 40000, ANA, 80, ACK)).unwrap();
    b.pasan(3_600_000);
    b.entra(&tcp(ANA, 80, YO, 40000, ACK | PSH)).unwrap();
    assert_eq!(
        b.entra(&tcp(BETO, 80, YO, 40000, ACK)),
        Err(SinFlujo),
        "otra persona no puede colarse"
    );
    assert_eq!(
        b.entra(&tcp(ANA, 81, YO, 40000, ACK)),
        Err(SinFlujo),
        "ni otro puerto de la misma"
    );
    assert_eq!(
        b.entra(&tcp(ANA, 80, YO, 40000, SYN)),
        Err(Nadie),
        "ni abrir otra por ese hueco"
    );
    b.entra(&tcp(ANA, 80, YO, 40000, FIN | ACK)).unwrap();
    b.sale(&tcp(YO, 40000, ANA, 80, FIN | ACK)).unwrap();
    b.pasan(121_000);
    assert_eq!(b.entra(&tcp(ANA, 80, YO, 40000, ACK)), Err(SinFlujo));
}

#[test]
fn tcp_que_empieza_alguien() {
    let b = pc();
    b.entra(&tcp(ANA, 40000, YO, 7777, SYN)).unwrap();
    b.sale(&tcp(YO, 7777, ANA, 40000, SYN | ACK)).unwrap();
    b.entra(&tcp(ANA, 40000, YO, 7777, ACK)).unwrap();
    assert_eq!(b.entra(&tcp(BETO, 40000, YO, 7777, ACK)), Err(SinFlujo));
    // El juego deja de aceptar gente, pero la partida sigue.
    b.pc.lock().unwrap().escuchas.clear();
    b.escudo.refrescar(b.ahora);
    b.entra(&tcp(ANA, 40000, YO, 7777, ACK)).unwrap();
    assert_eq!(b.entra(&tcp(ANA, 40001, YO, 7777, SYN)), Err(Nadie));
    // El puerto pasa a una herramienta: lo que quedaba abierto se corta.
    b.pc.lock().unwrap().escuchas = vec![escucha(false, "0.0.0.0", 7777, NODE, Dueno::Persona)];
    b.escudo.refrescar(b.ahora);
    assert_eq!(
        b.entra(&tcp(ANA, 40000, YO, 7777, ACK)),
        Err(Programa(Motivo::Trabajo))
    );
}

#[test]
fn udp_que_empieza_esta_pc() {
    let mut b = pc();
    let vuelta = udp(ANA, 27015, YO, 40000);
    assert_eq!(b.entra(&vuelta), Err(Nadie));
    b.sale(&udp(YO, 40000, ANA, 27015)).unwrap();
    b.entra(&vuelta).unwrap();
    assert_eq!(b.entra(&udp(BETO, 27015, YO, 40000)), Err(Nadie));
    assert_eq!(b.entra(&udp(ANA, 27016, YO, 40000)), Err(Nadie));
    // Que ella siga hablando no la mantiene abierta: hace falta que hable esta PC.
    for _ in 0..13 {
        b.pasan(10_000);
        let _ = b.entra(&vuelta);
    }
    assert_eq!(b.entra(&vuelta), Err(Nadie));
    // Un saludo a toda la sala no abre nada.
    b.sale(&udp(YO, 41000, TODOS, 27015)).unwrap();
    assert_eq!(b.entra(&udp(ANA, 27015, YO, 41000)), Err(Nadie));
}

fn servidor_java() -> Banco {
    let b = Banco::nuevo(vec![escucha(true, "0.0.0.0", 19132, JAVA, Dueno::Persona)]);
    b.escudo.marcar(vec![Marca::Programa(JAVA.into())]);
    b
}

/// El anfitrión cambia de juego y el servidor sigue encendido y contestando: con quien ya hablaba también se corta.
#[test]
fn udp_que_empieza_alguien_se_corta_al_cerrar() {
    // Por cómo se presentó Ana: directo al puerto, o preguntando a toda la sala quién tiene partida.
    for para in [YO, TODOS] {
        let mut b = servidor_java();
        b.entra(&udp(ANA, 40000, para, 19132)).unwrap();
        for _ in 0..30 {
            b.sale(&udp(YO, 19132, ANA, 40000)).unwrap();
            b.pasan(10_000);
            b.entra(&udp(ANA, 40000, YO, 19132)).unwrap();
        }
        b.escudo.marcar(vec![]);
        for _ in 0..20 {
            assert_eq!(
                b.entra(&udp(ANA, 40000, YO, 19132)),
                Err(Programa(Motivo::Trabajo)),
                "{para}"
            );
            b.sale(&udp(YO, 19132, ANA, 40000)).unwrap();
            b.pasan(1_000);
            b.escudo.refrescar(b.ahora);
        }
    }
}

/// Ana llena todo lo que se recuerda de ella para que su conversación parezca empezada por esta PC.
#[test]
fn llenar_la_memoria_no_cambia_quien_empezo() {
    let b = servidor_java();
    for p in 1..=20_000 {
        b.entra(&udp(ANA, p, YO, 19132)).unwrap();
        let _ = b.entra(&tcp(ANA, p, YO, 19132, SYN));
    }
    b.sale(&udp(YO, 19132, ANA, 1)).unwrap();
    b.escudo.marcar(vec![]);
    b.sale(&udp(YO, 19132, ANA, 1)).unwrap();
    assert_eq!(
        b.entra(&udp(ANA, 1, YO, 19132)),
        Err(Programa(Motivo::Trabajo))
    );
    // Lo que esta PC empieza desde otro puerto sigue volviendo.
    b.sale(&udp(YO, 41000, ANA, 1)).unwrap();
    b.entra(&udp(ANA, 1, YO, 41000)).unwrap();
}

#[test]
fn udp_cuando_el_puerto_cambia_de_manos() {
    let mut b = pc();
    // Uno lo empezó Ana y el otro esta PC: el servicio que hereda el puerto no tiene que ver con ninguno.
    b.entra(&udp(ANA, 40000, YO, 50001)).unwrap();
    b.sale(&udp(YO, 50001, ANA, 40000)).unwrap();
    b.sale(&udp(YO, 50001, BETO, 40000)).unwrap();
    b.entra(&udp(BETO, 40000, YO, 50001)).unwrap();
    b.pc.lock().unwrap().escuchas = vec![escucha(true, "0.0.0.0", 50001, SVCHOST, Dueno::Ajeno)];
    b.pasan(1_000);
    b.escudo.refrescar(b.ahora);
    for de in [ANA, BETO] {
        assert_eq!(
            b.entra(&udp(de, 40000, YO, 50001)),
            Err(Programa(Motivo::Sistema)),
            "{de}"
        );
    }
    // Un puerto que quedó libre y luego usa un programa de aquí para salir empieza de cero.
    b.pc.lock().unwrap().escuchas.clear();
    b.escudo.refrescar(b.ahora);
    b.sale(&udp(YO, 50001, ANA, 40000)).unwrap();
    b.entra(&udp(ANA, 40000, YO, 50001)).unwrap();
}

/// Lo que empezó esta PC sigue aunque el programa deje de ser de la sala.
#[test]
fn udp_que_empieza_esta_pc_sobrevive_al_cierre() {
    let b = servidor_java();
    b.sale(&udp(YO, 19132, ANA, 27015)).unwrap();
    b.entra(&udp(ANA, 27015, YO, 19132)).unwrap();
    b.escudo.marcar(vec![]);
    b.sale(&udp(YO, 19132, ANA, 27015)).unwrap();
    b.entra(&udp(ANA, 27015, YO, 19132)).unwrap();
    assert_eq!(
        b.entra(&udp(ANA, 27016, YO, 19132)),
        Err(Programa(Motivo::Trabajo))
    );
}

/// Beto gasta las lecturas tocando un puerto vacío; el anuncio de un programa recién abierto se calla igual.
#[test]
fn nadie_deja_escapar_un_anuncio() {
    let mut b = Banco::nuevo(vec![]);
    for vez in 0..100u16 {
        b.pasan(300);
        let _ = b.entra(&udp(BETO, 1, YO, 9));
        let puerto = 52000 + vez;
        b.pc.lock().unwrap().escuchas =
            vec![escucha(true, "0.0.0.0", puerto, DROPBOX, Dueno::Persona)];
        b.pasan(5);
        assert_eq!(b.sale(&udp(YO, puerto, TODOS, 17500)), Err(Ruido), "{vez}");
    }
    // Si se acaba de mirar y aún no se sabe de quién es, se calla; al volver a mirar, el juego sale.
    b.pc.lock().unwrap().escuchas = vec![escucha(true, "0.0.0.0", 50001, JUEGO, Dueno::Persona)];
    let busca = udp(YO, 50001, TODOS, 50001);
    assert_eq!(b.sale(&busca), Err(Ruido));
    b.pasan(300);
    b.sale(&busca).unwrap();
}

#[test]
fn trozos() {
    let mut b = pc();
    let primero = |p, id| trozo(udp(ANA, 40000, YO, p), id, 0, true);
    let resto = |de, id| trozo(ipv4(UDP, de, YO, &[7; 64]), id, 1376, false);
    b.entra(&primero(50001, 1)).unwrap();
    b.entra(&resto(ANA, 1)).unwrap();
    assert_eq!(b.entra(&resto(ANA, 2)), Err(Trozo));
    assert_eq!(
        b.entra(&resto(BETO, 1)),
        Err(Trozo),
        "los números de cada persona son suyos"
    );
    assert_eq!(b.entra(&primero(445, 3)), Err(Cerrado));
    assert_eq!(b.entra(&resto(ANA, 3)), Err(Trozo));
    // Reusar el número de uno aceptado para colar otro que no.
    assert_eq!(b.entra(&primero(445, 1)), Err(Cerrado));
    assert_eq!(b.entra(&resto(ANA, 1)), Err(Trozo));
    b.entra(&primero(50001, 4)).unwrap();
    // Un origen falso que acaba en el mismo número no toca lo de Ana.
    assert_eq!(
        b.entra(&trozo(udp("10.0.0.1", 1, YO, 50001), 4, 0, true)),
        Err(Origen)
    );
    b.entra(&resto(ANA, 4)).unwrap();
    b.pasan(6_000);
    assert_eq!(b.entra(&resto(ANA, 4)), Err(Trozo));

    b.sale(&trozo(udp(YO, 50001, TODOS, 50001), 8, 0, true))
        .unwrap();
    b.sale(&trozo(ipv4(UDP, YO, TODOS, &[7; 64]), 8, 1376, false))
        .unwrap();
}

#[test]
fn ecos_y_errores() {
    let mut b = pc();
    assert_eq!(
        (0..100)
            .filter(|_| b.entra(&icmp(ANA, YO, 8, 1, b"")).is_ok())
            .count(),
        10
    );
    assert!(
        b.entra(&icmp(BETO, YO, 8, 1, b"")).is_ok(),
        "el tope de Ana no afecta a Beto"
    );
    b.pasan(1_000);
    assert!(b.entra(&icmp(ANA, YO, 8, 1, b"")).is_ok());

    b.sale(&icmp(YO, ANA, 8, 77, b"")).unwrap();
    b.entra(&icmp(ANA, YO, 0, 77, b"")).unwrap();
    assert_eq!(b.entra(&icmp(ANA, YO, 0, 78, b"")), Err(SinFlujo));

    let mandado = udp(YO, 40000, ANA, 27015);
    let queja = |de: &str, p: &[u8]| icmp(de, YO, 3, 0, p);
    assert_eq!(
        b.entra(&queja(ANA, &mandado)),
        Err(SinFlujo),
        "aún no le mandé nada"
    );
    b.sale(&mandado).unwrap();
    b.entra(&queja(ANA, &mandado[..28])).unwrap();
    assert_eq!(
        b.entra(&queja(BETO, &mandado)),
        Err(SinFlujo),
        "solo se queja quien lo recibió"
    );
    assert_eq!(
        b.entra(&queja(ANA, &udp(ANA, 27015, YO, 40000))),
        Err(SinFlujo),
        "cita algo que no salió de aquí"
    );
    for corte in 0..28 {
        assert_eq!(
            b.entra(&queja(ANA, &mandado[..corte])),
            Err(SinFlujo),
            "cita cortada en {corte}"
        );
    }
    let largo = (0..200)
        .filter(|_| b.entra(&queja(ANA, &mandado)).is_ok())
        .count();
    assert!(largo < 50, "{largo}");
    // El juego de esta PC contestó a quien ya se fue.
    b.entra(&tcp(BETO, 40000, YO, 7777, SYN)).unwrap();
    b.entra(&queja(BETO, &tcp(YO, 7777, BETO, 40000, SYN | ACK)))
        .unwrap();
}

#[test]
fn llenar_las_tablas_no_estorba_a_otros() {
    let b = pc();
    // Beto juega, y esta PC tiene algo suyo con Beto y con Ana.
    b.entra(&tcp(BETO, 40000, YO, 7777, SYN)).unwrap();
    b.entra(&tcp(BETO, 40000, YO, 7777, ACK)).unwrap();
    b.sale(&udp(YO, 41000, BETO, 27015)).unwrap();
    b.sale(&tcp(YO, 42000, ANA, 80, SYN)).unwrap();
    // Ana manda de todo.
    for i in 0..=65535u16 {
        let _ = b.entra(&tcp(ANA, i, YO, 7777, SYN));
        let _ = b.entra(&udp(ANA, i, YO, 50001));
        let _ = b.entra(&trozo(udp(ANA, 1, YO, 50001), i, 0, true));
        let _ = b.entra(&icmp(ANA, YO, 8, i, b""));
    }
    b.entra(&tcp(BETO, 40000, YO, 7777, ACK)).unwrap();
    b.entra(&udp(BETO, 27015, YO, 41000)).unwrap();
    b.entra(&icmp(BETO, YO, 8, 1, b"")).unwrap();
    b.entra(&trozo(udp(BETO, 1, YO, 50001), 1, 0, true))
        .unwrap();
    b.entra(&trozo(ipv4(UDP, BETO, YO, &[0; 16]), 1, 1376, false))
        .unwrap();
    b.entra(&tcp(ANA, 80, YO, 42000, SYN | ACK))
        .expect("ni a lo que esta PC empezó con ella");
}

#[test]
fn la_basura_no_tumba_ni_abre() {
    let mut s = 88172645463325252u64;
    let mut azar = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    // Lo que sale va a otro escudo: así no abre nada en el que se está probando.
    let (mut b, salida) = (pc(), pc());
    let (mut leidos, mut pasaron) = (0, 0);
    for i in 0..300_000u32 {
        let largo = 20 + azar() as usize % 80;
        let mut p: Vec<u8> = (0..largo).map(|_| azar() as u8).collect();
        p[0] = if i % 5 == 0 { p[0] } else { 0x45 };
        p[2..4].copy_from_slice(&(largo as u16).to_be_bytes());
        if i % 3 != 0 {
            p[6..8].fill(0);
        }
        p[9] = [1, 6, 17, p[9]][i as usize % 4];
        p[12..15].copy_from_slice(&[192, 168, 213]);
        p[16..20].copy_from_slice(&ip([YO, TODOS][i as usize % 2]).octets());
        if p[9] == 17 && largo >= 28 && i % 3 != 0 {
            p[24..26].copy_from_slice(&(largo as u16 - 20).to_be_bytes());
        }
        let Some(v) = comun::paquete::Vista::leer(&p) else {
            continue;
        };
        leidos += 1;
        if b.escudo.entra(&v, b.ahora) == escudo::Veredicto::Pasa {
            pasaron += 1;
            // Sin que esta PC haya mandado nada, solo hay tres formas de entrar.
            let abierto = [50001, 4445, 7777, 9003].contains(&v.puerto_para);
            assert!(
                v.trozo || v.proto == 1 && v.cuerpo[0] == 8 || abierto,
                "{v:?}"
            );
            assert!(v.proto != TCP || abierto);
        }
        p[12..16].copy_from_slice(&ip(YO).octets());
        if let Some(v) = comun::paquete::Vista::leer(&p) {
            let _ = salida.escudo.sale(&v, b.ahora);
        }
        if i % 1000 == 0 {
            b.pasan(1000);
        }
    }
    assert!(leidos > 100_000 && pasaron > 0, "{leidos} {pasaron}");
}

#[test]
fn varios_hilos_a_la_vez() {
    let b = pc();
    std::thread::scope(|s| {
        for persona in 3..11 {
            let b = &b;
            s.spawn(move || {
                let de = format!("192.168.213.{persona}");
                for i in 0..5_000u16 {
                    b.entra(&tcp(&de, i, YO, 7777, SYN)).unwrap();
                    b.sale(&tcp(YO, 7777, &de, i, SYN | ACK)).unwrap();
                    b.entra(&udp(&de, i, YO, 50001)).unwrap();
                }
            });
        }
        s.spawn(|| {
            (0..200).for_each(|i| {
                b.escudo.refrescar(b.ahora);
                b.escudo.a_mano(3000, false, i % 2 == 0);
                b.escudo.vista();
            })
        });
    });
    assert_eq!(b.escudo.vista().detenidos, 0);
}
