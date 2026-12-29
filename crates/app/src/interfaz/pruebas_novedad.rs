//! Se publicó una Burbuja más nueva: cuándo se avisa, qué hace «Actualizar» y qué pasa si algo sale mal.
use super::*;

const HAY: &str = "Hay una versión nueva de Burbuja.";
const ABRIENDO: &str = "Abriendo la versión nueva…";
const FALLO: &str = "No se pudo actualizar.";

/// Con una versión nueva publicada, 21 segundos después de abrir.
fn avisada(escena: &str) -> Mesa {
    let mut m = Mesa::nueva(escena);
    m.falsos.hay_version.set(true);
    m.pasar(21.);
    m
}
fn bajando() -> Mesa {
    let mut m = avisada("casa");
    m.tocar("Actualizar");
    m
}
impl Mesa {
    fn va(&self, a: Avance) {
        let baja = self.falsos.baja.borrow();
        baja.as_ref().expect("no se está bajando").send(a).unwrap();
    }
    /// Terminó de bajar y ya se abrió, sin que nada estorbe.
    fn abriendo(mut self) -> Mesa {
        self.va(Avance::Lista);
        self.pasar(1.);
        assert!(self.falsos.abre.borrow().is_some() && self.dice(ABRIENDO));
        self
    }
    fn avisar(&mut self, si: bool) {
        let ajustes = Ajustes {
            avisar_versiones: si,
            ..self.motor.estado().ajustes.clone()
        };
        self.motor.mandar(Orden::Ajustar(ajustes));
        self.pasar(0.5);
    }
}

#[test]
fn al_abrir_no_se_busca_nada_y_el_aviso_no_hace_nada_solo() {
    let mut m = Mesa::nueva("casa");
    m.falsos.hay_version.set(true);
    m.pasar(19.);
    assert_eq!(m.falsos.busco.get(), 0);
    m.pasar(2.);
    assert_eq!(m.falsos.busco.get(), 1);
    assert!(m.dice(HAY) && m.dice("Actualizar"), "{:?}", m.nombres());
    m.pasar(30.);
    assert!(m.dice(HAY) && m.falsos.baja.borrow().is_none());
    assert!(m.falsos.abre.borrow().is_none() && m.hoja().is_none());
}

#[test]
fn un_clic_la_baja_la_abre_y_le_deja_el_lugar_sin_volver_a_preguntar() {
    let mut m = bajando();
    assert!(m.dice("Bajando… 0 %") && !m.dice("Actualizar"));
    for (va, dice) in [(3, "Bajando… 0 %"), (48, "Bajando… 45 %")] {
        m.va(Avance::Va(va));
        m.pasar(0.1);
        assert!(m.dice(dice), "{:?}", m.nombres());
    }
    let mut m = m.abriendo();
    assert_eq!(m.i.contesto_version(), None);
    m.i.llego_version_nueva();
    m.pasar(0.1);
    assert_eq!(m.i.contesto_version(), Some(true));
    assert_eq!(m.hoja(), None);
}

/// El segundo clic cae donde sale la equis del aviso que sigue.
#[test]
fn dos_clics_seguidos_no_la_bajan_dos_veces_ni_la_cancelan() {
    let mut m = avisada("casa");
    m.pasar(1.);
    let boton = m.caja("Actualizar").center();
    for _ in 0..4 {
        m.clic(boton);
    }
    m.pasar(1.);
    assert!(m.dice("Bajando… 0 %") && m.falsos.hay_version.get());
}

#[test]
fn si_mientras_tanto_abrio_una_burbuja_se_pregunta() {
    let mut m = bajando().abriendo();
    m.tocar("Abrir mi burbuja");
    m.i.llego_version_nueva();
    m.pasar(1.);
    assert_eq!(m.i.contesto_version(), None);
    assert_eq!(m.hoja(), Some(Hoja::VersionNueva));
    assert!(
        m.dice("La versión nueva ya está lista."),
        "{:?}",
        m.nombres()
    );
    assert!(m.dice("Se va a cerrar tu burbuja."));
    m.tocar("Ahora no");
    assert_eq!(m.i.contesto_version(), Some(false));
    // Ya dijo que no: no se le repite hoy.
    assert!(!m.falsos.hay_version.get());
    // La que abre la persona se sigue preguntando como siempre.
    m.i.llego_version_nueva();
    m.pasar(1.);
    assert!(m.dice("Abriste una versión más nueva."));
}

/// Uno sin contestar se perdería.
#[test]
fn si_mientras_tanto_llego_un_enlace_primero_se_contesta() {
    for rato in [0., 1.] {
        let mut m = bajando().abriendo();
        m.llega_un_enlace(9);
        m.pasar(rato);
        m.i.llego_version_nueva();
        m.pasar(1.);
        assert_eq!(m.i.contesto_version(), None, "{rato}");
        assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
        m.tocar("Ahora no");
        m.pasar(0.5);
        assert_eq!(m.hoja(), Some(Hoja::VersionNueva));
        assert!(m.dice("La versión nueva ya está lista."));
    }
}

#[test]
fn espera_a_que_se_cierre_la_hoja() {
    let mut m = bajando();
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.5);
    assert!(!m.dice("Bajando"));
    m.va(Avance::Lista);
    m.pasar(3.);
    assert!(m.falsos.abre.borrow().is_none() && m.hoja() == Some(Hoja::Tu));
    m.tecla(Key::Escape);
    m.pasar(0.5);
    assert!(m.falsos.abre.borrow().is_some());
}

#[test]
fn no_se_abre_encima_de_un_juego() {
    let mut m = bajando();
    assert!(m.motor.poner_escena("jugando"));
    hablar(&m.motor, Idioma::Es);
    m.pasar(1.);
    assert!(m.i.jugando());
    m.va(Avance::Lista);
    m.pasar(3.);
    assert!(m.falsos.abre.borrow().is_none());
    m.motor.poner_escena("casa");
    m.pasar(1.);
    assert!(m.falsos.abre.borrow().is_some());
}

#[test]
fn el_aviso_se_guarda_con_una_burbuja_abierta() {
    let mut m = avisada("sala");
    assert!(!m.dice(HAY), "{:?}", m.nombres());
    m.motor.mandar(Orden::Salir);
    m.pasar(5.);
    assert!(m.dice(HAY), "{:?}", m.nombres());
}

#[test]
fn si_falla_ofrece_la_pagina_en_su_idioma() {
    // Se corta al bajar, o la que se abrió nunca llega.
    let al_bajar = bajando();
    *al_bajar.falsos.baja.borrow_mut() = None;
    let al_abrir = bajando().abriendo();
    *al_abrir.falsos.abre.borrow_mut() = None;
    for mut m in [al_bajar, al_abrir] {
        m.pasar(1.);
        assert!(m.dice(FALLO), "{:?}", m.nombres());
        m.tocar("Abrir la página");
        assert_eq!(m.pagina, "https://burbujalan.com/#descargar");
        assert!(!m.dice(FALLO) && !m.falsos.hay_version.get());
        assert_eq!(m.i.contesto_version(), None);
    }
    let mut m = Mesa::con("casa", Idioma::En, Copia::AlDia);
    m.falsos.hay_version.set(true);
    m.falsos.sin_bajar.set(true);
    m.pasar(21.);
    assert!(m.dice("There’s a new version of Burbuja."));
    // Donde no se puede cambiar el programa, el mismo botón lleva a la página.
    m.tocar("Update");
    assert_eq!(m.pagina, "https://burbujalan.com/en/#descargar");
    assert!(!m.dice("new version") && m.falsos.baja.borrow().is_none());
}

#[test]
fn cerrar_el_aviso_lo_guarda_y_cerrar_el_avance_la_cancela() {
    let mut m = avisada("casa");
    m.tocar("Cerrar");
    m.pasar(1.);
    assert!(!m.dice(HAY) && !m.falsos.hay_version.get());
    // Una hora después se busca otra vez; ahí ya hay otra.
    m.falsos.hay_version.set(true);
    m.pasar(60.);
    assert_eq!(m.falsos.busco.get(), 1);
    m.reloj += 3600.;
    m.pasar(1.);
    assert!(m.falsos.busco.get() == 2 && m.dice(HAY));

    m.tocar("Actualizar");
    m.pasar(1.);
    m.tocar("Cerrar");
    let baja = m.falsos.baja.borrow_mut().take().unwrap();
    assert!(baja.send(Avance::Va(1)).is_err(), "nadie la detuvo");
    assert!(!m.dice("Bajando") && !m.dice(FALLO));
}

#[test]
fn apagado_no_se_busca_ni_se_avisa() {
    let mut m = Mesa::nueva("casa");
    m.falsos.hay_version.set(true);
    m.avisar(false);
    m.pasar(60.);
    assert!(m.falsos.busco.get() == 0 && !m.dice(HAY));
    // Lo que sobró de la vez pasada se borra igual.
    assert_eq!(m.falsos.limpio.get(), 1);
    m.avisar(true);
    m.pasar(21.);
    assert!(m.dice(HAY));
    // Apagarlo quita el aviso, pero no lo que ya se pidió bajar.
    m.avisar(false);
    m.pasar(0.5);
    assert!(!m.dice(HAY));
    m.avisar(true);
    m.pasar(21.);
    m.tocar("Actualizar");
    m.avisar(false);
    assert!(m.dice("Bajando"));
}

#[test]
fn el_interruptor_esta_en_tu_y_viene_encendido() {
    let mut m = Mesa::nueva("casa");
    assert!(m.motor.estado().ajustes.avisar_versiones);
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.6);
    m.tocar("Avisarme de versiones nuevas");
    assert!(!m.motor.estado().ajustes.avisar_versiones);
}

#[test]
fn sin_nombre_todavia_no_se_pregunta_nada() {
    let m = avisada("nacer");
    assert_eq!(m.falsos.busco.get(), 0);
}
