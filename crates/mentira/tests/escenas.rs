//! Las escenas y los guiones, vistos como los ve la pantalla: solo por el contrato `Motor` y el reloj.
mod ayudas;

use ayudas::{coherente, escena, fase, hacer, ms};
use comun::api::{Camino, Codigo, Entrada, Estado, Fase, Motivo, Motor, Orden, Presencia, Suceso};
use mentira::{ESCENAS, GUIONES, Mentira};
use std::{
    collections::HashSet,
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

#[test]
fn todas_las_escenas_se_montan_y_son_coherentes() {
    for nombre in ESCENAS {
        let m = escena(nombre);
        assert!(m.estado().version > 0);
        coherente(&m.estado());
        for _ in 0..200 {
            m.avanzar(ms(100));
            coherente(&m.estado());
        }
    }
    assert!(Mentira::escena("no-existe").is_none());
    assert!(!Mentira::nueva().poner_escena(""));
    assert_eq!(*Mentira::nueva().estado(), *escena("casa").estado());
}

#[test]
fn cada_escena_trae_lo_que_promete() {
    let e = escena("nacer").estado();
    assert!(
        !e.yo.nacido && e.yo.nombre.is_empty() && e.amigos.is_empty() && !e.ajustes.leyo_confianza
    );
    assert!(escena("casa-sola").estado().amigos.is_empty());

    let e = escena("casa").estado();
    assert_eq!(
        e.amigos
            .iter()
            .map(|a| a.nombre.as_str())
            .collect::<Vec<_>>(),
        ["Marisol", "Diego", "Valentina", "Bruno", "Inés"]
    );
    let cuantos = |f: fn(&Presencia) -> bool| e.amigos.iter().filter(|a| f(&a.presencia)).count();
    assert_eq!(cuantos(|p| *p == Presencia::Despierto), 2);
    assert_eq!(cuantos(|p| matches!(p, Presencia::Anfitrion { .. })), 1);
    assert_eq!(cuantos(|p| *p == Presencia::Dormido), 2);
    assert!(e.sala.is_none());

    for (nombre, suceso) in [
        ("solicitud", "SolicitudDe"),
        ("invitacion", "InvitacionDe"),
        ("tocan", "Toco"),
    ] {
        let m = escena(nombre);
        let sucesos = m.sucesos();
        assert!(
            sucesos.len() == 1 && format!("{sucesos:?}").starts_with(&format!("[{suceso}(")),
            "{nombre}: {sucesos:?}"
        );
        assert!(m.sucesos().is_empty(), "cada suceso se entrega una vez");
    }
    assert_eq!(escena("solicitud").estado().solicitudes.len(), 1);
    assert_eq!(escena("invitacion").estado().invitaciones.len(), 1);

    assert_eq!(fase(&escena("preparando")), Some(Fase::Preparando));
    assert_eq!(fase(&escena("permiso")), Some(Fase::Permiso));
    let sola = escena("sala-sola").estado().sala.clone().unwrap();
    assert!(
        sola.gente.is_empty()
            && sola.enlace.is_some()
            && sola.mi_ip == Some(Ipv4Addr::new(192, 168, 77, 1))
    );

    let sala = escena("sala").estado().sala.clone().unwrap();
    assert_eq!(sala.gente.len(), 3, "cuatro contando conmigo");
    assert_eq!(
        sala.gente
            .iter()
            .filter(|g| g.camino == Camino::Puente)
            .count(),
        1
    );
    let pings: HashSet<u32> = sala.gente.iter().filter_map(|g| g.ms).collect();
    assert_eq!(pings.len(), 3);

    assert_eq!(
        escena("tocan")
            .estado()
            .sala
            .as_ref()
            .unwrap()
            .tocando
            .len(),
        1
    );

    let s = escena("juego").estado().sala.clone().unwrap();
    let juego = s.juego.unwrap();
    assert!(juego.nombre == "Cometa" && juego.mio.is_some() && !juego.en_marcha);
    assert_eq!(s.gente.iter().filter(|g| g.listo).count(), 2);

    let s = escena("jugando").estado().sala.clone().unwrap();
    assert!(s.juego.unwrap().abierto && s.gente.iter().all(|g| g.jugando));

    let e = escena("sin-tarjeta").estado();
    assert_eq!(e.sala.as_ref().unwrap().fase, Fase::SinTarjeta);
    assert_eq!(e.sala.as_ref().unwrap().mi_ip, None);
    assert_eq!(e.problema.as_ref().unwrap().codigo, Codigo::PermisoNegado);

    let s = escena("reconectando").estado().sala.clone().unwrap();
    assert!(
        s.fase == Fase::Reconectando
            && !s.soy_anfitrion
            // Solo se perdió quien la abrió.
            && s.gente.len() > 1
            && s.gente
                .iter()
                .all(|g| (g.camino == Camino::Perdido) == g.anfitrion)
    );
    let s = escena("perdido").estado().sala.clone().unwrap();
    let perdidos = s.gente.iter().filter(|g| g.camino == Camino::Perdido);
    assert!(s.soy_anfitrion && s.fase == Fase::Abierta && perdidos.count() == 1);

    let escudo = escena("escudo").estado().sala.clone().unwrap().escudo;
    assert!(
        escudo.puertas.iter().filter(|p| p.abierta).count() >= 2
            && escudo.puertas.iter().any(|p| !p.abierta)
            && escudo
                .puertas
                .iter()
                .any(|p| p.motivo == Motivo::Antes && !p.abierta)
    );
    assert!(!escudo.bloqueados_por_windows.is_empty());
    // Es lo que se enseña en las fotos y en el video: calma, no asusta.
    assert!((1..=2).contains(&escudo.detenidos));
    let programa = |p: &comun::api::Puerta| p.programa.chars().any(char::is_uppercase);
    assert!(escudo.puertas.iter().all(programa), "{:?}", escudo.puertas);
}

#[test]
fn las_escenas_de_entrar_a_la_partida() {
    let sala = |nombre| {
        let e = escena(nombre).estado();
        let s = e.sala.clone().unwrap();
        let c = s.capsula.clone().unwrap();
        let instalada = e.capsulas.iter().any(|x| x.id == c.id);
        let j = s.juego.unwrap();
        assert!(!s.soy_anfitrion && j.en_marcha && j.mio.is_some() && !j.abierto);
        assert!(!c.pasos.is_empty());
        (c.entrada, instalada)
    };
    assert_eq!(sala("entrar-directo"), (Entrada::Directa, true));
    assert_eq!(sala("falta-capsula"), (Entrada::FaltaCapsula, false));
    // Quien crea la partida nunca «entra».
    let m = escena("sala");
    hacer(
        &m,
        Orden::UsarCapsula {
            id: "isla-de-cubos".into(),
            programa: None,
        },
    );
    let capsula = m.estado().sala.as_ref().unwrap().capsula.clone().unwrap();
    assert_eq!(capsula.entrada, Entrada::PorPasos);
}

#[test]
fn las_escenas_sin_nombre_dejan_como_distinguirlos() {
    let e = escena("sin-nombre").estado();
    let sin: Vec<_> = e.amigos.iter().filter(|a| a.nombre.is_empty()).collect();
    let numeros: HashSet<&str> = sin.iter().map(|a| a.numero.as_str()).collect();
    assert!(sin.len() == 3 && numeros.len() == 3 && numeros.contains(""));
    assert!(e.solicitudes[0].nombre.is_empty() && !e.solicitudes[0].numero.is_empty());
    let s = escena("sala-sin-nombre").estado().sala.clone().unwrap();
    assert!(s.nombre_anfitrion.is_empty());
    assert!(s.gente.len() == 2 && s.gente.iter().all(|g| g.nombre.is_empty()));
}

#[test]
fn el_cometa_solo_sale_donde_se_pide() {
    for nombre in ESCENAS {
        let tiene = escena(nombre)
            .estado()
            .juegos
            .iter()
            .any(|j| j.nombre == "Cometa");
        assert_eq!(
            tiene,
            matches!(nombre, "juego" | "jugando" | "sala-llena"),
            "{nombre}"
        );
    }
}

#[test]
fn los_pings_respiran_sin_dispararse() {
    let m = escena("sala");
    let mut vistos = vec![HashSet::new(); 3];
    for _ in 0..100 {
        m.avanzar(ms(250));
        for (i, g) in m.estado().sala.as_ref().unwrap().gente.iter().enumerate() {
            vistos[i].insert(g.ms.unwrap());
        }
    }
    for (v, base) in vistos.iter().zip([9u32, 42, 128]) {
        assert!(v.len() > 1, "el ping no se mueve");
        assert!(
            v.iter().all(|x| x.abs_diff(base) <= base / 8 + 1),
            "{base}: {v:?}"
        );
    }
}

/// Corre los cuatro guiones seguidos a saltos de `paso` y apunta lo que se vio cada segundo.
fn pelicula(paso: u64) -> (Vec<Estado>, Vec<Suceso>) {
    let m = escena("casa");
    let mut dura = Duration::ZERO;
    for g in GUIONES {
        dura = m.guion(g).unwrap();
    }
    let (mut fotos, mut sucesos) = (Vec::new(), Vec::new());
    for t in (paso..=dura.as_millis() as u64 + 1_000).step_by(paso as usize) {
        m.avanzar(ms(paso));
        coherente(&m.estado());
        sucesos.extend(m.sucesos());
        if t % 1_000 == 0 {
            let mut foto = (*m.estado()).clone();
            foto.version = 0;
            fotos.push(foto);
        }
    }
    (fotos, sucesos)
}

#[test]
fn los_guiones_salen_identicos_a_cualquier_ritmo() {
    let fino = pelicula(1);
    assert_eq!(fino, pelicula(20));
    assert_eq!(fino, pelicula(500));
}

#[test]
fn los_guiones_encadenados_cuentan_la_historia() {
    let m = escena("casa");
    assert_eq!(m.guion("no-existe"), None);
    let primero = m.guion("abrir-sala").unwrap();
    let dos = m.guion("invitar").unwrap();
    assert!(dos > primero, "el segundo va después del primero");
    m.guion("entra-gente").unwrap();
    let total = m.guion("a-jugar").unwrap();
    m.avanzar(total);
    let e = m.estado();
    let s = e.sala.as_ref().unwrap();
    assert_eq!(
        s.gente
            .iter()
            .map(|g| g.nombre.as_str())
            .collect::<Vec<_>>(),
        ["Marisol", "Diego", "Inés"]
    );
    assert!(
        s.gente
            .iter()
            .all(|g| g.listo && g.jugando && g.con_tarjeta)
    );
    let juego = s.juego.as_ref().unwrap();
    assert!(juego.nombre == "Carrera Lunar" && juego.en_marcha && juego.abierto);
    let sucesos = m.sucesos();
    let pos = |f: fn(&Suceso) -> bool| {
        sucesos
            .iter()
            .position(f)
            .unwrap_or_else(|| panic!("falta un suceso: {sucesos:?}"))
    };
    assert!(pos(|s| matches!(s, Suceso::Entro(_))) < pos(|s| matches!(s, Suceso::Toco(_))));
    assert!(pos(|s| matches!(s, Suceso::Toco(_))) < pos(|s| matches!(s, Suceso::AJugar)));
    assert_eq!(
        sucesos
            .iter()
            .filter(|s| matches!(s, Suceso::Entro(_)))
            .count(),
        3
    );
    assert_eq!(
        sucesos
            .iter()
            .filter(|s| matches!(s, Suceso::Dijo { .. }))
            .count(),
        2
    );
}

#[test]
fn avisa_cuando_algo_cambia_y_solo_entonces() {
    let m = Arc::new(escena("casa"));
    let avisos = Arc::new(AtomicUsize::new(0));
    let (debil, cuenta) = (Arc::downgrade(&m), avisos.clone());
    m.al_cambiar(Arc::new(move || {
        // Pedir el estado desde el aviso no puede trabarse.
        debil.upgrade().inspect(|m| drop(m.estado()));
        cuenta.fetch_add(1, Ordering::SeqCst);
    }));
    m.avanzar(ms(5_000));
    assert_eq!(avisos.load(Ordering::SeqCst), 0);
    let version = m.estado().version;
    hacer(&m, Orden::AbrirSala);
    assert_eq!(avisos.load(Ordering::SeqCst), 1);
    assert!(m.estado().version > version);
    hacer(&m, Orden::AbrirSala);
    assert_eq!(avisos.load(Ordering::SeqCst), 1);
    assert!(m.poner_escena("sala"));
    assert_eq!(m.ahora(), Duration::ZERO);
    assert_eq!(avisos.load(Ordering::SeqCst), 2);
}
