//! Lo que se quita de esta PC al salir de la burbuja, y en qué orden.
use super::*;
use adaptador::Fallo;
use comun::api::Camino;
use std::sync::mpsc;

/// Cuando se vaya la tarjeta dirá a qué hora fue, y si para entonces el cable ya se había cerrado.
fn al_irse_la_tarjeta(n: &Nodo) -> mpsc::Receiver<(Instant, bool)> {
    assert!(!n.puertos_del_cable().is_empty(), "hay cable");
    let (cerrado, (dice, oye)) = (n.cable_cerrado.clone(), mpsc::channel());
    n.pc.al_irse(move || {
        let _ = dice.send((Instant::now(), cerrado.load(Ordering::Relaxed)));
    });
    oye
}
fn abierta(e: &Estado) -> bool {
    e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
}

#[test]
fn la_tarjeta_se_quita_despues_del_cable() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    sala_de(&[&ana, &beto, &caro]);
    // Una sale, a otra se le acaba la sala, y otra cierra el programa.
    let se_va = |n: &Nodo, como: &dyn Fn()| {
        let oye = al_irse_la_tarjeta(n);
        let desde = Instant::now();
        como();
        let (hora, sin_cable) = oye.recv_timeout(PACIENCIA).unwrap();
        println!("{} tardó {:?}", n.nombre(), hora - desde);
        assert!(sin_cable, "{}: el cable seguía abierto", n.nombre());
    };
    se_va(&caro, &|| ana.bien(Orden::Sacar(caro.id())));
    se_va(&beto, &|| beto.bien(Orden::Salir));
    se_va(&ana, &|| ana.apagar());
}

/// Con un amigo caído se le está llamando, y la red tarda unos 3 s en cerrar una llamada que nadie contesta.
#[test]
fn con_alguien_caido_la_tarjeta_tambien_espera_al_cable() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    sala_de(&[&ana, &beto]);
    beto.matar();
    // Sin esperar los 20 s que tarda la red en dar el enlace por muerto.
    ana.cortar_enlaces();
    ana.espera("sin enlace con Beto", |_| {
        let m = ana.miembro(beto.id());
        m.is_some_and(|m| m.camino == Camino::Perdido && m.ms.is_none())
    });
    thread::sleep(Duration::from_millis(300));
    let oye = al_irse_la_tarjeta(&ana);
    let desde = Instant::now();
    ana.bien(Orden::Salir);
    let (hora, sin_cable) = oye.recv_timeout(PACIENCIA).unwrap();
    let tardo = hora - desde;
    println!("tardó {tardo:?}");
    assert!(sin_cable, "a los {tardo:?} el cable seguía abierto");
    let llamando = tardo > Duration::from_millis(1500);
    assert!(llamando, "no había llamada que cerrar: {tardo:?}");
}

#[test]
fn un_cable_atorado_no_se_queda_con_la_tarjeta() {
    let ana = Nodo::con("Ana", |o| o.cable_se_atora = Duration::from_secs(8));
    abrir(&ana);
    ana.espera("abierta", abierta);
    let oye = al_irse_la_tarjeta(&ana);
    let desde = Instant::now();
    ana.bien(Orden::Salir);
    let (hora, sin_cable) = oye.recv_timeout(PACIENCIA).unwrap();
    assert!(!sin_cable, "seguía atorado");
    let tardo = hora - desde;
    let plazo = Duration::from_millis(3400)..Duration::from_millis(4500);
    assert!(plazo.contains(&tardo), "{tardo:?}");
    ana.bien(Orden::AbrirSala);
    ana.espera("otra burbuja", abierta);
}

/// En Linux es uno solo para todas las tarjetas, y la burbuja siguiente lo necesita en cuanto tenga la suya: sin él, «Probar la red» falla.
#[test]
fn el_puerto_del_saludo_se_suelta_antes_que_la_tarjeta() {
    let ana = Nodo::con("Ana", |o| o.cable_se_atora = Duration::from_millis(1500));
    abrir(&ana);
    ana.espera("abierta", abierta);
    ana.espera("oír", |_| ana.pc.oye_saludos());
    let (pc, (dice, oye)) = (ana.pc.clone(), mpsc::channel());
    ana.pc.al_irse(move || {
        let _ = dice.send(pc.oye_saludos());
    });
    ana.bien(Orden::Salir);
    let ocupado = oye.recv_timeout(PACIENCIA).unwrap();
    assert!(!ocupado, "seguía ocupado");
}

#[test]
fn la_tarjeta_que_llega_tarde_tambien_espera_al_cable() {
    let ana = Nodo::con("Ana", |o| o.cable_se_atora = Duration::from_millis(900));
    ana.pc.fallara(Fallo::PermisoNegado);
    abrir(&ana);
    let oye = al_irse_la_tarjeta(&ana);
    ana.pc.permiso_tarda(Duration::from_millis(300));
    ana.bien(Orden::ReintentarTarjeta);
    thread::sleep(Duration::from_millis(100));
    ana.bien(Orden::Salir);
    let (_, sin_cable) = oye.recv_timeout(PACIENCIA).unwrap();
    assert!(sin_cable, "el cable seguía abierto");
}

/// Salir en cuanto se ve la tarjeta, con el cable todavía abriéndose.
#[test]
fn el_cable_que_se_esta_abriendo_tambien_cuenta() {
    let tarda = Duration::from_millis(700);
    let ana = Nodo::con("Ana", |o| o.cable_tarda = tarda);
    ana.bien(Orden::AbrirSala);
    ana.espera("la tarjeta", |_| !ana.pc.pedidas().is_empty());
    thread::sleep(Duration::from_millis(100));
    let (dice, oye) = mpsc::channel();
    ana.pc.al_irse(move || {
        let _ = dice.send(Instant::now());
    });
    let desde = Instant::now();
    ana.bien(Orden::Salir);
    let tardo = oye.recv_timeout(PACIENCIA).unwrap() - desde;
    assert!(tardo > tarda / 2, "{tardo:?}");
    assert!(ana.puertos_del_cable().is_empty());
}

#[test]
fn si_murio_el_ayudante_al_salir_se_ofrece_quitar_lo_que_dejo() {
    let ana = Nodo::nuevo("Ana");
    ana.bien(Orden::AbrirSala);
    ana.espera("abierta", abierta);
    ana.pc.con_restos();
    ana.pc.programas().matar();
    let sin_tarjeta = |e: &Estado| e.sala.as_ref().is_some_and(|s| s.fase == Fase::SinTarjeta);
    ana.espera("sin tarjeta", sin_tarjeta);
    ana.bien(Orden::Salir);
    ana.espera("ofrecer quitarlos", |e| e.sala.is_none() && e.restos);

    // Otra burbuja enseguida abre como siempre, y los quita ella.
    ana.bien(Orden::AbrirSala);
    ana.espera("abierta", |e| abierta(e) && !e.restos);
}

/// La sala termina con el permiso a la vista, y la persona dice que no.
#[test]
fn si_la_sala_termina_reintentando_tambien_se_ofrece() {
    let ana = Nodo::nuevo("Ana");
    ana.pc.fallara(Fallo::PermisoNegado);
    ana.bien(Orden::AbrirSala);
    ana.espera("que dijo que no", |e| e.problema.is_some());
    ana.pc.con_restos();
    ana.pc.fallara(Fallo::PermisoNegado);
    ana.pc.permiso_tarda(Duration::from_millis(500));
    ana.bien(Orden::ReintentarTarjeta);
    let permiso = |_: &Estado| ana.fase() == Some(Fase::Permiso);
    ana.espera("el permiso a la vista", permiso);
    ana.bien(Orden::Salir);
    ana.espera("ofrecer quitarlos", |e| e.sala.is_none() && e.restos);
}

#[test]
fn si_no_quedo_nada_no_se_ofrece() {
    let ana = Nodo::nuevo("Ana");
    ana.pc.fallara(Fallo::PermisoNegado);
    ana.bien(Orden::AbrirSala);
    ana.espera("que dijo que no", |e| e.problema.is_some());
    ana.bien(Orden::Salir);
    thread::sleep(Duration::from_millis(500));
    assert!(!ana.estado().restos);
}
