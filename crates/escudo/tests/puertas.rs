//! Quién escucha, quién decide y qué se le enseña a la persona.
mod ayuda;
use ayuda::*;
use comun::{api::Motivo, paquete::bandera::*};
use escudo::{Causa::*, Dueno, Marca};
use std::path::PathBuf;

#[test]
fn a_mano_gana_menos_a_la_lista() {
    let b = pc();
    let node = tcp(ANA, 40000, YO, 3000, SYN);
    assert!(b.escudo.a_mano(3000, false, true));
    b.entra(&node).unwrap();
    // Se corta también lo que ya estaba en marcha.
    b.entra(&tcp(ANA, 40000, YO, 3000, ACK)).unwrap();
    assert!(b.escudo.a_mano(3000, false, false));
    assert_eq!(b.entra(&node), Err(Programa(Motivo::Mano)));
    assert_eq!(
        b.entra(&tcp(ANA, 40000, YO, 3000, ACK)),
        Err(Programa(Motivo::Mano))
    );

    assert!(b.escudo.a_mano(50001, true, false));
    b.sale(&udp(YO, 50001, ANA, 50001)).unwrap();
    assert_eq!(
        b.entra(&udp(ANA, 50001, YO, 50001)),
        Err(Programa(Motivo::Mano)),
        "ni siquiera respuestas"
    );

    assert!(
        b.escudo.a_mano(5050, true, true),
        "un servicio, si la persona insiste"
    );
    b.entra(&udp(ANA, 1, YO, 5050)).unwrap();
    assert!(
        b.escudo.a_mano(6000, true, true),
        "también antes de que alguien escuche"
    );
    b.entra(&udp(ANA, 1, YO, 6000)).unwrap();

    assert!(!b.escudo.a_mano(445, false, true));
    assert!(!b.escudo.a_mano(0, true, true));
    assert_eq!(b.entra(&tcp(ANA, 40000, YO, 445, SYN)), Err(Cerrado));

    let v = b.escudo.vista();
    let p = v.puertas.iter().find(|p| p.puerto == 3000).unwrap();
    assert_eq!(
        (p.programa.as_str(), p.abierta, p.motivo),
        ("node", false, Motivo::Mano)
    );
}

#[test]
fn lo_de_la_sala() {
    let b = pc();
    let mine = tcp(ANA, 40000, YO, 25565, SYN);
    assert_eq!(b.entra(&mine), Err(Programa(Motivo::Trabajo)));
    for m in [
        Marca::Programa(PathBuf::from(JAVA.to_uppercase().replace('\\', "/"))),
        Marca::Proceso(PID + 25565),
        Marca::Puerto {
            puerto: 25565,
            udp: false,
        },
    ] {
        b.escudo.marcar(vec![m.clone()]);
        assert_eq!(b.entra(&mine), Ok(()), "{m:?}");
        assert_eq!(
            b.entra(&tcp(ANA, 40000, YO, 3000, SYN)),
            Err(Programa(Motivo::Trabajo)),
            "{m:?} no abre lo demás"
        );
    }
    assert_eq!(
        b.escudo
            .vista()
            .puertas
            .iter()
            .find(|p| p.puerto == 25565)
            .unwrap()
            .motivo,
        Motivo::Sala
    );
    b.escudo.marcar(vec![
        Marca::Puerto {
            puerto: 5050,
            udp: true,
        },
        Marca::Puerto {
            puerto: 445,
            udp: false,
        },
        Marca::Programa(SVCHOST.into()),
    ]);
    assert_eq!(
        b.entra(&udp(ANA, 1, YO, 5050)),
        Err(Programa(Motivo::Sistema)),
        "un servicio no puede ser de la sala"
    );
    assert_eq!(b.entra(&tcp(ANA, 1, YO, 445, SYN)), Err(Cerrado));
    assert_eq!(
        b.entra(&mine),
        Err(Programa(Motivo::Trabajo)),
        "las marcas nuevas sustituyen a las viejas"
    );
}

/// Una cápsula pide un número de puerto sin saber quién escucha ahí.
#[test]
fn el_puerto_de_una_capsula_no_abre_una_base_de_datos() {
    const MYSQL: &str = r"D:\Portables\mysqld.exe";
    let persona = |puerto, ruta| escucha(false, "0.0.0.0", puerto, ruta, Dueno::Persona);
    let b = Banco::nuevo(vec![
        ya_corria(persona(3306, MYSQL)),
        ya_corria(persona(25565, JAVA)),
        ya_corria(persona(3074, JUEGO)),
    ]);
    let entra = |puerto| b.entra(&tcp(ANA, 40000, YO, puerto, SYN));
    let pide = [3306, 25565, 3074].map(|puerto| Marca::Puerto { puerto, udp: false });
    b.escudo.marcar(pide.to_vec());
    assert_eq!(entra(3306), Err(Programa(Motivo::Trabajo)));
    let p = b.puerta(3306, false);
    assert_eq!((p.abierta, p.motivo), (false, Motivo::Trabajo));
    entra(25565).expect("con java corre Minecraft");
    entra(3074).expect("el juego, aunque ya estuviera abierto");
    assert_eq!(b.puerta(25565, false).motivo, Motivo::Sala);

    // Lo que el motor marca por programa o por proceso sigue abriendo, y la persona también puede.
    for m in [Marca::Programa(MYSQL.into()), Marca::Proceso(PID + 3306)] {
        b.escudo.marcar(vec![m.clone()]);
        assert_eq!(entra(3306), Ok(()), "{m:?}");
    }
    b.escudo.marcar(pide.to_vec());
    assert!(b.escudo.a_mano(3306, false, true));
    entra(3306).unwrap();
}

/// Lo que dicen el README y `docs/capsulas.md`: el Escudo no sabe si en ese puerto hay un juego. Se cierra lo conocido y los servicios;
/// lo demás se abre aunque ya corriera, también si es una base de datos sin nombre conocido o que corre con Java.
#[test]
fn el_puerto_de_una_capsula_abre_a_cualquiera_que_no_se_conozca() {
    let casos = [
        (4000, r"D:\Portables\tidb-server.exe", Motivo::Antes, true),
        (8080, r"D:\Portables\hfs.exe", Motivo::Antes, true),
        (9200, r"D:\elastic\jdk\bin\java.exe", Motivo::Trabajo, true),
        (8000, r"C:\Python312\python.exe", Motivo::Trabajo, true),
        (3000, NODE, Motivo::Trabajo, true),
        (5000, r"C:\dotnet\dotnet.exe", Motivo::Trabajo, true),
        (5432, r"D:\Portables\postgres.exe", Motivo::Trabajo, false),
        (5050, SVCHOST, Motivo::Sistema, false),
    ];
    let b = Banco::nuevo(
        casos
            .iter()
            .map(|(puerto, ruta, ..)| {
                ya_corria(escucha(false, "0.0.0.0", *puerto, ruta, Dueno::Persona))
            })
            .collect(),
    );
    for (puerto, ruta, motivo, _) in casos {
        let p = b.puerta(puerto, false);
        assert_eq!(
            (p.abierta, p.motivo),
            (false, motivo),
            "sin cápsula: {ruta}"
        );
    }
    let pide = casos.map(|(puerto, ..)| Marca::Puerto { puerto, udp: false });
    b.escudo.marcar(pide.to_vec());
    for (puerto, ruta, motivo, abre) in casos {
        let motivo = if abre { Motivo::Sala } else { motivo };
        let p = b.puerta(puerto, false);
        assert_eq!((p.abierta, p.motivo), (abre, motivo), "{ruta}");
        let entra = b.entra(&tcp(ANA, 40000, YO, puerto, SYN));
        assert_eq!(entra.is_ok(), abre, "{ruta}");
    }
}

/// El juego marcado termina y Windows le da su número a otro programa.
#[test]
fn la_marca_no_la_hereda_otro_proceso() {
    let pid = PID + 3000;
    let b = Banco::nuevo(vec![escucha(false, "0.0.0.0", 3000, JAVA, Dueno::Persona)]);
    b.pc.lock().unwrap().nacidos.insert(pid, 10);
    let entra = || b.entra(&tcp(ANA, 1, YO, 3000, SYN));
    b.escudo.marcar(vec![Marca::Proceso(pid)]);
    b.escudo.refrescar(b.ahora);
    entra().unwrap();
    {
        let mut pc = b.pc.lock().unwrap();
        pc.escuchas = vec![escucha(false, "0.0.0.0", 3000, NODE, Dueno::Persona)];
        pc.nacidos.insert(pid, 20);
    }
    b.escudo.refrescar(b.ahora);
    assert_eq!(entra(), Err(Programa(Motivo::Trabajo)));
    // El motor repite sus marcas a cada rato: tampoco así.
    b.escudo.marcar(vec![Marca::Proceso(pid)]);
    b.escudo.refrescar(b.ahora);
    assert_eq!(entra(), Err(Programa(Motivo::Trabajo)));
    // Quitarla y volver a ponerla sí es marcar al proceso de ahora.
    b.escudo.marcar(vec![]);
    b.escudo.marcar(vec![Marca::Proceso(pid)]);
    entra().unwrap();
}

#[test]
fn dos_programas_en_un_puerto_manda_el_cerrado() {
    let juego = escucha(true, "0.0.0.0", 27015, JUEGO, Dueno::Persona);
    let node = escucha(true, "::", 27015, NODE, Dueno::Persona);
    for v in [vec![juego.clone(), node.clone()], vec![node, juego]] {
        let b = Banco::nuevo(v);
        assert_eq!(
            b.entra(&udp(ANA, 1, YO, 27015)),
            Err(Programa(Motivo::Trabajo))
        );
        let v = b.escudo.vista();
        assert_eq!(
            (v.puertas.len(), v.puertas[0].programa.as_str()),
            (1, "node")
        );
    }
}

/// Burbuja misma, que escucha en ese puerto UDP.
fn burbuja(pid: u32, puerto: u16) -> escudo::Escucha {
    let ruta = std::env::current_exe().unwrap();
    let programa = std::sync::Arc::new(escudo::Programa::nuevo(pid, Some(ruta), Dueno::Persona));
    escudo::Escucha {
        udp: true,
        ip: "0.0.0.0".parse().unwrap(),
        puerto,
        programa,
        nacio: LUEGO,
    }
}

/// Con Burbuja ahí se abre y no se enseña. Con otro programa la marca no vale: ni lo abre ni lo esconde.
#[test]
fn el_puerto_propio_solo_es_de_burbuja() {
    const PROPIO: u16 = 28790;
    let queda = |v: Vec<escudo::Escucha>| {
        let b = Banco::nuevo(v);
        b.escudo
            .marcar(vec![Marca::Propio(PROPIO), Marca::Proceso(PID + 1)]);
        let puertas = b.escudo.vista().puertas.into_iter();
        let ve = puertas.map(|p| (p.programa, p.abierta)).collect::<Vec<_>>();
        (b.entra(&udp(ANA, 1, YO, PROPIO)), ve)
    };
    let mia = || burbuja(std::process::id(), PROPIO);
    let otro = |ruta| escucha(true, "0.0.0.0", PROPIO, ruta, Dueno::Persona);
    let ve = |programa: &str, abierta| vec![(programa.to_string(), abierta)];
    let antes = Err(Programa(Motivo::Antes));
    assert_eq!(queda(vec![mia()]), (Ok(()), vec![]));
    assert_eq!(
        queda(vec![ya_corria(otro(JUEGO))]),
        (antes, ve("Cometa", false))
    );
    assert_eq!(queda(vec![otro(JUEGO)]), (Ok(()), ve("Cometa", true)));
    // Con el mismo ejecutable corre también el servidor de una cápsula: marcado se abre y se enseña, y si no, nada.
    let servidor = |pid| queda(vec![burbuja(pid, PROPIO)]);
    assert_eq!(servidor(PID), (Err(Tunel), vec![]));
    let (entra, puertas) = servidor(PID + 1);
    assert_eq!((entra, puertas.len()), (Ok(()), 1));
    let trabajo = Err(Programa(Motivo::Trabajo));
    assert_eq!(queda(vec![otro(NODE)]), (trabajo, ve("node", false)));
    // Los dos a la vez, en cualquier orden.
    for v in [vec![mia(), otro(JUEGO)], vec![otro(JUEGO), mia()]] {
        assert_eq!(queda(v), (Ok(()), ve("Cometa", true)));
    }
    for v in [vec![mia(), otro(NODE)], vec![otro(NODE), mia()]] {
        assert_eq!(queda(v), (trabajo, ve("node", false)));
    }
}

#[test]
fn burbuja_no_se_ofrece_a_si_misma() {
    let mia = |pid| burbuja(pid, 61000);
    let b = Banco::nuevo(vec![mia(std::process::id())]);
    let p = udp(ANA, 1, YO, 61000);
    assert_eq!(b.entra(&p), Err(Tunel));
    assert_eq!(b.sale(&udp(YO, 61000, ANA, 61000)), Err(Tunel));
    assert_eq!(b.sale(&udp(YO, 61000, TODOS, 61000)), Err(Tunel));
    assert!(b.escudo.vista().puertas.is_empty());
    b.escudo.a_mano(61000, true, true);
    assert_eq!(b.entra(&p), Err(Tunel));
    b.escudo
        .marcar(vec![Marca::Programa(std::env::current_exe().unwrap())]);
    assert_eq!(
        b.entra(&p),
        Err(Tunel),
        "marcar el programa entero abriría el cable"
    );
    // El servidor de una cápsula: mismo programa, otro proceso.
    let b = Banco::nuevo(vec![mia(PID)]);
    assert_eq!(b.entra(&p), Err(Tunel));
    b.escudo.marcar(vec![Marca::Proceso(PID)]);
    assert_eq!(b.entra(&p), Ok(()));
}

#[test]
fn el_juego_abre_su_puerto_despues() {
    let mut b = Banco::nuevo(vec![]);
    let p = udp(ANA, 40000, YO, 50001);
    assert_eq!(b.entra(&p), Err(Nadie));
    b.pc.lock()
        .unwrap()
        .escuchas
        .push(escucha(true, "0.0.0.0", 50001, JUEGO, Dueno::Persona));
    assert_eq!(b.entra(&p), Err(Nadie), "se acaba de leer");
    b.pasan(300);
    assert_eq!(
        b.entra(&p),
        Ok(()),
        "se vuelve a mirar sin esperar a refrescar"
    );

    // Por mucho que toquen puertos vacíos, no más de cuatro lecturas por segundo.
    let antes = b.pc.lock().unwrap().lecturas;
    for i in 0..10_000u32 {
        b.ahora += std::time::Duration::from_micros(100);
        let _ = b.entra(&udp(ANA, 1, YO, 1024 + (i % 40_000) as u16));
    }
    let lecturas = b.pc.lock().unwrap().lecturas - antes;
    assert!((3..=4).contains(&lecturas), "{lecturas}");
}

#[test]
fn si_el_sistema_no_contesta_se_queda_lo_sabido() {
    let b = pc();
    b.pc.lock().unwrap().falla = true;
    b.escudo.refrescar(b.ahora);
    b.entra(&udp(ANA, 1, YO, 50001)).unwrap();
    assert_eq!(
        b.entra(&tcp(ANA, 1, YO, 3000, SYN)),
        Err(Programa(Motivo::Trabajo))
    );
}

#[test]
fn la_vista_va_ordenada_y_sin_repetir() {
    let mut escuchas = Vec::new();
    for (udp, puerto) in [(true, 9), (false, 9), (true, 3), (false, 60000), (true, 3)] {
        for donde in ["::", "0.0.0.0"] {
            escuchas.push(escucha(udp, donde, puerto, JUEGO, Dueno::Persona));
        }
    }
    let v = Banco::nuevo(escuchas).escudo.vista();
    let puertos: Vec<_> = v.puertas.iter().map(|p| (p.puerto, p.udp)).collect();
    assert_eq!(puertos, [(3, true), (9, false), (9, true), (60000, false)]);
    assert!(
        v.puertas
            .iter()
            .all(|p| p.programa == "Cometa" && p.abierta && p.motivo == Motivo::Programa)
    );
}

#[test]
fn avisa_de_los_que_windows_bloquea() {
    let mut b = pc();
    let otro = PathBuf::from(r"C:\Juegos\Otro\otro.exe");
    b.pc.lock().unwrap().bloqueados = vec![JUEGO.to_lowercase().into(), NODE.into(), otro.clone()];
    assert!(b.escudo.vista().bloqueados_por_windows.is_empty());
    b.pasan(16_000);
    b.escudo.refrescar(b.ahora);
    assert_eq!(
        b.escudo.vista().bloqueados_por_windows,
        [PathBuf::from(JUEGO)],
        "node está cerrado de todos modos"
    );
    b.escudo.marcar(vec![Marca::Programa(otro.clone())]);
    assert_eq!(
        b.escudo.vista().bloqueados_por_windows,
        [PathBuf::from(JUEGO), otro]
    );
}
