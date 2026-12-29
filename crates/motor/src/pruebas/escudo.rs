//! El Escudo de la sala, con lo que ya corría en esta PC al entrar.
use super::*;
use crate::sistema::PUERTO_SALUDO;
use comun::api::{Camino, Motivo, Puerta, Respuesta};

pub(super) fn puerta(n: &Nodo, puerto: u16) -> Option<Puerta> {
    let e = n.estado();
    let v = &e.sala.as_ref()?.escudo.puertas;
    v.iter().find(|p| p.puerto == puerto).cloned()
}
/// Si está abierta y por qué, en cuanto el Escudo lo sabe.
#[track_caller]
pub(super) fn queda(n: &Nodo, puerto: u16, abierta: bool, motivo: Motivo) {
    n.espera(&format!("{puerto} abierta={abierta} {motivo:?}"), |_| {
        puerta(n, puerto).is_some_and(|p| (p.abierta, p.motivo) == (abierta, motivo))
    });
}
fn agregar(n: &Nodo, programa: &str, nombre: &str) {
    n.bien(Orden::AgregarJuego {
        programa: programa.into(),
        nombre: Some(nombre.into()),
        linea: None,
    });
}

#[test]
fn mis_juegos_abiertos_de_antes_pasan_y_lo_demas_pregunta() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    ana.pc.ya_escuchaba("C:/juegos/Rally/rally.exe", 7001, true);
    ana.pc.ya_escuchaba("C:/cosas/musica.exe", 7002, true);
    ana.pc
        .ya_escuchaba("C:/juegos/Tardio/tardio.exe", 7003, true);
    agregar(&ana, "C:/juegos/Rally/rally.exe", "Rally");
    sala_de(&[&ana, &beto]);
    queda(&ana, 7001, true, Motivo::Programa);
    queda(&ana, 7002, false, Motivo::Antes);
    queda(&ana, 7003, false, Motivo::Antes);

    // El juego llega a mi lista con la sala ya abierta; y se va de ella.
    agregar(&ana, "C:/juegos/Tardio/tardio.exe", "Tardío");
    queda(&ana, 7003, true, Motivo::Programa);
    ana.bien(Orden::OlvidarJuego("mano:C:/juegos/Rally/rally.exe".into()));
    queda(&ana, 7001, false, Motivo::Antes);

    // La sala quiere llegar a ese programa: no le llega nada, pero se sabe.
    let ip = |n: &Nodo| n.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    let (a, b) = (ip(&ana), ip(&beto));
    let toca = |dice: &[u8]| {
        beto.pc.programas().mandar(pc::udp(b, 9, a, 7002, dice));
    };
    assert!(!puerta(&ana, 7002).unwrap().tocada);
    ana.espera("que la tocaron", |_| {
        toca(b"primero");
        puerta(&ana, 7002).is_some_and(|p| p.tocada && !p.abierta)
    });
    assert!(ana.pc.todo(Duration::from_millis(300)).is_empty());

    let pasar = |cual: &str| {
        ana.bien(Orden::PasarPrograma {
            programa: cual.into(),
        });
    };
    pasar("musica");
    queda(&ana, 7002, true, Motivo::Mano);
    toca(b"ahora si");
    let (_, p) = ana.pc.recibir(Duration::from_secs(3)).expect("ya le llega");
    assert_eq!(pc::carga(&p), b"ahora si");
    // Otro toque al mismo aviso, o el de un programa que ya no está, no es un problema.
    pasar("musica");
    pasar("no existe");
    assert!(ana.estado().problema.is_none());
    queda(&ana, 7002, true, Motivo::Mano);
    ana.bien(Orden::Salir);
    assert!(
        ana.pedir(Orden::PasarPrograma {
            programa: "musica".into()
        })
        .is_err(),
        "sin sala no hay a quién dejar pasar"
    );

    // Otra sala, otro Escudo: lo que dejé pasar en aquella no vale en esta.
    ana.bien(Orden::AbrirSala);
    queda(&ana, 7002, false, Motivo::Antes);
}

/// Sin él no se puede jugar, y no es algo de esta PC.
#[test]
fn el_puerto_del_saludo_no_se_ensena() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    sala_de(&[&ana, &beto]);
    for (a, b) in [(&ana, &beto), (&beto, &ana)] {
        let oyo = || a.pedir(Orden::ProbarRed) == Ok(Respuesta::Oyeron(vec![b.id()]));
        a.espera("que lo oigan", |_| oyo());
        queda(a, PUERTO_JUEGO, true, Motivo::Programa);
        assert_eq!(puerta(a, PUERTO_SALUDO), None);
    }
}

#[test]
fn el_java_de_un_juego_agregado_a_mano_no_es_una_herramienta() {
    let ana = Nodo::nuevo("Ana");
    agregar(&ana, "C:/juegos/Cubos/cubos.exe", "Cubos");
    ana.pc
        .se_abrio("C:/juegos/Cubos/jre/bin/java.exe", 7101, false);
    ana.pc.se_abrio("C:/trabajo/jdk/bin/java.exe", 7102, false);
    abrir(&ana);
    queda(&ana, 7101, true, Motivo::Programa);
    queda(&ana, 7102, false, Motivo::Trabajo);
}

#[test]
fn ocultar_mi_ip_se_dice_como_nacio_la_sala() {
    let ana = Nodo::nuevo("Ana");
    let ajustar = |ocultar_ip| {
        let ajustes = comun::api::Ajustes {
            ocultar_ip,
            ..ana.estado().ajustes.clone()
        };
        ana.bien(Orden::Ajustar(ajustes));
    };
    let oculta = || ana.estado().sala.as_ref().unwrap().ocultando_ip;
    ajustar(true);
    abrir(&ana);
    assert!(oculta());
    ajustar(false);
    assert!(oculta(), "la sala ya nació así");
    ana.bien(Orden::Salir);
    abrir(&ana);
    assert!(!oculta());
}

/// Tres en una burbuja y solo Beto va oculto: cada quien sabe con quién va por un faro y de quién es la conexión que lo pide.
#[test]
fn se_sabe_quien_va_oculto_y_quien_no() {
    let todos = ["Ana", "Beto", "Caro"].map(Nodo::nuevo);
    let [ana, beto, caro] = &todos;
    beto.bien(Orden::Ajustar(comun::api::Ajustes {
        ocultar_ip: true,
        ..beto.estado().ajustes.clone()
    }));
    let enlace = abrir(ana);
    for n in [beto, caro] {
        n.bien(Orden::AbrirEnlace(enlace.clone()));
    }
    for (de, a, camino, oculta) in [
        (ana, beto, Camino::Puente, true),
        (caro, beto, Camino::Puente, true),
        (beto, ana, Camino::Puente, false),
        (beto, caro, Camino::Puente, false),
        (ana, caro, Camino::Directo, false),
        (caro, ana, Camino::Directo, false),
    ] {
        de.espera("saber por dónde va", |_| {
            de.miembro(a.id())
                .is_some_and(|m| m.camino == camino && m.oculta == oculta)
        });
    }
    let naci = |n: &Nodo| n.estado().sala.as_ref().unwrap().ocultando_ip;
    assert_eq!([ana, beto, caro].map(naci), [false, true, false]);
    let registro = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
    let dice = |yo: &str, suya: &str| {
        let x = format!("Puente; mi conexión, {yo}; la suya, {suya}");
        assert!(registro.contains(&x), "falta «{x}»");
    };
    dice("rápida", "oculta");
    dice("oculta", "rápida");
}
