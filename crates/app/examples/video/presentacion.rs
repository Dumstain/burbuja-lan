//! Las pantallas del video de presentación: la aplicación de verdad, sin cursor. Los segundos son los del video, a 120 pulsos por
//! minuto. `toma-…` deja cuadros sueltos (`secuencias.rs`) y `foto-…` una imagen fija. La misma historia se ve desde varias PC.
use crate::{
    cortos::{VENTANA, acto, con_gente, jugando, todos_listos},
    cursor::{Blanco, Contesta, Cursor, Paso},
    curva::tramo,
    director::EL_JUEGO,
    rodaje::{Acto, Carga, Obra, PASO, Rodaje, Sale, entera},
    trailer::entra,
};
use anyhow::Context as _;
use app::interfaz::Hoja;
use comun::api::{Idioma, Motor as _, Orden, Presencia};
use eframe::egui::{Event, HoveredFile, Id, Modifiers, MouseWheelUnit, TouchPhase, Vec2, vec2};
use std::path::PathBuf;

/// Lo que va antes de todo lo demás.
const ANTES: f64 = -9.;
const TODOS: [&str; 5] = ["Marisol", "Diego", "Valentina", "Bruno", "Inés"];
/// Los que entran a la burbuja de Camila, y cuándo.
const ENTRAN: [(f64, &str); 3] = [(8.5, "Marisol"), (9., "Diego"), (9.5, "Bruno")];

pub fn obra(nombre: &str, idioma: Idioma) -> anyhow::Result<Option<Obra>> {
    let t = textos::para(idioma);
    Ok(Some(match nombre {
        // Una sola grabación: la segunda secuencia sigue donde va la primera.
        "toma-abrir" | "toma-sala" => abrir()?,
        "toma-sala-marisol" => llega("sala-marisol", 0)?,
        "toma-sala-diego" => llega("sala-diego", 1)?,
        "toma-sala-bruno" => llega("sala-bruno", 2)?,
        "toma-invitar" => invitar(t)?,
        "toma-recibe" => recibe(t)?,
        "toma-juegos" => juegos(t, "juegos", false)?,
        "toma-juegos-vacia" => juegos(t, "juegos-vacia", true)?,
        "toma-jugar" => jugar()?,
        "toma-jugar-marisol" => entrar("jugar-marisol", "Marisol", 22.)?,
        "toma-jugar-diego" => entrar("jugar-diego", "Diego", 22.25)?,
        "toma-escudo" => escudo()?,
        "toma-capsula" => capsula(t)?,
        "toma-conexion" => toma(
            vec![("conexion", 31., 34.4)],
            vec![],
            vec![acto(ANTES + 1., conexion)],
            |_| Ok(()),
        )?,
        "foto-noche" => foto("casa", |r| {
            todos_listos(r)?;
            r.toma.estudio.noche = 1.;
            Ok(())
        })?,
        "foto-perfil" => foto("nacer", |r| {
            r.toma.correr(1.);
            r.toma.tocar(Id::unique(("figura", "tortuga")))?;
            r.toma.tocar(Id::unique("nacer-nombre"))?;
            r.toma.estudio.escribir("Camila");
            r.toma.estudio.raton(5., 400.);
            Ok(())
        })?,
        "foto-dieciseis" => foto("sala-llena", |_| Ok(()))?,
        "foto-probar" => foto("casa", |r| {
            todos_listos(r)?;
            jugando(r);
            abre(r, Hoja::Escudo);
            let dice = textos::para(r.idioma).probar_red;
            let boton = r.toma.estudio.piezas().iter().find(|p| p.nombre == dice);
            let p = boton
                .context("no está el botón de probar la red")?
                .caja
                .center();
            r.toma.estudio.raton(p.x, p.y);
            r.toma.correr(0.05);
            r.toma.estudio.boton(p.x, p.y, true);
            r.toma.correr(0.05);
            r.toma.estudio.boton(p.x, p.y, false);
            r.toma.correr(0.2);
            r.director.oyeron()?;
            r.toma.correr(0.2);
            baja(r, 600.);
            Ok(())
        })?,
        "foto-conexion" => foto("casa", conexion)?,
        "foto-juegos" => foto("casa", |r| {
            todos_listos(r)?;
            abre(r, Hoja::Juegos);
            Ok(())
        })?,
        "foto-juegos-vacia" => foto("casa", |r| {
            todos_listos(r)?;
            vaciar(r);
            abre(r, Hoja::Juegos);
            Ok(())
        })?,
        _ => return Ok(None),
    }))
}

/// Una toma de 1180×760 puntos, al doble.
fn toma(
    tramos: Vec<(&'static str, f64, f64)>,
    mano: Vec<Paso>,
    mut actos: Vec<Acto>,
    base: fn(&Rodaje) -> anyhow::Result<()>,
) -> anyhow::Result<Obra> {
    actos.push(acto(ANTES, move |r| base(r)));
    let desde = tramos.iter().fold(f64::MAX, |a, t| a.min(t.1));
    let hasta = tramos.iter().fold(0f64, |a, t| a.max(t.2));
    Ok(Obra {
        desde,
        // Con el último cuadro incluido.
        dura: hasta + PASO,
        sale: Sale::Secuencias(tramos),
        cuadros_por_segundo: 60,
        salida: [2360, 1520],
        ventana: |_| VENTANA,
        densidad: 2.,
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
        bucle: 0.,
    })
}

fn foto(escena: &'static str, f: fn(&mut Rodaje) -> anyhow::Result<()>) -> anyhow::Result<Obra> {
    Ok(Obra {
        desde: 0.,
        sale: Sale::Foto,
        escena,
        ..toma(
            vec![("", 0., 0.)],
            vec![],
            vec![acto(ANTES + 1., f)],
            |_| Ok(()),
        )?
    })
}

/// Se enciende, se aprieta y contesta; luego el dedo se quita. La pieza se toca en su centro.
fn dedo(enciende: f64, aprieta: f64, contesta: f64, b: Blanco, que: Contesta) -> Vec<Paso> {
    vec![
        Paso::Entra(enciende, b.clone()),
        Paso::Va(enciende, enciende, b, Vec2::ZERO),
        Paso::Toca(aprieta, contesta - PASO, que),
        Paso::Sale(contesta + 0.1),
    ]
}
fn pieza(id: &str) -> Blanco {
    Blanco::Id(Id::unique(id))
}
fn despiertos(r: &Rodaje, quienes: &[&str]) -> anyhow::Result<()> {
    for n in TODOS {
        // En la PC de alguien más, esa persona no está entre sus amigos: está Camila.
        if r.director.quien(n).is_ok() {
            let p = if quienes.contains(&n) {
                Presencia::Despierto
            } else {
                Presencia::Dormido
            };
            r.director.presencia(n, p)?;
        }
    }
    Ok(())
}
fn abre(r: &mut Rodaje, h: Hoja) {
    r.toma.correr(1.);
    let ctx = r.toma.estudio.ctx().clone();
    r.toma.interfaz.abrir(&ctx, h);
    r.toma.correr(1.2);
}
fn vaciar(r: &Rodaje) {
    let huecos: Vec<_> = r.portadas.iter().map(|p| (p.0, r.hueco.clone())).collect();
    r.director.portadas(&huecos);
}
/// Desplaza la hoja abierta esos puntos, o hasta donde llegue.
fn baja(r: &mut Rodaje, cuanto: f32) {
    let e = &mut r.toma.estudio;
    e.raton(590., 400.);
    e.evento(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0., -cuanto),
        phase: TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Trackpad,
        modifiers: Modifiers::NONE,
    });
    r.toma.correr(0.8);
    r.toma.estudio.raton(5., 400.);
}

/// La hoja «Tú» con la conexión a la vista, en Rápida, que es como viene. Hasta ahí ningún renglón queda cortado.
fn conexion(r: &mut Rodaje) -> anyhow::Result<()> {
    abre(r, Hoja::Tu);
    baja(r, 335.);
    Ok(())
}

/// La casa, y la burbuja que crece en el golpe de 8.
fn abrir() -> anyhow::Result<Obra> {
    let despierta =
        |t, n: &'static str| acto(t, move |r| r.director.presencia(n, Presencia::Despierto));
    let mut actos = vec![
        despierta(6.4, "Marisol"),
        despierta(6.8, "Diego"),
        despierta(7.2, "Bruno"),
    ];
    actos.extend(ENTRAN.into_iter().flat_map(|(t, n)| entra(t, n)));
    let mano = dedo(
        7.5,
        7.8,
        8.,
        pieza("orilla-centro"),
        Contesta::Orden(|o| *o == Orden::AbrirSala),
    );
    let tramos = vec![("abrir", 5., 8.6), ("sala", 8., 12.4)];
    Ok(Obra {
        cada: Box::new(|r, t| {
            r.director
                .trafico(0.14 + 0.5 * tramo(t, 10., 10.6) as f32, t);
            Ok(())
        }),
        ..toma(tramos, mano, actos, |r| despiertos(r, &[]))?
    })
}

/// La PC de quien entra en el lugar `i`: ve abrirse la burbuja de Camila, entra, y llegan los demás.
fn llega(nombre: &'static str, i: usize) -> anyhow::Result<Obra> {
    let (cuando, quien) = ENTRAN[i];
    let estan: Vec<&str> = ENTRAN[..i].iter().map(|e| e.1).collect();
    let mut actos = vec![
        acto(ANTES, move |r| {
            r.director.soy(quien)?;
            despiertos(r, &ENTRAN.map(|e| e.1))
        }),
        acto(8., |r| {
            r.director.presencia(
                "Camila",
                Presencia::Anfitrion {
                    gente: 1,
                    juego: None,
                },
            )
        }),
        acto(cuando - 0.45, move |r| r.director.voy_con("Camila", &estan)),
        acto(cuando, |r| {
            r.director.llegue();
            Ok(())
        }),
    ];
    actos.extend(ENTRAN[i + 1..].iter().flat_map(|(t, n)| entra(*t, n)));
    let obra = toma(vec![(nombre, 8., 12.4)], vec![], actos, |_| Ok(()))?;
    Ok(Obra {
        salida: [1180, 760],
        cada: abrir()?.cada,
        ..obra
    })
}

fn invitar(t: &textos::Frases) -> anyhow::Result<Obra> {
    // La burbuja «+» de la escena.
    let mas = Blanco::Id(Id::unique(("burbuja", 1u64)));
    let mano = [
        dedo(12., 12.05, 12.2, mas, Contesta::Abre(t.invitar.into())),
        dedo(
            12.75,
            13.,
            13.12,
            Blanco::Dice(t.copiar_invitacion.into()),
            Contesta::ALaVista,
        ),
        dedo(
            13.75,
            13.9,
            14.02,
            Blanco::Dice(t.cerrar.into()),
            Contesta::Cierra,
        ),
    ];
    toma(
        vec![("invitar", 12., 16.4)],
        mano.concat(),
        entra(15., "Inés").into(),
        |r| {
            con_gente(r)?;
            r.director.presencia("Inés", Presencia::Despierto)
        },
    )
}

/// La PC de Inés: le llega el enlace, Burbuja pregunta, y entra.
fn recibe(t: &textos::Frases) -> anyhow::Result<Obra> {
    let entrar = Contesta::Orden(|o| matches!(o, Orden::AbrirEnlace(_)));
    let mano = dedo(14.4, 14.6, 14.75, Blanco::Dice(t.entrar.into()), entrar);
    let actos = vec![
        acto(13.5, |r| {
            let enlace = r.director.enlace_de("Camila")?;
            r.toma.interfaz.enlace_de_fuera(enlace);
            Ok(())
        }),
        acto(14.76, |r| {
            r.director.voy_con("Camila", &ENTRAN.map(|e| e.1))
        }),
        acto(15., |r| {
            r.director.llegue();
            Ok(())
        }),
    ];
    toma(vec![("recibe", 13.4, 16.4)], mano, actos, |r| {
        r.director.soy("Inés")?;
        despiertos(r, &ENTRAN.map(|e| e.1))?;
        r.director.presencia(
            "Camila",
            Presencia::Anfitrion {
                gente: 4,
                juego: None,
            },
        )
    })
}

/// En la casa, que es donde está el botón «Juegos». Con `vacia`, las portadas no están en la hoja: se despegaron.
fn juegos(t: &textos::Frases, nombre: &'static str, vacia: bool) -> anyhow::Result<Obra> {
    let portada = Blanco::Id(Id::unique(("portada", Some(&EL_JUEGO.0.to_owned()))));
    let boton = pieza("orilla-juegos");
    let mut abre = dedo(
        15.6,
        16.1,
        16.3,
        boton.clone(),
        Contesta::Abre(t.juegos.into()),
    );
    // Sobre el control de juego, no entre el control y su palabra.
    abre[1] = Paso::Va(15.6, 15.6, boton, vec2(44., 0.));
    let mano = [
        abre,
        dedo(
            18.2,
            18.4,
            18.53,
            portada,
            Contesta::Abre(EL_JUEGO.1.into()),
        ),
        // Lo que releva a otra hoja tarda .6 s en contestar.
        dedo(
            19.16,
            19.16,
            19.3,
            Blanco::Dice(t.abrir_burbuja.into()),
            Contesta::Orden(|o| *o == Orden::AbrirSala),
        ),
    ];
    let mut actos = vec![];
    if vacia {
        actos.push(acto(ANTES + 1., |r| {
            vaciar(r);
            Ok(())
        }));
        // En cuanto la hoja se va, la portada queda en la burbuja.
        actos.push(acto(19.52, |r| {
            r.director.portadas(&r.portadas);
            Ok(())
        }));
    }
    toma(vec![(nombre, 16., 20.4)], mano.concat(), actos, |r| {
        despiertos(r, &["Marisol", "Diego", "Bruno", "Inés"])
    })
}

fn corre_la_luz(desde: f64) -> crate::rodaje::Cada {
    Box::new(move |r, t| {
        r.director
            .trafico(0.14 + 0.8 * tramo(t, desde, desde + 0.5) as f32, t);
        Ok(())
    })
}

fn jugar() -> anyhow::Result<Obra> {
    let mano = dedo(
        20.7,
        21.,
        21.13,
        pieza("orilla-juego"),
        Contesta::Orden(|o| *o == Orden::Alojar),
    );
    let obra = toma(
        vec![("jugar", 20., 24.4)],
        mano,
        vec![ya_abrio(22.6)],
        todos_listos,
    )?;
    Ok(Obra {
        cada: corre_la_luz(21.13),
        ..obra
    })
}
fn ya_abrio(t: f64) -> Acto {
    acto(t, |r| {
        r.director.abrio();
        Ok(())
    })
}

/// La PC de un invitado: Camila ya empezó, y con un toque entra a su partida.
fn entrar(nombre: &'static str, quien: &'static str, toca: f64) -> anyhow::Result<Obra> {
    let mano = dedo(
        toca - 0.2,
        toca,
        toca + 0.13,
        pieza("orilla-juego"),
        Contesta::Orden(|o| *o == Orden::Jugar),
    );
    let actos = vec![
        acto(ANTES, move |r| {
            r.director.soy(quien)?;
            despiertos(r, &[])?;
            let otros: Vec<_> = ENTRAN.iter().map(|e| e.1).filter(|n| *n != quien).collect();
            r.director.voy_con("Camila", &otros)?;
            r.director.llegue();
            r.director.eligieron();
            Ok(())
        }),
        // Con tiempo: un botón que cambia de palabras no contesta en sus primeros .6 s.
        acto(21.35, |r| {
            r.director.empiezan();
            Ok(())
        }),
        ya_abrio(toca + 1.2),
    ];
    let obra = toma(vec![(nombre, 20., 24.4)], mano, actos, |_| Ok(()))?;
    Ok(Obra {
        salida: [1770, 1140],
        cada: corre_la_luz(21.35),
        ..obra
    })
}

fn escudo() -> anyhow::Result<Obra> {
    let mut actos: Vec<Acto> = [25., 25.5, 26.]
        .into_iter()
        .enumerate()
        .map(|(i, t)| detenidos(t, i as u64 + 1))
        .collect();
    actos.push(detenidos(ANTES + 1., 0));
    actos.push(acto(ANTES + 2., |r| {
        abre(r, Hoja::Escudo);
        Ok(())
    }));
    let obra = toma(vec![("escudo", 24., 28.4)], vec![], actos, |r| {
        todos_listos(r)?;
        jugando(r);
        Ok(())
    })?;
    Ok(Obra {
        cada: corre_la_luz(0.),
        ..obra
    })
}
fn detenidos(t: f64, n: u64) -> Acto {
    acto(t, move |r| {
        r.director
            .cambiar(|e, _| e.sala.iter_mut().for_each(|s| s.escudo.detenidos = n));
        Ok(())
    })
}

/// La PC de Diego: suelta en la ventana la cápsula que hizo Camila, la instala y la usa en su burbuja. Lo que tarda cada
/// respuesta es lo de la aplicación: una pregunta no contesta en sus primeros .6 s, y una hoja que releva a otra tampoco.
fn capsula(t: &textos::Frases) -> anyhow::Result<Obra> {
    const SUELTA: f64 = 28.625;
    let instalar = Contesta::Orden(|o| matches!(o, Orden::InstalarCapsula(_)));
    let usar = Contesta::Orden(|o| matches!(o, Orden::UsarCapsula { .. }));
    let dice = |boton: &str| Blanco::Dice(boton.into());
    let mano = [
        vec![
            Paso::Entra(27.9, Blanco::Punto(-800., 150.)),
            Paso::Va(27.9, 28.5, Blanco::Punto(0., 400.), Vec2::ZERO),
            Paso::Sale(28.7),
        ],
        dedo(29.26, 29.36, 29.5, dice(t.instalar), instalar),
        dedo(30.1, 30.11, 30.25, dice(t.usar_capsula), usar),
    ];
    let archivo = PathBuf::from("mods.burbuja");
    let trae = HoveredFile {
        path: Some(archivo.clone()),
        ..Default::default()
    };
    let actos = vec![
        acto(28.05, |r| {
            r.toma.estudio.en_el_aire = vec![trae];
            Ok(())
        }),
        acto(SUELTA, |r| {
            r.toma.estudio.en_el_aire.clear();
            let ctx = r.toma.estudio.ctx().clone();
            r.toma.interfaz.soltar(&ctx, archivo);
            Ok(())
        }),
    ];
    let obra = toma(vec![("capsula", 27.5, 32.)], mano.concat(), actos, |r| {
        r.director.soy("Diego")?;
        r.director.recien_bajada();
        despiertos(r, &[])?;
        r.director.mandar(Orden::AbrirSala);
        for n in ["Marisol", "Camila", "Bruno"] {
            r.director.entrar(n)?;
            r.director.enlazar(n)?;
        }
        Ok(())
    })?;
    Ok(Obra {
        carga: Some(Carga {
            suelta: SUELTA,
            talla: 2.6,
        }),
        ..obra
    })
}
