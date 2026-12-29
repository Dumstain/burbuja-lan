//! Quién aloja la partida: cualquiera de la burbuja, de uno en uno, y los demás entran con esa persona.
use super::{
    directo::{argumentos, capsula, en_espanol, espera_entrada, instalar, ip, jugar, receta},
    *,
};
use comun::api::{Aloja, Camino, Codigo, Entrada};

pub(super) const RARO: &str = "mano:C:/juegos/raro.exe";

pub(super) fn aloja(n: &Nodo) -> Option<Aloja> {
    n.estado().sala.as_ref()?.aloja
}
pub(super) fn puedo(n: &Nodo) -> bool {
    n.estado().sala.as_ref().is_some_and(|s| s.puedo_alojar)
}
/// Con «Raro» agregado a mano: a ese sí se le puede decir a dónde entrar.
pub(super) fn con_raro(nombre: &str) -> Nodo {
    let n = Nodo::nuevo(nombre);
    agregar_raro(&n);
    n
}
pub(super) fn agregar_raro(n: &Nodo) {
    en_espanol(n);
    n.bien(Orden::AgregarJuego {
        programa: "C:/juegos/raro.exe".into(),
        nombre: Some("Raro".into()),
        linea: None,
    });
}
/// Todos dentro y con «Raro» puesto: puede alojar cualquiera.
#[track_caller]
pub(super) fn listos(todos: &[&Nodo]) -> String {
    let enlace = sala_de(todos);
    todos[0].bien(Orden::ElegirJuego(RARO.into()));
    for n in todos {
        n.espera("poder alojar", |_| puedo(n));
    }
    enlace
}
/// Todos ven a esa persona alojar, y si ya se puede entrar; o a nadie.
#[track_caller]
pub(super) fn ven(todos: &[&Nodo], quien: Option<(&Nodo, bool)>) {
    let ya = quien.map(|(n, lista)| Aloja {
        quien: n.id(),
        lista,
    });
    for n in todos {
        n.espera(&format!("{ya:?}"), |e| {
            let j = e.sala.as_ref().and_then(|s| s.juego.as_ref());
            aloja(n) == ya && j.is_none_or(|j| j.en_marcha == ya.is_some())
        });
    }
}
pub(super) fn veces(n: &Nodo, aloja: &Nodo) -> usize {
    n.hubo(|s| *s == Suceso::Aloja(aloja.id()))
}
pub(super) fn abrio(n: &Nodo) -> usize {
    n.juegos.0.historia.lock().unwrap().len()
}
#[track_caller]
pub(super) fn no_puede(n: &Nodo, codigo: Codigo, dato: Option<&str>) {
    let no = n.pedir(Orden::Alojar).unwrap_err();
    assert_eq!((no.codigo, no.dato.as_deref()), (codigo, dato));
}
/// Y que se note: si apenas se estaba abriendo, tarda un poco más.
fn cerrar(n: &Nodo) {
    n.juegos.cerrar();
    n.espera("cerrado", |e| {
        let j = e.sala.as_ref().and_then(|s| s.juego.as_ref());
        j.is_some_and(|j| !j.abierto && !j.abriendo)
    });
}

#[test]
fn aloja_un_invitado_y_los_demas_entran_con_esa_persona() {
    let (ana, beto, caro) = (con_raro("Ana"), con_raro("Beto"), con_raro("Caro"));
    for n in [&ana, &caro] {
        instalar(n, "1.0.0", "[\"+entra\", \"{host_ip}\"]");
    }
    let todos = [&ana, &beto, &caro];
    listos(&todos);

    // Beto no tiene la cápsula: abre su juego sin nada de más, y cuándo creó la partida no se sabe.
    beto.bien(Orden::Alojar);
    assert!(argumentos(&beto).is_empty());
    ven(&todos, Some((&beto, false)));
    for (n, entrada) in [
        (&ana, Entrada::Directa),
        (&beto, Entrada::FaltaCapsula),
        (&caro, Entrada::Directa),
    ] {
        espera_entrada(n, entrada);
        let paso = format!("Entra con Beto, {}.", n.nombre());
        n.espera("los pasos con Beto", |_| {
            capsula(n).is_some_and(|c| c.pasos[0].texto == paso)
        });
        assert!(!puedo(n));
        assert_eq!(veces(n, &beto), 1);
        assert_eq!(n.hubo(|s| *s == Suceso::AJugar), 1);
    }
    // Volver a tocar no abre otro ni avisa.
    beto.bien(Orden::Alojar);
    assert_eq!((abrio(&beto), veces(&ana, &beto)), (1, 1));
    // Quien abrió la burbuja entra como cualquiera.
    for n in [&ana, &caro] {
        no_puede(n, Codigo::YaAlojan, Some("Beto"));
        assert_eq!(abrio(n), 0);
        assert_eq!(jugar(n), ["+entra".to_string(), ip(&beto)]);
    }

    beto.juegos.cerrar();
    ven(&todos, None);
    ana.espera("los pasos de siempre", |_| {
        capsula(&ana).unwrap().pasos[0].texto == "Entra con Ana, Ana."
    });
    // Ahora Caro, que sí la tiene: crea la partida con lo que diga.
    for n in [&ana, &caro] {
        cerrar(n);
    }
    caro.bien(Orden::Alojar);
    assert_eq!(argumentos(&caro), ["+crear"]);
    ven(&todos, Some((&caro, true)));
    assert_eq!(jugar(&ana), ["+entra".to_string(), ip(&caro)]);
    // Y quien la abrió, como siempre.
    for n in [&ana, &caro] {
        cerrar(n);
    }
    ven(&todos, None);
    ana.bien(Orden::Jugar);
    assert_eq!(argumentos(&ana), ["+crear"]);
    ven(&todos, Some((&ana, true)));
    assert_eq!(jugar(&caro), ["+entra".to_string(), ip(&ana)]);
}

#[test]
fn si_tocan_a_la_vez_aloja_uno_solo() {
    let nodos = ["Ana", "Beto", "Caro"].map(con_raro);
    let mut todos = nodos.each_ref();
    listos(&todos);
    for vez in 1..=6 {
        // Cada vez empieza otro, y los demás enseguida.
        todos.rotate_left(1);
        let pedidas = todos.map(|n| {
            let r = n.mandar(Orden::Alojar);
            thread::sleep(Duration::from_millis(2));
            r
        });
        let r = pedidas.map(|r| r.recv_timeout(PACIENCIA).unwrap());
        let ganan: Vec<&Nodo> = todos
            .iter()
            .zip(&r)
            .filter_map(|(n, r)| r.is_ok().then_some(*n))
            .collect();
        let [gana] = ganan[..] else { panic!("{r:?}") };
        eprintln!("{vez}: {}", gana.nombre());
        for no in r.iter().filter_map(|r| r.as_ref().err()) {
            assert_eq!(no.codigo, Codigo::YaAlojan);
            assert_eq!(no.dato, Some(gana.nombre()));
        }
        assert_eq!(todos.iter().map(|n| abrio(n)).sum::<usize>(), vez);
        ven(&todos, Some((gana, true)));
        gana.juegos.cerrar();
        ven(&todos, None);
    }
}

#[test]
fn se_libera_si_su_juego_no_abre_se_cierra_o_ya_no_esta() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    listos(&todos);
    let j = &beto.juegos.0;
    for (falla, dice_que_si) in [
        (&j.no_abre, false),
        (&j.sin_permiso, false),
        (&j.se_muere, true),
    ] {
        let antes = veces(&ana, &beto);
        *falla.lock().unwrap() = true;
        assert_eq!(beto.pedir(Orden::Alojar).is_ok(), dice_que_si);
        ana.espera("que lo intentó", |_| veces(&ana, &beto) == antes + 1);
        ven(&todos, None);
        beto.espera("poder otra vez", |_| puedo(&beto));
    }
    beto.bien(Orden::Alojar);
    ven(&todos, Some((&beto, true)));
    beto.bien(Orden::OlvidarJuego(RARO.into()));
    ven(&todos, None);
    assert!(puedo(&ana) && !puedo(&beto));
    no_puede(&beto, Codigo::JuegoNoEsta, None);
}

#[test]
fn se_libera_si_quien_aloja_se_va_lo_sacan_o_no_vuelve() {
    let ana = Nodo::con("Ana", |o| o.tiempos.lugar = Duration::from_secs(3));
    agregar_raro(&ana);
    let [beto, caro, dani] = ["Beto", "Caro", "Dani"].map(con_raro);
    listos(&[&ana, &beto, &caro, &dani]);
    let empieza = |n: &Nodo, quedan: &[&Nodo]| {
        n.bien(Orden::Alojar);
        ven(quedan, Some((n, true)));
    };
    empieza(&beto, &[&ana, &beto, &caro, &dani]);
    beto.bien(Orden::Salir);
    ven(&[&ana, &caro, &dani], None);

    empieza(&caro, &[&ana, &caro, &dani]);
    ana.bien(Orden::Sacar(caro.id()));
    ven(&[&ana, &dani], None);

    empieza(&dani, &[&ana, &dani]);
    dani.matar();
    ana.espera("a Dani perdido", |_| {
        ana.miembro(dani.id())
            .is_some_and(|m| m.camino == Camino::Perdido)
    });
    assert!(aloja(&ana).is_some(), "se le espera");
    ven(&[&ana], None);
    ana.bien(Orden::Alojar);
}

#[test]
fn si_se_le_corta_y_vuelve_la_sigue_alojando() {
    let (ana, beto, caro) = (con_raro("Ana"), con_raro("Beto"), con_raro("Caro"));
    let todos = [&ana, &beto, &caro];
    listos(&todos);
    beto.bien(Orden::Alojar);
    ven(&todos, Some((&beto, true)));
    let sin_camino = |vetado: bool| {
        for (a, b) in [(&ana, &beto), (&beto, &ana)] {
            let mut v = a.sin_enlace_con.lock().unwrap();
            v.clear();
            v.extend(vetado.then(|| b.id()));
        }
    };
    let se_corta = || {
        sin_camino(true);
        beto.cortar_enlaces();
        ana.espera("a Beto perdido", |_| {
            ana.miembro(beto.id())
                .is_some_and(|m| m.camino == Camino::Perdido)
        });
    };
    se_corta();
    thread::sleep(Duration::from_secs(1));
    ven(&[&ana, &caro], Some((&beto, true)));
    no_puede(&caro, Codigo::YaAlojan, Some("Beto"));
    sin_camino(false);
    juntos(&todos);
    thread::sleep(Duration::from_millis(500));
    ven(&todos, Some((&beto, true)));
    for n in todos {
        assert_eq!(veces(n, &beto), 1, "no es otra partida");
    }

    // Cierra el juego mientras no hay enlace: se sabe cuando vuelve.
    se_corta();
    cerrar(&beto);
    assert!(aloja(&ana).is_some() && aloja(&beto).is_none());
    sin_camino(false);
    ven(&todos, None);
}

#[test]
fn se_puede_entrar_cuando_su_juego_ya_escucha() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    let puertos = "[network]\nports = [\"udp/7000\", \"tcp/7001\"]\n";
    for n in todos {
        n.instalar(receta("1.0.0", "[\"{host_ip}\"]", puertos).ruta());
    }
    listos(&todos);
    for n in [&beto, &ana] {
        n.bien(Orden::Alojar);
        n.espera("abierto", |e| {
            e.sala.as_ref().unwrap().juego.as_ref().unwrap().abierto
        });
        // Otros puertos del mismo juego todavía no son la partida.
        n.pc.escucha("raro.exe", 7000, false);
        n.pc.escucha("raro.exe", 7002, true);
        thread::sleep(Duration::from_millis(1500));
        ven(&todos, Some((n, false)));
        n.pc.escucha("raro.exe", 7001, false);
        ven(&todos, Some((n, true)));
        n.juegos.cerrar();
        ven(&todos, None);
    }
}

#[test]
fn si_quien_abrio_la_burbuja_no_contesta_no_se_abre_nada() {
    let ana = con_raro("Ana");
    let beto = Nodo::con("Beto", |o| {
        o.tiempos.sin_anfitrion = Duration::from_secs(60)
    });
    agregar_raro(&beto);
    listos(&[&ana, &beto]);
    ana.congelar(Duration::from_secs(7));
    // Lo que tarda en detenerse entera.
    thread::sleep(Duration::from_millis(500));
    no_puede(&beto, Codigo::NoHayCamino, Some("Ana"));
    // Le toca cuando ya no lo esperaba: lo devuelve.
    ana.espera("lo que había pedido", |_| veces(&ana, &beto) == 1);
    ven(&[&ana, &beto], None);
    assert_eq!(abrio(&beto), 0);
    beto.espera("poder otra vez", |_| puedo(&beto));
    beto.bien(Orden::Alojar);
    ven(&[&ana, &beto], Some((&beto, true)));
}

#[test]
fn si_su_juego_abre_tarde_o_se_reinicia_la_aloja_si_nadie_mas_empezo() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    listos(&todos);
    let aparece = || {
        let mut abiertos = beto.juegos.0.abiertos.lock().unwrap();
        abiertos.insert(RARO.into());
    };
    let se_rinde = || {
        *beto.juegos.0.se_muere.lock().unwrap() = true;
        beto.bien(Orden::Alojar);
        ven(&todos, Some((&beto, false)));
        ven(&todos, None);
    };
    se_rinde();
    aparece();
    ven(&todos, Some((&beto, true)));
    beto.juegos.cerrar();
    ven(&todos, None);
    aparece();
    ven(&todos, Some((&beto, true)));
    cerrar(&beto);
    ven(&todos, None);

    se_rinde();
    ana.bien(Orden::Alojar);
    ven(&todos, Some((&ana, true)));
    aparece();
    beto.espera("abierto", |e| {
        e.sala.as_ref().unwrap().juego.as_ref().unwrap().abierto
    });
    thread::sleep(Duration::from_millis(500));
    ven(&todos, Some((&ana, true)));

    // Abrirlo sin haber dicho que la aloja no es alojarla.
    cerrar(&beto);
    cerrar(&ana);
    ven(&todos, None);
    aparece();
    ana.espera("a Beto jugando", |_| {
        ana.miembro(beto.id()).unwrap().jugando
    });
    ven(&todos, None);
}

/// Los servidores corren en la PC de quien abrió la burbuja, que es quien los aprobó.
#[test]
fn con_un_servidor_solo_aloja_quien_abrio_la_burbuja() {
    let _turno = TURNO_DE_SALUDO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    ana.instalar(SALUDO.as_ref());
    listos(&todos);
    beto.bien(Orden::Alojar);
    ven(&todos, Some((&beto, true)));
    ana.bien(Orden::UsarCapsula {
        id: "hello".into(),
        programa: None,
    });
    ven(&todos, None);
    beto.espera("que ya no puede", |_| !puedo(&beto));
    assert!(puedo(&ana));
    let solo_ana = "esta partida solo la aloja quien abrió la burbuja";
    no_puede(&beto, Codigo::Interno, Some(solo_ana));
    ana.bien(Orden::Alojar);
    ven(&todos, Some((&ana, true)));
    let pasos = capsula(&beto).unwrap().pasos;
    assert_eq!(pasos[0].copiar, Some(ip(&ana)));

    ana.bien(Orden::SoltarCapsula);
    ana.juegos.cerrar();
    ven(&todos, None);
    beto.espera("poder otra vez", |_| puedo(&beto));
}

#[test]
fn con_otro_juego_nadie_la_aloja() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    ana.juegos.poner("Otro", "otro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    let todos = [&ana, &beto];
    listos(&todos);
    beto.bien(Orden::Alojar);
    ven(&todos, Some((&beto, true)));
    ana.bien(Orden::ElegirJuego("falso:Otro".into()));
    ven(&todos, None);
    beto.espera("el otro juego", |e| {
        let j = e.sala.as_ref().unwrap().juego.as_ref();
        j.is_some_and(|j| j.nombre == "Otro")
    });
    no_puede(&beto, Codigo::JuegoNoEsta, None);
    ana.bien(Orden::QuitarJuego);
    beto.espera("sin juego", |e| e.sala.as_ref().unwrap().juego.is_none());
    no_puede(&beto, Codigo::Interno, Some("no hay juego elegido"));
    beto.bien(Orden::Salir);
    no_puede(&beto, Codigo::SalaCerrada, None);
}
