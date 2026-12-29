//! Lo que puede intentar alguien con un programa cambiado, y por qué no le sirve.
use super::{
    intruso::{Intruso, SalaFalsa, a_tiempo, con_pase, hola, lee, manda, manda_en_sala},
    *,
};
use crate::{
    firma::Firma,
    mensajes::{Como, MsjPuerta, MsjSala, Negativa},
};
use comun::api::{Codigo, Foto, Idioma, Motivo};
use image::{ImageFormat, Rgb, RgbImage};
use red::Llave;
use std::io::Cursor;

/// Manchas al azar: una imagen que no se deja comprimir.
fn manchas(semilla: u32, lado: u32) -> RgbImage {
    let mut s = semilla;
    RgbImage::from_fn(lado, lado, |_, _| {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        Rgb([(s >> 24) as u8, (s >> 16) as u8, (s >> 8) as u8])
    })
}
fn con_foto_pesada(n: &Nodo) -> [u8; 32] {
    let archivo = n.carpeta.ruta().join("manchas.png");
    manchas(1, 300).save(&archivo).unwrap();
    n.bien(Orden::PonerFoto(archivo));
    let Foto::Imagen(h) = n.estado().yo.foto else {
        panic!("sin foto")
    };
    h
}

#[test]
fn quien_no_lee_no_detiene_la_despedida() {
    let ana = Nodo::nuevo("Ana");
    let foto = con_foto_pesada(&ana);
    let enlace = abrir(&ana);
    let (x, y) = (Intruso::nuevo(), Intruso::nuevo());
    let dentro = [x.entrar(&ana, &enlace), y.entrar(&ana, &enlace)];
    // Llenan lo que la red guarda por ellos sin leer nada, y luego la cola de mensajes, sin pasarse: así no se les corta antes.
    for _ in 0..12 {
        for d in &dentro {
            manda_en_sala(&d.enlace, &MsjSala::DameImagen(foto));
        }
        thread::sleep(Duration::from_millis(1050));
    }
    for i in 0..40 {
        let como = Como {
            listo: i % 2 == 0,
            ..Como::default()
        };
        manda_en_sala(&dentro[0].enlace, &MsjSala::Yo(como));
    }
    thread::sleep(Duration::from_millis(500));
    assert_eq!(ana.estado().sala.as_ref().unwrap().gente.len(), 2);

    // A quien se saca se le cuelga, lea o no lea.
    ana.bien(Orden::Sacar(x.id()));
    let colgado = a_tiempo(Duration::from_secs(4), dentro[0].enlace.terminado());
    assert!(colgado.is_some(), "su conexión sigue abierta");

    // Y la burbuja siguiente no espera a nadie de la anterior.
    ana.bien(Orden::Salir);
    let desde = Instant::now();
    ana.bien(Orden::AbrirSala);
    ana.espera("abierta otra vez", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
    let tardo = desde.elapsed();
    assert!(tardo < Duration::from_secs(3), "{tardo:?}");
}

#[test]
fn quien_no_lee_por_la_puerta_se_queda_sin_ella() {
    let ana = Nodo::con("Ana", |o| o.tiempos.sin_leer = Duration::from_millis(800));
    let foto = con_foto_pesada(&ana);
    let x = Intruso::nuevo();
    let h = x.hacerse_amigo(&ana);
    for _ in 0..3 {
        manda(&h, &MsjPuerta::DameImagen(foto));
    }
    // Primero las fotos, que llenan lo que la red guarda por él; luego algo que se quede haciendo cola.
    thread::sleep(Duration::from_secs(1));
    for i in 0..60 {
        ana.bien(Orden::PonerNombre(format!("Ana {i}")));
    }
    let fin = a_tiempo(Duration::from_secs(8), h.terminado());
    assert!(fin.is_some(), "la conversación sigue abierta");
}

#[test]
fn quien_dejo_de_ser_amigo_ya_no_entra() {
    let ana = Nodo::nuevo("Ana");
    let (x, y) = (Intruso::nuevo(), Intruso::nuevo());
    let hilos = [x.hacerse_amigo(&ana), y.hacerse_amigo(&ana)];
    abrir(&ana);
    for id in [x.id(), y.id()] {
        ana.bien(Orden::Invitar(id));
    }
    // El segundo ya fue admitido, y le falta decir dónde está.
    let quiero = MsjPuerta::QuieroEntrar {
        pase: None,
        vuelvo: None,
    };
    manda(&hilos[1], &quiero);
    let pasa = lee(&hilos[1], |m| match m {
        MsjPuerta::Pasa(p) => Some(*p),
        _ => None,
    });
    for id in [x.id(), y.id()] {
        ana.bien(Orden::QuitarAmigo(id));
    }
    assert!(ana.estado().sala.as_ref().unwrap().invitados.is_empty());

    let h = x.llamar(&ana);
    manda(&h, &quiero);
    let no = lee(&h, |m| match m {
        MsjPuerta::Pasa(_) => Some(None),
        MsjPuerta::NoPasa(n) => Some(Some(n)),
        _ => None,
    });
    assert_eq!(no, Some(Negativa::Cerrada));
    let h = y.llamar(&ana);
    let (_cable, senas) = y.cable();
    let firma = Firma::nueva(&y.llave, &pasa.sala, ana.id(), senas.id());
    let sala = pasa.sala;
    manda(&h, &MsjPuerta::Aqui { sala, senas, firma });
    thread::sleep(Duration::from_secs(1));
    assert!(ana.estado().sala.as_ref().unwrap().gente.is_empty());
}

/// Si el anfitrión lo sentara así, los demás no le harían caso a ninguna lista suya.
#[test]
fn sin_firmar_bien_no_se_sienta() {
    let ana = Nodo::nuevo("Ana");
    let enlace = abrir(&ana);
    let x = Intruso::nuevo();
    let h = x.llamar(&ana);
    manda(&h, &con_pase(&enlace));
    let sala = lee(&h, |m| match m {
        MsjPuerta::Pasa(p) => Some(p.sala),
        _ => None,
    });
    let (_cable, senas) = x.cable();
    let mala = Firma::nueva(&Llave::nueva(), &sala, ana.id(), senas.id());
    let buena = Firma::nueva(&x.llave, &sala, ana.id(), senas.id());
    let aqui = |firma| MsjPuerta::Aqui {
        sala,
        senas: senas.clone(),
        firma,
    };
    manda(&h, &aqui(mala));
    thread::sleep(Duration::from_millis(700));
    assert!(ana.miembro(x.id()).is_none());
    manda(&h, &aqui(buena));
    ana.espera("ahora sí", |_| ana.miembro(x.id()).is_some());
}

/// Dice que el cable de alguien más es otro suyo, antes y después de que llegue. Si se le creyera, al sacar a quien hace trampa se cortaría.
#[test]
fn nadie_se_apunta_el_cable_de_otra_persona() {
    let ana = Nodo::nuevo("Ana");
    let enlace = abrir(&ana);
    let (x, y) = (Intruso::nuevo(), Intruso::nuevo());
    let (dentro, de_y) = (x.entrar(&ana, &enlace), y.cable());
    let ajena = MsjSala::Atajo(de_y.1.id());
    let lo_dice = || {
        manda_en_sala(&dentro.enlace, &ajena);
        thread::sleep(Duration::from_millis(500));
    };
    lo_dice();
    let de_y = y.entrar_con(de_y, &ana, &enlace);
    lo_dice();
    ana.bien(Orden::Sacar(x.id()));
    let se_corto = a_tiempo(Duration::from_secs(3), de_y.enlace.terminado());
    assert!(se_corto.is_none());
}

#[test]
fn nadie_sienta_a_quien_no_vino() {
    let (beto, caro) = (Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    amigos(&beto, &caro);
    let x = Intruso::nuevo();
    let s = SalaFalsa::con_invitado(&x, &beto);
    // «Caro» con un cable del intruso. La firma, la única que puede hacer.
    let (_cable, senas) = x.cable();
    let yo = x.ficha(&x.llave, x.id(), 1, &s.clave, s.senas.clone());
    let falsa = x.ficha(&x.llave, caro.id(), 3, &s.clave, senas);
    manda(&s.hilo, &s.pasa(vec![yo.clone(), falsa.clone()]));
    let desde = Instant::now();
    while desde.elapsed() < Duration::from_millis(1500) {
        assert!(beto.miembro(caro.id()).is_none(), "Caro está en su casa");
        thread::sleep(Duration::from_millis(20));
    }

    // Con la lista verdadera sí entra; y ya dentro, tampoco se la cuelan.
    manda(&s.hilo, &s.pasa(vec![yo.clone()]));
    let suyas = lee(&s.hilo, |m| match m {
        MsjPuerta::Aqui { sala, senas, firma } => {
            assert!(firma.vale(beto.id(), &sala, x.id(), senas.id()));
            Some((senas, firma))
        }
        _ => None,
    });
    s.cable.permitir(&suyas.0);
    let enlace = MUNDO.0.block_on(s.cable.llamar(&suyas.0)).unwrap();
    let mut el = x.ficha(&x.llave, beto.id(), 2, &s.clave, suyas.0);
    el.firma = suyas.1;
    let lista = |version, gente| MsjSala::Lista(crate::mensajes::Lista { version, gente });
    manda_en_sala(&enlace, &lista(2, vec![yo.clone(), el.clone()]));
    beto.espera("dentro", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
    manda_en_sala(&enlace, &lista(3, vec![yo, el, falsa]));
    let dijo = |lugar, texto: String| MsjSala::Dijo { lugar, texto };
    manda_en_sala(&enlace, &dijo(3, "soy Caro".into()));
    // Lo que sí puede decir, con tope: 60 de golpe no llenan la pantalla.
    for i in 0..60 {
        manda_en_sala(&enlace, &dijo(1, format!("{i}")));
    }
    beto.suceso(
        "lo primero que dijo",
        |s| matches!(s, Suceso::Dijo { texto, .. } if texto == "0"),
    );
    thread::sleep(Duration::from_secs(2));
    assert!(beto.miembro(caro.id()).is_none());
    assert_eq!(
        beto.hubo(|s| matches!(s, Suceso::Dijo { de, .. } if *de == caro.id())),
        0
    );
    let dichos = beto.hubo(|s| matches!(s, Suceso::Dijo { .. }));
    assert!((8..=14).contains(&dichos), "{dichos}");
}

#[test]
fn cambiar_de_foto_sin_parar_no_llena_el_disco() {
    let ana = Nodo::nuevo("Ana");
    let x = Intruso::que_conoce(HashSet::from([ana.id()]));
    let h = x.hacerse_amigo(&ana);
    let (mut ultima, mut suyos) = (Foto::default(), ([0; 32], vec![]));
    let mut fotos = HashSet::new();
    for i in 0..15 {
        let mut v = Cursor::new(vec![]);
        let imagen = manchas(i + 7, 60);
        imagen.write_to(&mut v, ImageFormat::Png).unwrap();
        let datos = v.into_inner();
        let huella = *blake3::hash(&datos).as_bytes();
        ultima = Foto::Imagen(huella);
        manda(&h, &hola(&format!("Zoe {i}"), ultima.clone()));
        thread::sleep(Duration::from_millis(60));
        manda(&h, &MsjPuerta::Imagen(huella, datos.clone()));
        fotos.insert(ana.estado().amigos[0].foto.clone());
        suyos = (huella, datos);
    }
    // A la última le hacen caso, aunque tarde.
    let (huella, datos) = suyos;
    lee(&h, |m| {
        matches!(m, MsjPuerta::DameImagen(d) if d == huella).then_some(())
    });
    manda(&h, &MsjPuerta::Imagen(huella, datos));
    ana.espera("su última foto", |e| {
        e.amigos[0].foto == ultima && e.amigos[0].nombre == "Zoe 14"
    });
    fotos.insert(ultima.clone());
    fotos.remove(&Foto::default());
    assert!((2..=5).contains(&fotos.len()), "{}", fotos.len());
    ana.espera("tenerla", |_| ana.imagen(&ultima).is_some());
    thread::sleep(Duration::from_millis(500));
    let hay = std::fs::read_dir(ana.carpeta.ruta().join("imagenes")).unwrap();
    assert_eq!(hay.count(), 1, "solo la última");
}

#[test]
fn invitar_y_arrepentirse_no_suena_sin_parar() {
    let ana = Nodo::nuevo("Ana");
    let x = Intruso::nuevo();
    let h = x.hacerse_amigo(&ana);
    let invita = |juego: &str| MsjPuerta::TeInvito {
        juego: Some(juego.into()),
        gente: 1,
    };
    let quiero = MsjPuerta::QuieroEntrar {
        pase: None,
        vuelvo: None,
    };
    abrir(&ana);
    for _ in 0..20 {
        manda(&h, &invita("Raro"));
        manda(&h, &MsjPuerta::YaNoTeInvito);
        manda(&h, &quiero);
        manda(&h, &MsjPuerta::YaNoQuiero);
    }
    manda(&h, &invita("Cometa"));
    let de = x.id();
    ana.espera("la última", |e| {
        e.invitaciones
            .iter()
            .any(|i| i.juego.as_deref() == Some("Cometa"))
    });
    assert_eq!(ana.hubo(|s| *s == Suceso::InvitacionDe(de)), 3);
    assert_eq!(ana.hubo(|s| *s == Suceso::Toco(de)), 3);

    // «Ahora no» vale aunque la retire y la mande otra vez.
    ana.bien(Orden::RechazarInvitacion(de));
    manda(&h, &MsjPuerta::YaNoTeInvito);
    manda(&h, &invita("Cometa"));
    manda(&h, &quiero);
    ana.espera("lo que mandó después", |e| {
        e.sala.as_ref().unwrap().tocando.len() == 1
    });
    assert!(ana.estado().invitaciones.is_empty());
}

#[test]
fn a_un_desconocido_se_le_contesta_igual_con_sala_y_sin_ella() {
    let ana = Nodo::nuevo("Ana");
    let x = Intruso::nuevo();
    let inventado =
        comun::enlace::de_burbuja(&ana.id(), &[1; 16], "Ana", &Default::default(), Idioma::Es);
    let pregunta = || {
        let h = x.llamar(&ana);
        manda(&h, &con_pase(&inventado));
        lee(&h, |m| match m {
            MsjPuerta::NoPasa(n) => Some(n),
            _ => None,
        })
    };
    let sin = pregunta();
    abrir(&ana);
    assert_eq!(pregunta(), sin);
}

/// Un desconocido con llaves de sobra no deja sin lugar a quien pide amistad de verdad.
#[test]
fn las_solicitudes_caducan_y_tienen_tope() {
    let carpeta = Arc::new(Carpeta::nueva("Ana"));
    let ahora = crate::cerebro::hora();
    let vieja = |n: u8, cuando| {
        serde_json::json!({
            "de": Llave::de_bytes(&[n; 32]).id().to_string(), "nombre": format!("V{n}"), "foto": "figura:pez", "cuando": cuando,
        })
    };
    let mut recibidas = vec![vieja(100, ahora - 31 * 86400)];
    recibidas.extend((0..50).map(|n| vieja(n + 1, ahora - 1000 + u64::from(n))));
    let guardado = serde_json::json!({"version": 1, "datos": {"recibidas": recibidas}});
    std::fs::write(carpeta.ruta().join("pendientes.json"), guardado.to_string()).unwrap();
    let ana = Nodo::en(carpeta, |_| {});
    let nombres = || -> Vec<String> {
        let e = ana.estado();
        e.solicitudes.iter().map(|s| s.nombre.clone()).collect()
    };
    assert_eq!(nombres().len(), 50, "la de hace un mes ya no");
    assert!(!nombres().contains(&"V100".to_string()));

    let nuevos: Vec<_> = (0..22).map(|_| Intruso::nuevo()).collect();
    let entregada = |x: &Intruso| {
        let h = x.llamar(&ana);
        manda(&h, &MsjPuerta::QuieroAgregarte);
        let r = a_tiempo(Duration::from_millis(400), async {
            while let Ok(m) = h.recibir::<MsjPuerta>().await {
                if matches!(m, MsjPuerta::Recibida) {
                    return;
                }
            }
            std::future::pending::<()>().await;
        });
        r.is_some()
    };
    let entregadas = nuevos.iter().filter(|x| entregada(x)).count();
    assert_eq!(entregadas, 20, "las demás tendrán que insistir");
    let v = nombres();
    assert_eq!(v.len(), 50);
    assert_eq!(v[0], "V21", "salieron las más viejas");
    assert_eq!(v.iter().filter(|n| *n == "Zoe").count(), 20);
}

/// El anfitrión nombra una cápsula que tengo instalada para otro juego: sus puertos no se abren por eso.
#[test]
fn la_capsula_de_otro_juego_no_abre_mis_puertos() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    ana.juegos.poner("Blur", "otro.exe", None);
    beto.juegos.poner("Otro", "otro.exe", None);
    beto.juegos.poner("Blur", "Blur.exe", None);
    beto.pc.escucha("node.exe", 3074, false);
    for n in [&ana, &beto] {
        n.bien(Orden::BuscarJuegos);
    }
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    ana.bien(Orden::UsarCapsula {
        id: "blur".into(),
        programa: None,
    });
    beto.espera("la cápsula, con el otro juego", |e| {
        let s = e.sala.as_ref().unwrap();
        let mio = s.juego.as_ref().and_then(|j| j.mio.as_deref());
        s.capsula.as_ref().is_some_and(|c| c.id == "blur") && mio == Some("falso:Otro")
    });
    let motivo = |n: &Nodo| {
        let e = n.estado();
        let v = &e.sala.as_ref().unwrap().escudo.puertas;
        v.iter().find(|p| p.puerto == 3074).map(|p| p.motivo)
    };
    // Más de un repaso del Escudo.
    thread::sleep(Duration::from_millis(2500));
    assert_eq!(motivo(&beto), Some(Motivo::Trabajo));
    // Si mi juego sí es el de esa cápsula, sí.
    beto.bien(Orden::ElegirJuego("falso:Blur".into()));
    beto.espera("abierto para el juego", |_| {
        motivo(&beto) == Some(Motivo::Sala)
    });
    assert_eq!(
        beto.pedir(Orden::QuitarJuego).unwrap_err().codigo,
        Codigo::Interno
    );
}
