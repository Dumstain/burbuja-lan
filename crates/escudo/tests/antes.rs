//! Lo que ya corría cuando entré y lo que abrí estando en la burbuja.
mod ayuda;
use ayuda::*;
use comun::{api::Motivo, paquete::bandera::*};
use escudo::{Causa::*, Dueno::*, Escucha, Marca};

const P: u16 = 34197;

/// El juego ya estaba abierto: escucha por TCP y UDP en el mismo puerto.
fn abierto_antes() -> Vec<Escucha> {
    [true, false]
        .map(|udp| ya_corria(proceso(PID, udp, P, FABRICA)))
        .to_vec()
}
/// `escucha` da un número distinto a cada puerto; aquí son varios puertos del mismo proceso.
fn proceso(pid: u32, udp: bool, puerto: u16, ruta: &str) -> Escucha {
    let nombre = ruta.rsplit(['\\', '/']).next().unwrap();
    let mut e = escucha(udp, "0.0.0.0", puerto, ruta, Persona);
    e.programa = std::sync::Arc::new(escudo::Programa::con_nombre(
        pid,
        Some(ruta.into()),
        nombre,
        Persona,
    ));
    e
}
fn como_esta(b: &Banco, puerto: u16, udp: bool) -> (bool, Motivo, bool) {
    let p = b.puerta(puerto, udp);
    (p.abierta, p.motivo, p.tocada)
}
const CERRADA: (bool, Motivo, bool) = (false, Motivo::Antes, false);
const TOCADA: (bool, Motivo, bool) = (false, Motivo::Antes, true);
const ABIERTA: (bool, Motivo, bool) = (true, Motivo::Programa, false);

#[test]
fn lo_que_se_abre_despues_y_lo_que_ya_corria() {
    let casos = [
        ("después", LUEGO, Some(AL_ENTRAR), true),
        ("justo entonces", YA_CORRIA, Some(AL_ENTRAR), false),
        ("mucho antes", Some(1), Some(AL_ENTRAR), false),
        ("no se sabe cuándo nació", None, Some(AL_ENTRAR), false),
        ("no se sabe a qué hora entré", LUEGO, None, false),
        ("no se sabe nada", None, None, false),
    ];
    for (nombre, nacio, hora, abre) in casos {
        let mut e = escucha(true, "0.0.0.0", P, FABRICA, Persona);
        e.nacio = nacio;
        let b = Banco::con(Falsa {
            escuchas: vec![e],
            hora,
            ..Falsa::default()
        });
        let r = b.entra(&udp(ANA, 1, YO, P));
        let esperado = if abre {
            Ok(())
        } else {
            Err(Programa(Motivo::Antes))
        };
        assert_eq!(r, esperado, "{nombre}");
        assert_eq!(b.puerta(P, true).abierta, abre, "{nombre}");
    }
}

/// Windows arrancó con el reloj adelantado y lo corrigió antes de entrar: lo que ya corría parece nacido después.
#[test]
fn el_reloj_de_la_pc_se_atraso() {
    let del_futuro = |pid, ruta| {
        let mut e = proceso(pid, true, (pid - PID) as u16 + 1, ruta);
        e.nacio = Some(AL_ENTRAR + 500);
        e
    };
    // El segundo se abrió de verdad después: entonces ese número era de otro.
    let entonces = proceso(PID + 1, true, 9, SVCHOST);
    let b = Banco::con(Falsa {
        escuchas: vec![del_futuro(PID, FABRICA), del_futuro(PID + 1, JUEGO)],
        hora: Some(AL_ENTRAR),
        corriendo: vec![del_futuro(PID, FABRICA), entonces],
        ..Falsa::default()
    });
    assert_eq!(como_esta(&b, 1, true), CERRADA);
    assert_eq!(como_esta(&b, 2, true), ABIERTA);
}

#[test]
fn servicios_y_herramientas_siguen_cerrados_aunque_nazcan_despues() {
    let mut b = Banco::nuevo(vec![]);
    b.ahora_escuchan(vec![
        escucha(false, "0.0.0.0", 3000, NODE, Persona),
        escucha(false, "0.0.0.0", 8000, FABRICA, Ajeno),
        escucha(false, "0.0.0.0", 8001, SVCHOST, Persona),
    ]);
    // Ni siquiera diciendo que son juegos de la lista.
    b.escudo
        .mis_juegos(vec![NODE.into(), FABRICA.into(), SVCHOST.into()], vec![]);
    for (puerto, motivo) in [
        (3000, Motivo::Trabajo),
        (8000, Motivo::Sistema),
        (8001, Motivo::Sistema),
    ] {
        assert_eq!(
            b.entra(&tcp(ANA, 1, YO, puerto, SYN)),
            Err(Programa(motivo)),
            "{puerto}"
        );
        assert_eq!(como_esta(&b, puerto, false), (false, motivo, false));
    }
}

#[test]
fn mis_juegos_quedan_abiertos_aunque_ya_corrieran() {
    let b = Banco::nuevo(abierto_antes());
    for (ruta, abre) in [
        (r"C:\Juegos\Fabrica\bin\fabrica.exe", true),
        ("c:/juegos/FABRICA/bin/Fabrica.exe", true),
        (r"C:\Juegos\Fabrica", true),
        (r"\\?\C:\Juegos\Fabrica\", true),
        (r"C:\Juegos\Fabrica2", false),
        (r"C:\Juegos\Fab", false),
        (r"C:\Juegos\Fabrica\bin\fabrica", false),
        (r"C:\Juegos\Fabrica\bin\otro.exe", false),
        (r"C:\", false),
        ("/", false),
        ("", false),
    ] {
        b.escudo.mis_juegos(vec![JUEGO.into(), ruta.into()], vec![]);
        let r = b.entra(&tcp(ANA, 1, YO, P, SYN));
        assert_eq!(r.is_ok(), abre, "{ruta}");
        assert_eq!(b.puerta(P, true).abierta, abre, "{ruta}");
    }
}

/// Las marcas y lo que decide la persona mandan, como siempre.
#[test]
fn la_sala_y_la_persona_pueden_abrir_lo_que_ya_corria() {
    let b = Banco::nuevo(abierto_antes());
    let p = udp(ANA, 1, YO, P);
    b.escudo.marcar(vec![Marca::Programa(FABRICA.into())]);
    b.entra(&p).unwrap();
    assert_eq!(b.puerta(P, true).motivo, Motivo::Sala);
    b.escudo.marcar(vec![]);
    assert_eq!(b.entra(&p), Err(Programa(Motivo::Antes)));
    assert!(b.escudo.a_mano(P, true, true));
    b.entra(&p).unwrap();
    b.sale(&udp(YO, P, TODOS, P)).unwrap();
    // Y al revés: un juego de la lista cerrado a mano sigue cerrado.
    b.escudo.mis_juegos(vec![FABRICA.into()], vec![]);
    assert!(b.escudo.a_mano(P, true, false));
    assert_eq!(b.entra(&p), Err(Programa(Motivo::Mano)));
}

/// El programa que ya corría termina y el sistema le da su número a otro programa, o al revés.
#[test]
fn otro_proceso_con_el_mismo_numero() {
    let mut b = Banco::nuevo(abierto_antes());
    let p = udp(ANA, 1, YO, P);
    assert_eq!(b.entra(&p), Err(Programa(Motivo::Antes)));
    assert_eq!(como_esta(&b, P, true), TOCADA);
    b.ahora_escuchan(vec![proceso(PID, true, P, JUEGO)]);
    b.entra(&p).unwrap();
    assert_eq!(como_esta(&b, P, true), ABIERTA, "es otra puerta");
    b.ahora_escuchan(abierto_antes());
    assert_eq!(b.entra(&udp(BETO, 1, YO, P)), Err(Programa(Motivo::Antes)));
}

#[test]
fn tocada_cuando_la_sala_quiere_llegar() {
    for p in [
        udp(ANA, 1, YO, P),
        udp(ANA, 1, TODOS, P),
        udp(ANA, 1, "224.0.2.60", P),
    ] {
        let mut b = Banco::nuevo(abierto_antes());
        assert_eq!(como_esta(&b, P, true), CERRADA);
        assert_eq!(b.entra(&p), Err(Programa(Motivo::Antes)));
        assert_eq!(como_esta(&b, P, true), TOCADA);
        assert_eq!(como_esta(&b, P, false), CERRADA, "solo ese puerto");
        // Dura lo que la puerta, aunque cambie de motivo.
        b.ahora_escuchan(abierto_antes());
        assert_eq!(como_esta(&b, P, true), TOCADA);
        b.escudo.a_mano(P, true, true);
        assert_eq!(como_esta(&b, P, true), (true, Motivo::Mano, true));
        b.ahora_escuchan(vec![]);
        assert!(!b.puerta(P, true).tocada);
        b.ahora_escuchan(abierto_antes());
        assert!(!b.puerta(P, true).tocada);
    }
    let b = Banco::nuevo(abierto_antes());
    let _ = b.entra(&tcp(ANA, 1, YO, P, ACK));
    assert_eq!(como_esta(&b, P, false), CERRADA, "eso no es querer entrar");
    let _ = b.entra(&tcp(ANA, 1, YO, P, SYN));
    assert_eq!(como_esta(&b, P, false), TOCADA);
}

#[test]
fn tocada_cuando_el_programa_quiere_avisar() {
    for para in [TODOS, "192.168.213.255", "224.0.2.60"] {
        // Avisa desde un puerto cualquiera y espera a la gente en otro.
        let mut escuchas = abierto_antes();
        escuchas.push(ya_corria(proceso(PID, true, 51000, FABRICA)));
        escuchas.push(ya_corria(proceso(PID + 1, true, 52000, JUEGO)));
        let b = Banco::nuevo(escuchas);
        assert_eq!(b.sale(&udp(YO, 51000, para, 9999)), Err(Ruido));
        for (puerto, es_udp) in [(51000, true), (P, true), (P, false)] {
            assert_eq!(como_esta(&b, puerto, es_udp), TOCADA, "{para} {puerto}");
        }
        assert_eq!(como_esta(&b, 52000, true), CERRADA, "es otro programa");
    }
    // Hablarle a una sola persona no se calla, así que no hay nada que preguntar.
    let b = Banco::nuevo(abierto_antes());
    b.sale(&udp(YO, P, ANA, P)).unwrap();
    b.entra(&udp(ANA, P, YO, P)).unwrap();
    assert_eq!(como_esta(&b, P, true), CERRADA);
}

/// Ni el ruido del sistema, ni lo de siempre cerrado, ni lo que se calla por otro motivo.
#[test]
fn nada_mas_enciende_tocada() {
    let mut escuchas = abierto_antes();
    let ruido = [67, 68, 137, 138, 1900, 3702, 5353, 5355];
    let cerrados = [22, 445, 3389, 5900];
    for p in ruido.into_iter().chain(cerrados) {
        escuchas.push(ya_corria(proceso(PID, true, p, FABRICA)));
    }
    escuchas.push(ya_corria(proceso(PID + 1, true, 3000, NODE)));
    escuchas.push(ya_corria(escucha(true, "0.0.0.0", 5050, SVCHOST, Ajeno)));
    escuchas.push(proceso(PID + 2, true, 50001, JUEGO));
    let b = Banco::nuevo(escuchas);
    for p in ruido.into_iter().chain(cerrados) {
        assert_eq!(b.entra(&udp(ANA, 1, YO, p)), Err(Cerrado), "{p}");
        assert_eq!(b.entra(&udp(ANA, 1, TODOS, p)), Err(Cerrado), "{p}");
        // El programa pregunta por aparatos de la casa, o lo hace desde uno de esos puertos.
        b.sale(&udp(YO, P, TODOS, p)).unwrap_err();
        b.sale(&udp(YO, p, TODOS, 9999)).unwrap_err();
    }
    for p in [3000, 5050] {
        b.entra(&udp(ANA, 1, YO, p)).unwrap_err();
        b.sale(&udp(YO, p, TODOS, p)).unwrap_err();
    }
    b.entra(&udp(ANA, 1, YO, 50001)).unwrap();
    b.sale(&udp(YO, 50001, TODOS, 50001)).unwrap();
    let _ = b.entra(&udp("8.8.8.8", 1, YO, P));
    let _ = b.entra(&udp(ANA, 1, BETO, P));
    let tocadas: Vec<_> = b.escudo.vista().puertas;
    assert!(tocadas.iter().all(|p| !p.tocada), "{tocadas:?}");
}

/// Alguien recorre todos los puertos: solo se enciende lo que hay, y no nace ninguna puerta.
#[test]
fn recorrer_los_puertos_no_hace_crecer_nada() {
    let b = Banco::nuevo(abierto_antes());
    for p in 0..=u16::MAX {
        let _ = b.entra(&udp(ANA, 1, YO, p));
        let _ = b.entra(&tcp(ANA, 1, YO, p, SYN));
    }
    let v = b.escudo.vista().puertas;
    assert_eq!(v.len(), 2);
    assert!(v.iter().all(|p| p.tocada && !p.abierta));
}

#[test]
fn compartir_puerto_manda_el_mas_cerrado() {
    let despues = proceso(PID, true, P, FABRICA);
    let antes = ya_corria(proceso(PID + 1, true, P, JUEGO));
    let node = proceso(PID + 2, true, P, NODE);
    for (dos, programa, motivo) in [
        ([&despues, &antes], "Cometa", Motivo::Antes),
        ([&antes, &node], "node", Motivo::Trabajo),
    ] {
        for v in [[dos[0], dos[1]], [dos[1], dos[0]]] {
            let b = Banco::nuevo(v.map(Clone::clone).to_vec());
            assert_eq!(b.entra(&udp(ANA, 1, YO, P)), Err(Programa(motivo)));
            assert_eq!(b.puerta(P, true).programa, programa);
        }
    }
}

/// Quitar un juego de la lista mientras alguien juega corta lo que empezó esa persona, por UDP y por TCP.
#[test]
fn las_conversaciones_se_cortan_al_cerrar() {
    let b = Banco::nuevo(abierto_antes());
    b.escudo
        .mis_juegos(vec![r"C:\Juegos\Fabrica".into()], vec![]);
    b.entra(&udp(ANA, 5, YO, P)).unwrap();
    b.sale(&udp(YO, P, ANA, 5)).unwrap();
    b.entra(&tcp(ANA, 5, YO, P, SYN)).unwrap();
    b.sale(&tcp(YO, P, ANA, 5, SYN | ACK)).unwrap();
    b.entra(&tcp(ANA, 5, YO, P, ACK)).unwrap();

    b.escudo.mis_juegos(vec![], vec![]);
    for _ in 0..3 {
        b.sale(&udp(YO, P, ANA, 5)).unwrap();
        assert_eq!(b.entra(&udp(ANA, 5, YO, P)), Err(Programa(Motivo::Antes)));
        assert_eq!(
            b.entra(&tcp(ANA, 5, YO, P, ACK)),
            Err(Programa(Motivo::Antes))
        );
    }
    b.escudo.mis_juegos(vec![FABRICA.into()], vec![]);
    b.entra(&udp(ANA, 5, YO, P)).unwrap();
    b.entra(&tcp(ANA, 5, YO, P, ACK)).unwrap();
}

/// Se reinicia, o abre un hijo con el mismo ejecutable: ya corría. Aunque entonces no escuchara en ningún puerto.
#[test]
fn otro_proceso_del_mismo_programa() {
    let en_mayusculas = FABRICA.to_uppercase();
    for corria in [FABRICA, &en_mayusculas] {
        let mut b = Banco::con(Falsa {
            corriendo: vec![ya_corria(proceso(PID, true, 9, corria))],
            hora: Some(AL_ENTRAR),
            ..Falsa::default()
        });
        b.ahora_escuchan(vec![
            proceso(PID + 1, true, P, FABRICA),
            proceso(PID + 2, true, 50001, JUEGO),
        ]);
        assert_eq!(como_esta(&b, P, true), CERRADA);
        assert_eq!(b.entra(&udp(ANA, 1, YO, P)), Err(Programa(Motivo::Antes)));
        assert_eq!(como_esta(&b, 50001, true), ABIERTA, "es otro programa");
        // Si es de mis juegos, o de la sala, da igual.
        b.escudo.mis_juegos(vec![FABRICA.into()], vec![]);
        b.entra(&udp(ANA, 1, YO, P)).unwrap();
    }
}

#[test]
fn dejar_pasar_vale_para_el_programa_entero() {
    let mano = |tocada| (true, Motivo::Mano, tocada);
    let mut b = Banco::nuevo(abierto_antes());
    let _ = b.entra(&udp(ANA, 1, YO, P));
    assert!(b.escudo.dejar_pasar("fabrica"));
    assert_eq!(como_esta(&b, P, true), mano(true));
    assert_eq!(como_esta(&b, P, false), mano(false));
    b.entra(&udp(ANA, 1, YO, P)).unwrap();
    b.entra(&tcp(ANA, 1, YO, P, SYN)).unwrap();

    // Al crear la partida abre otro puerto y la anuncia; y si se reinicia, sigue pasando.
    let mut escuchas = abierto_antes();
    escuchas.push(ya_corria(proceso(PID, true, 51000, FABRICA)));
    escuchas.push(proceso(PID + 1, true, 51001, FABRICA));
    escuchas.push(ya_corria(proceso(PID + 2, true, 52000, JUEGO)));
    b.ahora_escuchan(escuchas);
    for puerto in [51000, 51001] {
        assert_eq!(como_esta(&b, puerto, true), mano(false), "{puerto}");
        b.entra(&udp(ANA, 1, YO, puerto)).unwrap();
        b.sale(&udp(YO, puerto, TODOS, 9999)).unwrap();
    }
    assert_eq!(como_esta(&b, 52000, true), CERRADA, "es otro programa");

    // Lo que la persona cierra a mano manda, y solo en ese puerto.
    assert!(b.escudo.a_mano(51000, true, false));
    assert_eq!(
        b.entra(&udp(ANA, 1, YO, 51000)),
        Err(Programa(Motivo::Mano))
    );
    assert!(!b.escudo.dejar_pasar("fabrica"), "ya no hay qué abrir");
    assert_eq!(
        b.entra(&udp(ANA, 1, YO, 51000)),
        Err(Programa(Motivo::Mano))
    );
    b.entra(&udp(ANA, 1, YO, 51001)).unwrap();
}

#[test]
fn dejar_pasar_no_abre_nada_mas() {
    let mut escuchas = abierto_antes();
    escuchas.extend([
        ya_corria(proceso(PID, true, 445, FABRICA)),
        ya_corria(proceso(PID + 1, true, 3000, NODE)),
        ya_corria(escucha(true, "0.0.0.0", 5050, SVCHOST, Ajeno)),
        // Una herramienta comparte puerto con el juego.
        ya_corria(proceso(PID, true, 6000, FABRICA)),
        ya_corria(proceso(PID + 1, true, 6000, NODE)),
    ]);
    let b = Banco::nuevo(escuchas);
    for nombre in ["node", "svchost", "Fabrica", "fabrica.exe", "nadie", ""] {
        assert!(!b.escudo.dejar_pasar(nombre), "{nombre}");
    }
    assert!(b.escudo.vista().puertas.iter().all(|p| !p.abierta));
    assert!(b.escudo.dejar_pasar("fabrica"));
    for (puerto, causa) in [
        (445, Cerrado),
        (3000, Programa(Motivo::Trabajo)),
        (5050, Programa(Motivo::Sistema)),
        (6000, Programa(Motivo::Trabajo)),
    ] {
        assert_eq!(b.entra(&udp(ANA, 1, YO, puerto)), Err(causa), "{puerto}");
    }
    b.entra(&udp(ANA, 1, YO, P)).unwrap();
}

/// Con solo el nombre, dejar pasar a uno abriría también al otro.
#[test]
fn dejar_pasar_a_uno_no_deja_pasar_a_su_tocayo() {
    let (uno, dos) = (r"C:\Juegos\Uno\server.exe", r"C:\Juegos\Dos\server.exe");
    let suya = |pid, puerto, ruta| ya_corria(proceso(pid, true, puerto, ruta));
    let los_dos = || vec![suya(PID, 1, uno), suya(PID + 1, 2, dos)];
    let mut b = Banco::nuevo(los_dos());
    let se_llama = |b: &Banco, puerto| b.puerta(puerto, true).programa;
    assert_eq!(se_llama(&b, 1), "server (Uno)");
    assert_eq!(se_llama(&b, 2), "server (Dos)");
    assert!(!b.escudo.dejar_pasar("server"), "no se sabe cuál");
    assert!(b.escudo.dejar_pasar("server (Uno)"));
    let abiertas = |b: &Banco| [1, 2].map(|p| b.puerta(p, true).abierta);
    assert_eq!(abiertas(&b), [true, false]);

    b.ahora_escuchan(vec![suya(PID, 1, uno)]);
    assert!(b.puerta(1, true).abierta);
    b.ahora_escuchan(vec![suya(PID + 1, 2, dos)]);
    assert!(!b.puerta(2, true).abierta);
    b.ahora_escuchan(los_dos());
    assert_eq!(abiertas(&b), [true, false]);
}

/// Se pregunta por uno, se cierra, y su tocayo empieza a escuchar antes de que la persona conteste.
#[test]
fn el_nombre_de_uno_no_pasa_a_su_tocayo() {
    let suya = |pid, puerto, carpeta: &str| {
        let ruta = format!(r"C:\Juegos\{carpeta}\server.exe");
        ya_corria(proceso(pid, true, puerto, &ruta))
    };
    let (uno, dos) = (suya(PID, 1, "Uno"), suya(PID + 1, 2, "Dos"));
    let mut b = Banco::con(Falsa {
        corriendo: vec![uno.clone(), dos.clone()],
        escuchas: vec![uno],
        hora: Some(AL_ENTRAR),
        ..Falsa::default()
    });
    let preguntado = b.puerta(1, true).programa;
    b.ahora_escuchan(vec![dos]);
    assert!(!b.escudo.dejar_pasar(&preguntado), "{preguntado}");
    let ahora = b.puerta(2, true);
    assert!(!ahora.abierta);
    assert_eq!(ahora.programa, "server (Dos)");
    assert!(b.escudo.dejar_pasar(&ahora.programa));

    // Uno abierto después sí le cambia el nombre, pero no se queda con él.
    let otro = proceso(PID + 2, true, 3, r"C:\Juegos\Tres\fabrica.exe");
    let mut b = Banco::nuevo(abierto_antes());
    assert_eq!(b.puerta(P, true).programa, "fabrica");
    b.ahora_escuchan(vec![otro]);
    assert_eq!(b.puerta(3, true).programa, "fabrica (Tres)");
}

/// Un juego suelto, agregado a mano, que recibe a los invitados con el Python que trae dentro.
#[test]
fn el_interprete_que_trae_un_juego_suelto() {
    for (juego, carpeta, python, ajeno, mysqld, anydesk, otro) in [
        (
            r"D:\Portables\X\X.exe",
            r"D:\Portables\X",
            r"D:\Portables\X\kit\python\python.exe",
            r"C:\Python312\python.exe",
            r"D:\Portables\X\db\mysqld.exe",
            r"D:\Portables\X\AnyDesk.exe",
            r"D:\Portables\X\otro.exe",
        ),
        (
            "/home/ana/juegos/X/X",
            "/home/ana/juegos/X",
            "/home/ana/juegos/X/kit/python/bin/python3.12",
            "/usr/bin/python3.12",
            "/home/ana/juegos/X/db/mysqld",
            "/home/ana/juegos/X/anydesk",
            "/home/ana/juegos/X/otro",
        ),
    ] {
        let nombre = python.rsplit(['\\', '/']).next().unwrap();
        let nombre = nombre.trim_end_matches(".exe");
        let suyos = || {
            [
                (false, 10070),
                (false, 10012),
                (false, 36101),
                (true, 36101),
            ]
            .map(|(udp, puerto)| proceso(PID, udp, puerto, python))
        };
        let los_demas = || {
            [
                proceso(PID + 1, true, 1001, ajeno),
                proceso(PID + 2, true, 1002, mysqld),
                proceso(PID + 3, true, 1003, anydesk),
            ]
        };
        let trabajo = (false, Motivo::Trabajo, false);
        let cierra_los_demas = |b: &Banco| {
            for p in [1001, 1002, 1003] {
                assert_eq!(como_esta(b, p, true), trabajo, "{python} {p}");
            }
        };

        // Se abre estando en la burbuja.
        let mut b = Banco::nuevo(vec![ya_corria(proceso(PID + 4, true, 1004, otro))]);
        b.escudo
            .mis_juegos(vec![juego.into()], vec![carpeta.into()]);
        b.ahora_escuchan(suyos().into_iter().chain(los_demas()).collect());
        for (udp, puerto) in [
            (false, 10070),
            (false, 10012),
            (false, 36101),
            (true, 36101),
        ] {
            assert_eq!(como_esta(&b, puerto, udp), ABIERTA, "{python} {puerto}");
        }
        b.entra(&tcp(ANA, 1, YO, 10070, SYN)).unwrap();
        cierra_los_demas(&b);

        // Ya corría, junto con un desconocido que vive al lado.
        let mut escuchas: Vec<_> = suyos().into_iter().chain(los_demas()).collect();
        escuchas.push(proceso(PID + 4, true, 1004, otro));
        let b = Banco::nuevo(escuchas.into_iter().map(ya_corria).collect());
        assert_eq!(como_esta(&b, 10070, false), trabajo, "aún no se sabe");
        b.escudo
            .mis_juegos(vec![juego.into()], vec![carpeta.into()]);
        assert_eq!(como_esta(&b, 10070, false), CERRADA);
        assert_eq!(como_esta(&b, 1004, true), CERRADA);
        cierra_los_demas(&b);
        // El otro Python se llama igual: no vale para los dos.
        assert!(!b.escudo.dejar_pasar(nombre));
        assert!(b.escudo.dejar_pasar(&b.puerta(10070, false).programa));
        assert_eq!(como_esta(&b, 36101, true), (true, Motivo::Mano, false));
        b.entra(&tcp(ANA, 1, YO, 10070, SYN)).unwrap();
        assert_eq!(como_esta(&b, 1004, true), CERRADA, "es otro programa");
        cierra_los_demas(&b);

        // Si la carpeta es de una tienda, entera es del juego; la raíz de una unidad no es de nadie.
        b.escudo.mis_juegos(vec![carpeta.into()], vec![]);
        assert_eq!(como_esta(&b, 10070, false), ABIERTA);
        assert_eq!(como_esta(&b, 1004, true), ABIERTA);
        cierra_los_demas(&b);
        b.escudo
            .mis_juegos(vec![juego.into()], vec![r"D:\".into(), "/".into()]);
        assert_eq!(como_esta(&b, 10070, false), trabajo);
    }
}
