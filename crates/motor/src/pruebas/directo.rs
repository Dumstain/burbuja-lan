//! Entrar a la partida de un toque: el juego del invitado se abre ya con la dirección del anfitrión, o no se le pasa nada.
use super::*;
use comun::api::{Ajustes, CapsulaEnSala, Entrada, Idioma};

fn capsula(n: &Nodo) -> Option<CapsulaEnSala> {
    n.estado().sala.as_ref()?.capsula.clone()
}
#[track_caller]
fn espera_entrada(n: &Nodo, entrada: Entrada) {
    n.espera(&format!("{entrada:?}"), |_| {
        capsula(n).is_some_and(|c| c.entrada == entrada)
    });
}
fn ip(n: &Nodo) -> String {
    n.estado().sala.as_ref().unwrap().mi_ip.unwrap().to_string()
}
/// Con qué se abrió el último juego.
fn argumentos(n: &Nodo) -> Vec<String> {
    let v = n.juegos.0.historia.lock().unwrap();
    v.last().expect("no abrió ninguno").1.clone()
}
fn jugar(n: &Nodo) -> Vec<String> {
    n.bien(Orden::Jugar);
    argumentos(n)
}
/// Una cápsula que mete directo, instalada en esa PC.
fn instalar(n: &Nodo, version: &str, invitado: &str) {
    let carpeta = Carpeta::nueva("capsula");
    let ficha = format!(
        "formato = 1\nid = \"raro\"\nnombre = \"Raro\"\nautor = \"yo\"\nversion = \"{version}\"\nlicencia = \"MIT\"\n\
         clase = \"receta\"\n[resumen]\nes = \"Prueba\"\nen = \"Test\"\n[juego]\nejecutables = [\"raro.exe\"]\n\
         [lanzar]\nanfitrion = [\"+crear\"]\ninvitado = {invitado}\n\
         [[pasos]]\nquien = \"todos\"\nes = \"Entra con {{anfitrion}}, {{mi_nombre}}.\"\nen = \"Join {{anfitrion}}, {{mi_nombre}}.\"\n"
    );
    std::fs::write(carpeta.ruta().join("capsula.toml"), ficha).unwrap();
    n.instalar(carpeta.ruta());
}

#[test]
fn con_la_capsula_incluida_el_juego_abre_en_la_partida_del_anfitrion() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    let (caro, dani) = (Nodo::nuevo("Caro"), Nodo::nuevo("Dani"));
    ana.juegos.poner("Call of Duty 4", "iw3mp.exe", Some(7940));
    beto.juegos.poner("COD4", "iw3mp.exe", Some(7940));
    // El mismo juego, pero de Epic: a sus enlaces no se les puede agregar nada.
    caro.juegos.poner("COD4 de Epic", "iw3mp.exe", None);
    // Reconoce el juego por el nombre, pero la cápsula no reconoce este programa.
    dani.juegos
        .poner("Call of Duty 4", "otra cosa.exe", Some(1));
    for n in [&ana, &beto, &caro, &dani] {
        n.bien(Orden::BuscarJuegos);
    }
    sala_de(&[&ana, &beto, &caro, &dani]);
    ana.bien(Orden::ElegirJuego("falso:Call of Duty 4".into()));
    for n in [&beto, &caro, &dani] {
        n.espera("la cápsula y el juego", |e| {
            let s = e.sala.as_ref().unwrap();
            s.capsula.is_some() && s.juego.as_ref().is_some_and(|j| j.mio.is_some())
        });
    }
    espera_entrada(&beto, Entrada::Directa);
    espera_entrada(&caro, Entrada::PorPasos);
    espera_entrada(&dani, Entrada::PorPasos);
    espera_entrada(&ana, Entrada::PorPasos);

    assert_eq!(
        jugar(&beto),
        ["+connect".to_string(), format!("{}:28960", ip(&ana))]
    );
    for n in [&ana, &caro, &dani] {
        assert!(jugar(n).is_empty(), "{}", n.nombre());
    }
}

#[test]
fn sin_la_capsula_del_anfitrion_no_se_pasa_nada_y_con_ella_manda_la_mia() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    instalar(&ana, "1.0.0", "[\"+entra\", \"{ip_anfitrion}\"]");
    for n in [&ana, &beto] {
        n.bien(Orden::AgregarJuego {
            programa: "C:/juegos/raro.exe".into(),
            nombre: Some("Raro".into()),
            linea: None,
        });
    }
    sala_de(&[&ana, &beto]);
    let elegir = || ana.bien(Orden::ElegirJuego("mano:C:/juegos/raro.exe".into()));
    elegir();
    espera_entrada(&beto, Entrada::FaltaCapsula);
    beto.espera("reconocer el juego", |e| {
        let j = e.sala.as_ref().unwrap().juego.as_ref();
        j.is_some_and(|j| j.mio.is_some())
    });
    assert_eq!(capsula(&beto).unwrap().nombre, "Raro");
    assert!(jugar(&beto).is_empty(), "nada de lo que diga otra PC");
    espera_entrada(&ana, Entrada::PorPasos);
    assert_eq!(jugar(&ana), ["+crear"]);

    // Con la suya instalada, que además es otra versión, valen los argumentos de la suya.
    instalar(&beto, "2.0.0", "[\"+mia\", \"{ip_anfitrion}:5\"]");
    espera_entrada(&beto, Entrada::Directa);
    beto.juegos.cerrar();
    beto.espera("cerrado", |e| {
        !e.sala.as_ref().unwrap().juego.as_ref().unwrap().abierto
    });
    assert_eq!(
        jugar(&beto),
        ["+mia".to_string(), format!("{}:5", ip(&ana))]
    );
    beto.bien(Orden::QuitarCapsula("raro".into()));
    espera_entrada(&beto, Entrada::FaltaCapsula);
}

#[test]
fn si_la_capsula_no_mete_directo_son_los_pasos() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    en_espanol(&beto);
    instalar(&ana, "1.0.0", "[\"+pantalla\"]");
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    beto.espera("la cápsula", |_| capsula(&beto).is_some());
    assert_eq!(capsula(&beto).unwrap().entrada, Entrada::PorPasos);
    assert_eq!(
        capsula(&beto).unwrap().pasos[0].texto,
        "Entra con Ana, Beto."
    );
}

/// Los pasos se leen en el idioma de cada quien, y el de la PC que prueba puede ser cualquiera.
fn en_espanol(n: &Nodo) {
    n.bien(Orden::Ajustar(Ajustes {
        idioma: Idioma::Es,
        ..Ajustes::default()
    }));
}

/// Quien todavía no dice su nombre llega sin él: ni su llave, ni un hueco en las frases.
#[test]
fn sin_nombre_no_se_inventa_uno() {
    let ana = Nodo::nuevo("Ana");
    let beto = Nodo::en(Arc::new(Carpeta::nueva("Beto")), |_| {});
    en_espanol(&beto);
    instalar(&ana, "1.0.0", "[\"+pantalla\"]");
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    ana.bien(Orden::AbrirEnlace(beto.estado().yo.enlace.clone()));
    let solicitud = beto.hasta("la solicitud", |e| e.solicitudes.first().cloned());
    assert_eq!(solicitud.nombre, "Ana");
    beto.bien(Orden::ContestarSolicitud {
        de: ana.id(),
        acepta: true,
    });
    let amigo = ana.hasta("a Beto", |e| {
        let a = e.amigos.first()?;
        (a.presencia != Presencia::Dormido).then(|| a.clone())
    });
    assert_eq!(amigo.nombre, "");
    let enlace = abrir(&ana);
    beto.bien(Orden::AbrirEnlace(enlace));
    juntos(&[&ana, &beto]);
    assert_eq!(ana.miembro(beto.id()).unwrap().nombre, "");
    assert_eq!(beto.miembro(ana.id()).unwrap().nombre, "Ana");
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    let c = beto.hasta("la cápsula", |_| capsula(&beto));
    assert_eq!(c.pasos[0].texto, "Entra con Ana, alguien.");
    let llave = beto.id().corta();
    assert!(
        !format!("{:?}", ana.estado())
            .replace(&format!("Id({llave})"), "")
            .contains(&llave)
    );

    // Un problema sobre alguien sin nombre no lleva dato.
    ana.bien(Orden::Salir);
    beto.apagar();
    ana.espera("dormido", |_| {
        ana.presencia(beto.id()) == Some(Presencia::Dormido)
    });
    let p = ana.pedir(Orden::Entrar(beto.id())).unwrap_err();
    assert_eq!((p.codigo, p.dato), (comun::api::Codigo::AmigoDormido, None));
}
