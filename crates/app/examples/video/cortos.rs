//! Los videos cortos de la página: la ventana entera, sin mover la cámara, y en bucle. El de la casa va dos veces: en la ventana
//! de siempre y en una angosta para el teléfono, donde los amigos de afuera también tienen que verse.
use crate::{
    cursor::{Blanco, Contesta, Cursor, Paso, contesto},
    director::juego,
    rodaje::{Acto, Carga, Obra, PASO, Rodaje, entera},
    trailer::escudo as abrir_puertas,
};
use anyhow::Context as _;
use comun::api::{Idioma, Motor, Orden, Presencia};
use eframe::egui::{HoveredFile, Id, Vec2, vec2};
use std::path::Path;

const VENTANA: Vec2 = vec2(1180., 760.);
const ANGOSTA: Vec2 = vec2(720., 720.);

fn toca(aprieta: f64, contesta: f64, que: Contesta) -> Paso {
    Paso::Toca(aprieta, contesta - PASO, que)
}
fn acto(t: f64, f: impl FnOnce(&mut Rodaje) -> anyhow::Result<()> + 'static) -> Acto {
    (t, Box::new(f))
}

fn corto(dura: f64, mano: Vec<Paso>, actos: Vec<Acto>) -> anyhow::Result<Obra> {
    Ok(Obra {
        dura,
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
        Paso::Entra(8.5, Blanco::Punto(entra - 30., 560.)),
        Paso::Va(8.5, 9.2, Blanco::Visita("Marisol"), vec2(20., 6.)),
        toca(
            9.25,
            9.4,
            Contesta::Orden(|o| matches!(o, Orden::ContestarToque { pasa: true, .. })),
        ),
        Paso::Sale(9.7),
    ];
    let actos = vec![
        acto(1.2, |r| r.director.presencia("Inés", Presencia::Despierto)),
        acto(7.15, |r| r.director.enlazar("Diego")),
        acto(7.5, |r| r.director.entrar("Inés")),
        acto(7.9, |r| r.director.enlazar("Inés")),
        acto(8.2, |r| r.director.toca("Marisol")),
        acto(9.8, |r| r.director.enlazar("Marisol")),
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
fn con_gente(r: &Rodaje) -> anyhow::Result<()> {
    r.director.mandar(Orden::AbrirSala);
    for nombre in ["Marisol", "Diego", "Bruno"] {
        r.director.entrar(nombre)?;
        r.director.enlazar(nombre)?;
    }
    // Quien tiene su propia burbuja no pinta nada aquí.
    r.director.presencia("Valentina", Presencia::Dormido)
}

/// Qué queda a la vista de la sala: el juego y nada más.
pub fn escudo(idioma: Idioma) -> anyhow::Result<Obra> {
    let t = textos::para(idioma);
    let mano = vec![
        Paso::Entra(0.1, Blanco::Punto(330., 600.)),
        Paso::Va(
            0.1,
            0.6,
            Blanco::Id(Id::unique("orilla-escudo")),
            vec2(34., 4.),
        ),
        toca(0.65, 0.8, Contesta::Abre(t.escudo.into())),
        Paso::Va(
            1.2,
            2.,
            Blanco::Dice(juego("Carrera Lunar", idioma).into()),
            vec2(-250., 16.),
        ),
        Paso::Va(
            2.6,
            3.1,
            Blanco::Dice(t.siempre_cerrado.into()),
            vec2(-50., 14.),
        ),
        Paso::Va(3.4, 3.8, Blanco::Dice(t.un_intento.into()), vec2(-50., 12.)),
        Paso::Va(4., 4.4, Blanco::Dice(t.probar_red.into()), vec2(36., 6.)),
        toca(4.45, 4.6, Contesta::Orden(|o| *o == Orden::ProbarRed)),
        Paso::Va(6.05, 6.95, Blanco::Dice(t.cerrar.into()), vec2(4., 4.)),
        toca(7.15, 7.3, Contesta::Cierra),
        Paso::Sale(7.42),
    ];
    let actos = vec![
        acto(-9., |r| {
            con_gente(r)?;
            r.director
                .mandar(Orden::ElegirJuego("carrera-lunar".into()));
            for nombre in ["Marisol", "Diego", "Bruno"] {
                r.director.listo(nombre)?;
            }
            r.director.mandar(Orden::Jugar);
            abrir_puertas(r);
            Ok(())
        }),
        acto(5.6, |r| r.director.oyeron()),
    ];
    let cada = Box::new(|r: &mut Rodaje, t| {
        r.director.trafico(0.9, t);
        Ok(())
    });
    Ok(Obra {
        cada,
        ..corto(8., mano, actos)?
    })
}

/// Un archivo que se suelta en la ventana, lo que pide antes de instalarse, y el servidor encendido.
pub fn capsula(idioma: Idioma, carpeta: &Path) -> anyhow::Result<Obra> {
    let nombre = juego("Tanques", idioma);
    let t = textos::para(idioma);
    std::fs::create_dir_all(carpeta)?;
    let archivo = std::path::absolute(carpeta.join(format!("{nombre}.burbuja")))?;
    let suelta = 1.95;
    let mano = vec![
        Paso::Entra(0.6, Blanco::Punto(-680., 250.)),
        Paso::Va(0.6, 1.8, Blanco::Punto(-30., 350.), Vec2::ZERO),
        Paso::Sale(2.15),
        Paso::Entra(3.65, Blanco::Punto(250., 560.)),
        Paso::Va(3.7, 4.5, Blanco::Dice(t.instalar.into()), vec2(24., 6.)),
        toca(
            4.65,
            4.8,
            Contesta::Orden(|o| matches!(o, Orden::InstalarCapsula(_))),
        ),
        // Se aparta del renglón para que se lea.
        Paso::Va(
            4.95,
            5.45,
            Blanco::Dice(t.usar_capsula.into()),
            vec2(66., 34.),
        ),
        Paso::Va(6., 6.4, Blanco::Dice(t.usar_capsula.into()), vec2(40., 6.)),
        toca(
            6.55,
            6.7,
            Contesta::Orden(|o| matches!(o, Orden::UsarCapsula { .. })),
        ),
        Paso::Va(
            6.95,
            7.4,
            Blanco::Id(Id::unique("pastilla-juego")),
            vec2(36., 8.),
        ),
        toca(7.45, 7.6, Contesta::Abre(t.como_jugar(nombre))),
        Paso::Sale(7.85),
    ];
    let (trae, cae) = (archivo.clone(), archivo.clone());
    let actos = vec![
        acto(-9., |r| {
            // Con menos cápsulas instaladas, la nueva se ve sin tener que bajar.
            r.director.cambiar(|e, _| e.capsulas.retain(|c| c.incluida));
            con_gente(r)
        }),
        acto(0.75, move |r| {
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
        // De aquí al fundido, tiempo para leer los dos pasos.
        acto(8., |r| r.director.servidor_listo()),
    ];
    Ok(Obra {
        carga: Some(Carga {
            nombre: format!("{}.burbuja", nombre.to_lowercase()),
            suelta,
        }),
        ..corto(12., mano, actos)?
    })
}
