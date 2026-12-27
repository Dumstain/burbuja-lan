//! Quitar Burbuja, con permiso y sin él, y borrar lo mío donde no está instalada.
use super::*;

const PERMISO: &str = "Windows te pedirá permiso para quitar también su tarjeta de red.";

fn abrir(m: &mut Mesa) {
    m.i.abrir(&m.ctx.clone(), Hoja::Quitar);
    m.pasar(0.6);
}

#[test]
fn quitar_burbuja_pide_confirmar_y_el_perfil_se_queda_si_no_se_dice() {
    let mut m = Mesa::nueva("casa");
    let aviso = "No se puede deshacer: si vuelves, tendrás otro número.";
    abrir(&mut m);
    assert!(m.dice("Tu perfil y tus amigos se quedan guardados") && !m.dice(aviso));
    m.tocar("Borrar también mi perfil y mis amigos");
    assert!(m.dice(aviso), "{:?}", m.nombres());
    // Ya no se queda guardado: la explicación tampoco lo dice.
    assert!(!m.dice("se quedan guardados") && m.dice("junto con tu perfil y tus amigos."));
    m.tocar("Ahora no");
    assert!(m.falsos.al_cerrar.borrow().is_empty());
    // El interruptor no se queda encendido para la próxima.
    abrir(&mut m);
    m.tocar("Quitar");
    let quitar = |perfil| AlCerrar::Quitar { perfil };
    assert_eq!(*m.falsos.al_cerrar.borrow(), [quitar(false)]);
    assert!(m.cerro);

    let mut m = Mesa::nueva("casa");
    abrir(&mut m);
    m.tocar("Borrar también mi perfil y mis amigos");
    m.tocar("Quitar");
    assert_eq!(*m.falsos.al_cerrar.borrow(), [quitar(true)]);
}

#[test]
fn el_permiso_se_anuncia_solo_si_se_va_a_pedir_y_no_congela() {
    let mut m = Mesa::nueva("casa");
    abrir(&mut m);
    assert!(!m.dice(PERMISO), "nunca abrió una burbuja");
    m.tecla(Key::Escape);

    m.falsos.con_permiso.set(true);
    abrir(&mut m);
    assert!(m.dice(PERMISO), "{:?}", m.nombres());
    m.tocar("Quitar");
    // Mientras el sistema pregunta la ventana sigue viva, y no se puede pedir otra vez.
    m.pasar(5.);
    assert!(!m.cerro && m.falsos.pregunta.borrow().is_some());
    let activo = |m: &Mesa, dice| m.leido.iter().any(|n| n.1 == dice && n.3);
    assert!(m.dice("Quitar") && !activo(&m, "Quitar") && !activo(&m, "Ahora no"));
    // Lo demás ya quedó dicho, por si cierra la ventana sin contestar.
    let quitar = [AlCerrar::Quitar { perfil: false }];
    assert_eq!(*m.falsos.al_cerrar.borrow(), quitar);
    // Que sí o que no, se cierra; y no se vuelve a preguntar.
    m.falsos.pregunta.borrow_mut().take();
    m.pasar(0.2);
    assert!(m.cerro && m.falsos.pregunta.borrow().is_none());
    assert_eq!(*m.falsos.al_cerrar.borrow(), quitar);
}

#[test]
fn con_una_burbuja_abierta_primero_se_sale() {
    let mut m = Mesa::nueva("sala");
    m.falsos.con_permiso.set(true);
    abrir(&mut m);
    m.tocar("Quitar");
    assert!(m.motor.estado().sala.is_none());
    // La tarjeta en uso no se puede quitar: espera a que se suelte.
    assert!(!m.cerro && m.falsos.pregunta.borrow().is_none());
    m.pasar(3.);
    assert!(!m.cerro && m.falsos.pregunta.borrow().is_some());
}

/// Se jugó con el archivo descargado, sin instalarlo: la tarjeta de red quedó, y por aquí se va.
#[test]
fn sin_instalar_tambien_se_quita_lo_que_quedo() {
    let mut m = Mesa::nueva("casa");
    m.falsos.sin_instalar.set(true);
    m.falsos.con_permiso.set(true);
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.8);
    m.tocar("Más ajustes");
    assert!(!m.dice("Borrar mi perfil y mis amigos"));
    m.tocar("Quitar Burbuja de esta PC");
    assert_eq!(m.hoja(), Some(Hoja::Quitar));
    // No está en el menú ni en los programas: no se dice que se va de ahí.
    assert!(m.dice("Se quita lo que Burbuja dejó en esta PC.") && m.dice(PERMISO));
    assert!(!m.dice("menú Inicio"), "{:?}", m.nombres());
    m.tocar("Borrar también mi perfil y mis amigos");
    assert!(m.dice("junto con tu perfil y tus amigos.") && !m.dice("menú Inicio"));
    m.tocar("Quitar");
    let quitar = [AlCerrar::Quitar { perfil: true }];
    assert_eq!(*m.falsos.al_cerrar.borrow(), quitar);
    assert!(m.falsos.pregunta.borrow().is_some());
}

#[test]
fn sin_instalar_se_puede_borrar_lo_mio() {
    let mio = "Borrar mi perfil y mis amigos";
    let en_mas_ajustes = |sin_instalar| {
        let mut m = Mesa::nueva("casa");
        m.falsos.sin_instalar.set(sin_instalar);
        m.i.abrir(&m.ctx.clone(), Hoja::Tu);
        m.pasar(0.8);
        m.tocar("Más ajustes");
        m
    };
    let m = en_mas_ajustes(false);
    assert!(m.dice("Quitar Burbuja") && !m.dice(mio));
    let mut m = en_mas_ajustes(true);
    assert!(!m.dice("Quitar Burbuja"));
    m.tocar(mio);
    for dice in [
        "¿Borrar tu perfil y tus amigos?",
        "Se borran de esta PC y Burbuja se cierra.",
        "No se puede deshacer: si vuelves, tendrás otro número.",
    ] {
        assert!(m.dice(dice), "{dice}: {:?}", m.nombres());
    }
    m.tocar("Ahora no");
    assert!(!m.cerro && m.falsos.al_cerrar.borrow().is_empty());
    m.i.abrir(&m.ctx.clone(), Hoja::BorrarPerfil);
    m.pasar(0.6);
    m.tocar("Borrar");
    assert!(m.cerro);
    assert_eq!(*m.falsos.al_cerrar.borrow(), [AlCerrar::BorrarPerfil]);
}

/// Desde Aplicaciones instaladas: solo sale la pregunta, y ahí decide.
#[test]
fn pedirlo_desde_fuera_ensena_la_pregunta_y_no_quita_nada() {
    for escena in ["casa", "sala", "nacer"] {
        let mut m = Mesa::nueva(escena);
        m.i.preguntar_si_se_quita();
        m.pasar(0.4);
        assert_eq!(m.hoja(), Some(Hoja::Quitar), "{escena}");
        // Sale sola: un toque que ya iba en camino no la contesta.
        let quitar = m.caja("Quitar").center();
        m.clic(quitar);
        m.pasar(5.);
        assert!(!m.cerro && m.falsos.al_cerrar.borrow().is_empty());
        assert_eq!(m.motor.estado().sala.is_some(), escena == "sala");
        // Decir que no la cierra y no vuelve a salir.
        m.tocar("Ahora no");
        m.pasar(1.);
        assert_eq!(m.hoja(), None, "{escena}");
        m.i.preguntar_si_se_quita();
        m.pasar(1.);
        m.tocar("Quitar");
        m.pasar(3.);
        let quitar = [AlCerrar::Quitar { perfil: false }];
        assert_eq!(*m.falsos.al_cerrar.borrow(), quitar, "{escena}");
        assert!(m.cerro && m.motor.estado().sala.is_none(), "{escena}");
    }
}

/// Otra pregunta que espera respuesta no se releva: se contestaría por algo que nadie leyó.
#[test]
fn quitar_desde_fuera_espera_a_la_pregunta_que_ya_esta() {
    let mut m = Mesa::nueva("casa");
    m.i.llego_version_nueva();
    m.pasar(1.);
    m.i.preguntar_si_se_quita();
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::VersionNueva));
    m.tocar("Ahora no");
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::Quitar));
}
