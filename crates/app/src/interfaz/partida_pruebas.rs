use super::*;
use crate::interfaz::palabras::Antes;
use comun::api::{Escudo, Idioma, Motor};
use mentira::Mentira;

fn estado(escena: &str) -> Estado {
    (*Mentira::escena(escena).unwrap().estado()).clone()
}
fn ahora(e: &Estado) -> Central {
    // Aunque lleve un rato esperando: sin sala que conteste, el emulador no deja entrar.
    let antes = Antes {
        tarda: true,
        podia: false,
    };
    Central::de(e, antes)
}
/// Lo que dice el botón grande, si contesta, el chico y las notas.
fn mira(e: &Estado) -> (String, bool, Option<Chico>, Vec<String>) {
    let (t, central) = (textos::para(Idioma::Es), ahora(e));
    let notas = central.notas(e, t, true);
    (
        central.texto(e, t),
        !central.espera(),
        central.chico(e),
        notas,
    )
}
fn en_partida(e: &mut Estado) -> &mut Partida {
    let sala = e.sala.as_mut().unwrap();
    sala.piloto.as_mut().unwrap().partida.as_mut().unwrap()
}

const RETRASO: &str = "Tus botones van a tardar unas 8 centésimas de segundo.";

/// Escena, botón grande, si contesta, el chico y las notas.
type Caso<'a> = (&'a str, &'a str, bool, Option<Chico>, &'a [&'a str]);

#[test]
fn cada_momento_dice_lo_suyo() {
    use Chico::*;
    let casos: [Caso; 23] = [
        (
            "dolphin-alojar",
            "Alojar",
            true,
            None,
            &["Quien aloja crea la partida y los demás entran."],
        ),
        (
            "dolphin-abriendo",
            "Abriendo la sala en Dolphin…",
            false,
            Some(Detener),
            &[],
        ),
        (
            "dolphin-esperando",
            "Empezar",
            false,
            None,
            &["Falta que entre alguien más."],
        ),
        (
            "dolphin-falta",
            "Empezar",
            false,
            None,
            &[
                "1 de 3 listos.",
                "A Marisol le falta el juego.",
                "Diego trae Dolphin 2609b y tú 2612.",
            ],
        ),
        (
            "dolphin-otra-region",
            "Empezar",
            false,
            None,
            &[
                "1 de 3 listos.",
                "El juego de Marisol es de otra región.",
                "Comparando el juego de Diego…",
            ],
        ),
        // No se dice que está bien.
        (
            "dolphin-sin-saber",
            "Empezar",
            true,
            None,
            &[RETRASO, "No se sabe si Diego trae el mismo juego."],
        ),
        (
            "dolphin-listos",
            "Empezar",
            true,
            None,
            &["3 de 3 listos.", RETRASO],
        ),
        ("dolphin-empezando", "Empezando…", false, Some(Detener), &[]),
        (
            "dolphin-jugando",
            "Jugando BOSQUE DE FAROLES",
            false,
            None,
            &[],
        ),
        (
            "dolphin-otra-vez",
            "Empezar otra vez",
            true,
            None,
            &["3 de 3 listos.", RETRASO],
        ),
        (
            "dolphin-pregunta",
            "Volver a intentar",
            true,
            Some(Pasos),
            &["Dolphin te pregunta algo. Contéstale en su ventana."],
        ),
        (
            "dolphin-a-mano",
            "Volver a intentar",
            true,
            Some(Pasos),
            &["Burbuja no pudo seguir en Dolphin."],
        ),
        (
            "dolphin-no-se-deja",
            "Volver a intentar",
            true,
            Some(Pasos),
            &[
                "Burbuja no pudo manejar Dolphin. Ciérralo y vuelve a intentar.",
                "Si lo abres como administrador, quítale esa opción.",
            ],
        ),
        (
            "dolphin-lejos",
            "Empezar",
            false,
            None,
            &["Diego está más lejos: cierra Dolphin y vuelve a alojar."],
        ),
        (
            "dolphin-bloqueada",
            "Valentina está creando la partida…",
            false,
            None,
            &["El Firewall de Windows no deja entrar a la partida de Valentina."],
        ),
        (
            "dolphin-entrar",
            "Entrar a la partida de Valentina",
            true,
            None,
            &["Van a jugar BOSQUE DE FAROLES."],
        ),
        (
            "dolphin-entrando",
            "Entrando a la partida de Valentina…",
            false,
            Some(Detener),
            &[],
        ),
        (
            "dolphin-dentro",
            "Esperando a que Valentina empiece…",
            false,
            None,
            &[RETRASO],
        ),
        (
            "dolphin-me-falta",
            "Elegir mi juego",
            true,
            None,
            &["Te falta el juego de esta partida."],
        ),
        (
            "dolphin-mi-version",
            "Entrar a la partida de Valentina",
            false,
            None,
            &[
                "Traes Dolphin 2609b y Valentina trae 2612.",
                "Para jugar tienen que traer la misma.",
            ],
        ),
        (
            "dolphin-tarde",
            "Entrar a la partida de Valentina",
            false,
            None,
            &["Ya empezaron. Puedes entrar cuando terminen."],
        ),
        (
            "dolphin-cerro",
            "Alojar",
            true,
            None,
            &["Quien aloja crea la partida y los demás entran."],
        ),
        (
            "dolphin-sala-de-antes",
            "Entrando a la partida de Valentina…",
            false,
            Some(Detener),
            &["Cierra el Dolphin que tienes abierto y Burbuja sigue sola."],
        ),
    ];
    for (escena, gel, contesta, chico, notas) in casos {
        let notas = notas.iter().map(|n| n.to_string()).collect();
        assert_eq!(
            mira(&estado(escena)),
            (gel.into(), contesta, chico, notas),
            "{escena}"
        );
    }
}

/// Con el archivo ya elegido se lee cuál es, y se puede cambiar antes de alojar.
#[test]
fn antes_de_alojar_se_ve_con_que_juego() {
    let mut e = estado("dolphin-alojar");
    let p = e.sala.as_mut().unwrap().piloto.as_mut().unwrap();
    (p.archivo, p.falta_archivo) = (Some("Faroles.rvz".into()), false);
    let (_, _, chico, notas) = mira(&e);
    assert_eq!(chico, Some(Chico::OtroJuego));
    assert_eq!(notas, ["Tu juego: Faroles.rvz"]);
}

/// La sala ya está, pero Windows no deja pasar a nadie: a quien aloja se le dice, y a los demás no se les enciende.
#[test]
fn si_windows_bloquea_el_emulador_nadie_espera_en_balde() {
    let mut e = estado("dolphin-esperando");
    let s = e.sala.as_mut().unwrap();
    s.aloja.as_mut().unwrap().lista = false;
    s.escudo = Escudo {
        bloqueados_por_windows: vec!["C:/Juegos/Dolphin.exe".into()],
        ..Default::default()
    };
    let dice = [
        "El Firewall de Windows bloquea Dolphin.exe: los demás no van a ver tu partida.",
        "En Windows busca “Permitir una aplicación a través del Firewall” y marca Dolphin.exe.",
    ];
    assert_eq!(mira(&e).3, dice);
    assert!(ahora(&estado("dolphin-bloqueada")).espera());
}

/// Se busca el emulador, no «GameCube / Wii (Dolphin)».
#[test]
fn si_falta_dolphin_se_pregunta_por_dolphin() {
    for escena in ["dolphin-alojar", "dolphin-entrar"] {
        let mut e = estado(escena);
        let j = e.sala.as_mut().unwrap().juego.as_mut().unwrap();
        (j.mio, j.nombre) = (None, "GameCube / Wii (Dolphin)".into());
        assert_eq!(mira(&e).0, "¿Dónde está Dolphin?");
    }
}

/// Quien entró por fuera también cuenta, con el nombre que trae en la sala.
#[test]
fn quien_entro_por_fuera_tambien_cuenta() {
    let mut e = estado("dolphin-listos");
    en_partida(&mut e).gente.push(EnPartida {
        quien: None,
        nombre: "Beto".into(),
        dentro: true,
        como: ComoVa::OtroDisco,
    });
    let (_, contesta, _, notas) = mira(&e);
    assert!(!contesta);
    assert_eq!(notas, ["3 de 4 listos.", "El juego de Beto es otro disco."]);
    let Some(Orden::Empezar { vistos }) = empezar(&e) else {
        panic!("no hay sala")
    };
    assert_eq!(vistos, ["Camila", "Marisol", "Diego", "Beto"]);
}

/// Lo que le falta a una persona se le dice a ella y a quien aloja, y a nadie más.
#[test]
fn a_los_demas_no_se_les_dice_que_le_falta_a_nadie() {
    let t = textos::para(Idioma::Es);
    let mut e = estado("dolphin-dentro");
    let (yo, mateo) = (e.yo.id, en_partida(&mut e).gente.len() - 1);
    let partida = en_partida(&mut e);
    let otra = (partida.gente.iter()).position(|p| p.nombre == "Mateo");
    let otra = otra.unwrap_or(mateo);
    partida.gente[otra].como = ComoVa::FaltaJuego;
    let s = e.sala.as_ref().unwrap();
    let p = &super::partida(s).unwrap().gente[otra];
    assert_eq!(junto_a(s, p, yo, t), ("Ya entró".into(), false));
    assert_eq!(mira(&e).3, [RETRASO]);
}

/// Mientras elegía el archivo pasó otra cosa: no se abre nada que ya no toca.
#[test]
fn al_tener_el_archivo_solo_sigue_si_todavia_toca() {
    let en = |escena: &str, s: Sigue| s.en_pie(&estado(escena));
    assert!(en("dolphin-alojar", Sigue::Alojar) && en("dolphin-abriendo", Sigue::Alojar));
    assert!(!en("dolphin-entrar", Sigue::Alojar) && en("dolphin-entrar", Sigue::Entrar));
    for escena in ["dolphin-tarde", "dolphin-cerro", "dolphin-listos", "alojar"] {
        assert!(!en(escena, Sigue::Entrar), "{escena}");
    }
    assert!(!en("dolphin-alojar", Sigue::Nada) && !en("casa", Sigue::Alojar));
}
