//! El guion completo sin grabar nada, y lo que pasa cuando la mano se equivoca.
use crate::{
    camara::Camara,
    cortos,
    cursor::{Blanco, Contesta, Cursor, Paso},
    director::{Director, con_mods, tanques},
    presentacion,
    rodaje::{Obra, PASO, Sale, grabar, recorrer},
    rotulista::Sitio,
    trailer,
};
use app::estudio::Pieza;
use comun::api::{Idioma, Motor, Orden, Presencia, Reparto, Suceso};
use eframe::egui::{Id, Vec2, vec2};
use mentira::Mentira;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

#[test]
fn la_camara_del_trailer_no_se_sale_y_los_titulos_dan_tiempo_de_leer() {
    for idioma in [Idioma::Es, Idioma::En] {
        let o = trailer::obra(idioma).unwrap();
        recorrer(&o.camara, o.ventana, o.dura, o.densidad, vec2(1920., 1080.)).unwrap();
        let grandes: Vec<_> = o
            .titulos
            .iter()
            .filter(|t| matches!(t.sitio, Sitio::Izquierda))
            .collect();
        assert_eq!(grandes.len(), 6);
        for t in &grandes {
            // Completos: sin contar lo que tardan en entrar y en salir.
            assert!(
                t.a - t.de - 0.55 - 0.35 >= 2.4,
                "«{}» no da tiempo de leerse",
                t.texto
            );
            assert!((2..=3).contains(&t.texto.lines().count()));
        }
        assert!(
            grandes.windows(2).all(|p| p[0].a < p[1].de),
            "dos títulos se enciman"
        );
    }
}

#[test]
fn el_director_cumple_y_reclama_lo_que_no_esta_en_el_guion() {
    let d = Director::nuevo(&Mentira::escena("casa").unwrap(), &[]);
    assert!(d.quien("Nadie").is_err() && d.listo("Inés").is_err());
    d.esconder();
    assert!(d.estado().amigos.is_empty());
    d.aparecer("Inés").unwrap();
    assert!(d.aparecer("Inés").is_err());
    assert_eq!(d.estado().amigos[0].presencia, Presencia::Dormido);

    d.mandar(Orden::AbrirSala);
    d.entrar("Inés").unwrap();
    d.entrar("Inés").unwrap();
    let e = d.estado();
    assert_eq!(e.sala.as_ref().unwrap().gente.len(), 1);
    assert_eq!(d.sucesos(), [Suceso::Entro(e.amigos[0].id)]);
    assert!(d.oyeron().is_err());
    d.revisar().unwrap();
    assert!(d.pidieron(|o| *o == Orden::AbrirSala) && !d.pidieron(|o| *o == Orden::Jugar));
    d.mandar(Orden::Salir);
    assert!(d.revisar().is_err());
}

#[test]
fn nadie_acepta_una_capsula_antes_de_que_se_comparta() {
    let d = Director::nuevo(&Mentira::escena("casa").unwrap(), &[]);
    let reparto = || d.estado().sala.as_ref()?.capsula.as_ref()?.reparto.clone();
    d.mandar(Orden::AbrirSala);
    d.entrar("Inés").unwrap();
    d.mandar(Orden::InstalarCapsula("tanques.burbuja".into()));
    let (id, programa) = ("tanques".into(), None);
    d.mandar(Orden::UsarCapsula { id, programa });
    assert_eq!(reparto(), Some(Reparto::default()));
    assert!(d.acepta("Inés").is_err());
    d.mandar(Orden::CompartirCapsula);
    d.acepta("Inés").unwrap();
    d.revisar().unwrap();
    let suya = d.quien("Inés").unwrap();
    assert!(reparto().is_some_and(|r| r.ofrecida && r.tienen == [suya]));
}

/// El video no enseña cápsulas incluidas: solo la que se acaba de instalar, y con ella el juego ya se puede abrir.
#[test]
fn en_la_presentacion_la_unica_capsula_es_la_de_camila() {
    for idioma in [Idioma::Es, Idioma::En] {
        let d = Director::nuevo(&Mentira::escena("casa").unwrap(), &[]);
        d.cambiar(|e, _| e.ajustes.idioma = idioma);
        d.recien_bajada();
        d.mandar(Orden::AbrirSala);
        let nombre = con_mods(idioma);
        d.mandar(Orden::InstalarCapsula("mods.burbuja".into()));
        let e = d.estado();
        let [c] = e.capsulas.as_slice() else {
            panic!("hay {} cápsulas", e.capsulas.len())
        };
        assert_eq!((c.nombre.as_str(), c.autor.as_str()), (nombre, "Camila"));
        let (id, programa) = (c.id.clone(), None);
        d.mandar(Orden::UsarCapsula { id, programa });
        let e = d.estado();
        let juego = e.sala.as_ref().unwrap().juego.as_ref().unwrap();
        let suyo = (juego.nombre.as_str(), juego.mio.as_deref());
        assert_eq!(suyo, (nombre, Some("minecraft")));
    }
}

#[test]
fn las_tomas_de_la_presentacion_estan_completas_en_los_dos_idiomas() {
    for idioma in [Idioma::Es, Idioma::En] {
        for (nombre, desde, hasta) in [
            ("abrir", 5., 12.4_f64),
            ("sala-marisol", 8., 12.4),
            ("sala-bruno", 8., 12.4),
            ("invitar", 12., 16.4),
            ("recibe", 13.4, 16.4),
            ("juegos-vacia", 16., 20.4),
            ("jugar", 20., 24.4),
            ("jugar-diego", 20., 24.4),
            ("escudo", 24., 28.4),
            ("capsula", 27.5, 32.),
            ("conexion", 31., 34.4),
        ] {
            let o = presentacion::obra(&format!("toma-{nombre}"), idioma);
            let o = o.unwrap().unwrap();
            assert_eq!(
                (o.desde, (o.dura * 60.).round()),
                (desde, (hasta * 60.).round() + 1.)
            );
            let salida = vec2(o.salida[0] as f32, o.salida[1] as f32);
            recorrer(&o.camara, o.ventana, 0.1, o.densidad, salida).unwrap();
        }
    }
    assert!(
        presentacion::obra("toma-que-no-hay", Idioma::Es)
            .unwrap()
            .is_none()
    );
}

/// Una obra chiquita con esa mano.
fn ensayo(mano: Vec<Paso>) -> anyhow::Result<()> {
    const VENTANA: Vec2 = vec2(1180., 760.);
    let carpeta = std::env::temp_dir().join("burbuja-ensayo");
    let obra = Obra {
        desde: 0.,
        dura: 1.5,
        sale: Sale::Video,
        cuadros_por_segundo: 60,
        salida: [590, 380],
        ventana: |_| VENTANA,
        densidad: 0.5,
        escena: "casa",
        camara: Camara::nueva(&[(0., 0., 380., 1180.)]),
        titulos: vec![],
        mano: Cursor::nuevo(mano)?,
        carga: None,
        actos: vec![],
        cada: Box::new(|_, _| Ok(())),
        velo: |_| ([0.; 3], 0.),
        bucle: 0.,
    };
    grabar(obra, Idioma::Es, "ensayo", &carpeta, Some((9., 9., 1.)))
}

#[test]
fn un_clic_que_no_sirve_detiene_la_grabacion() {
    if lienzo::se_salta() {
        return;
    }
    let abrir = |que| {
        let gel = Blanco::Id(Id::unique("orilla-centro"));
        vec![
            Paso::Entra(0.1, Blanco::Punto(0., 500.)),
            Paso::Va(0.1, 0.4, gel, Vec2::ZERO),
            Paso::Toca(0.45, 0.6, que),
        ]
    };
    ensayo(abrir(Contesta::Orden(|o| *o == Orden::AbrirSala))).unwrap();
    // El botón contesta, pero no con lo que se esperaba.
    let e = ensayo(abrir(Contesta::Abre("Escudo".into()))).unwrap_err();
    assert!(e.to_string().contains("no sirvió"), "{e}");
    // El botón no está.
    let mut perdida = abrir(Contesta::Cierra);
    perdida[1] = Paso::Va(0.1, 0.4, Blanco::Dice("Probar la red".into()), Vec2::ZERO);
    let e = ensayo(perdida).unwrap_err();
    assert!(e.to_string().contains("nada dice"), "{e}");
    // Aprieta antes de llegar, y pasos en desorden.
    let mut pronto = abrir(Contesta::Cierra);
    pronto[2] = Paso::Toca(0.3, 0.6, Contesta::Cierra);
    assert!(ensayo(pronto).is_err());
    let mut desorden = abrir(Contesta::Cierra);
    desorden.swap(0, 2);
    assert!(Cursor::nuevo(desorden).is_err());
}

/// Un corto entero sin guardar nada. `mira` recibe lo que hay a la vista en cada cuadro, también en los que no se graban.
fn ensayar(obra: Obra, idioma: Idioma, mira: impl Fn(f64, &[Pieza]) + 'static) {
    let cada = obra.cada;
    let obra = Obra {
        salida: [590, 380],
        densidad: 0.5,
        cada: Box::new(move |r, t| {
            mira(t, r.toma.estudio.piezas());
            cada(r, t)
        }),
        ..obra
    };
    let carpeta = std::env::temp_dir().join("burbuja-ensayo");
    grabar(obra, idioma, "ensayo", &carpeta, Some((99., 99., 1.))).unwrap();
}

/// Cada clic encuentra su botón, y lo que cuenta el video se queda a la vista lo que tarda en leerse.
#[test]
fn los_cortos_de_las_hojas_dan_tiempo_de_leer() {
    if lienzo::se_salta() {
        return;
    }
    let carpeta = std::env::temp_dir().join("burbuja-ensayo");
    for idioma in [Idioma::Es, Idioma::En] {
        let t = textos::para(idioma);
        let nombre = tanques(idioma);
        let obras = [
            (
                cortos::capsula(idioma, &carpeta),
                vec![
                    (1.2, t.sueltala.to_owned()),
                    (3., t.instalar_titulo(nombre)),
                    (1.2, t.usar_capsula.to_owned()),
                    (3., t.servidor_listo.to_owned()),
                    (1.6, t.se_la_mande_a_varios("Marisol, Diego, Bruno")),
                    (1.3, t.todos_la_tienen.to_owned()),
                ],
            ),
            (
                cortos::escudo(idioma),
                vec![(1.7, t.te_oyeron("Marisol, Diego, Bruno"))],
            ),
        ];
        for (obra, leer) in obras {
            let (obra, vistas) = (obra.unwrap(), Rc::new(RefCell::new(HashMap::new())));
            let (desde, apunta) = (obra.desde, vistas.clone());
            ensayar(obra, idioma, move |t, piezas| {
                let dicen: HashSet<_> = piezas.iter().map(|p| p.nombre.clone()).collect();
                for que in dicen.into_iter().filter(|_| t >= desde) {
                    *apunta.borrow_mut().entry(que).or_insert(0.) += PASO;
                }
            });
            for (segundos, que) in leer {
                let duro = vistas.borrow().get(&que).copied().unwrap_or(0.);
                assert!(duro >= segundos, "«{que}» solo se ve {duro:.2} s");
            }
        }
    }
}

/// Los dos lados del fundido del Escudo dicen lo mismo en el mismo sitio.
#[test]
fn el_bucle_del_escudo_no_brinca() {
    if lienzo::se_salta() {
        return;
    }
    let obra = cortos::escudo(Idioma::Es).unwrap();
    let juntas = [obra.desde, obra.dura].map(|t| t - obra.bucle..t);
    let lados: Rc<RefCell<[Vec<Vec<String>>; 2]>> = Rc::default();
    let apunta = lados.clone();
    ensayar(obra, Idioma::Es, move |t, piezas| {
        if let Some(i) = juntas.iter().position(|j| j.contains(&t)) {
            let de_hoja = piezas.iter().filter(|p| p.de_hoja);
            let dice = de_hoja.map(|p| format!("{} {:?}", p.nombre, p.caja));
            let mut dice: Vec<_> = dice.collect();
            dice.sort();
            apunta.borrow_mut()[i].push(dice);
        }
    });
    let [antes, despues] = lados.take();
    assert!(antes.len() == 30 && antes[0].len() > 10, "{antes:?}");
    assert_eq!(antes, despues);
}
