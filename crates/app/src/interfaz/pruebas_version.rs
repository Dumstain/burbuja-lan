//! Con esta Burbuja abierta se abre una más nueva.
use super::*;

const DICE: &str = "Abriste una versión más nueva.";

fn llega(escena: &str) -> Mesa {
    let mut m = Mesa::nueva(escena);
    m.i.llego_version_nueva();
    m.pasar(1.);
    m
}

#[test]
fn pregunta_y_solo_pasa_si_dice_que_si() {
    let mut m = llega("casa");
    assert_eq!(m.hoja(), Some(Hoja::VersionNueva));
    assert!(m.dice(DICE) && m.dice("¿Cerrar esta y pasar a ella?"));
    assert!(!m.dice("Se va a cerrar tu burbuja.") && m.i.contesto_version().is_none());
    m.tocar("Cerrar y pasar");
    assert_eq!(m.i.contesto_version(), Some(true));
    assert_eq!((m.i.contesto_version(), m.hoja()), (None, None));

    // Con mi burbuja abierta dice lo que se pierde, y cerrar la pregunta es decir que no.
    let mut m = llega("sala");
    assert!(m.dice("Se va a cerrar tu burbuja."), "{:?}", m.nombres());
    m.tecla(Key::Escape);
    assert_eq!(m.i.contesto_version(), Some(false));
    let mut m = llega("casa");
    m.tocar("Ahora no");
    assert_eq!(m.i.contesto_version(), Some(false));
    // Si se abre otra vez, se vuelve a preguntar.
    m.i.llego_version_nueva();
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::VersionNueva));
}

#[test]
fn espera_a_que_tenga_nombre_y_a_que_conteste_la_pregunta_de_antes() {
    let mut m = llega("nacer");
    assert_eq!(m.hoja(), None);
    m.escribir("Ana");
    m.tecla(Key::Enter);
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::VersionNueva));

    let mut m = Mesa::nueva("casa");
    m.i.enlace_de_fuera(comun::enlace::de_amistad(
        &Persona([9; 32]),
        "X",
        &Default::default(),
        comun::api::Idioma::Es,
    ));
    m.pasar(1.);
    m.i.llego_version_nueva();
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
    m.tocar("Ahora no");
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::VersionNueva));
}

#[test]
fn la_nueva_que_toma_el_lugar_cambia_la_copia_del_menu_sin_volver_a_preguntar() {
    for (copia, veces) in [(Copia::Vieja, 1), (Copia::AlDia, 0), (Copia::Falta, 0)] {
        let mut m = Mesa::con("casa", Idioma::Es, copia);
        m.i.actualizar_copia(&m.ctx.clone());
        m.pasar(1.);
        assert_eq!(m.falsos.instalo.get(), veces, "{copia:?}");
        assert!(!m.dice("Esta Burbuja es más nueva"), "{:?}", m.nombres());
    }
}

/// Con la pregunta puesta, cerrar la vieja con su X es pasar a la nueva: si contestara que no, no quedaría ninguna.
#[test]
fn cerrar_la_ventana_con_la_pregunta_puesta_no_dice_que_no() {
    let x = pos2(1180. - 36., crate::tema::medida::TECHO / 2.);
    // De un golpe, en el mismo cuadro, y dejándola apretada un rato.
    for dura in [None, Some(0.), Some(0.25)] {
        let mut m = llega("casa");
        m.con_techo = true;
        m.cuadro(vec![Event::PointerMoved(x)]);
        match dura {
            None => m.cuadro(vec![boton(x, true), boton(x, false)]),
            Some(s) => {
                m.cuadro(vec![boton(x, true)]);
                m.pasar(s);
                m.cuadro(vec![boton(x, false)]);
            }
        }
        assert_eq!(m.al_techo, Some(Accion::Cerrar), "{dura:?}");
        m.pasar(0.3);
        assert_eq!(m.i.contesto_version(), None, "{dura:?}");
    }
    // Tocar el agua sí es decir que no, y a las demás hojas el techo las cierra como siempre.
    let mut m = llega("casa");
    m.clic(pos2(1100., 300.));
    assert_eq!(m.i.contesto_version(), Some(false));
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.6);
    m.clic(x);
    assert_eq!(m.hoja(), None);
}
