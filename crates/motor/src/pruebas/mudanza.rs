//! Los juegos que pone la persona cuando su archivo cambia de carpeta. Los archivos son de verdad; solo abrirlos es de mentira.
use super::{
    escudo::{puerta, queda},
    juegos::{capsula_de, usar},
    *,
};
use comun::api::{Codigo, Juego, JuegoEnSala, Motivo, Problema, Respuesta};

fn con_disco(nombre: &str) -> Nodo {
    let n = Nodo::nuevo(nombre);
    disco(&n, true);
    n
}
/// Sin él se agrega cualquier ruta, exista o no, y nadie mira si sigue ahí.
fn disco(n: &Nodo, hay: bool) {
    *n.juegos.0.con_disco.lock().unwrap() = hay;
}
fn programa(en: &Carpeta, ruta: &str) -> PathBuf {
    let ruta = ruta
        .split('/')
        .fold(en.ruta().to_path_buf(), |r, p| r.join(p));
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    std::fs::write(&ruta, "x").unwrap();
    #[cfg(unix)]
    std::fs::set_permissions(&ruta, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    ruta
}
fn llevar(de: &Path, a: &Path) {
    std::fs::create_dir_all(a.parent().unwrap()).unwrap();
    std::fs::rename(de, a).unwrap();
}
/// En un disco que no está puesto.
fn sin_su_disco() -> PathBuf {
    if !cfg!(windows) {
        return "/media/burbuja-no-esta/Dolphin/Dolphin.exe".into();
    }
    let puesto = |l: &char| Path::new(&format!(r"{l}:\")).exists();
    let libre = ('D'..='Z').rev().find(|l| !puesto(l)).unwrap();
    format!(r"{libre}:\Dolphin\Dolphin.exe").into()
}

#[track_caller]
fn agregado(r: Resultado) -> String {
    match r {
        Ok(Respuesta::Agregado(id)) => id,
        otra => panic!("{otra:?}"),
    }
}
#[track_caller]
fn agregar(n: &Nodo, programa: &Path) -> String {
    let con_disco = *n.juegos.0.con_disco.lock().unwrap();
    agregar_como(n, programa, (!con_disco).then_some("Dolphin"))
}
/// Con nombre, como si viniera de un acceso directo que se llama así.
#[track_caller]
fn agregar_como(n: &Nodo, programa: &Path, nombre: Option<&str>) -> String {
    agregado(n.pedir(Orden::AgregarJuego {
        programa: programa.into(),
        nombre: nombre.map(Into::into),
        linea: None,
    }))
}
fn mover(n: &Nodo, id: &str, programa: &Path) -> Resultado {
    n.pedir(Orden::MoverJuego {
        id: id.into(),
        programa: programa.into(),
        linea: None,
    })
}
fn mio(n: &Nodo, id: &str) -> Option<Juego> {
    n.estado().juegos.iter().find(|j| j.id == id).cloned()
}
fn puesto(n: &Nodo) -> Option<JuegoEnSala> {
    n.estado().sala.as_ref()?.juego.clone()
}
#[track_caller]
fn es_ese(n: &Nodo, id: &str) {
    n.espera("que sea ese", |_| {
        puesto(n).is_some_and(|j| j.mio.as_deref() == Some(id))
    });
}
/// Lo abre y lo cierra: desde entonces se sabe cuándo se usó.
#[track_caller]
fn jugar_un_rato(n: &Nodo) {
    let abierto = |si| n.espera("el juego", |_| puesto(n).is_some_and(|j| j.abierto == si));
    n.bien(Orden::Jugar);
    abierto(true);
    n.juegos.cerrar();
    abierto(false);
}
fn no_esta(nombre: &str) -> Resultado {
    Err(Problema::con(Codigo::JuegoNoEsta, nombre))
}

/// Lo que pasaba: el programa cambia de carpeta, se agrega otra vez y quedaban dos.
#[test]
fn movido_y_agregado_otra_vez_sigue_siendo_uno() {
    let (ana, beto) = (con_disco("Ana"), Nodo::nuevo("Beto"));
    let d = Carpeta::nueva("mudanza");
    let viejo = programa(&d, "Dolphin/Dolphin.exe");
    let id = agregar(&ana, &viejo);
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego(id.clone()));
    jugar_un_rato(&ana);
    beto.bien(Orden::Listo(true));
    ana.espera("listo", |_| ana.miembro(beto.id()).unwrap().listo);
    let antes = mio(&ana, &id).unwrap();
    assert!(antes.usado.is_some() && !antes.falta);

    let nuevo = d.ruta().join("Emuladores/Dolphin/Dolphin.exe");
    llevar(&viejo, &nuevo);
    ana.bien(Orden::RevisarJuegos);
    ana.espera("que falta", |e| e.juegos[0].falta);
    let otro = agregar(&ana, &nuevo);
    assert_ne!(otro, id);
    let ahora = Juego {
        id: otro.clone(),
        carpetas: vec!["Emuladores".into(), "Dolphin".into()],
        ..antes
    };
    assert_eq!(ana.estado().juegos, [ahora]);
    es_ese(&ana, &otro);
    let listo = |n: &Nodo| n.estado().sala.as_ref().unwrap().listo;
    assert!(ana.miembro(beto.id()).unwrap().listo && listo(&beto));
    jugar_un_rato(&ana);
}

/// A quien ya le habían quedado dos se le arregla solo, también al abrir Burbuja.
#[test]
fn si_ya_habia_dos_quedan_en_uno() {
    let ana = Nodo::nuevo("Ana");
    let d = Carpeta::nueva("mudanza");
    let viejo = d.ruta().join("Dolphin").join("Dolphin.exe");
    let nuevo = programa(&d, "Emuladores/Dolphin/Dolphin.exe");
    let id = agregar(&ana, &viejo);
    ana.bien(Orden::AbrirSala);
    ana.bien(Orden::ElegirJuego(id.clone()));
    jugar_un_rato(&ana);
    let otro = agregar(&ana, &nuevo);
    assert_eq!(ana.estado().juegos.len(), 2);
    let usado = mio(&ana, &id).unwrap().usado;
    let copia = Carpeta::nueva("mudanza-copia");
    ana.espera("que se guarden los dos", |_| {
        let guardado = std::fs::read_to_string(ana.carpeta.ruta().join("juegos.json"));
        let guardado = guardado.unwrap_or_default();
        std::fs::write(copia.ruta().join("juegos.json"), &guardado).unwrap();
        guardado.contains("Emuladores") && guardado.contains("usado")
    });

    disco(&ana, true);
    ana.bien(Orden::RevisarJuegos);
    let uno_solo = |n: &Nodo| {
        n.espera("uno solo", |e| e.juegos.len() == 1);
        let queda = mio(n, &otro).expect("el que sí está");
        assert_eq!((queda.nombre.as_str(), queda.usado), ("Dolphin", usado));
        assert!(!queda.falta);
    };
    uno_solo(&ana);
    es_ese(&ana, &otro);

    let juegos = pc::Juegos::default();
    *juegos.0.con_disco.lock().unwrap() = true;
    let otra_vez = Nodo::en(Arc::new(copia), |o| o.ludoteca = Arc::new(juegos));
    uno_solo(&otra_vez);
}

#[test]
fn si_los_dos_archivos_estan_son_dos() {
    let ana = con_disco("Ana");
    let d = Carpeta::nueva("mudanza");
    let ids = ["Estable", "Desarrollo"].map(|carpeta| {
        let ruta = programa(&d, &format!("{carpeta}/Dolphin.exe"));
        agregar(&ana, &ruta)
    });
    // Cuando se sabe que este falta, ya se miraron todos.
    let otro = programa(&d, "Cometa/cometa.exe");
    let id = agregar(&ana, &otro);
    std::fs::remove_file(&otro).unwrap();
    ana.espera("que falta", |_| {
        ana.bien(Orden::RevisarJuegos);
        mio(&ana, &id).unwrap().falta
    });
    let [a, b] = ids.map(|id| mio(&ana, &id).unwrap());
    assert!(!a.falta && !b.falta);
    let carpetas = [a, b].map(|j| j.carpetas.last().cloned().unwrap());
    assert_eq!(carpetas, ["Estable", "Desarrollo"]);
}

/// Su memoria está desconectada: nadie sabe si se movió.
#[test]
fn sin_su_disco_no_se_toca_nada() {
    let ana = Nodo::nuevo("Ana");
    let d = Carpeta::nueva("mudanza");
    let id = agregar(&ana, &sin_su_disco());
    disco(&ana, true);
    let otro = agregar(&ana, &programa(&d, "Dolphin/Dolphin.exe"));
    ana.espera("que falta", |_| mio(&ana, &id).unwrap().falta);
    assert!(!mio(&ana, &otro).unwrap().falta);
    assert_eq!(ana.estado().juegos.len(), 2);
}

/// Sus programas se llaman igual, pero ellos no.
#[test]
fn dos_que_se_abren_con_launcher_no_se_confunden() {
    let ana = con_disco("Ana");
    let d = Carpeta::nueva("mudanza");
    let uno = programa(&d, "Cometa/launcher.exe");
    let id = agregar(&ana, &uno);
    std::fs::remove_file(&uno).unwrap();
    let otro = agregar(&ana, &programa(&d, "Galaxia/launcher.exe"));
    ana.espera("que falta", |_| mio(&ana, &id).unwrap().falta);
    let nombres = [&id, &otro].map(|id| mio(&ana, id).unwrap().nombre);
    assert_eq!(nombres, ["Cometa", "Galaxia"]);
}

/// Se movió y volvió a la lista con otro nombre: son dos. En la burbuja de alguien más se juega con el que sí está.
#[test]
fn de_dos_que_sirven_se_toma_el_que_si_esta() {
    let (ana, beto) = (Nodo::nuevo("Ana"), con_disco("Beto"));
    let d = Carpeta::nueva("mudanza");
    ana.juegos.poner("Dolphin", "Dolphin.exe", None);
    ana.bien(Orden::BuscarJuegos);
    let viejo = programa(&d, "Dolphin/Dolphin.exe");
    let id = agregar(&beto, &viejo);
    sala_de(&[&ana, &beto]);
    let proponer = || {
        ana.bien(Orden::QuitarJuego);
        beto.espera("sin juego", |_| puesto(&beto).is_none());
        ana.bien(Orden::ElegirJuego("falso:Dolphin".into()));
    };
    let faltan = |ids: &[&String]| {
        beto.bien(Orden::RevisarJuegos);
        beto.espera("cuáles faltan", |e| {
            e.juegos.iter().all(|j| j.falta == ids.contains(&&j.id))
        });
    };
    proponer();
    es_ese(&beto, &id);
    beto.bien(Orden::ElegirJuego(id.clone()));

    let nuevo = d.ruta().join("Emuladores").join("Dolphin.exe");
    llevar(&viejo, &nuevo);
    let otro = agregar_como(&beto, &nuevo, Some("Mi emulador"));
    faltan(&[&id]);
    proponer();
    es_ese(&beto, &otro);
    beto.bien(Orden::Alojar);

    // Lo que dijo no se olvida: vale si están los dos, y si no está ninguno.
    std::fs::copy(&nuevo, &viejo).unwrap();
    faltan(&[]);
    proponer();
    es_ese(&beto, &id);
    for archivo in [&viejo, &nuevo] {
        std::fs::remove_file(archivo).unwrap();
    }
    faltan(&[&id, &otro]);
    proponer();
    es_ese(&beto, &id);
}

/// Lo mismo en mi burbuja, al usar la cápsula de ese juego.
#[test]
fn la_capsula_toma_el_que_si_esta() {
    let ana = Nodo::nuevo("Ana");
    let d = Carpeta::nueva("mudanza");
    let en_la_memoria = agregar(&ana, &sin_su_disco());
    ana.bien(Orden::AbrirSala);
    ana.bien(Orden::ElegirJuego(en_la_memoria.clone()));
    jugar_un_rato(&ana);
    ana.bien(Orden::QuitarJuego);
    disco(&ana, true);
    let aqui = agregar(&ana, &programa(&d, "Dolphin/Dolphin.exe"));
    ana.espera("que falta", |_| mio(&ana, &en_la_memoria).unwrap().falta);
    let c = capsula_de("cubos", "executables = [\"Dolphin.exe\"]");
    ana.instalar(c.ruta());
    usar(&ana, "cubos");
    es_ese(&ana, &aqui);
}

/// La persona dice dónde quedó, aunque el archivo se llame distinto. Quien jugaba con él en otra burbuja no lo tiene que volver a decir.
#[test]
fn cambiar_de_lugar_es_el_mismo_juego() {
    let (ana, beto) = (Nodo::nuevo("Ana"), con_disco("Beto"));
    let d = Carpeta::nueva("mudanza");
    ana.juegos.poner("Carrera", "carrera.exe", None);
    ana.bien(Orden::BuscarJuegos);
    let viejo = programa(&d, "Dolphin/Dolphin.exe");
    let id = agregar(&beto, &viejo);
    sala_de(&[&ana, &beto]);
    let proponer = || ana.bien(Orden::ElegirJuego("falso:Carrera".into()));
    proponer();
    beto.espera("el juego", |_| puesto(&beto).is_some());
    beto.bien(Orden::ElegirJuego(id.clone()));
    jugar_un_rato(&beto);
    let antes = mio(&beto, &id).unwrap();

    let nuevo = d.ruta().join("Emuladores").join("Dolphin-x64.exe");
    llevar(&viejo, &nuevo);
    assert_eq!(
        mover(&beto, &id, &d.ruta().join("no.exe"))
            .unwrap_err()
            .codigo,
        Codigo::JuegoNoEsta
    );
    let otro = agregado(mover(&beto, &id, &nuevo));
    let ahora = Juego {
        id: otro.clone(),
        carpetas: mio(&beto, &otro).unwrap().carpetas,
        ..antes
    };
    assert_eq!(ahora.carpetas.last().unwrap(), "Emuladores");
    assert_eq!(beto.estado().juegos, [ahora]);
    es_ese(&beto, &otro);
    jugar_un_rato(&beto);
    ana.bien(Orden::QuitarJuego);
    beto.espera("sin juego", |_| puesto(&beto).is_none());
    proponer();
    es_ese(&beto, &otro);

    // Uno que ya no está en la lista, y uno de tienda: ese lo mueve su tienda.
    for (n, id) in [(&beto, id.as_str()), (&ana, "falso:Carrera")] {
        assert_eq!(
            mover(n, id, &nuevo).unwrap_err().codigo,
            Codigo::JuegoNoEsta
        );
    }
    assert_eq!(
        (ana.estado().juegos.len(), beto.estado().juegos.len()),
        (1, 1)
    );
}

/// Señala por error el archivo de otro de su lista: ese no se pierde.
#[test]
fn si_ahi_ya_habia_otro_juego_queda_ese() {
    let ana = con_disco("Ana");
    let d = Carpeta::nueva("mudanza");
    let [dolphin, cometa] = ["Dolphin", "Cometa"].map(|n| programa(&d, &format!("{n}/{n}.exe")));
    let (id, otro) = (agregar(&ana, &dolphin), agregar(&ana, &cometa));
    ana.bien(Orden::AbrirSala);
    ana.bien(Orden::ElegirJuego(otro.clone()));
    jugar_un_rato(&ana);
    let antes = mio(&ana, &otro).unwrap();
    std::fs::remove_file(&dolphin).unwrap();
    assert_eq!(agregado(mover(&ana, &id, &cometa)), otro);
    assert_eq!(ana.estado().juegos, [antes]);
    es_ese(&ana, &otro);

    // El mismo archivo con otro nombre es el mismo juego, y se llama como lo último que se agregó.
    assert_eq!(agregar_como(&ana, &cometa, Some("El de siempre")), otro);
    let juegos = ana.estado().juegos.clone();
    assert_eq!(
        (juegos.len(), juegos[0].nombre.as_str()),
        (1, "El de siempre")
    );
}

/// Si lo que señala es un acceso directo con argumentos, primero se le enseñan.
#[test]
fn al_cambiar_de_lugar_tambien_se_ensenan_los_argumentos() {
    let ana = Nodo::nuevo("Ana");
    let id = agregar(&ana, "C:/a/x.exe".as_ref());
    *ana.juegos.0.ajenos.lock().unwrap() = "-red".into();
    let mover = |linea: Option<&str>| {
        ana.pedir(Orden::MoverJuego {
            id: id.clone(),
            programa: "C:/b/x.lnk".into(),
            linea: linea.map(Into::into),
        })
    };
    let linea = "-red".to_string();
    assert_eq!(mover(None), Ok(Respuesta::Argumentos { linea }));
    assert!(mio(&ana, &id).is_some(), "todavía no se mueve nada");
    let otro = agregado(mover(Some("-red")));
    assert!(mio(&ana, &otro).is_some() && mio(&ana, &id).is_none());
}

#[test]
fn se_quita_con_la_burbuja_abierta() {
    let ana = con_disco("Ana");
    let d = Carpeta::nueva("mudanza");
    let ruta = programa(&d, "Dolphin/Dolphin.exe");
    let id = agregar(&ana, &ruta);
    ana.bien(Orden::AbrirSala);
    ana.bien(Orden::ElegirJuego(id.clone()));
    ana.bien(Orden::OlvidarJuego(id));
    assert!(ana.estado().juegos.is_empty());
    assert_eq!(puesto(&ana).unwrap().mio, None);
    assert!(ruta.is_file(), "el juego se queda en la PC");
}

/// Se quiere alojar y el archivo ya no está. Al encontrarlo todo sigue como iba, y el Escudo deja pasar al programa nuevo.
#[test]
fn alojar_con_el_archivo_movido() {
    let (ana, beto) = (con_disco("Ana"), Nodo::nuevo("Beto"));
    let d = Carpeta::nueva("mudanza");
    let viejo = programa(&d, "Dolphin/Dolphin.exe");
    let nuevo = d.ruta().join("Emuladores").join("Dolphin.exe");
    ana.pc.ya_escuchaba(nuevo.to_str().unwrap(), 7001, true);
    let id = agregar(&ana, &viejo);
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego(id.clone()));
    // Por qué está cerrada depende de en qué carpeta caiga la prueba.
    ana.espera("cerrada", |_| {
        puerta(&ana, 7001).is_some_and(|p| !p.abierta)
    });
    llevar(&viejo, &nuevo);
    assert_eq!(ana.pedir(Orden::Alojar), no_esta("Dolphin"));
    let nadie = || !puesto(&ana).unwrap().en_marcha;
    ana.espera("que falta y quede libre", |_| {
        mio(&ana, &id).unwrap().falta && nadie()
    });
    // Ya se sabe: no se le vuelve a anunciar a nadie una partida que no va a abrir.
    let avisos = ana.hubo(|s| *s == Suceso::AJugar);
    assert_eq!(ana.pedir(Orden::Alojar), no_esta("Dolphin"));
    assert_eq!(ana.pedir(Orden::Jugar), no_esta("Dolphin"));
    assert_eq!(ana.hubo(|s| *s == Suceso::AJugar), avisos);

    let otro = agregado(mover(&ana, &id, &nuevo));
    es_ese(&ana, &otro);
    queda(&ana, 7001, true, Motivo::Sala);
    ana.bien(Orden::Alojar);
    beto.espera("la partida", |_| puesto(&beto).unwrap().en_marcha);
    ana.espera("abierto", |_| puesto(&ana).unwrap().abierto);

    // Lo mismo si el disco se fue y vuelve: nadie tiene que decir nada.
    ana.juegos.cerrar();
    ana.espera("cerrado", |_| nadie());
    llevar(&nuevo, &viejo);
    assert_eq!(ana.pedir(Orden::Alojar), no_esta("Dolphin"));
    llevar(&viejo, &nuevo);
    ana.espera("que volvió", |_| !mio(&ana, &otro).unwrap().falta);
    ana.bien(Orden::Alojar);
}
