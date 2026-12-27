//! Lo que pasa pocas veces y hay que poder ver: tocayos, restos de un corte, números estorbados, accesos directos.
mod ayudas;

use ayudas::{codigo, escena, hacer, ms, pedir};
use comun::api::{Ajustes, Codigo, Idioma, Motor, Orden, PasoEnviada, Respuesta};
use std::{collections::HashSet, fs, path::PathBuf};

fn archivo(nombre: &str) -> PathBuf {
    let ruta = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(nombre);
    fs::write(&ruta, b"ejemplo").unwrap();
    ruta
}

#[test]
fn un_acceso_directo_ensena_su_linea_y_espera_el_si() {
    let m = escena("casa");
    let antes = m.estado().juegos.len();
    for nombre in ["Rally Nocturno.lnk", "Rally en Mayusculas.LNK"] {
        let agregar = |linea| Orden::AgregarJuego {
            programa: archivo(nombre),
            nombre: None,
            linea,
        };
        let Ok(Respuesta::Argumentos { linea }) = pedir(&m, agregar(None)) else {
            panic!("{nombre}: no enseñó la línea")
        };
        assert!(linea.contains("-lan"));
        // Decir que sí a otra línea no vale: vuelve a enseñar la de verdad.
        assert_eq!(
            pedir(&m, agregar(Some("-otra".into()))),
            Ok(Respuesta::Argumentos {
                linea: linea.clone()
            })
        );
        assert!(
            !m.estado()
                .juegos
                .iter()
                .any(|j| nombre.starts_with(&j.nombre))
        );
        let Ok(Respuesta::Agregado(id)) = pedir(&m, agregar(Some(linea))) else {
            panic!("{nombre}: no se agregó")
        };
        assert!(m.estado().juegos.iter().any(|j| j.id == id));
    }
    assert_eq!(m.estado().juegos.len(), antes + 2);
}

#[test]
fn los_restos_se_limpian_solo_sin_sala() {
    let m = escena("restos");
    assert!(m.estado().restos);
    hacer(&m, Orden::AbrirSala);
    assert_eq!(codigo(&m, Orden::LimpiarRestos), Codigo::Interno);
    assert!(m.estado().restos);
    hacer(&m, Orden::Salir);
    hacer(&m, Orden::LimpiarRestos);
    assert!(!m.estado().restos);
}

#[test]
fn un_numero_estorbado_no_acaba_en_amistad() {
    let paso = |m: &mentira::Mentira| m.estado().enviadas.first().map(|e| e.paso);
    assert_eq!(paso(&escena("estorbado")), Some(PasoEnviada::Estorbada));
    let m = escena("casa");
    hacer(&m, Orden::AbrirEnlace("9999 0000 0000 0004".into()));
    assert_eq!(paso(&m), Some(PasoEnviada::Buscando));
    m.avanzar(ms(20_000));
    assert_eq!(paso(&m), Some(PasoEnviada::Estorbada));
    assert_eq!(m.estado().amigos.len(), 5);
}

#[test]
fn los_tocayos_comparten_nombre_y_nada_mas() {
    let e = escena("tocayos").estado();
    let marisoles: Vec<_> = e.amigos.iter().filter(|a| a.nombre == "Marisol").collect();
    assert_eq!(marisoles.len(), 2);
    assert_ne!(marisoles[0].numero, marisoles[1].numero);
    let extrano = &e.solicitudes[0];
    let amigo = e
        .amigos
        .iter()
        .find(|a| a.nombre == extrano.nombre)
        .unwrap();
    assert!(amigo.id != extrano.de && amigo.numero != extrano.numero);
}

#[test]
fn tres_llaman_y_la_sala_se_llena() {
    let e = escena("llaman").estado();
    assert_eq!((e.solicitudes.len(), e.invitaciones.len()), (2, 1));
    let mas_largo = e.solicitudes.iter().map(|s| s.nombre.chars().count()).max();
    assert_eq!(mas_largo, Some(24));

    let e = escena("sala-llena").estado();
    let gente = &e.sala.as_ref().unwrap().gente;
    assert_eq!(gente.len(), 15, "dieciséis contando conmigo");
    let numeros: HashSet<&str> = gente.iter().map(|g| g.numero.as_str()).collect();
    assert_eq!(numeros.len(), 15);
    assert!(gente.iter().any(|g| g.listo) && gente.iter().any(|g| !g.listo));
}

#[test]
fn en_ingles_los_resumenes_van_en_ingles() {
    let m = escena("casa");
    let resumen = || m.estado().capsulas[0].resumen.clone();
    assert_eq!(resumen(), "Carreras en la luna por LAN.");
    for (idioma, dice) in [
        (Idioma::En, "Races on the moon over LAN."),
        (Idioma::Es, "Carreras en la luna por LAN."),
    ] {
        let ajustes = Ajustes {
            idioma,
            ..m.estado().ajustes.clone()
        };
        hacer(&m, Orden::Ajustar(ajustes));
        assert_eq!(resumen(), dice);
    }
}

#[test]
fn los_enlaces_van_en_el_idioma_de_quien_los_manda() {
    let m = escena("casa");
    hacer(&m, Orden::AbrirSala);
    m.avanzar(ms(10_000));
    for (idioma, amistad, burbuja) in [
        (Idioma::En, ".dev/en/a#", ".dev/en/u#"),
        (Idioma::Es, ".dev/a#", ".dev/u#"),
    ] {
        let ajustes = Ajustes {
            idioma,
            ..m.estado().ajustes.clone()
        };
        hacer(&m, Orden::Ajustar(ajustes));
        let e = m.estado();
        assert!(e.yo.enlace.contains(amistad), "{}", e.yo.enlace);
        let suyo = e.sala.as_ref().and_then(|s| s.enlace.clone()).unwrap();
        assert!(suyo.contains(burbuja), "{suyo}");
    }
}
