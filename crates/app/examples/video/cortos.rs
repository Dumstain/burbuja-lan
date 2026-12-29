//! Los videos cortos de la página: la ventana entera, sin mover la cámara, y en bucle. El de la casa va dos veces: en la ventana
//! de siempre y en una angosta para el teléfono, donde los amigos de afuera también tienen que verse.
use crate::{
    cursor::{Blanco, Contesta, Cursor, Paso, contesto},
    director::{EL_JUEGO, tanques},
    rodaje::{Acto, Carga, Obra, PASO, Rodaje, Sale, entera},
    trailer::escudo as abrir_puertas,
};
use anyhow::Context as _;
use comun::api::{Idioma, Motor, Orden, Presencia};
use eframe::egui::{HoveredFile, Id, Vec2, vec2};
use std::path::Path;

pub const VENTANA: Vec2 = vec2(1180., 760.);
const ANGOSTA: Vec2 = vec2(720., 720.);

fn toca(aprieta: f64, contesta: f64, que: Contesta) -> Paso {
    Paso::Toca(aprieta, contesta - PASO, que)
}
pub fn acto(t: f64, f: impl FnOnce(&mut Rodaje) -> anyhow::Result<()> + 'static) -> Acto {
    (t, Box::new(f))
}

fn corto(dura: f64, mano: Vec<Paso>, actos: Vec<Acto>) -> anyhow::Result<Obra> {
    Ok(Obra {
        desde: 0.,
        dura,
        sale: Sale::Video,
        cuadros_por_segundo: 30,
        salida: [1770, 1140],
        ventana: |_| VENTANA,
        densidad: 3.,
        escena: "casa",
        camara: entera(VENTANA),
        titulos: vec![],
        mano: Cursor::nuevo(mano)?,
        carga: None,
        actos,
        cada: Box::new(|r, t| {
            r.director.trafico(0.14, t);
            Ok(())
        }),
        velo: |_| ([0.; 3], 0.),
        bucle: 0.5,
    })
}

/// Alguien despierta, abro mi burbuja, meto a Diego y dejo pasar a Marisol.
pub fn casa(telefono: bool) -> anyhow::Result<Obra> {
    // De dónde entra la mano y dónde deja a Diego: en la angosta, más cerca del centro y sin taparme.
    let (entra, deja) = if telefono {
        (180., Blanco::Punto(-95., 290.))
    } else {
        (330., Blanco::Punto(-120., 330.))
    };
    let gel = Blanco::Id(Id::unique("orilla-centro"));
    let mano = vec![
        Paso::Entra(2.3, Blanco::Punto(entra, 560.)),
        Paso::Va(2.35, 3.2, gel, vec2(66., 8.)),
        toca(3.25, 3.4, Contesta::Orden(|o| *o == Orden::AbrirSala)),
        Paso::Va(4.2, 5.1, Blanco::Burbuja("Diego"), vec2(6., 8.)),
        Paso::Toma(5.2),
        Paso::Va(5.3, 6.6, deja, Vec2::ZERO),
        Paso::Suelta(
            6.8 - PASO,
            Contesta::Orden(|o| matches!(o, Orden::Invitar(_))),
        ),
        Paso::Sale(7.2),
        Paso::Entra(8.6, Blanco::Punto(entra - 30., 560.)),
        Paso::Va(8.7, 9.3, Blanco::Visita, vec2(20., 6.)),
        toca(
            9.35,
            9.5,
            Contesta::Orden(|o| matches!(o, Orden::ContestarToque { pasa: true, .. })),
        ),
        Paso::Sale(9.75),
    ];
    let actos = vec![
        acto(1.2, |r| r.director.presencia("Inés", Presencia::Despierto)),
        acto(7.15, |r| r.director.enlazar("Diego")),
        acto(7.5, |r| r.director.entrar("Inés")),
        acto(7.9, |r| r.director.enlazar("Inés")),
        // La tarjeta tarda en contestar, para que dé tiempo de leerla.
        acto(7.8, |r| r.director.toca("Marisol")),
        acto(9.9, |r| r.director.enlazar("Marisol")),
    ];
    let obra = corto(11., mano, actos)?;
    if !telefono {
        return Ok(obra);
    }
    Ok(Obra {
        salida: [1080, 1080],
        ventana: |_| ANGOSTA,
        camara: entera(ANGOSTA),
        ..obra
    })
}

/// La burbuja ya abierta con tres amigos adentro.
pub fn con_gente(r: &Rodaje) -> anyhow::Result<()> {
    r.director.mandar(Orden::AbrirSala);
    for nombre in ["Marisol", "Diego", "Bruno"] {
        r.director.entrar(nombre)?;
        r.director.enlazar(nombre)?;
    }
    // Quien tiene su propia burbuja no pinta nada aquí.
    r.director.presencia("Valentina", Presencia::Dormido)
}

/// El juego elegido y cada quien con su palomita.
pub fn todos_listos(r: &Rodaje) -> anyhow::Result<()> {
    con_gente(r)?;
    r.director.mandar(Orden::ElegirJuego(EL_JUEGO.0.into()));
    for nombre in ["Marisol", "Diego", "Bruno"] {
        r.director.listo(nombre)?;
    }
    Ok(())
}

/// La partida en marcha, y lo que el Escudo ve con ella.
pub fn jugando(r: &Rodaje) {
    r.director.mandar(Orden::Jugar);
    r.director.abrio();
    abrir_puertas(r);
}

/// Qué queda a la vista de la sala: el juego y nada más. El bucle se junta a media vuelta, con la hoja abierta y sin la mano: en la
/// burbuja, cada quien flota a su aire y el fundido enseñaría dobles las caras y los nombres.
pub fn escudo(idioma: Idioma) -> anyhow::Result<Obra> {
    const VUELTA: f64 = 8.;
    let junta = 6.4;
    let t = textos::para(idioma);
    let abre = |v: f64| {
        [
            Paso::Entra(v + 0.1, Blanco::Punto(330., 600.)),
            Paso::Va(
                v + 0.1,
                v + 0.6,
                Blanco::Id(Id::unique("orilla-escudo")),
                vec2(34., 4.),
            ),
            toca(v + 0.65, v + 0.8, Contesta::Abre(t.escudo.into())),
            // Baja por la orilla derecha: ahí no hay letras que tapar.
            Paso::Va(
                v + 1.2,
                v + 2.,
                Blanco::Dice(EL_JUEGO.1.into()),
                vec2(16., 32.),
            ),
            Paso::Va(
                v + 2.6,
                v + 3.1,
                Blanco::Dice(t.siempre_cerrado.into()),
                vec2(250., 24.),
            ),
            Paso::Va(
                v + 3.5,
                v + 4.4,
                Blanco::Dice(t.probar_red.into()),
                vec2(36., 15.),
            ),
            toca(
                v + 4.45,
                v + 4.6,
                Contesta::Orden(|o| *o == Orden::ProbarRed),
            ),
            // La respuesta sale justo donde estaba.
            Paso::Sale(v + 4.85),
        ]
    };
    let cierra = [
        Paso::Entra(6.45, Blanco::Punto(292., 340.)),
        Paso::Va(6.45, 7.15, Blanco::Dice(t.cerrar.into()), vec2(4., 4.)),
        toca(7.3, 7.45, Contesta::Cierra),
        Paso::Sale(7.57),
    ];
    let mano = [&abre(0.)[..], &cierra, &abre(VUELTA)].concat();
    let actos = vec![
        acto(-9., |r| {
            todos_listos(r)?;
            jugando(r);
            Ok(())
        }),
        acto(5.6, |r| r.director.oyeron()),
        acto(VUELTA + 5.6, |r| r.director.oyeron()),
    ];
    let cada = Box::new(|r: &mut Rodaje, t| {
        r.director.trafico(0.9, t);
        Ok(())
    });
    Ok(Obra {
        desde: junta,
        cada,
        ..corto(junta + VUELTA, mano, actos)?
    })
}

/// Una cápsula de principio a fin: el archivo que se suelta, lo que pide, el vuelo hasta mi burbuja, su servidor, y los demás con ella.
pub fn capsula(idioma: Idioma, carpeta: &Path) -> anyhow::Result<Obra> {
    let nombre = tanques(idioma);
    let t = textos::para(idioma);
    std::fs::create_dir_all(carpeta)?;
    let archivo = format!("{}.burbuja", nombre.to_lowercase());
    let archivo = std::path::absolute(carpeta.join(archivo))?;
    let suelta = 1.6;
    // Abajo de lo que dice cada botón, para que se lea.
    let gel = vec2(30., 18.);
    let mano = vec![
        // El archivo llega por abajo y queda encima del que enseña la hoja, entre la tapa y el vaso.
        Paso::Entra(-0.4, Blanco::Punto(-285., 1000.)),
        Paso::Va(-0.4, 1.15, Blanco::Punto(-207., 410.), Vec2::ZERO),
        Paso::Sale(suelta + 0.03),
        Paso::Entra(3.95, Blanco::Punto(-262., 690.)),
        Paso::Va(3.95, 4.55, Blanco::Dice(t.instalar.into()), gel),
        toca(
            4.65,
            4.8,
            Contesta::Orden(|o| matches!(o, Orden::InstalarCapsula(_))),
        ),
        // El otro botón sale en el mismo sitio.
        Paso::Va(5.5, 5.7, Blanco::Dice(t.usar_capsula.into()), gel),
        toca(
            5.95,
            6.1,
            Contesta::Orden(|o| matches!(o, Orden::UsarCapsula { .. })),
        ),
        // Nada tapa el vuelo.
        Paso::Sale(6.1),
        Paso::Entra(7., Blanco::Punto(150., 640.)),
        Paso::Va(
            7.,
            7.45,
            Blanco::Id(Id::unique("pastilla-juego")),
            vec2(22., 18.),
        ),
        toca(7.5, 7.65, Contesta::Abre(t.como_jugar(nombre))),
        // Debajo de ella queda «Quitar de la burbuja».
        Paso::Sale(7.65),
        Paso::Entra(8.1, Blanco::Punto(290., 430.)),
        Paso::Va(
            8.1,
            8.65,
            Blanco::Dice(t.compartir_con_todos.into()),
            vec2(44., 17.),
        ),
        toca(
            8.75,
            8.9,
            Contesta::Orden(|o| *o == Orden::CompartirCapsula),
        ),
        Paso::Sale(8.95),
    ];
    let (trae, cae) = (archivo.clone(), archivo);
    let actos = vec![
        acto(-9., |r| con_gente(r)),
        // Al pasar la orilla de la ventana.
        acto(0.3, move |r| {
            r.toma.estudio.en_el_aire = vec![HoveredFile {
                path: Some(trae),
                ..Default::default()
            }];
            Ok(())
        }),
        acto(suelta, move |r| {
            r.toma.estudio.en_el_aire.clear();
            let ctx = r.toma.estudio.ctx().clone();
            r.toma.interfaz.soltar(&ctx, cae);
            Ok(())
        }),
        acto(suelta + 0.3, move |r| {
            let abrio = Contesta::Abre(textos::para(r.idioma).instalar_titulo(nombre));
            contesto(r, &abrio)
                .then_some(())
                .context("soltar el archivo no abrió la hoja")
        }),
        acto(8.15, |r| r.director.servidor_listo()),
        // A la vez: la frase pasa de «falta que acepten» a «ya la tienen todos», sin las de en medio.
        acto(10.6, |r| {
            let todos = ["Marisol", "Diego", "Bruno"];
            todos.iter().try_for_each(|n| r.director.acepta(n))
        }),
    ];
    Ok(Obra {
        carga: Some(Carga { suelta, talla: 1. }),
        ..corto(12., mano, actos)?
    })
}
