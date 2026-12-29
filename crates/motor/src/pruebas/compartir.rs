//! Compartir la cápsula de la burbuja: como una invitación, y sin que nada entre en una PC antes de que su dueño diga que sí.
use super::{
    alojar::{RARO, con_raro, listos},
    directo::{capsula, espera_entrada, instalar, ip, jugar, receta},
    intruso::{Intruso, SalaFalsa, manda_en_sala},
    presencia::{UN_RATO, entra_beto, llega, llegan},
    *,
};
use crate::mensajes::{Alojar, CapsulaContada, FichaJuego, MsjSala, OfertaContada, TOPE_CAPSULA};
use ::capsulas::Paquete;
use comun::api::{
    Capsula, ClaseCapsula, Codigo, Entrada, Oferta, ParaJuego, Problema, Reparto, Respuesta,
};
use red::Enlace;

const ENTRA: &str = "[\"+entra\", \"{host_ip}\"]";

fn oferta(n: &Nodo) -> Option<Oferta> {
    n.estado().sala.as_ref()?.oferta.clone()
}
fn reparto(n: &Nodo) -> Option<Reparto> {
    capsula(n)?.reparto
}
fn la_tienen(n: &Nodo, quienes: &[&Nodo]) {
    let ids: HashSet<Id> = quienes.iter().map(|q| q.id()).collect();
    n.espera("quién la tiene", |_| {
        reparto(n).is_some_and(|r| r.tienen.iter().copied().collect::<HashSet<_>>() == ids)
    });
}
fn preguntas(n: &Nodo) -> usize {
    n.hubo(|s| matches!(s, Suceso::Comparte(_)))
}
/// Cuál tiene instalada, según la pantalla y según el disco.
fn instalada(n: &Nodo, id: &str) -> Option<String> {
    let e = n.estado();
    let c = e.capsulas.iter().find(|c| c.id == id);
    let archivo = n
        .carpeta
        .ruta()
        .join("capsulas")
        .join(format!("{id}.burbuja"));
    assert_eq!(c.is_some(), archivo.exists());
    c.map(|c| c.version.clone())
}
#[track_caller]
fn mirar(n: &Nodo) -> (Capsula, bool) {
    let Respuesta::Capsula {
        capsula,
        ya_la_tengo,
        ..
    } = n.pedir(Orden::MirarOferta).unwrap()
    else {
        panic!()
    };
    (capsula, ya_la_tengo)
}
fn llego(n: &Nodo, version: &str) -> Oferta {
    n.hasta("la oferta", |_| oferta(n).filter(|o| o.version == version))
}

#[test]
fn se_comparte_con_todos_a_la_vez() {
    let nodos = ["Ana", "Beto", "Caro", "Dani"].map(con_raro);
    let [ana, beto, caro, dani] = &nodos;
    for n in [ana, dani] {
        instalar(n, "1.0.0", ENTRA);
    }
    let enlace = listos(&nodos.each_ref());
    // Trae una versión que no la puede recibir.
    let x = Intruso::nuevo();
    let vieja = x.entrar(ana, &enlace);
    let antes = Reparto {
        tienen: vec![dani.id()],
        ofrecida: false,
        no_pueden: vec![x.id()],
    };
    ana.espera("quién puede", |_| reparto(ana).as_ref() == Some(&antes));
    for n in [beto, caro, dani] {
        assert_eq!((oferta(n), reparto(n)), (None, None));
        let no = n.pedir(Orden::CompartirCapsula).unwrap_err();
        assert_eq!(no.codigo, Codigo::Interno);
    }

    ana.bien(Orden::CompartirCapsula);
    assert!(reparto(ana).unwrap().ofrecida);
    for n in [beto, caro] {
        let suya = Oferta {
            de: ana.id(),
            id: "raro".into(),
            nombre: "Raro".into(),
            version: "1.0.0".into(),
            tengo_otra: false,
            apartada: false,
        };
        assert_eq!(llego(n, "1.0.0"), suya);
        n.suceso("que se comparte", |s| *s == Suceso::Comparte(ana.id()));
    }

    // Verla no la instala ni cambia nada.
    let no = beto.pedir(Orden::InstalarOferta).unwrap_err();
    assert_eq!(no.codigo, Codigo::Interno, "sin haberla visto");
    let (c, ya) = mirar(beto);
    assert_eq!(
        (c.id.as_str(), c.version.as_str(), ya),
        ("raro", "1.0.0", false)
    );
    assert_eq!(instalada(beto, "raro"), None);
    espera_entrada(beto, Entrada::FaltaCapsula);
    beto.bien(Orden::InstalarOferta);
    assert_eq!(oferta(beto), None);
    assert_eq!(instalada(beto, "raro").as_deref(), Some("1.0.0"));
    espera_entrada(beto, Entrada::Directa);
    la_tienen(ana, &[beto, dani]);

    // «Ahora no» no vuelve a preguntar, y queda a mano.
    caro.bien(Orden::RechazarOferta);
    assert!(oferta(caro).unwrap().apartada);
    ana.bien(Orden::CompartirCapsula);
    caro.cortar_enlaces();
    thread::sleep(Duration::from_millis(1500));
    assert!(oferta(caro).unwrap().apartada);
    assert_eq!([beto, caro, dani].map(preguntas), [1, 1, 0]);
    mirar(caro);
    caro.bien(Orden::InstalarOferta);
    la_tienen(ana, &[beto, caro, dani]);
    let ofrecidas = llega(&vieja.enlace, UN_RATO, |m| {
        matches!(m, MsjSala::Ofrece(_)).then_some(())
    });
    assert!(ofrecidas.is_empty(), "a esa no se le ofrece");
}

/// La 0.1.3 no sabe leer una cápsula que pide el piloto: se dice que no puede, y no se le ofrece algo que le va a fallar.
#[test]
fn la_del_piloto_no_se_ofrece_a_una_burbuja_de_antes() {
    let nodos = ["Ana", "Beto"].map(Nodo::nuevo);
    let [ana, beto] = &nodos;
    for n in &nodos {
        n.bien(Orden::AgregarJuego {
            programa: "C:/Dolphin/Dolphin.exe".into(),
            nombre: Some("Dolphin".into()),
            linea: None,
        });
    }
    ana.instalar(&Path::new(SALUDO).with_file_name("gamecube-dolphin"));
    let enlace = sala_de(&[ana, beto]);
    let suyo = ana.estado().juegos[0].id.clone();
    ana.bien(Orden::ElegirJuego(suyo));
    let x = Intruso::nuevo();
    let vieja = x.entrar(ana, &enlace);
    // Sabe que cualquiera aloja, como la 0.1.3, y no cuenta nada de su emulador.
    manda_en_sala(&vieja.enlace, &MsjSala::Alojo(Alojar::No));
    ana.espera("quién no puede", |_| {
        reparto(ana).is_some_and(|r| r.no_pueden == [x.id()])
    });
    ana.bien(Orden::CompartirCapsula);
    llego(beto, "0.3.0");
    let ofrecidas = llega(&vieja.enlace, UN_RATO, |m| {
        matches!(m, MsjSala::Ofrece(_)).then_some(())
    });
    assert!(ofrecidas.is_empty());
}

#[test]
fn quien_la_quita_ya_no_cuenta_como_que_la_tiene() {
    let nodos = ["Ana", "Beto"].map(con_raro);
    let [ana, beto] = &nodos;
    for n in &nodos {
        instalar(n, "1.0.0", ENTRA);
    }
    listos(&nodos.each_ref());
    la_tienen(ana, &[beto]);
    beto.bien(Orden::QuitarCapsula("raro".into()));
    la_tienen(ana, &[]);
    instalar(beto, "1.0.0", ENTRA);
    la_tienen(ana, &[beto]);
}

#[test]
fn quien_entra_despues_tambien_la_recibe() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let puertos = "[network]\nports = [\"udp/7000\"]\n";
    ana.instalar(receta("1.0.0", ENTRA, puertos).ruta());
    let enlace = abrir(&ana);
    ana.bien(Orden::ElegirJuego(RARO.into()));
    ana.bien(Orden::CompartirCapsula);
    beto.bien(Orden::AbrirEnlace(enlace));
    juntos(&[&ana, &beto]);
    llego(&beto, "1.0.0");

    // La pide justo cuando se le corta: le llega al volver, sin otro aviso.
    let sin_camino = |vetado: bool| {
        for (a, b) in [(&ana, &beto), (&beto, &ana)] {
            let mut v = a.sin_enlace_con.lock().unwrap();
            v.clear();
            v.extend(vetado.then(|| b.id()));
        }
    };
    sin_camino(true);
    beto.cortar_enlaces();
    beto.espera("el corte", |_| beto.fase() == Some(Fase::Reconectando));
    let pedida = beto.mandar(Orden::MirarOferta);
    thread::sleep(UN_RATO);
    sin_camino(false);
    let r = pedida.recv_timeout(PACIENCIA).unwrap().unwrap();
    assert!(matches!(r, Respuesta::Capsula { .. }));
    assert_eq!(preguntas(&beto), 1);

    // Nadie abre un puerto suyo hasta que la acepta.
    beto.pc.ya_escuchaba("C:/otro/servidor.exe", 7000, true);
    let abierta = || {
        let e = beto.estado();
        let v = &e.sala.as_ref().unwrap().escudo.puertas;
        v.iter().find(|p| p.puerto == 7000).map(|p| p.abierta)
    };
    beto.espera("ver el puerto", |_| abierta().is_some());
    thread::sleep(Duration::from_millis(1200));
    assert_eq!(abierta(), Some(false));
    beto.bien(Orden::InstalarOferta);
    beto.espera("el puerto de la partida", |_| abierta() == Some(true));

    // Si la quita, no se le vuelve a preguntar: queda a mano.
    beto.bien(Orden::QuitarCapsula("raro".into()));
    assert!(oferta(&beto).unwrap().apartada);
    assert_eq!(preguntas(&beto), 1);
}

#[test]
fn si_cambia_de_version_se_ofrece_la_nueva() {
    let nodos = ["Ana", "Beto", "Caro"].map(con_raro);
    let [ana, beto, caro] = &nodos;
    instalar(ana, "1.0.0", ENTRA);
    listos(&nodos.each_ref());
    ana.bien(Orden::CompartirCapsula);
    for n in [beto, caro] {
        llego(n, "1.0.0");
    }
    mirar(beto);
    beto.bien(Orden::InstalarOferta);
    la_tienen(ana, &[beto]);

    instalar(ana, "2.0.0", ENTRA);
    ana.bien(Orden::UsarCapsula {
        id: "raro".into(),
        programa: None,
    });
    la_tienen(ana, &[]);
    assert!(!reparto(ana).unwrap().ofrecida, "esa todavía no");
    caro.espera("que la otra ya no", |_| oferta(caro).is_none());
    ana.bien(Orden::CompartirCapsula);
    for (n, tengo_otra) in [(beto, true), (caro, false)] {
        assert_eq!(llego(n, "2.0.0").tengo_otra, tengo_otra);
        let (c, ya) = mirar(n);
        assert_eq!((c.version.as_str(), ya), ("2.0.0", false));
        n.bien(Orden::InstalarOferta);
        assert_eq!(instalada(n, "raro").as_deref(), Some("2.0.0"));
    }
    la_tienen(ana, &[beto, caro]);

    // Con una oferta sin contestar, se pasa a otra que Caro ya tenía: cuenta desde que se pone.
    instalar(ana, "3.0.0", ENTRA);
    let usar = |id: &str| {
        ana.bien(Orden::UsarCapsula {
            id: id.into(),
            programa: None,
        });
    };
    usar("raro");
    ana.bien(Orden::CompartirCapsula);
    llego(caro, "3.0.0");
    for n in [ana, caro] {
        n.instalar(con_id("a-raro").ruta());
    }
    usar("a-raro");
    la_tienen(ana, &[caro]);
    assert_eq!(oferta(caro), None);

    ana.bien(Orden::SoltarCapsula);
    let no = ana.pedir(Orden::CompartirCapsula).unwrap_err();
    assert_eq!(no.codigo, Codigo::Interno, "ya no hay ninguna");
}

#[test]
fn vale_aunque_ya_tuviera_otra_para_ese_juego() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    instalar(&ana, "1.0.0", ENTRA);
    // Va antes en su lista: es la que usaría en su propia burbuja.
    beto.instalar(con_id("a-raro").ruta());
    listos(&[&ana, &beto]);
    espera_entrada(&beto, Entrada::FaltaCapsula);
    ana.bien(Orden::CompartirCapsula);
    assert!(!llego(&beto, "1.0.0").tengo_otra);
    mirar(&beto);
    beto.bien(Orden::InstalarOferta);
    espera_entrada(&beto, Entrada::Directa);
    assert_eq!(jugar(&beto), ["+entra".to_string(), ip(&ana)]);
}

/// La que se acepta para el juego de hoy puede servir también para otros, y ahí ocupa el lugar de la que ya se usaba.
#[test]
fn al_verla_se_sabe_con_que_juegos_se_va_a_usar() {
    let n = con_raro("Beto");
    n.juegos.poner("COD4", "iw3mp.exe", Some(7940));
    n.juegos.poner("Otro", "otro.exe", None);
    n.bien(Orden::BuscarJuegos);
    let c = receta("1.0.0", ENTRA, "");
    let archivo = c.ruta().join("capsule.toml");
    let toml = std::fs::read_to_string(&archivo).unwrap();
    let con_numero = toml.replace("[game]\n", "[game]\nsteam = [7940]\n");
    std::fs::write(&archivo, con_numero).unwrap();
    let juegos = || {
        let r = n.pedir(Orden::MirarCapsula(c.ruta().into()));
        let Ok(Respuesta::Capsula { mut juegos, .. }) = r else {
            panic!("{r:?}")
        };
        juegos.sort_by(|a, b| a.juego.cmp(&b.juego));
        juegos
    };
    let para = |juego: &str, quita: Option<&str>| ParaJuego {
        juego: juego.into(),
        quita: quita.map(Into::into),
    };
    let nombre = |id: &str| {
        let e = n.estado();
        let c = e.capsulas.iter().find(|c| c.id == id);
        c.unwrap().nombre.clone()
    };
    let suya = nombre("cod4");
    assert_eq!(juegos(), [para("COD4", Some(&suya)), para("Raro", None)]);
    // Una nueva versión de la que ya tengo no le quita el lugar a nadie.
    n.bien(Orden::InstalarCapsula(c.ruta().into()));
    assert_eq!(juegos(), [para("COD4", None), para("Raro", None)]);
}

/// Beto en la burbuja de Zoe, que trae un programa cambiado y ya puso la cápsula con ese id.
fn con_zoe(id: &str) -> (Nodo, Intruso, SalaFalsa, Enlace) {
    let beto = con_raro("Beto");
    let x = Intruso::nuevo();
    let s = SalaFalsa::con_invitado(&x, &beto);
    let (enlace, ..) = entra_beto(&x, &s, &beto, &[]);
    manda_en_sala(&enlace, &MsjSala::Aloja(None));
    let juego = FichaJuego {
        nombre: "Raro".into(),
        ..FichaJuego::default()
    };
    manda_en_sala(&enlace, &MsjSala::Juego(Some(juego)));
    manda_en_sala(&enlace, &MsjSala::Capsula(Some(contada(id))));
    beto.espera("la cápsula", |_| capsula(&beto).is_some());
    (beto, x, s, enlace)
}
fn contada(id: &str) -> CapsulaContada {
    CapsulaContada {
        id: id.into(),
        nombre: "Raro".into(),
        pasos: vec![],
        grupos: vec![],
        servidor: None,
        directa: true,
    }
}
fn ficha(id: &str, huella: [u8; 32]) -> OfertaContada {
    OfertaContada {
        id: id.into(),
        nombre: "Raro".into(),
        version: "1.0.0".into(),
        huella,
        peso: 900,
    }
}
fn paquete(version: &str) -> Paquete {
    ::capsulas::leer(receta(version, ENTRA, "").ruta()).unwrap()
}
/// La misma receta con otro id.
fn con_id(id: &str) -> Carpeta {
    let c = receta("1.0.0", "[\"+otra\", \"{host_ip}\"]", "");
    let archivo = c.ruta().join("capsule.toml");
    let t = std::fs::read_to_string(&archivo).unwrap();
    std::fs::write(&archivo, t.replace("\"raro\"", &format!("{id:?}"))).unwrap();
    c
}
/// Beto pide esa, una vez.
#[track_caller]
fn pide(e: &Enlace, h: [u8; 32]) {
    llegan(e, &[h], |m| match m {
        MsjSala::DameCapsula(h) => Some(h),
        _ => None,
    });
}

#[test]
fn lo_que_llega_se_revisa_como_cualquier_archivo_ajeno() {
    let (beto, _x, _s, enlace) = con_zoe("raro");
    let dice = |m: MsjSala| manda_en_sala(&enlace, &m);
    let buena = paquete("1.0.0");
    let (h, zip) = (buena.huella(), buena.comprimir().unwrap());

    // Ni una que no es la de la burbuja, ni una que no cabe, ni bytes que nadie pidió.
    let pesada = OfertaContada {
        peso: TOPE_CAPSULA as u32 + 1,
        ..ficha("raro", h)
    };
    dice(MsjSala::Ofrece(ficha("otra", h)));
    dice(MsjSala::Ofrece(pesada));
    dice(MsjSala::Llevate(h, zip.clone()));
    thread::sleep(UN_RATO);
    assert_eq!((oferta(&beto), preguntas(&beto)), (None, 0));
    dice(MsjSala::Ofrece(ficha("raro", h)));
    llego(&beto, "1.0.0");
    dice(MsjSala::Llevate(h, zip.clone()));
    thread::sleep(UN_RATO);
    let no = beto.pedir(Orden::InstalarOferta).unwrap_err();
    assert_eq!(no.codigo, Codigo::Interno, "no la había pedido");

    let reservada = ::capsulas::leer(con_id("cod4").ruta()).unwrap();
    for mala in [
        paquete("6.6.6").comprimir().unwrap(),
        reservada.comprimir().unwrap(),
        zip[..zip.len() / 2].to_vec(),
        vec![],
        vec![7; TOPE_CAPSULA],
    ] {
        let pedida = beto.mandar(Orden::MirarOferta);
        pide(&enlace, h);
        // Con otra huella no es la respuesta.
        dice(MsjSala::Llevate([0; 32], zip.clone()));
        dice(MsjSala::Llevate(h, mala));
        let no = pedida.recv_timeout(PACIENCIA).unwrap().unwrap_err();
        assert_eq!(no.codigo, Codigo::CapsulaNoSirve, "{no:?}");
        assert!(no.dato.is_some());
        assert!(beto.pedir(Orden::InstalarOferta).is_err());
        assert_eq!(instalada(&beto, "raro"), None);
    }
    // Dos que la quieren ver a la vez la piden una sola vez.
    let pedidas = [(); 2].map(|()| beto.mandar(Orden::MirarOferta));
    pide(&enlace, h);
    dice(MsjSala::Llevate(h, zip));
    for r in pedidas {
        r.recv_timeout(PACIENCIA).unwrap().unwrap();
    }
    beto.bien(Orden::InstalarOferta);
    assert_eq!(instalada(&beto, "raro").as_deref(), Some("1.0.0"));
    llegan(&enlace, &[h], |m| match m {
        MsjSala::YaLaTengo(h) => Some(h),
        _ => None,
    });
}

#[test]
fn mil_ofertas_no_llenan_la_pantalla() {
    let (beto, _x, _s, enlace) = con_zoe("raro");
    let ultima = 1000u32;
    let huella = |i: u32| {
        let mut h = [9; 32];
        h[..4].copy_from_slice(&i.to_le_bytes());
        h
    };
    for i in 1..=ultima {
        let mut f = ficha("raro", huella(i));
        f.version = i.to_string();
        manda_en_sala(&enlace, &MsjSala::Ofrece(f));
    }
    let desde = Instant::now();
    beto.bien(Orden::Listo(true));
    assert!(desde.elapsed() < Duration::from_secs(3));
    assert!(llego(&beto, &ultima.to_string()).apartada);
    assert_eq!(preguntas(&beto), 3);
    // La última se puede ver igual, y si nadie contesta se dice.
    let no = beto.pedir(Orden::MirarOferta).unwrap_err();
    assert_eq!(
        (no.codigo, no.dato.as_deref()),
        (Codigo::NoHayCamino, Some("Zoe"))
    );

    // Una que ya viene con Burbuja la tienen todos: se dice, y no hay nada que aceptar.
    manda_en_sala(&enlace, &MsjSala::Capsula(Some(contada("cod4"))));
    manda_en_sala(&enlace, &MsjSala::Ofrece(ficha("cod4", [1; 32])));
    llegan(&enlace, &[()], |m| {
        matches!(m, MsjSala::YaLaTengo(_)).then_some(())
    });
    assert_eq!((oferta(&beto), preguntas(&beto)), (None, 3));
}

#[test]
fn al_salir_lo_que_esperaba_se_queda_con_respuesta() {
    let (beto, _x, _s, enlace) = con_zoe("raro");
    manda_en_sala(&enlace, &MsjSala::Ofrece(ficha("raro", [1; 32])));
    llego(&beto, "1.0.0");
    let esperan = [Orden::Alojar, Orden::MirarOferta].map(|o| beto.mandar(o));
    thread::sleep(UN_RATO);
    beto.bien(Orden::Salir);
    for r in esperan {
        let no = r.recv_timeout(PACIENCIA).unwrap().unwrap_err();
        assert_eq!(no.codigo, Codigo::SalaCerrada);
    }
}

#[test]
fn los_bytes_solo_van_a_quien_los_pide() {
    let ana = con_raro("Ana");
    instalar(&ana, "1.0.0", ENTRA);
    let enlace = abrir(&ana);
    ana.bien(Orden::ElegirJuego(RARO.into()));
    let x = Intruso::nuevo();
    let zoe = x.entrar(&ana, &enlace);
    let h = paquete("1.0.0").huella();
    let dice = |m: MsjSala| manda_en_sala(&zoe.enlace, &m);
    // Lo que se ofrece y lo que se manda, por su huella.
    let busca = |m| match m {
        MsjSala::Ofrece(o) => Some((o.huella, None)),
        MsjSala::Llevate(h, zip) => Some((h, Some(zip))),
        _ => None,
    };
    let oye = |espero: &[_]| llegan(&zoe.enlace, espero, busca);
    dice(MsjSala::Alojo(Alojar::No));
    dice(MsjSala::DameCapsula(h));
    oye(&[]);
    ana.bien(Orden::CompartirCapsula);
    oye(&[(h, None)]);
    dice(MsjSala::DameCapsula([1; 32]));
    oye(&[]);
    for _ in 0..50 {
        dice(MsjSala::DameCapsula(h));
    }
    let zip = paquete("1.0.0").comprimir().unwrap();
    oye(&[
        (h, Some(zip.clone())),
        (h, Some(zip.clone())),
        (h, Some(zip.clone())),
    ]);
    let beto = Nodo::nuevo("Beto");
    let suelta = beto.carpeta.ruta().join("suelta.burbuja");
    std::fs::write(&suelta, zip).unwrap();
    beto.instalar(&suelta);
    assert_eq!(instalada(&beto, "raro").as_deref(), Some("1.0.0"));
    dice(MsjSala::YaLaTengo(h));
    ana.espera("que ya la tiene", |_| {
        reparto(&ana).unwrap().tienen == [x.id()]
    });
}

#[test]
fn la_que_no_cabe_no_se_comparte_y_se_dice_por_que() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let c = receta("1.0.0", ENTRA, "");
    let mut s = 1u32;
    let ruido = [(); 300 << 10].map(|()| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (s >> 24) as u8
    });
    std::fs::write(c.ruta().join("fondo.png"), ruido).unwrap();
    ana.instalar(c.ruta());
    listos(&[&ana, &beto]);
    let no = ana.pedir(Orden::CompartirCapsula).unwrap_err();
    assert_eq!(no, Problema::nuevo(Codigo::CapsulaPesada));
    assert!(!reparto(&ana).unwrap().ofrecida);
    thread::sleep(UN_RATO);
    assert_eq!(oferta(&beto), None);
}

/// A quien la recibe, Burbuja le pide elegir su propio archivo y decir que sí a su propia orden.
#[test]
fn una_que_enciende_un_programa_no_enciende_nada_al_recibirla() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let c = Carpeta::nueva("capsula");
    let programa = ejemplo();
    let archivo = programa.file_name().unwrap().to_str().unwrap();
    let toml = format!(
        "format = 1\nid = \"mio\"\nname = \"Mio\"\nauthor = \"yo\"\nversion = \"1.0.0\"\nlicense = \"MIT\"\n\
         kind = \"program\"\n[summary]\nes = \"Prueba\"\nen = \"Test\"\n\
         [program]\nfiles = [\"{archivo}\"]\nargs = [\"no\", \"sirve\"]\n\
         [program.name]\nes = \"El servidor\"\nen = \"The server\"\n"
    );
    std::fs::write(c.ruta().join("capsule.toml"), toml).unwrap();
    ana.instalar(c.ruta());
    sala_de(&[&ana, &beto]);
    let usar = |programa| Orden::UsarCapsula {
        id: "mio".into(),
        programa,
    };
    ana.bien(usar(Some(programa.clone())));
    ana.bien(Orden::CompartirCapsula);
    llego(&beto, "1.0.0");
    let (c, _) = mirar(&beto);
    assert_eq!((c.clase, &c.programa), (ClaseCapsula::Programa, &None));
    beto.bien(Orden::InstalarOferta);
    assert_eq!(instalada(&beto, "mio").as_deref(), Some("1.0.0"));
    assert!(beto.estado().capsulas.iter().all(|c| c.programa.is_none()));
    beto.bien(Orden::Salir);
    abrir(&beto);
    let no = beto.pedir(usar(None)).unwrap_err();
    assert_eq!(no.codigo, Codigo::CapsulaNoSirve, "falta elegir su archivo");
}
