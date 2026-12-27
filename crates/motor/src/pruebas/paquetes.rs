use super::{
    pc::{carga, tcp, udp},
    *,
};
use comun::{api::Camino, paquete::Vista};
use std::{collections::HashMap, net::Ipv4Addr};

fn ip(n: &Nodo) -> Ipv4Addr {
    n.estado().sala.as_ref().unwrap().mi_ip.unwrap()
}
const RATO: Duration = Duration::from_millis(700);
const PLAZO: Duration = Duration::from_secs(4);

#[test]
fn cuatro_en_malla() {
    let todos = ["Ana", "Beto", "Caro", "Dani"].map(Nodo::nuevo);
    let v: Vec<&Nodo> = todos.iter().collect();
    sala_de(&v);
    let grande = vec![7u8; 1400 - 28];
    for a in &v {
        for b in v.iter().filter(|b| b.id() != a.id()) {
            let (de, para) = (ip(a), ip(b));
            let marca = format!("{de}>{para}").into_bytes();
            let paquetes = [
                udp(de, 40000, para, PUERTO_JUEGO, &marca),
                udp(de, 40000, para, PUERTO_JUEGO, &grande),
                tcp(de, 40001, para, PUERTO_JUEGO, 2, &[]),
            ];
            for p in &paquetes {
                assert!(a.pc.programas().mandar(p.clone()));
            }
            let mut llegaron: Vec<_> = (0..3)
                .map(|_| b.pc.recibir(PLAZO).expect("se perdió un paquete").1)
                .collect();
            for p in &paquetes {
                // El escudo achica el MSS de un SYN si hace falta, así que del TCP se mira la carga y los puertos.
                let i = llegaron.iter().position(|l| {
                    let (x, y) = (Vista::leer(l).unwrap(), Vista::leer(p).unwrap());
                    (x.de, x.para, x.puerto_de, x.proto) == (y.de, y.para, y.puerto_de, y.proto)
                        && carga(l) == carga(p)
                });
                llegaron.remove(i.expect("llegó distinto"));
            }
            // La respuesta del TCP vuelve a un puerto donde nadie escucha: pasa porque la conversación la empezó `a`.
            b.pc.programas()
                .mandar(tcp(para, PUERTO_JUEGO, de, 40001, 0x12, b"si"));
            assert_eq!(carga(&a.pc.recibir(PLAZO).expect("la vuelta").1), b"si");
        }
    }
    // Un aviso a todos llega una vez a cada quien, y a mí no me vuelve.
    for a in &v {
        for destino in [Ipv4Addr::BROADCAST, crate::reparto::ip_en(ip(a), 255)] {
            a.pc.programas().mandar(udp(
                ip(a),
                PUERTO_JUEGO,
                destino,
                PUERTO_JUEGO,
                b"hay partida?",
            ));
        }
    }
    for a in &v {
        let mut cuenta: HashMap<Ipv4Addr, usize> = HashMap::new();
        for p in a.pc.todo(RATO) {
            assert_eq!(carga(&p), b"hay partida?");
            *cuenta.entry(Vista::leer(&p).unwrap().de).or_default() += 1;
        }
        let esperado: HashMap<_, _> = v
            .iter()
            .filter(|b| b.id() != a.id())
            .map(|b| (ip(b), 2))
            .collect();
        assert_eq!(cuenta, esperado, "{}", a.nombre());
    }
    // Hacerse pasar por otro no llega a nadie, y lo que sale del propio cable tampoco.
    let [ana, beto, caro, _] = &todos;
    ana.pc
        .programas()
        .mandar(udp(ip(beto), 40000, ip(caro), PUERTO_JUEGO, b"soy beto"));
    assert!(caro.pc.recibir(RATO).is_none());
}

#[test]
fn sin_enlace_directo_pasa_por_el_anfitrion() {
    let todos = ["Ana", "Beto", "Caro", "Dani"].map(Nodo::nuevo);
    let [ana, beto, caro, dani] = &todos;
    beto.sin_enlace_con.lock().unwrap().insert(caro.id());
    caro.sin_enlace_con.lock().unwrap().insert(beto.id());
    let enlace = abrir(ana);
    for n in [beto, caro, dani] {
        n.bien(Orden::AbrirEnlace(enlace.clone()));
    }
    for (x, y) in [(beto, caro), (caro, beto)] {
        x.espera("pasar por el anfitrión", |e| {
            let g = e.sala.as_ref().map(|s| &s.gente);
            g.is_some_and(|g| {
                g.iter()
                    .any(|m| m.id == y.id() && m.camino == Camino::Anfitrion && m.ms.is_some())
            })
        });
    }
    for n in [ana, beto, caro] {
        n.espera("con Dani, directo", |_| {
            n.miembro(dani.id())
                .is_some_and(|m| m.camino == Camino::Directo)
        });
    }
    for (x, y) in [(beto, caro), (caro, beto)] {
        x.pc.programas()
            .mandar(udp(ip(x), 1, ip(y), PUERTO_JUEGO, b"por arriba"));
        assert_eq!(
            carga(&y.pc.recibir(PLAZO).expect("no llegó").1),
            b"por arriba"
        );
    }
    for n in [ana, dani] {
        assert!(n.pc.recibir(RATO).is_none(), "nadie más lo ve");
    }
    // Un aviso a todos: una sola vez a cada quien, también al que va por el rodeo.
    beto.pc.programas().mandar(udp(
        ip(beto),
        PUERTO_JUEGO,
        Ipv4Addr::BROADCAST,
        PUERTO_JUEGO,
        b"a todos",
    ));
    for n in [ana, caro, dani] {
        assert_eq!(n.pc.todo(RATO).len(), 1, "{}", n.nombre());
    }
    // Si vuelve a haber camino, se usa.
    beto.sin_enlace_con.lock().unwrap().clear();
    caro.sin_enlace_con.lock().unwrap().clear();
    beto.espera("directo de nuevo", |_| {
        beto.miembro(caro.id())
            .is_some_and(|m| m.camino == Camino::Directo)
    });
}

#[test]
fn el_escudo_de_punta_a_punta() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    beto.pc.escucha("postgres.exe", 5432, false);
    sala_de(&[&ana, &beto]);
    let (de, para) = (ip(&ana), ip(&beto));
    let manda = |puerto, udp_| {
        let p = if udp_ {
            udp(de, 7, para, puerto, b"?")
        } else {
            tcp(de, 7, para, puerto, 2, &[])
        };
        ana.pc.programas().mandar(p);
    };
    for (puerto, u) in [(5432, false), (445, false), (3389, false), (9999, true)] {
        manda(puerto, u);
    }
    assert!(beto.pc.recibir(RATO).is_none());
    // Los otros dos ni salieron de la PC de Ana: su propio escudo los calla.
    beto.espera("contarlos", |e| {
        e.sala.as_ref().unwrap().escudo.detenidos == 2
    });
    let puerta = beto.hasta("verla", |e| {
        e.sala
            .as_ref()?
            .escudo
            .puertas
            .iter()
            .find(|p| p.puerto == 5432)
            .cloned()
    });
    assert!(!puerta.abierta);
    // Abrirla a mano es cosa de su dueño; el 445 no se abre ni así.
    beto.bien(Orden::Puerta {
        puerto: 5432,
        udp: false,
        abierta: true,
    });
    beto.espera("abierta", |e| {
        e.sala
            .as_ref()
            .unwrap()
            .escudo
            .puertas
            .iter()
            .any(|p| p.puerto == 5432 && p.abierta)
    });
    manda(5432, false);
    assert!(beto.pc.recibir(PLAZO).is_some());
    assert!(
        beto.pedir(Orden::Puerta {
            puerto: 445,
            udp: false,
            abierta: true
        })
        .is_err()
    );
    manda(445, false);
    assert!(beto.pc.recibir(RATO).is_none());
}

/// El bucle que ahoga a otras redes virtuales: el cable mandando sus propios paquetes por la tarjeta que él alimenta.
#[test]
fn el_tunel_no_viaja_dentro_de_si_mismo() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    sala_de(&[&ana, &beto]);
    let puertos = ana.puertos_del_cable();
    assert!(!puertos.is_empty());
    beto.pc.escucha("juego.exe", 6000, true);
    for p in &puertos {
        ana.pc
            .programas()
            .mandar(udp(ip(&ana), *p, ip(&beto), PUERTO_JUEGO, b"bucle"));
    }
    ana.pc
        .programas()
        .mandar(udp(ip(&ana), 6001, ip(&beto), PUERTO_JUEGO, b"normal"));
    let v = beto.pc.todo(RATO);
    assert_eq!(v.iter().map(|p| carga(p)).collect::<Vec<_>>(), [b"normal"]);
}
