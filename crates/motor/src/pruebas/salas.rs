use super::*;
use comun::api::{Codigo, Conexion};

fn problema(n: &Nodo) -> Codigo {
    n.hasta("un problema", |e| e.problema.as_ref().map(|p| p.codigo))
}

#[test]
fn invitar_tocar_y_dejar_pasar_o_no() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    amigos(&ana, &beto);
    amigos(&ana, &caro);

    // Invitar abre la burbuja si no había.
    ana.bien(Orden::Invitar(beto.id()));
    beto.suceso("invitación", |s| *s == Suceso::InvitacionDe(ana.id()));
    beto.espera("verla", |e| {
        e.invitaciones.len() == 1 && e.invitaciones[0].nombre == "Ana"
    });
    beto.bien(Orden::RechazarInvitacion(ana.id()));
    assert!(beto.estado().invitaciones.is_empty());
    beto.espera("la presencia", |e| {
        matches!(e.amigos[0].presencia, Presencia::Anfitrion { gente: 1, .. })
    });

    // Rechazar es solo mío: puede entrar de todos modos, sin tocar.
    beto.bien(Orden::Entrar(ana.id()));
    juntos(&[&ana, &beto]);
    ana.suceso("entró", |s| *s == Suceso::Entro(beto.id()));
    assert_eq!(ana.hubo(|s| matches!(s, Suceso::Toco(_))), 0);
    let s = ana.estado().sala.clone().unwrap();
    assert!(s.invitados.is_empty() && s.soy_anfitrion && s.mi_ip.unwrap().octets()[3] == 1);
    assert_eq!(
        s.gente[0].ip,
        beto.estado().sala.as_ref().unwrap().mi_ip.unwrap()
    );
    assert!(
        ana.estado().sala.as_ref().unwrap().gente[0].con_tarjeta
            || beto.fase() == Some(Fase::Abierta)
    );

    // Caro no fue invitada: toca.
    caro.espera("verla con dos", |e| {
        matches!(e.amigos[0].presencia, Presencia::Anfitrion { gente: 2, .. })
    });
    caro.bien(Orden::Entrar(ana.id()));
    ana.suceso("toc toc", |s| *s == Suceso::Toco(caro.id()));
    assert_eq!(caro.fase(), Some(Fase::Tocando));
    assert!(caro.estado().sala.as_ref().unwrap().mi_ip.is_none());
    ana.bien(Orden::ContestarToque {
        de: caro.id(),
        pasa: false,
    });
    caro.suceso("no la dejaron", |s| {
        *s == Suceso::Revento {
            por: Some(Codigo::NoTeDejaronPasar),
        }
    });
    assert_eq!(problema(&caro), Codigo::NoTeDejaronPasar);
    assert!(caro.estado().sala.is_none());

    caro.bien(Orden::Entrar(ana.id()));
    ana.espera("tocan otra vez", |e| {
        e.sala.as_ref().unwrap().tocando.len() == 1
    });
    // Se arrepiente.
    caro.bien(Orden::Salir);
    ana.espera("se fue", |e| e.sala.as_ref().unwrap().tocando.is_empty());
    caro.bien(Orden::Entrar(ana.id()));
    ana.espera("y otra", |e| e.sala.as_ref().unwrap().tocando.len() == 1);
    ana.bien(Orden::ContestarToque {
        de: caro.id(),
        pasa: true,
    });
    juntos(&[&ana, &beto, &caro]);

    // Dichos: a todos una vez, y con el nombre de quien es.
    beto.bien(Orden::Decir("  hola\u{7} a todos ".into()));
    for n in [&ana, &beto, &caro] {
        let suyo = |s: &Suceso| {
            *s == Suceso::Dijo {
                de: beto.id(),
                texto: "hola a todos".into(),
            }
        };
        n.suceso("el dicho", suyo);
        assert_eq!(n.hubo(suyo), 1);
    }
    // Probar la red, por el mismo camino que un juego.
    let r = caro.pedir(Orden::ProbarRed).unwrap();
    let comun::api::Respuesta::Oyeron(mut v) = r else {
        panic!("{r:?}")
    };
    let mut todos = vec![ana.id(), beto.id()];
    v.sort();
    todos.sort();
    assert_eq!(v, todos);

    // Salir y cerrar.
    beto.bien(Orden::Salir);
    ana.suceso("salió", |s| *s == Suceso::Salio(beto.id()));
    caro.suceso("salió", |s| *s == Suceso::Salio(beto.id()));
    juntos(&[&ana, &caro]);
    ana.bien(Orden::Salir);
    caro.suceso("reventó", |s| {
        *s == Suceso::Revento {
            por: Some(Codigo::SalaCerrada),
        }
    });
    caro.espera("en casa", |e| {
        matches!(e.amigos[0].presencia, Presencia::Despierto)
    });
}

#[test]
fn enlace_sin_ser_amigos_y_enlace_viejo() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    let viejo = sala_de(&[&ana, &beto]);
    assert!(ana.estado().amigos.is_empty());
    assert_eq!(beto.estado().sala.as_ref().unwrap().nombre_anfitrion, "Ana");
    ana.bien(Orden::RenovarEnlace);
    let nuevo = ana.estado().sala.as_ref().unwrap().enlace.clone().unwrap();
    assert_ne!(viejo, nuevo);
    caro.bien(Orden::AbrirEnlace(viejo));
    assert_eq!(problema(&caro), Codigo::EnlaceNoSirve);
    assert!(caro.estado().sala.is_none());
    caro.bien(Orden::AbrirEnlace(nuevo.clone()));
    juntos(&[&ana, &beto, &caro]);
    ana.bien(Orden::Salir);
    beto.espera("fuera", |e| e.sala.is_none());
    // La sala de ese enlace ya no existe. Quien no es su amigo no sabe si fue eso o el enlace.
    beto.bien(Orden::AbrirEnlace(nuevo));
    assert_eq!(problema(&beto), Codigo::EnlaceNoSirve);
}

#[test]
fn sacar_a_alguien() {
    let todos = ["Ana", "Beto", "Caro"].map(Nodo::nuevo);
    let [ana, beto, caro] = &todos;
    let enlace = sala_de(&[ana, beto, caro]);
    let ip = |n: &Nodo| n.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    let (ip_beto, ip_caro) = (ip(beto), ip(caro));
    // Se guarda su tarjeta, como quien sigue mandando con un programa cambiado.
    let suyos = beto.pc.programas();
    let manda = || suyos.mandar(pc::udp(ip_beto, 9, ip_caro, PUERTO_JUEGO, b"x"));
    assert!(manda());
    assert!(caro.pc.recibir(Duration::from_secs(3)).is_some());

    ana.bien(Orden::Sacar(beto.id()));
    beto.suceso("me sacaron", |s| {
        *s == Suceso::Revento {
            por: Some(Codigo::TeSacaron),
        }
    });
    juntos(&[ana, caro]);
    manda();
    assert!(
        caro.pc.recibir(Duration::from_millis(500)).is_none(),
        "sus paquetes ya no llegan a nadie"
    );
    beto.bien(Orden::AbrirEnlace(enlace));
    assert_eq!(problema(beto), Codigo::NoTeDejaronPasar);
    // Ni con el enlace nuevo; el anfitrión puede perdonarlo invitándolo, si son amigos.
    beto.bien(Orden::AbrirEnlace(
        ana.estado().sala.as_ref().unwrap().enlace.clone().unwrap(),
    ));
    beto.espera("tampoco", |e| e.sala.is_none() && e.problema.is_some());
}

#[test]
fn hasta_dieciseis() {
    let ana = Nodo::nuevo("Ana");
    let enlace = abrir(&ana);
    let gente: Vec<Nodo> = (0..16).map(|i| Nodo::nuevo(&format!("P{i}"))).collect();
    for n in &gente[..15] {
        n.bien(Orden::AbrirEnlace(enlace.clone()));
    }
    ana.espera("dieciséis", |e| e.sala.as_ref().unwrap().gente.len() == 15);
    gente[15].bien(Orden::AbrirEnlace(enlace));
    assert_eq!(problema(&gente[15]), Codigo::SalaLlena);
    assert_eq!(ana.estado().sala.as_ref().unwrap().gente.len(), 15);
    let ips: HashSet<_> = ana
        .estado()
        .sala
        .as_ref()
        .unwrap()
        .gente
        .iter()
        .map(|m| m.ip)
        .collect();
    assert_eq!(ips.len(), 15, "cada quien su dirección");
    for n in &gente[..15] {
        n.espera("ver a los quince", |e| {
            e.sala.as_ref().is_some_and(|s| s.gente.len() == 15)
        });
    }
}

#[test]
fn se_va_el_anfitrion_y_vuelve() {
    let carpeta = Arc::new(Carpeta::nueva("Beto"));
    let paciente = |o: &mut Opciones| o.tiempos.sin_anfitrion = Duration::from_secs(60);
    let ana = Nodo::nuevo("Ana");
    let beto = Nodo::en(carpeta, paciente);
    sala_de(&[&ana, &beto]);
    let antes = beto.estado().sala.as_ref().unwrap().mi_ip;
    // Se corta el camino entre los dos: el enlace se cierra y no se puede rehacer por un rato.
    ana.sin_enlace_con.lock().unwrap().insert(beto.id());
    beto.sin_enlace_con.lock().unwrap().insert(ana.id());
    beto.cortar_enlaces();
    beto.espera("reconectando", |e| {
        e.sala.as_ref().unwrap().fase == Fase::Reconectando
    });
    thread::sleep(Duration::from_secs(1));
    ana.sin_enlace_con.lock().unwrap().clear();
    beto.sin_enlace_con.lock().unwrap().clear();
    juntos(&[&ana, &beto]);
    assert_eq!(beto.fase(), Some(Fase::Abierta));
    assert_eq!(
        beto.estado().sala.as_ref().unwrap().mi_ip,
        antes,
        "con su misma dirección"
    );
    assert_eq!(beto.hubo(|s| matches!(s, Suceso::Revento { .. })), 0);
    assert_eq!(beto.pc.pedidas().len(), 1, "y sin volver a pedir permiso");
}

#[test]
fn anfitrion_que_muere_sin_despedirse() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    sala_de(&[&ana, &beto, &caro]);
    ana.matar();
    beto.espera("reconectando", |e| {
        e.sala
            .as_ref()
            .is_some_and(|s| s.fase == Fase::Reconectando)
    });
    // Mientras se le espera, los demás siguen jugando.
    let ip = |n: &Nodo| n.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    beto.pc
        .programas()
        .mandar(pc::udp(ip(&beto), 9, ip(&caro), PUERTO_JUEGO, b"sigo"));
    let (_, p) = caro
        .pc
        .recibir(Duration::from_secs(3))
        .expect("los invitados se siguen viendo");
    assert_eq!(pc::carga(&p), b"sigo");
    for n in [&beto, &caro] {
        n.suceso("se cansó de esperar", |s| {
            *s == Suceso::Revento {
                por: Some(Codigo::SalaCerrada),
            }
        });
        assert!(n.estado().sala.is_none());
    }
}

#[test]
fn permiso_negado_y_otra_vez() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    beto.pc.permiso_tarda(Duration::from_millis(400));
    beto.pc.fallara(adaptador::Fallo::PermisoNegado);
    let enlace = abrir(&ana);
    beto.bien(Orden::AbrirEnlace(enlace));
    beto.espera("la ventana de permiso", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Permiso)
    });
    beto.espera("dentro sin tarjeta", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::SinTarjeta)
    });
    assert_eq!(problema(&beto), Codigo::PermisoNegado);
    ana.espera("se nota", |e| {
        e.sala
            .as_ref()
            .unwrap()
            .gente
            .first()
            .is_some_and(|m| !m.con_tarjeta)
    });
    beto.bien(Orden::ReintentarTarjeta);
    beto.espera("abierta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::Abierta && e.problema.is_none()
    });
    ana.espera("ya", |e| e.sala.as_ref().unwrap().gente[0].con_tarjeta);

    // Se muere el ayudante a media partida.
    beto.pc.programas().matar();
    beto.espera("sin tarjeta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::SinTarjeta
    });
    assert_eq!(problema(&beto), Codigo::TarjetaFallo);
    beto.bien(Orden::ReintentarTarjeta);
    beto.espera("abierta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::Abierta
    });
}

/// Si se muere al abrirse, el aviso puede llegar antes que ella: la burbuja no se queda como abierta, y no se vuelve a preguntar sin que la
/// persona toque nada.
#[test]
fn la_tarjeta_que_se_muere_al_nacer_se_dice() {
    let ana = Nodo::nuevo("Ana");
    ana.pc.muere_al_nacer();
    ana.bien(Orden::AbrirSala);
    ana.espera("sin tarjeta", |_| ana.fase() == Some(Fase::SinTarjeta));
    assert_eq!(problema(&ana), Codigo::TarjetaFallo);
    assert_eq!(ana.pc.pedidas().len(), 1);
}

#[test]
fn redes_que_chocan() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    // El anfitrión prueba otra sin molestar a nadie.
    ana.pc.fallara(adaptador::Fallo::RedOcupada);
    let enlace = abrir(&ana);
    ana.espera("abierta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::Abierta
    });
    let v = ana.pc.pedidas();
    assert_eq!(v.len(), 2);
    assert_ne!(v[0].ip, v[1].ip);
    assert!(ana.estado().problema.is_none());
    // Quien entra no puede elegir: se le dice.
    beto.pc.ocupar((v[1].ip, 24));
    beto.bien(Orden::AbrirEnlace(enlace));
    assert_eq!(problema(&beto), Codigo::RedChoca);
    assert!(
        beto.pc.pedidas().is_empty(),
        "sin pedirle permiso para nada"
    );
    ana.espera("su lugar no estorba", |e| {
        e.sala.as_ref().unwrap().gente.is_empty()
    });
}

#[test]
fn salir_y_volver_a_abrir_seguido() {
    let ana = Nodo::nuevo("Ana");
    ana.espera("con red", |e| e.red == Conexion::Lista);
    for _ in 0..4 {
        ana.bien(Orden::AbrirSala);
        ana.bien(Orden::Salir);
    }
    ana.bien(Orden::AbrirSala);
    ana.espera("abierta", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
    assert!(ana.estado().problema.is_none());
    assert_eq!(
        ana.pedir(Orden::Sacar(ana.id())).unwrap_err().codigo,
        Codigo::Interno
    );
}
