//! Los juegos que pone la persona cuando su archivo cambia de carpeta. Los archivos son de verdad.
mod ayudas;

use ayudas::{codigo, escena, hacer, ms, pedir, sala};
use comun::api::{Codigo, Juego, Motor, Orden, Problema, Respuesta};
use mentira::Mentira;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Una carpeta vacía para esa prueba.
fn carpeta(nombre: &str) -> PathBuf {
    let ruta = Path::new(env!("CARGO_TARGET_TMPDIR")).join(nombre);
    let _ = fs::remove_dir_all(&ruta);
    fs::create_dir_all(&ruta).unwrap();
    ruta
}
fn programa(en: &Path, ruta: &str) -> PathBuf {
    let ruta = en.join(ruta);
    fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    fs::write(&ruta, "ejemplo").unwrap();
    ruta
}
fn llevar(de: &Path, a: &Path) {
    fs::create_dir_all(a.parent().unwrap()).unwrap();
    fs::rename(de, a).unwrap();
}
fn agregar(m: &Mentira, programa: &Path) -> String {
    let orden = Orden::AgregarJuego {
        programa: programa.into(),
        nombre: None,
        linea: None,
    };
    agregado(m, orden)
}
fn mover(id: &str, programa: &Path) -> Orden {
    Orden::MoverJuego {
        id: id.into(),
        programa: programa.into(),
        linea: None,
    }
}
fn agregado(m: &Mentira, orden: Orden) -> String {
    match pedir(m, orden) {
        Ok(Respuesta::Agregado(id)) => id,
        otra => panic!("{otra:?}"),
    }
}
fn se_llaman(m: &Mentira, nombre: &str) -> Vec<Juego> {
    let e = m.estado();
    let suyos = e.juegos.iter().filter(|j| j.nombre == nombre);
    suyos.cloned().collect()
}

#[test]
fn el_que_se_mudo_sigue_siendo_uno() {
    let (m, d) = (escena("sala-sola"), carpeta("se-mudo"));
    let viejo = programa(&d, "Dolphin/Dolphin.exe");
    let nuevo = d.join("Emuladores/Dolphin/Dolphin.exe");
    let id = agregar(&m, &viejo);
    assert_eq!(agregar(&m, &viejo), id, "el mismo archivo es el mismo");
    hacer(&m, Orden::ElegirJuego(id.clone()));
    let usado = se_llaman(&m, "Dolphin")[0].usado;
    assert!(usado.is_some());

    llevar(&viejo, &nuevo);
    hacer(&m, Orden::RevisarJuegos);
    assert!(se_llaman(&m, "Dolphin")[0].falta);
    let otro = agregar(&m, &nuevo);
    let uno = se_llaman(&m, "Dolphin");
    assert_eq!(uno.len(), 1);
    assert_eq!(
        (&uno[0].id, uno[0].usado, uno[0].falta),
        (&otro, usado, false)
    );
    assert_eq!(uno[0].carpetas, ["Emuladores", "Dolphin"]);
    assert_eq!(sala(&m).juego.unwrap().mio, Some(otro));

    // Con los dos archivos en su sitio, son dos; y si uno se borra, el otro toma su lugar.
    let copia = programa(&d, "Copia/Dolphin.exe");
    agregar(&m, &copia);
    assert_eq!(se_llaman(&m, "Dolphin").len(), 2);
    fs::remove_file(&nuevo).unwrap();
    hacer(&m, Orden::RevisarJuegos);
    let uno = se_llaman(&m, "Dolphin");
    assert_eq!((uno.len(), uno[0].usado), (1, usado));
    assert_eq!(sala(&m).juego.unwrap().mio, Some(uno[0].id.clone()));
}

#[test]
fn alojar_uno_movido_y_decir_donde_quedo() {
    let (m, d) = (escena("sala-sola"), carpeta("movido"));
    let viejo = programa(&d, "Dolphin/Dolphin.exe");
    let id = agregar(&m, &viejo);
    hacer(&m, Orden::ElegirJuego(id.clone()));
    let nuevo = d.join("Emuladores/Dolphin-x64.exe");
    llevar(&viejo, &nuevo);
    let falta = Err(Problema::con(Codigo::JuegoNoEsta, "Dolphin"));
    m.sucesos();
    for orden in [Orden::Alojar, Orden::Jugar] {
        assert_eq!(pedir(&m, orden), falta);
    }
    assert!(m.sucesos().is_empty() && sala(&m).aloja.is_none());
    assert_eq!(codigo(&m, mover(&id, &viejo)), Codigo::JuegoNoEsta);
    assert_eq!(codigo(&m, mover("no-existe", &nuevo)), Codigo::JuegoNoEsta);

    let otro = agregado(&m, mover(&id, &nuevo));
    assert_ne!(otro, id);
    let uno = se_llaman(&m, "Dolphin");
    assert_eq!(
        (uno.len(), uno[0].falta),
        (1, false),
        "sin cambiar de nombre"
    );
    hacer(&m, Orden::Alojar);
    m.avanzar(ms(1_200));
    assert!(sala(&m).juego.unwrap().abierto);
}

#[test]
fn la_escena_del_que_falta() {
    let (m, d) = (escena("juego-perdido"), carpeta("escena"));
    hacer(&m, Orden::RevisarJuegos);
    let falta = m.estado().juegos.iter().find(|j| j.falta).cloned();
    let falta = falta.expect("sigue faltando");
    assert_eq!(sala(&m).juego.unwrap().mio.as_ref(), Some(&falta.id));
    assert_eq!(se_llaman(&m, "Fábrica de Nubes").len(), 2);
    assert_eq!(codigo(&m, Orden::Alojar), Codigo::JuegoNoEsta);
    agregado(&m, mover(&falta.id, &programa(&d, "Isla/Isla.exe")));
    hacer(&m, Orden::Alojar);
}
