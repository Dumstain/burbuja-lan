//! El guion completo sin grabar nada, y lo que pasa cuando la mano se equivoca.
use crate::{
    camara::Camara,
    cursor::{Blanco, Contesta, Cursor, Paso},
    director::Director,
    rodaje::{Obra, grabar, recorrer},
    rotulista::Sitio,
    trailer,
};
use comun::api::{Idioma, Motor, Orden, Presencia, Suceso};
use eframe::egui::{Id, Vec2, vec2};
use mentira::Mentira;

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

/// Una obra chiquita con esa mano.
fn ensayo(mano: Vec<Paso>) -> anyhow::Result<()> {
    const VENTANA: Vec2 = vec2(1180., 760.);
    let carpeta = std::env::temp_dir().join("burbuja-ensayo");
    let obra = Obra {
        dura: 1.5,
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
