//! El emulador que maneja Burbuja: alojar, entrar, empezar, y lo que se atraviesa.
mod ayudas;

use ayudas::{codigo, coherente, escena, hacer, ms, pedir, sala};
use comun::api::{
    Codigo, ComoVa, Emulador, EnPartida, Entrada, Motor, Orden, Partida, PasoPiloto, Permiso,
    Piloto, Problema, Ronda, Tropiezo,
};
use mentira::{ESCENAS, Mentira};
use std::path::PathBuf;

fn piloto(m: &Mentira) -> Piloto {
    sala(m).piloto.expect("sin piloto")
}
fn partida(m: &Mentira) -> Partida {
    piloto(m).partida.expect("sin sala")
}
fn vistos(m: &Mentira) -> Vec<String> {
    partida(m).dentro().map(|p| p.nombre.clone()).collect()
}
fn mio(m: &Mentira) -> EnPartida {
    let yo = m.estado().yo.id;
    let gente = partida(m).gente;
    gente.into_iter().find(|p| p.quien == Some(yo)).unwrap()
}
fn archivo(nombre: &str) -> PathBuf {
    let ruta = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(nombre);
    std::fs::write(&ruta, "ejemplo").unwrap();
    ruta
}
fn pasa(m: &Mentira, segundos: u64) {
    for _ in 0..segundos * 10 {
        m.avanzar(ms(100));
        coherente(&m.estado());
    }
}

/// Dos toques, y otro para la revancha.
#[test]
fn quien_aloja_elige_su_juego_una_vez_y_empieza() {
    let m = escena("dolphin-alojar");
    assert!(sala(&m).puedo_alojar && piloto(&m).falta_archivo);
    assert_eq!(codigo(&m, Orden::Alojar), Codigo::ArchivoNoSirve);
    for malo in [archivo("notas.txt"), "no/esta.iso".into()] {
        let orden = Orden::ElegirArchivo(malo);
        assert_eq!(codigo(&m, orden), Codigo::ArchivoNoSirve);
    }
    hacer(&m, Orden::ElegirArchivo(archivo("Mi juego.ISO")));
    let p = piloto(&m);
    assert_eq!(p.archivo.as_deref(), Some("Mi juego.ISO"));
    assert!(!p.falta_archivo && p.paso == PasoPiloto::Quieto);

    hacer(&m, Orden::Alojar);
    assert_eq!(piloto(&m).paso, PasoPiloto::Abriendo);
    assert!(!sala(&m).aloja.unwrap().lista);
    pasa(&m, 2);
    assert!(sala(&m).aloja.unwrap().lista && piloto(&m).paso == PasoPiloto::EnSala);
    assert_eq!(partida(&m).listos(), (1, 1));
    let solo = Orden::Empezar { vistos: vistos(&m) };
    assert_eq!(codigo(&m, solo), Codigo::NoEmpezo);
    pasa(&m, 5);
    assert_eq!(partida(&m).listos(), (3, 3));
    for ronda in [Ronda::PorEmpezar, Ronda::Termino] {
        assert!(partida(&m).se_puede_empezar() && partida(&m).ronda == ronda);
        hacer(&m, Orden::Empezar { vistos: vistos(&m) });
        assert_eq!(piloto(&m).paso, PasoPiloto::Empezando);
        pasa(&m, 2);
        assert_eq!(partida(&m).ronda, Ronda::Jugando);
        pasa(&m, 20);
    }
}

/// No empieza sin quien se fue entre que la persona miró y tocó.
#[test]
fn no_empieza_sin_quien_se_fue() {
    let m = escena("dolphin-listos");
    let antes = vistos(&m);
    let diego = sala(&m).gente[1].id;
    hacer(&m, Orden::Sacar(diego));
    let falta = pedir(&m, Orden::Empezar { vistos: antes });
    assert_eq!(falta, Err(Problema::con(Codigo::NoEmpezo, "Diego")));
    assert_eq!(piloto(&m).paso, PasoPiloto::EnSala);
    hacer(&m, Orden::Empezar { vistos: vistos(&m) });
}

#[test]
fn se_entra_de_un_toque() {
    let m = escena("dolphin-entrar");
    let capsula = sala(&m).capsula.unwrap();
    assert_eq!(capsula.entrada, Entrada::Directa);
    let p = piloto(&m);
    assert!(p.archivo.is_none() && !p.falta_archivo, "no se le pregunta");
    hacer(&m, Orden::Jugar);
    assert_eq!(piloto(&m).paso, PasoPiloto::Abriendo);
    pasa(&m, 3);
    assert_eq!(piloto(&m).paso, PasoPiloto::EnSala);
    assert_eq!((mio(&m).dentro, mio(&m).como), (true, ComoVa::Bien));
    let no = Orden::Empezar { vistos: vistos(&m) };
    assert_eq!(codigo(&m, no), Codigo::Interno, "solo quien aloja");
    pasa(&m, 5);
    assert_eq!(partida(&m).ronda, Ronda::Jugando);
}

#[test]
fn detener_suelta_lo_que_estaba_haciendo() {
    let m = escena("dolphin-alojar");
    hacer(&m, Orden::ElegirArchivo(archivo("Otro.rvz")));
    hacer(&m, Orden::Alojar);
    hacer(&m, Orden::Detener);
    pasa(&m, 10);
    assert!(sala(&m).aloja.is_none() && sala(&m).puedo_alojar);
    assert_eq!(piloto(&m).paso, PasoPiloto::Quieto);

    let m = escena("dolphin-entrando");
    hacer(&m, Orden::Detener);
    pasa(&m, 10);
    assert!(sala(&m).aloja.is_some() && !mio(&m).dentro);

    let m = escena("dolphin-listos");
    hacer(&m, Orden::Empezar { vistos: vistos(&m) });
    hacer(&m, Orden::Detener);
    pasa(&m, 10);
    assert_eq!(piloto(&m).paso, PasoPiloto::EnSala);
    assert!(partida(&m).se_puede_empezar());
}

/// El aviso, la partida y a quién le falta qué, en cada escena.
#[test]
fn cada_escena_trae_lo_suyo() {
    let como = |nombre: &str| {
        let m = escena(nombre);
        let p = piloto(&m);
        let x = p.partida.as_ref();
        let sala = x.map(|x| (x.ronda, x.listos(), x.se_puede_empezar()));
        (p.paso, sala)
    };
    use PasoPiloto::*;
    use Ronda::*;
    for (nombre, paso, partida) in [
        ("dolphin-alojar", Quieto, None),
        ("dolphin-abriendo", Abriendo, None),
        (
            "dolphin-esperando",
            EnSala,
            Some((PorEmpezar, (1, 1), false)),
        ),
        ("dolphin-falta", EnSala, Some((PorEmpezar, (1, 2), false))),
        (
            "dolphin-otra-region",
            EnSala,
            Some((PorEmpezar, (1, 3), false)),
        ),
        (
            "dolphin-sin-saber",
            EnSala,
            Some((PorEmpezar, (3, 3), true)),
        ),
        ("dolphin-listos", EnSala, Some((PorEmpezar, (3, 3), true))),
        (
            "dolphin-empezando",
            Empezando,
            Some((PorEmpezar, (3, 3), true)),
        ),
        ("dolphin-jugando", EnSala, Some((Jugando, (3, 3), false))),
        ("dolphin-otra-vez", EnSala, Some((Termino, (3, 3), true))),
        ("dolphin-a-mano", Tropezo(Tropiezo::NoPudo), None),
        ("dolphin-no-se-deja", Tropezo(Tropiezo::SinPermiso), None),
        ("dolphin-lejos", EnSala, Some((PorEmpezar, (3, 3), true))),
        (
            "dolphin-bloqueada",
            Quieto,
            Some((PorEmpezar, (2, 2), true)),
        ),
        ("dolphin-entrar", Quieto, Some((PorEmpezar, (2, 2), true))),
        (
            "dolphin-entrando",
            Abriendo,
            Some((PorEmpezar, (2, 2), true)),
        ),
        ("dolphin-dentro", EnSala, Some((PorEmpezar, (3, 3), true))),
        (
            "dolphin-me-falta",
            EnSala,
            Some((PorEmpezar, (2, 3), false)),
        ),
        (
            "dolphin-mi-version",
            Quieto,
            Some((PorEmpezar, (2, 2), true)),
        ),
        ("dolphin-tarde", Quieto, Some((Jugando, (2, 2), false))),
        ("dolphin-cerro", Quieto, None),
        (
            "dolphin-sala-de-antes",
            Tropezo(Tropiezo::SalaDeAntes),
            Some((PorEmpezar, (2, 2), true)),
        ),
    ] {
        assert_eq!(como(nombre), (paso, partida), "{nombre}");
    }
    let m = escena("dolphin-pregunta");
    assert!(matches!(piloto(&m).paso, Tropezo(Tropiezo::Pregunta(_))));
    assert!(piloto(&escena("dolphin-me-falta")).falta_archivo);
    let otra = mio(&escena("dolphin-mi-version")).como;
    assert!(matches!(otra, ComoVa::OtraVersion { .. }));
    let cerro = escena("dolphin-cerro").estado().problema.clone().unwrap();
    assert_eq!(cerro.dato.as_deref(), Some("Valentina"));
}

/// Solo con la cápsula que lo pide.
#[test]
fn sin_la_capsula_no_hay_piloto() {
    for nombre in ESCENAS {
        let e = escena(nombre).estado();
        let piloto = e.sala.as_ref().is_some_and(|s| s.piloto.is_some());
        assert_eq!(piloto, nombre.starts_with("dolphin-"), "{nombre}");
    }
    let m = escena("dolphin-listos");
    let capsulas = m.estado().capsulas.clone();
    let suya = capsulas
        .iter()
        .find(|c| c.id == "gamecube-dolphin")
        .unwrap();
    assert!(suya.directa && suya.permisos.contains(&Permiso::Manejar(Emulador::Dolphin)));
    hacer(&m, Orden::SoltarCapsula);
    assert!(sala(&m).piloto.is_none());
}
