//! Lo que se copia para mandarlo, y lo que se pregunta antes de cerrar mi burbuja o de instalar una cápsula.
use super::*;
use comun::api::Sala;

#[test]
fn se_copia_un_mensaje_con_el_enlace_y_no_el_enlace_solo() {
    for (idioma, ven, agregame) in [
        (
            Idioma::Es,
            "Entra a mi burbuja para jugar: ",
            "Agrégame en Burbuja: ",
        ),
        (
            Idioma::En,
            "Join my bubble to play: ",
            "Add me on Burbuja: ",
        ),
    ] {
        let mut m = Mesa::con("sala", idioma, Copia::AlDia);
        let t = m.i.frases();
        let e = m.motor.estado();
        let de_sala = e.sala.as_ref().unwrap().enlace.clone().unwrap();
        for (hoja, boton, espera) in [
            (
                Hoja::Invitar,
                t.copiar_invitacion,
                format!("{ven}{de_sala}"),
            ),
            (
                Hoja::Agregar,
                t.copiar_enlace,
                format!("{agregame}{}", e.yo.enlace),
            ),
        ] {
            m.i.abrir(&m.ctx.clone(), hoja);
            m.pasar(0.6);
            m.tocar(boton);
            assert_eq!(m.copiado, espera);
            // El botón sigue diciendo lo mismo: lo copiado se nota en su icono.
            assert!(m.leido.iter().any(|n| n.1 == boton && n.3));
        }
    }
}

#[test]
fn sin_enlace_todavia_no_hay_que_copiar() {
    let mut m = Mesa::nueva("sala");
    let mut e = (*m.motor.estado()).clone();
    e.sala.as_mut().unwrap().enlace = None;
    m.con_estado(e);
    m.i.abrir(&m.ctx.clone(), Hoja::Invitar);
    m.pasar(0.6);
    let copiar = m.leido.iter().find(|n| n.1 == "Copiar invitación").unwrap();
    assert!(!copiar.3);
}

/// Mi burbuja con esta gente adentro.
fn con_gente(m: &Mesa, cuantos: usize) -> Estado {
    let mut e = (*m.motor.estado()).clone();
    let s: &mut Sala = e.sala.as_mut().unwrap();
    s.gente.truncate(cuantos);
    assert_eq!(s.gente.len(), cuantos);
    e
}

#[test]
fn cerrar_mi_burbuja_con_gente_dice_a_quien_deja_y_pregunta() {
    let llena = || Mesa::nueva("sala-llena");
    let nombres: Vec<String> = {
        let e = llena().motor.estado();
        let gente = &e.sala.as_ref().unwrap().gente;
        gente.iter().map(|p| p.nombre.clone()).collect()
    };
    let (a, b, c) = (&nombres[0], &nombres[1], &nombres[2]);
    for (cuantos, dice) in [
        (1, format!("{a} se va a quedar sin burbuja.")),
        (2, format!("Se van a quedar sin burbuja: {a}, {b}.")),
        (3, format!("Se van a quedar sin burbuja: {a}, {b}, {c}.")),
        (4, format!("Se van a quedar sin burbuja: {a}, {b} y 2 más.")),
    ] {
        let mut m = llena();
        let e = con_gente(&m, cuantos);
        let motor = m.con_estado(e);
        m.tocar("Salir");
        assert_eq!(m.hoja(), Some(Hoja::CerrarBurbuja));
        assert!(m.dice(&dice), "{:?}", m.nombres());
        // Con dos toques seguidos no se cierra sin leer.
        m.i.abrir(&m.ctx.clone(), Hoja::CerrarBurbuja);
        let cierra = |m: &Mesa| m.leido.iter().any(|n| n.1 == "Cerrar mi burbuja" && n.3);
        m.pasar(0.3);
        assert!(!cierra(&m));
        m.pasar(0.4);
        assert!(cierra(&m));
        m.tocar("Quedarme");
        assert!(m.hoja().is_none() && motor.ordenes.lock().unwrap().is_empty());
        m.tocar("Salir");
        m.pasar(0.3);
        m.tocar("Cerrar mi burbuja");
        assert_eq!(*motor.ordenes.lock().unwrap(), [Orden::Salir]);
        assert_eq!(m.hoja(), None);
    }
}

#[test]
fn solo_o_de_invitado_salgo_de_un_toque() {
    let mut m = Mesa::nueva("sala");
    let solo = con_gente(&m, 0);
    let mut invitado = (*m.motor.estado()).clone();
    invitado.sala.as_mut().unwrap().soy_anfitrion = false;
    for e in [solo, invitado] {
        let motor = m.con_estado(e);
        m.tocar("Salir");
        assert_eq!(*motor.ordenes.lock().unwrap(), [Orden::Salir]);
        assert_eq!(m.hoja(), None);
    }
}

/// Si el último se va con la pregunta abierta, ya no hay de quién preguntar.
#[test]
fn la_pregunta_se_quita_si_ya_no_queda_nadie() {
    let mut m = Mesa::nueva("sala");
    m.tocar("Salir");
    assert_eq!(m.hoja(), Some(Hoja::CerrarBurbuja));
    let gente = m.motor.estado().sala.clone().unwrap().gente;
    for p in gente {
        m.motor.mandar(Orden::Sacar(p.id));
    }
    m.pasar(0.5);
    assert_eq!(m.hoja(), None);
    assert!(m.motor.estado().sala.is_some());
}

#[test]
fn entendido_no_se_acepta_sin_leer() {
    let mut m = Mesa::nueva("casa");
    m.sin_leer_confianza();
    m.tocar("Abrir mi burbuja");
    assert_eq!(m.hoja(), Some(Hoja::AntesDeEmpezar));
    let listo = |m: &Mesa| m.leido.iter().any(|n| n.1 == "Entendido" && n.3);
    assert!(!listo(&m));
    m.pasar(0.3);
    assert!(listo(&m));
}

#[test]
fn una_capsula_dice_a_cual_reemplaza_y_la_misma_no_se_instala() {
    let mut m = Mesa::nueva("casa");
    let (_c, ruta) = Carpeta::con("reemplaza", "Rally de Arena.burbuja");
    let ctx = m.ctx.clone();
    m.i.soltar(&ctx, ruta.clone());
    m.pasar(0.5);
    assert!(!m.dice("Reemplaza") && !m.dice("Ya la tienes."));
    m.tocar("Instalar");

    // La misma, otra vez: se abre la mía.
    m.i.soltar(&ctx, ruta.clone());
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    assert!(m.dice("Ya la tienes.") && m.dice("Rally de Arena"));
    assert!(!m.nombres().contains(&"Instalar") && !m.dice("¿Instalar"));
    m.tocar("Cerrar");
    assert_eq!(m.hoja(), None);

    // Tenía otra con el mismo identificador.
    let mut e = (*m.motor.estado()).clone();
    let mia = e.capsulas.iter_mut().find(|c| c.id == "rally-de-arena");
    let mia = mia.unwrap();
    (mia.nombre, mia.version, mia.autor) = ("Rally".into(), "0.9".into(), "Pablo".into());
    m.motor
        .mandar(Orden::QuitarCapsula("rally-de-arena".into()));
    m.con_estado(e);
    m.i.soltar(&ctx, ruta);
    m.pasar(0.5);
    let dice = "Reemplaza a la que ya tienes: Rally 0.9, de Pablo.";
    assert!(m.dice(dice) && m.dice("Instalar"), "{:?}", m.nombres());
}

/// Al decir que sí, de quien hablaba la hoja ya no está; el título se va diciendo lo mismo.
#[test]
fn una_hoja_que_se_va_no_cambia_de_titulo() {
    let titulos = |m: &Mesa| -> Vec<String> {
        let suyos = m.leido.iter().filter(|n| n.0 == accesskit::Role::Heading);
        suyos.map(|n| n.1.clone()).collect()
    };
    let bruno = Mesa::nueva("casa").amigo("Bruno");
    let e = Mesa::nueva("sala-llena").motor.estado();
    let gente = &e.sala.as_ref().unwrap().gente;
    let mut casos = vec![("casa", Hoja::QuitarAmigo(bruno), "Quitar")];
    casos.extend(
        gente
            .iter()
            .map(|g| ("sala-llena", Hoja::Persona(g.id), "Sacar de la burbuja")),
    );
    casos.push(("sala", Hoja::CerrarBurbuja, "Cerrar mi burbuja"));
    for (escena, hoja, si) in casos {
        let mut m = Mesa::nueva(escena);
        m.i.abrir(&m.ctx.clone(), hoja);
        m.pasar(1.);
        let (antes, p) = (titulos(&m), m.caja(si).center());
        assert_eq!(antes.len(), 1, "{hoja:?}");
        m.clic(p);
        let mut cuadros = 0;
        while !titulos(&m).is_empty() {
            assert_eq!(titulos(&m), antes, "{hoja:?}, cuadro {cuadros}");
            cuadros += 1;
            m.cuadro(vec![]);
        }
        assert!((3..10).contains(&cuadros), "{hoja:?}: {cuadros}");
    }
}
