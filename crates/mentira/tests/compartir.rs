//! Compartir la cápsula de la burbuja con todos.
mod ayudas;

use ayudas::{amigo, codigo, coherente, escena, hacer, ms, sala};
use comun::{
    Id,
    api::{Codigo, Entrada, Idioma, Motor, Orden, ParaJuego, Respuesta, Resultado, Suceso},
};
use mentira::Mentira;

/// Nombres de quienes la tienen y de quienes no la pueden recibir, y si ya se ofreció.
fn reparto(m: &Mentira) -> Option<(Vec<String>, Vec<String>, bool)> {
    let s = sala(m);
    let r = s.capsula?.reparto?;
    let nombre = |id: &Id| {
        let suyo = s.gente.iter().find(|g| g.id == *id);
        suyo.unwrap().nombre.clone()
    };
    let nombres = |ids: &[Id]| ids.iter().map(nombre).collect();
    Some((nombres(&r.tienen), nombres(&r.no_pueden), r.ofrecida))
}
fn son(
    tienen: &[&str],
    no_pueden: &[&str],
    ofrecida: bool,
) -> Option<(Vec<String>, Vec<String>, bool)> {
    let v = |v: &[&str]| v.iter().map(|n| n.to_string()).collect();
    Some((v(tienen), v(no_pueden), ofrecida))
}

#[test]
fn las_escenas_de_compartir() {
    let dos = ["Marisol", "Diego"];
    for (nombre, como) in [
        ("alojar-mia", son(&[], &[], false)),
        ("comparto", son(&dos, &[], true)),
        ("comparto-vieja", son(&dos, &["Bruno"], true)),
        // Solo lo sabe quien la puso.
        ("alojar", None),
        ("oferta", None),
    ] {
        let m = escena(nombre);
        m.avanzar(ms(60_000));
        assert_eq!(reparto(&m), como, "{nombre}");
    }
    assert_eq!(sala(&escena("comparto")).gente.len(), 3);
}

#[test]
fn ofrecerla_a_todos_y_a_quien_llegue_despues() {
    let m = escena("alojar-mia");
    hacer(&m, Orden::CompartirCapsula);
    assert_eq!(reparto(&m), son(&[], &[], true));
    m.avanzar(ms(2_500));
    assert_eq!(reparto(&m), son(&["Marisol"], &[], true));
    // Tocarlo otra vez no se la ofrece dos veces a nadie.
    hacer(&m, Orden::CompartirCapsula);
    m.avanzar(ms(10_000));
    assert_eq!(reparto(&m), son(&["Marisol", "Diego", "Bruno"], &[], true));
    let marisol = amigo(&m, "Marisol");
    hacer(&m, Orden::Sacar(marisol));
    assert_eq!(reparto(&m), son(&["Diego", "Bruno"], &[], true));
    hacer(&m, Orden::Invitar(marisol));
    m.avanzar(ms(10_000));
    assert_eq!(reparto(&m), son(&["Diego", "Bruno", "Marisol"], &[], true));
    coherente(&m.estado());

    // Otra cápsula empieza de cero, y la que viene con Burbuja ya la tienen todos.
    let usar = |id: &str| {
        let (id, programa) = (id.into(), None);
        hacer(&m, Orden::UsarCapsula { id, programa });
    };
    usar("isla-de-cubos");
    assert_eq!(reparto(&m), son(&[], &[], false));
    usar("carrera-lunar");
    assert_eq!(reparto(&m), None);
    assert_eq!(codigo(&m, Orden::CompartirCapsula), Codigo::Interno);
}

/// Lo que contesta «Ver», cuando llega.
fn ver(m: &Mentira) -> Resultado {
    let espera = m.mandar(Orden::MirarOferta);
    assert!(
        espera.try_recv().is_err(),
        "la cápsula viene de otra PC: tarda"
    );
    m.avanzar(ms(2_000));
    espera.try_recv().unwrap()
}

#[test]
fn aceptar_la_que_me_comparten() {
    let m = escena("oferta");
    let quien = sala(&m).anfitrion;
    assert_eq!(m.sucesos(), [Suceso::Comparte(quien)]);
    let o = sala(&m).oferta.unwrap();
    assert!(o.de == quien && o.nombre == "Torneo de Canicas" && !o.apartada);
    let entrada = |m: &Mentira| sala(m).capsula.unwrap().entrada;
    assert_eq!(entrada(&m), Entrada::FaltaCapsula);
    // Primero se ve qué pide.
    let antes = m.estado().capsulas.len();
    assert_eq!(codigo(&m, Orden::InstalarOferta), Codigo::Interno);
    let Ok(Respuesta::Capsula {
        capsula,
        ya_la_tengo,
        juegos,
    }) = ver(&m)
    else {
        panic!("no la enseñó")
    };
    let suyo = ParaJuego {
        juego: "Torneo de Canicas".into(),
        quita: None,
    };
    assert_eq!(juegos, [suyo]);
    assert!(capsula.id == o.id && !capsula.permisos.is_empty() && !ya_la_tengo);
    assert_eq!(m.estado().capsulas.len(), antes, "verla no la instala");
    hacer(&m, Orden::InstalarOferta);
    let e = m.estado();
    assert!(e.capsulas.contains(&capsula));
    assert_eq!((sala(&m).oferta, entrada(&m)), (None, Entrada::Directa));
    coherente(&e);
}

#[test]
fn ahora_no_la_deja_a_la_mano() {
    let m = escena("oferta");
    for _ in 0..2 {
        hacer(&m, Orden::RechazarOferta);
        assert!(sala(&m).oferta.unwrap().apartada);
    }
    m.sucesos();
    m.avanzar(ms(60_000));
    assert!(m.sucesos().is_empty(), "no vuelve a preguntar");
    assert!(ver(&m).is_ok());
    hacer(&m, Orden::InstalarOferta);
    assert_eq!(sala(&m).oferta, None);
}

#[test]
fn sin_oferta_no_hay_nada_que_ver() {
    let m = escena("sala");
    assert_eq!(ver(&m).unwrap_err().codigo, Codigo::Interno);
    hacer(&m, Orden::RechazarOferta);
    // La burbuja se cerró mientras llegaba.
    let m = escena("oferta");
    let espera = m.mandar(Orden::MirarOferta);
    hacer(&m, Orden::Salir);
    m.avanzar(ms(2_000));
    assert_eq!(
        espera.try_recv().unwrap().unwrap_err().codigo,
        Codigo::Interno
    );
    assert_eq!(codigo(&m, Orden::InstalarOferta), Codigo::Interno);
    assert_eq!(codigo(&m, Orden::CompartirCapsula), Codigo::SalaCerrada);
    // Un invitado no comparte la de otra persona.
    assert_eq!(
        codigo(&escena("alojar"), Orden::CompartirCapsula),
        Codigo::Interno
    );
}

#[test]
fn la_oferta_habla_el_idioma_de_la_persona() {
    let m = escena("oferta");
    let mut ajustes = m.estado().ajustes.clone();
    ajustes.idioma = Idioma::En;
    hacer(&m, Orden::Ajustar(ajustes));
    let Ok(Respuesta::Capsula { capsula, .. }) = ver(&m) else {
        panic!("no la enseñó")
    };
    assert!(capsula.resumen.starts_with("Marbles"));
    let paso = sala(&m).capsula.unwrap().pasos[0].texto.clone();
    assert!(paso.contains("Valentina's match"), "{paso}");
}
