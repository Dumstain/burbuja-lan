//! GameCube y Wii de un toque: dos toques de quien aloja, uno de quien entra, y lo que se atraviesa.
use super::*;
use comun::api::{Emulador, Sala};
use partida::{LARGO, PERSONA};

const DOLPHIN: QueArchivo = QueArchivo::DelEmulador(Emulador::Dolphin);

impl Mesa {
    fn sala(&self) -> Sala {
        self.motor.estado().sala.clone().unwrap()
    }
    /// Lo que se lee bajo el botón grande.
    fn en_la_orilla(&self, dice: &str) -> bool {
        self.pintado.iter().any(|p| p.0.contains(dice) && !p.1)
    }
}

/// La primera vez se elige el archivo, y con eso ya se aloja: no hay que volver a tocar.
#[test]
fn quien_aloja_toca_dos_veces() {
    let mut m = Mesa::nueva("dolphin-alojar");
    let (_c, iso) = Carpeta::con("dolphin", "Faroles.ISO");
    *m.falsos.archivo.borrow_mut() = Some(iso);
    m.tocar("Alojar");
    assert_eq!(*m.falsos.pidio.borrow(), [DOLPHIN]);
    assert!(!m.activo("Abriendo la sala en Dolphin…") && m.activo("Detener"));
    m.pasar(8.);
    assert!(m.en_la_orilla("3 de 3 listos. Tus botones van a tardar unas 8 centésimas"));
    assert!(m.anuncia.iter().any(|a| a.contains("3 de 3 listos")));
    // Está viendo la ventana del emulador: se le llama.
    assert!(m.sonidos.contains(&Sonido::Listo) && m.i.atencion());
    m.tocar("Empezar");
    m.pasar(2.5);
    assert!(!m.activo("Jugando BOSQUE DE FAROLES"));
    m.pasar(21.);
    m.tocar("Empezar otra vez");
    assert!(m.dice("Empezando…"));
}

/// Si se arrepiente en la ventana de elegir, no pasa nada.
#[test]
fn sin_elegir_no_se_abre_nada() {
    let mut m = Mesa::nueva("dolphin-alojar");
    m.tocar("Alojar");
    m.pasar(3.);
    assert!(m.sala().aloja.is_none() && m.activo("Alojar"));
    let (_c, notas) = Carpeta::con("dolphin-malo", "notas.txt");
    *m.falsos.archivo.borrow_mut() = Some(notas);
    m.tocar("Alojar");
    assert!(m.dice("Ese archivo no es de un juego que se pueda abrir"));
    assert!(m.sala().aloja.is_none());
}

#[test]
fn quien_entra_toca_una_vez_y_no_se_le_pregunta_nada() {
    let mut m = Mesa::nueva("dolphin-entrar");
    m.tocar("Entrar a la partida de Valentina");
    assert!(!m.activo("Entrando a la partida de Valentina…"));
    m.pasar(3.);
    assert!(!m.activo("Esperando a que Valentina empiece…"));
    assert!(m.falsos.pidio.borrow().is_empty());
}

/// Su Dolphin no sabe decir si le falta: se elige antes, y entra solo.
#[test]
fn si_hace_falta_su_archivo_se_elige_y_entra() {
    for (escena, boton) in [
        ("dolphin-entrar", "Entrar a la partida de Valentina"),
        ("dolphin-me-falta", "Elegir mi juego"),
    ] {
        let mut m = Mesa::nueva(escena);
        let mut e = (*m.motor.estado()).clone();
        let p = e.sala.as_mut().unwrap().piloto.as_mut().unwrap();
        p.falta_archivo = true;
        let motor = m.con_estado(e);
        let (_c, iso) = Carpeta::con(escena, "Faroles.iso");
        *m.falsos.archivo.borrow_mut() = Some(iso.clone());
        m.tocar(boton);
        m.pasar(0.2);
        assert_eq!(
            motor.pidieron(),
            [Orden::ElegirArchivo(iso), Orden::Jugar],
            "{escena}"
        );
    }
}

#[test]
fn detener_regresa_a_donde_estaba() {
    let mut m = Mesa::nueva("dolphin-abriendo");
    m.tocar("Detener");
    m.pasar(0.6);
    assert!(m.activo("Alojar") && m.sala().aloja.is_none());
    let mut m = Mesa::nueva("dolphin-empezando");
    m.enfocar("Detener");
    m.tecla(Key::Enter);
    m.pasar(0.6);
    assert!(m.activo("Empezar"));
}

/// El juego de otro día: se cambia antes de alojar, sin alojar todavía.
#[test]
fn se_cambia_de_juego_sin_alojar() {
    let mut m = Mesa::nueva("dolphin-alojar");
    let (_c, uno) = Carpeta::con("dolphin-uno", "Uno.iso");
    // También soltándolo en la ventana.
    m.i.soltar(&m.ctx.clone(), uno);
    m.pasar(0.3);
    assert!(m.en_la_orilla("Tu juego: Uno.iso"), "{:?}", m.nombres());
    let (_d, dos) = Carpeta::con("dolphin-dos", "Dos.rvz");
    *m.falsos.archivo.borrow_mut() = Some(dos);
    m.tocar("Elegir otro");
    assert!(m.en_la_orilla("Tu juego: Dos.rvz") && m.sala().aloja.is_none());
    // Sin un emulador en la burbuja, ese archivo no es de nada.
    let mut m = Mesa::nueva("sala");
    m.i.soltar(&m.ctx.clone(), "Uno.iso".into());
    m.pasar(0.3);
    assert!(m.dice("Ese archivo no es un juego"));
}

/// Lo que pregunta el emulador se enseña tal cual, y Burbuja no lo contesta.
#[test]
fn lo_que_pregunta_el_emulador_se_lee_y_quedan_los_pasos() {
    let mut m = Mesa::nueva("dolphin-pregunta");
    m.pasar(1.);
    let pregunta = "¿Quieres dejar de emular el juego actual?";
    assert!(m.dice(&format!("Dolphin pregunta: “{pregunta}”")));
    m.tocar("Cerrar");
    m.pasar(1.);
    assert!(!m.dice(pregunta) && m.dice("Dolphin te pregunta algo."));
    m.tocar("Pasos a mano");
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::ComoJugar));
    assert!(m.dice(pregunta) && m.dice("Si Burbuja no pudo, a mano"));
    // Lo que hace Burbuja sola ya no viene al caso.
    assert!(!m.dice("Toca Alojar."));
}

/// Los pasos a mano no estorban mientras Burbuja puede.
#[test]
fn en_la_hoja_estan_todos_y_los_pasos_van_plegados() {
    let mut m = Mesa::nueva("dolphin-falta");
    m.como_jugar();
    for dice in [
        "La partida en Dolphin",
        "Van a jugar BOSQUE DE FAROLES.",
        "Marisol, Le falta el juego",
        "Diego, Trae Dolphin 2609b",
        "solo se ve el juego de la partida",
    ] {
        assert!(m.dice(dice), "{dice}: {:?}", m.nombres());
    }
    assert!(!m.dice("Si Burbuja no pudo, a mano"));
    m.tocar("Pasos a mano");
    assert!(m.dice("Toca Alojar.") && m.dice("Si Burbuja no pudo, a mano"));
}

/// A quien entró sin elegir archivo no se le dice que su lista es otra: es la de siempre.
#[test]
fn a_quien_entro_con_su_lista_no_se_le_avisa() {
    let mut m = Mesa::nueva("dolphin-dentro");
    m.pasar(1.);
    assert!(!m.dice("solo se ve el juego de la partida"));
    assert!(!m.motor.estado().ajustes.leyo_piloto);
    m.como_jugar();
    assert!(!m.dice("solo se ve el juego de la partida"));
    assert!(m.dice("Dolphin encontró tu juego en tu lista."));
}

/// Quien está entrando no tiene nada que elegir todavía, y un botón apagado pide una explicación.
#[test]
fn a_quien_esta_entrando_no_le_sale_un_boton_apagado() {
    let mut m = Mesa::nueva("dolphin-entrando");
    m.pasar(1.);
    m.como_jugar();
    for no in ["Elegir mi juego", "Elegir otro", "Todavía no lo eliges"] {
        assert!(!m.dice(no), "{no}");
    }
}

/// Se dice una vez en la vida: con el botón o con la equis, no vuelve.
#[test]
fn que_solo_se_ve_ese_juego_se_dice_una_vez() {
    for cierra in ["Entendido", "Cerrar"] {
        let mut m = Mesa::nueva("dolphin-listos");
        m.pasar(1.);
        assert!(m.dice("En este Dolphin solo se ve el juego de la partida."));
        m.tocar(cierra);
        m.pasar(1.);
        assert!(m.motor.estado().ajustes.leyo_piloto);
        assert!(!m.dice("En este Dolphin solo se ve"));
    }
}

/// Tener abierto Dolphin no es estar listo: la palomita es de quien entró y trae el juego.
#[test]
fn junto_a_cada_quien_se_lee_que_le_falta() {
    if lienzo::se_salta() {
        return;
    }
    let l = lienzo::Lienzo::nuevo(8, 8).unwrap();
    let mut m = Mesa::ante(
        "dolphin-falta",
        Idioma::Es,
        Copia::AlDia,
        Fondo::nuevo(l.gl()),
    );
    m.pasar(2.);
    assert!(m.dice("Marisol, Le falta el juego") && m.dice("Diego, Trae Dolphin 2609b"));
    assert!(!m.nombres().iter().any(|n| n.contains("Listo")));
}

#[test]
fn si_cierran_la_partida_se_dice_y_se_le_llama() {
    let mut m = Mesa::nueva("dolphin-cerro");
    m.pasar(0.5);
    assert!(m.dice("Valentina cerró la partida.") && m.i.atencion());
    // Y puede alojar quien quiera, aunque le quede abierto Dolphin.
    assert!(m.activo("Alojar"));
}

/// En los dos idiomas y con los nombres más largos, en la ventana más chica.
#[test]
fn nada_del_emulador_sale_cortado() {
    let mut mal = vec![];
    for escena in mentira::ESCENAS.iter().filter(|e| e.starts_with("dolphin")) {
        for idioma in [Idioma::Es, Idioma::En] {
            for medida in [vec2(853., 432.), vec2(900., 600.), vec2(1180., 760.)] {
                let mut m = Mesa::con(escena, idioma, Copia::AlDia);
                m.medida = medida;
                let mut e = (*m.motor.estado()).clone();
                let s = e.sala.as_mut().unwrap();
                s.nombre_anfitrion = PERSONA.into();
                (s.gente.iter_mut()).for_each(|g| g.nombre = PERSONA.into());
                (e.amigos.iter_mut()).for_each(|a| a.nombre = PERSONA.into());
                let p = s.piloto.as_mut().unwrap();
                if let Some(x) = &mut p.partida {
                    x.juego = Some(LARGO.into());
                }
                m.con_estado(e);
                m.pasar(1.);
                let mut mira = |m: &Mesa, donde: &str| {
                    // Bajo las caras de a quién compartirle, el puro nombre sí se corta.
                    let sabe = |p: &str| !donde.is_empty() && p == PERSONA;
                    let cortados = m.pintado.iter().filter(|p| p.1 && !sabe(&p.0));
                    let cortados = cortados.map(|p| &p.0);
                    mal.extend(
                        cortados.map(|p| format!("{escena}{donde} {idioma:?} {medida:?}: {p}")),
                    );
                };
                mira(&m, "");
                m.como_jugar();
                mira(&m, ", su hoja");
            }
        }
    }
    assert!(mal.is_empty(), "{mal:#?}");
}
