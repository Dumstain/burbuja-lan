//! Las escenas de la pantalla de cápsulas.
mod ayudas;

use ayudas::{coherente, escena, hacer, ms, sala};
use comun::api::{Ajustes, Capsula, ClaseCapsula, Entrada, Idioma, Motor, Orden, Respuesta};
use mentira::Mentira;
use std::path::PathBuf;

fn ids(m: &Mentira) -> Vec<String> {
    m.estado().capsulas.iter().map(|c| c.id.clone()).collect()
}

/// Lo que se sabe de una antes de instalarla, y si ya la tengo.
fn mirar(m: &Mentira, orden: Orden) -> (Capsula, bool) {
    let espera = m.mandar(orden);
    m.avanzar(ms(2_000));
    match espera.try_recv().unwrap() {
        Ok(Respuesta::Capsula {
            capsula,
            ya_la_tengo,
            ..
        }) => (capsula, ya_la_tengo),
        otra => panic!("no enseñó la cápsula: {otra:?}"),
    }
}

#[test]
fn cuantas_tengo_y_cual_esta_puesta() {
    // La puesta en la burbuja, si la tengo y si tengo su juego.
    for (nombre, cuantas, puesta) in [
        ("sin-capsulas", 0, None),
        ("una-capsula", 1, None),
        ("cinco-capsulas", 5, None),
        ("ocho-capsulas", 8, None),
        ("ocho-en-casa", 8, None),
        ("ocho-en-uso", 8, Some(("left-4-dead-2", true, true))),
        ("ocho-sin-juego", 8, Some(("cod4", true, false))),
        ("ocho-ajena", 8, Some(("gamecube-dolphin", true, true))),
        ("muchas-capsulas", 24, Some(("left-4-dead-2", true, true))),
        ("por-compartir", 8, Some(("ascension-r", true, true))),
        ("por-compartir-vieja", 8, Some(("ascension-r", true, true))),
        ("oferta-servidor", 8, Some(("isla-de-cubos", false, false))),
        ("oferta-reemplaza", 8, Some(("ascension-r", true, true))),
        ("oferta-tramposa", 8, Some(("al-tope", false, false))),
        ("capsulas-tramposas", 5, Some(("al-tope", true, false))),
    ] {
        let m = escena(nombre);
        m.avanzar(ms(60_000));
        let e = m.estado();
        coherente(&e);
        assert_eq!(e.capsulas.len(), cuantas, "{nombre}");
        let suya = e.sala.as_ref().and_then(|s| {
            let id = s.capsula.as_ref()?.id.as_str();
            let la_tengo = e.capsulas.iter().any(|c| c.id == id);
            Some((id, la_tengo, s.juego.as_ref()?.mio.is_some()))
        });
        assert_eq!(suya, puesta, "{nombre}");
    }
    assert!(escena("ocho-en-casa").estado().sala.is_none());
    assert!(!sala(&escena("ocho-ajena")).soy_anfitrion);
}

#[test]
fn las_ocho_van_como_las_da_el_motor() {
    let m = escena("ocho-en-casa");
    let e = m.estado();
    // Primero las instaladas y luego las de Burbuja, por su id.
    let directas = [
        ("ascension-r", true),
        ("gamecube-dolphin", true),
        ("n64-gopher64", false),
        ("blur", false),
        ("cod4", true),
        ("left-4-dead-2", true),
        ("minecraft-java", false),
        ("warcraft-iii", false),
    ];
    let son: Vec<_> = (e.capsulas.iter())
        .map(|c| (c.id.as_str(), c.directa))
        .collect();
    assert_eq!(son, directas);
    assert_eq!(les_falta(&m), ["cod4"]);
}

/// Las que dicen que me falta su juego.
fn les_falta(m: &Mentira) -> Vec<String> {
    let e = m.estado();
    let falta = e.capsulas.iter().filter(|c| c.falta_juego);
    falta.map(|c| c.id.clone()).collect()
}

#[test]
fn a_cuales_les_falta_su_juego() {
    // En las escenas de siempre, cada quien tiene el juego de las suyas.
    for nombre in ["casa", "sala-sola", "juego", "alojo"] {
        assert!(les_falta(&escena(nombre)).is_empty(), "{nombre}");
    }
    assert_eq!(les_falta(&escena("ocho-sin-juego")), ["cod4"]);
    assert_eq!(les_falta(&escena("muchas-capsulas")).len(), 6);
    // Se agrega el juego y ya no le falta. En mi burbuja se pone con él, sin pedirla.
    let m = escena("ocho-capsulas");
    let archivo = "Call of Duty 4 Modern Warfare.exe";
    let programa = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(archivo);
    std::fs::write(&programa, "ejemplo").unwrap();
    let agregar = m.mandar(Orden::AgregarJuego {
        programa,
        nombre: None,
        linea: None,
    });
    m.avanzar(ms(2_000));
    let Ok(Respuesta::Agregado(juego)) = agregar.try_recv().unwrap() else {
        panic!("no se agregó")
    };
    assert!(les_falta(&m).is_empty());
    hacer(&m, Orden::ElegirJuego(juego.clone()));
    assert_eq!(sala(&m).capsula.unwrap().id, "cod4");
    hacer(&m, Orden::OlvidarJuego(juego));
    assert_eq!(les_falta(&m), ["cod4"]);
}

#[test]
fn las_que_me_ofrecen() {
    for (nombre, clase, tengo_otra) in [
        ("oferta-servidor", ClaseCapsula::Servidor, false),
        ("oferta-reemplaza", ClaseCapsula::Receta, true),
        ("oferta-tramposa", ClaseCapsula::Programa, false),
    ] {
        let m = escena(nombre);
        let (oferta, antes) = (sala(&m).oferta.unwrap(), ids(&m));
        assert_eq!(oferta.tengo_otra, tengo_otra, "{nombre}");
        let (capsula, ya_la_tengo) = mirar(&m, Orden::MirarOferta);
        assert_eq!((capsula.clase, ya_la_tengo), (clase, false), "{nombre}");
        assert_eq!(
            (&oferta.id, &oferta.version),
            (&capsula.id, &capsula.version)
        );
        hacer(&m, Orden::InstalarOferta);
        assert!(m.estado().capsulas.contains(&capsula), "{nombre}");
        // La que reemplaza a otra se queda en su lugar.
        assert_eq!(ids(&m) == antes, tengo_otra, "{nombre}");
        let s = sala(&m);
        let entra = s.capsula.unwrap().entrada;
        assert_eq!((s.oferta, entra), (None, Entrada::Directa), "{nombre}");
    }
}

#[test]
fn las_de_un_archivo() {
    let m = escena("ocho-en-casa");
    for (archivo, clase, la_tengo) in [
        ("Fortaleza Polar", ClaseCapsula::Programa, false),
        ("n64-gopher64", ClaseCapsula::Receta, true),
        ("impostora", ClaseCapsula::Programa, false),
    ] {
        let ruta = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{archivo}.burbuja"));
        std::fs::write(&ruta, "ejemplo").unwrap();
        let (capsula, ya) = mirar(&m, Orden::MirarCapsula(ruta));
        assert_eq!((capsula.clase, ya), (clase, la_tengo), "{archivo}");
        assert!(!capsula.incluida, "{archivo}");
    }
}

#[test]
fn se_leen_en_los_dos_idiomas() {
    for nombre in ["muchas-capsulas", "capsulas-tramposas"] {
        let m = escena(nombre);
        let habla = |idioma| {
            let ajustes = Ajustes {
                idioma,
                ..m.estado().ajustes.clone()
            };
            hacer(&m, Orden::Ajustar(ajustes));
            m.estado().capsulas.clone()
        };
        let (es, en) = (m.estado().capsulas.clone(), habla(Idioma::En));
        for (a, b) in es.iter().zip(&en) {
            let de_puro_simbolo = ["sin-espacios", "en-blanco"].contains(&a.id.as_str());
            assert_eq!(a.resumen == b.resumen, de_puro_simbolo, "{}", a.id);
        }
        assert_eq!(habla(Idioma::Es), es, "{nombre}");
    }
}
