use super::*;
use comun::api::{Idioma, JuegoEnSala, Motor};
use mentira::Mentira;

fn estado(escena: &str) -> Estado {
    (*Mentira::escena(escena).unwrap().estado()).clone()
}
fn t() -> &'static Frases {
    textos::para(Idioma::Es)
}

#[test]
fn la_frase_de_cada_escena() {
    for (escena, dice) in [
        ("nacer", ""),
        ("casa-sola", "Agrega a un amigo o abre tu burbuja."),
        ("casa", "Valentina tiene su burbuja abierta."),
        ("preparando", "Inflando tu burbuja…"),
        ("sala-sola", "Tu burbuja está lista. Invita a alguien."),
        ("sala", "Están en la misma red."),
        ("sin-tarjeta", "Los juegos todavía no se ven entre sí."),
        ("reconectando", "Se cortó la conexión. Volviendo…"),
    ] {
        assert_eq!(frase(&estado(escena), t()), dice, "{escena}");
    }
    let mut e = estado("casa");
    e.amigos
        .retain(|a| !matches!(a.presencia, Presencia::Anfitrion { .. }));
    assert_eq!(frase(&e, t()), "2 amigos están aquí.");
    e.amigos.remove(0);
    assert_eq!(frase(&e, t()), "Diego está aquí.");
    e.amigos.remove(0);
    assert_eq!(frase(&e, t()), "Nadie más tiene Burbuja abierta.");
    e.red = Conexion::SinInternet;
    assert_eq!(frase(&e, t()), "No hay internet. Revisa tu conexión.");
}

#[test]
fn con_uno_sin_tarjeta_se_dice_quien_y_nunca_que_estan_en_la_misma_red() {
    let no_se_ven = "Los juegos todavía no se ven entre sí.";
    let falta_diego = "A Diego le falta activar la red.";
    let con = |cambia: fn(&mut Vec<Miembro>)| {
        let mut e = estado("sala");
        cambia(&mut e.sala.as_mut().unwrap().gente);
        frase(&e, t())
    };
    let uno = con(|g| g[1].con_tarjeta = false);
    assert_eq!(uno, falta_diego);
    // Mientras otros sigan jugando juntos se dice quién falta, no que nadie se ve.
    let perdido = con(|g| g[1].camino = Camino::Perdido);
    assert_eq!(perdido, "Se perdió Diego. Volviendo…");
    let dos = con(|g| {
        g.iter_mut()
            .take(2)
            .for_each(|m| m.camino = Camino::Perdido)
    });
    assert_eq!(dos, "Se perdieron 2. Volviendo…");
    let y_otro = con(|g| (g[0].con_tarjeta, g[1].camino) = (false, Camino::Perdido));
    assert_eq!(y_otro, "Se perdió Diego. Volviendo…");
    let dos = con(|g| g[1..].iter_mut().for_each(|m| m.con_tarjeta = false));
    assert_eq!(dos, falta_diego);
    let llega = con(|g| (g[1].con_tarjeta, g[1].camino) = (false, Camino::Buscando));
    assert_eq!(llega, "Esperando a Diego…");
    let mut e = estado("sala");
    e.sala.as_mut().unwrap().ocultando_ip = true;
    let oculta = "Están en la misma red. Tu conexión está oculta y a veces va más lenta.";
    assert_eq!(frase(&e, t()), oculta);
    // Y si no queda nadie, sí.
    let todos = con(|g| g.iter_mut().for_each(|m| m.camino = Camino::Perdido));
    assert_eq!(todos, no_se_ven);
    let todos = con(|g| g.iter_mut().for_each(|m| m.con_tarjeta = false));
    assert_eq!(todos, no_se_ven);
}

#[test]
fn sin_internet_tambien_se_dice_dentro_de_la_sala() {
    for escena in ["sala", "sala-sola", "reconectando", "sin-tarjeta"] {
        let mut e = estado(escena);
        e.red = Conexion::SinInternet;
        let dice = "No hay internet. Revisa tu conexión.";
        assert_eq!(frase(&e, t()), dice, "{escena}");
    }
    // Lo que Windows está preguntando va primero.
    let mut e = estado("permiso");
    e.red = Conexion::SinInternet;
    assert_eq!(frase(&e, t()), t().pidiendo_permiso());
}

const TARDA: Antes = Antes {
    tarda: true,
    podia: false,
};
fn ahora(e: &Estado) -> Central {
    Central::de(e, Antes::default())
}
/// Lo que dice el gel, y su nota si cabe entero.
fn mira(e: &Estado) -> (String, Option<String>) {
    let central = ahora(e);
    (central.texto(e, t()), central.nota(e, t(), true))
}
fn dice(e: &Estado) -> String {
    mira(e).0
}

/// El renglón de la tabla de cada escena donde todos pueden alojar.
#[test]
fn el_gel_segun_quien_aloja() {
    const TODOS: &str = "Quien aloja crea la partida y los demás entran.";
    for (escena, gel, nota) in [
        ("alojar", "Alojar", Some(TODOS)),
        ("alojar-mia", "Alojar", Some(TODOS)),
        ("creando", "Marisol está creando la partida…", None),
        ("creada", "Entrar a la partida de Mateo", None),
        (
            "creada-por-pasos",
            "Abrir Carrera Lunar",
            Some("La partida es de Mateo."),
        ),
        ("alojo", "Jugando Torneo de Canicas", None),
    ] {
        let suyo = (gel.to_string(), nota.map(str::to_string));
        assert_eq!(mira(&estado(escena)), suyo, "{escena}");
    }
}

#[test]
fn mientras_no_contesta_se_espera_y_despues_de_un_rato_se_entra_igual() {
    let mut e = estado("creando");
    let espera = ahora(&e);
    assert!(espera.espera() && matches!(espera, Central::Creando(_)));
    // Cansado de esperar, entra igual, y se le dice que la partida tiene que existir.
    let central = Central::de(&e, TARDA);
    assert_eq!(central.texto(&e, t()), "Entrar a la partida de Marisol");
    let nota = central.nota(&e, t(), true);
    assert_eq!(nota.as_deref(), Some("Cuando Marisol ya la haya creado"));
    // Ya me tocó a mí, y mi juego todavía no se ve.
    let yo = e.yo.id;
    e.sala.as_mut().unwrap().aloja.as_mut().unwrap().quien = yo;
    assert_eq!(Central::de(&e, TARDA), Central::Abriendo);
}

/// Lo que no cabe en el gel se dice debajo: de quién es la partida.
#[test]
fn si_el_nombre_no_cabe_va_en_la_nota() {
    for (escena, corto, nota) in [
        (
            "creando",
            "Creando la partida…",
            "La partida es de Marisol.",
        ),
        ("creada", "Entrar a la partida", "La partida es de Mateo."),
    ] {
        let e = estado(escena);
        let central = ahora(&e);
        assert_eq!(central.corto(t()), Some(corto));
        assert_eq!(central.nota(&e, t(), false).as_deref(), Some(nota));
    }
}

/// En una burbuja de una versión vieja, y con el servidor de una cápsula, nadie más puede alojar.
#[test]
fn donde_solo_aloja_quien_abrio_todo_queda_como_antes() {
    let mut e = estado("alojar");
    let s = e.sala.as_mut().unwrap();
    s.puedo_alojar = false;
    assert_eq!(mira(&e), ("Estoy listo".into(), None));
    assert!(!ahora(&e).con_listo(&e));
    e.sala.as_mut().unwrap().listo = true;
    assert_eq!(mira(&e), ("Listo".into(), None));
    // Empezó, y no dice quién aloja: es quien abrió la burbuja.
    let s = e.sala.as_mut().unwrap();
    s.juego.as_mut().unwrap().en_marcha = true;
    let espera = Some("Cuando Valentina ya la haya creado".into());
    assert_eq!(
        mira(&e),
        ("Entrar a la partida de Valentina".into(), espera)
    );
    let s = e.sala.as_mut().unwrap();
    s.capsula.as_mut().unwrap().entrada = Entrada::FaltaCapsula;
    let suya = Some("La partida es de Valentina.".into());
    assert_eq!(mira(&e), ("Abrir Torneo de Canicas".into(), suya));
    // A quien no ha dicho su nombre se le menciona igual.
    let mut e = estado("entrar-directo");
    let s = e.sala.as_mut().unwrap();
    s.aloja = None;
    s.nombre_anfitrion.clear();
    let anfitrion = s.anfitrion;
    for m in &mut s.gente {
        m.nombre.clear();
        m.numero.clear();
    }
    e.amigos.retain(|a| a.id != anfitrion);
    let espera = Some("Cuando alguien ya la haya creado".to_string());
    assert_eq!(mira(&e).1, espera);

    // Quien enciende el servidor sí aloja, y en vez de la explicación lee cuántos están listos.
    let mut e = estado("alojar-mia");
    let s = e.sala.as_mut().unwrap();
    s.capsula.as_mut().unwrap().servidor = Some(comun::api::EstadoServidor::Listo);
    s.gente[0].listo = true;
    assert_eq!(mira(&e), ("Alojar".into(), Some("1 de 3 listos".into())));
    e.sala.as_mut().unwrap().gente.clear();
    assert_eq!(mira(&e).1, None);
}

/// Terminó la partida de otra persona, o lo abrí por fuera: con mi juego abierto también puedo alojar. Si no, se dice por qué o de
/// quién es la partida.
#[test]
fn con_mi_juego_ya_abierto() {
    let abierto = |escena: &str| {
        let mut e = estado(escena);
        e.sala.as_mut().unwrap().juego.as_mut().unwrap().abierto = true;
        e
    };
    for escena in ["alojar", "alojar-mia", "juego"] {
        let e = abierto(escena);
        let todos = "Quien aloja crea la partida y los demás entran.";
        assert_eq!(mira(&e), ("Alojar".into(), Some(todos.into())), "{escena}");
        // Quien ya lo abrió está más que listo.
        assert!(!ahora(&e).espera() && !ahora(&e).con_listo(&e), "{escena}");
    }
    let jugando = |e: &Estado, nota: Option<&str>| {
        assert!(ahora(e).espera());
        let suyo = "Jugando Torneo de Canicas".to_string();
        assert_eq!(mira(e), (suyo, nota.map(str::to_string)));
    };
    jugando(&abierto("creada"), Some("La partida es de Mateo."));
    jugando(&abierto("alojo"), None);
    // Con algunas cápsulas se es anfitrión desde que se abre el juego.
    let mut e = abierto("alojar");
    let s = e.sala.as_mut().unwrap();
    (s.puedo_alojar, s.cierra_para_alojar) = (false, true);
    jugando(&e, Some("Para alojar, cierra primero tu juego."));
    // En una burbuja de una versión vieja nada cambia.
    e.sala.as_mut().unwrap().cierra_para_alojar = false;
    jugando(&e, None);
}

/// Arriba dice que se perdió. Abajo no hay a quién alcanzar hasta que vuelva, y se enciende solo.
#[test]
fn si_se_pierde_quien_aloja_el_gel_espera() {
    for escena in ["creada", "creada-por-pasos", "entrar-directo"] {
        let mut e = estado(escena);
        let (dice, quien) = (dice(&e), e.sala.as_ref().unwrap().aloja.unwrap().quien);
        for (camino, espera) in [(Camino::Perdido, true), (Camino::Directo, false)] {
            let gente = e.sala.iter_mut().flat_map(|s| &mut s.gente);
            let suyo = gente.filter(|m| m.id == quien);
            suyo.for_each(|m| m.camino = camino);
            let central = ahora(&e);
            let late = matches!(central, Central::Abrir { late: true, .. });
            assert_eq!((central.espera(), late), (espera, !espera), "{escena}");
            assert_eq!(central.texto(&e, t()), dice);
        }
    }
    // Se corta con quien abrió la burbuja: si aloja otra persona, con ella se sigue jugando.
    for (escena, espera) in [("creada", false), ("entrar-directo", true)] {
        let mut e = estado(escena);
        e.sala.as_mut().unwrap().fase = Fase::Reconectando;
        assert_eq!(ahora(&e).espera(), espera, "{escena}");
    }
}

/// Uno que se llama igual que quien abrió la burbuja: el renglón dice con cuál se entra, aunque el nombre quepa en el gel.
#[test]
fn si_dos_se_llaman_igual_se_dice_cual_aloja() {
    let mut e = estado("creada");
    let s = e.sala.as_mut().unwrap();
    let quien = s.aloja.unwrap().quien;
    let otro = s.nombre_anfitrion.clone();
    let suyos = s.gente.iter_mut().filter(|m| m.id == quien);
    suyos.for_each(|m| m.nombre.clone_from(&otro));
    e.amigos.retain(|a| a.id != quien);
    let numero = identidad::numero(&e, quien).unwrap();
    let suya = format!("La partida es de Valentina ({numero}).");
    let gel = "Entrar a la partida de Valentina".to_string();
    assert_eq!(mira(&e), (gel, Some(suya.clone())));
    e.sala.as_mut().unwrap().juego.as_mut().unwrap().abierto = true;
    assert_eq!(mira(&e).1, Some(suya.clone()));
    let s = e.sala.as_mut().unwrap();
    s.juego.as_mut().unwrap().abierto = false;
    s.aloja.as_mut().unwrap().lista = false;
    assert_eq!(mira(&e).1, Some(suya));
    let nota = Central::de(&e, TARDA).nota(&e, t(), true);
    let espera = format!("Cuando Valentina ({numero}) ya la haya creado");
    assert_eq!(nota, Some(espera));
}

/// Mientras nadie aloja, «Estoy listo» va aparte; a solas no hay a quién decírselo.
#[test]
fn el_boton_chico_solo_va_con_alojar() {
    let con = |e: &Estado| ahora(e).con_listo(e);
    for (escena, si) in [
        ("alojar", true),
        ("alojar-mia", true),
        ("creando", false),
        ("creada", false),
        ("alojo", false),
    ] {
        assert_eq!(con(&estado(escena)), si, "{escena}");
    }
    let mut e = estado("alojar-mia");
    e.sala.as_mut().unwrap().gente.clear();
    assert!(!con(&e));
}

#[test]
fn varios_se_nombran_sin_llenar_el_renglon() {
    let e = estado("sala-llena");
    let gente: Vec<Id> = (e.sala.as_ref().unwrap().gente.iter())
        .map(|m| m.id)
        .collect();
    let llama = |i: usize| identidad::llamar(&e, gente[i], t());
    assert_eq!(nombres(&e, &gente[..1], t()), llama(0));
    let tres = [llama(0), llama(1), llama(2)].join(", ");
    assert_eq!(nombres(&e, &gente[..3], t()), tres);
    let cinco = format!("{}, {} y 3 más", llama(0), llama(1));
    assert_eq!(nombres(&e, &gente[..5], t()), cinco);
}

#[test]
fn el_numero_se_lee_en_grupos_y_lo_raro_no_se_ensena() {
    let bien = numero("4539148803436467");
    assert_eq!(bien.as_deref(), Some("4539 1488 0343 6467"));
    for malo in [
        "",
        "abcdefgh",
        "453914880343646",
        "éééééééé",
        "45391488034364６7",
    ] {
        assert_eq!(numero(malo), None, "{malo}");
    }
}

#[test]
fn mientras_me_abren_dice_a_quien_espero() {
    use comun::api::Orden;
    let m = Mentira::escena("casa").unwrap();
    let de = m.estado().amigos[2].id;
    m.mandar(Orden::Entrar(de));
    let central = ahora(&m.estado());
    assert_eq!(central.texto(&m.estado(), t()), "Esperando a Valentina…");
    assert!(central.espera());
    m.avanzar(std::time::Duration::from_secs(3));
    assert_eq!(ahora(&m.estado()), Central::Conectando);
}

/// Quien ya abrió el juego está más que listo, aunque no lo haya dicho.
#[test]
fn el_que_ya_juega_cuenta_como_listo() {
    let mut m = estado("creada").sala.unwrap().gente.remove(0);
    for (listo, jugando) in [(false, false), (true, false), (false, true)] {
        (m.listo, m.jugando) = (listo, jugando);
        assert_eq!(esta_listo(&m), listo || jugando);
    }
}

/// Lo demás de la tabla de geles de la sala, renglón por renglón.
#[test]
fn el_gel_de_cada_situacion() {
    let mut e = estado("sala");
    assert_eq!(dice(&estado("casa")), "Abrir mi burbuja");
    assert_eq!(mira(&e), ("Elegir juego".into(), None));
    assert_eq!(dice(&estado("juego")), "Alojar");

    let s = e.sala.as_mut().unwrap();
    s.soy_anfitrion = false;
    assert_eq!(dice(&e), "Esperando el juego");
    e.sala.as_mut().unwrap().juego = Some(JuegoEnSala {
        nombre: "Cometa".into(),
        mio: None,
        capsula: None,
        en_marcha: true,
        abriendo: false,
        abierto: false,
    });
    assert_eq!(dice(&e), "¿Dónde está Cometa?");
    // Sé cuál es, pero ya no está donde estaba. Si ya corre, da igual.
    let mut e = estado("juego-perdido");
    assert_eq!(dice(&e), "¿Dónde está Isla de Cubos?");
    let j = e.sala.as_mut().unwrap().juego.as_mut().unwrap();
    j.abierto = true;
    assert_eq!(dice(&e), "Alojar");
    // Mientras se abre no hay nada que tocar.
    for escena in ["juego", "creada", "jugando"] {
        let mut e = estado(escena);
        let j = e.sala.as_mut().unwrap().juego.as_mut().unwrap();
        (j.abriendo, j.abierto) = (true, false);
        assert_eq!(mira(&e), ("Abriendo…".into(), None), "{escena}");
        assert!(ahora(&e).espera());
    }
    // Sin tarjeta manda sobre todo lo demás.
    assert_eq!(dice(&estado("sin-tarjeta")), "Activar la red");
}
