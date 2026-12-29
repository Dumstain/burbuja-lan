//! Fotos de cada pantalla y videos de los guiones, con el motor de mentira.
//!
//! ```text
//! cargo run -p app --no-default-features --features estudio --example pantallas -- fotos CARPETA [filtro] [densidad]
//! cargo run … -- video SALIDA.mp4 [--escena casa] [--guion abrir-sala,entra-gente] [--medida 1920x1080]
//!                [--densidad 1] [--segundos 8] [--noche] [--en]
//! ```
//! `--medida` va en puntos: el video sale de medida × densidad píxeles. Con varios guiones van uno tras otro.
//!
//! El filtro es un pedazo del nombre de la foto, o varios separados por comas: `capsulas` saca entera la pantalla de cápsulas. Las
//! portadas oficiales no van en el repositorio: salen de la carpeta que diga `BURBUJA_PORTADAS`. Sin ella, las que hicimos. Con una
//! densidad, todas salen en ella: a 2 se comparan con las de un diseño.
mod capsulas;
mod emulador;
mod juegos;
mod partida;
mod retoques;
mod situaciones;

// Sin motor: solo piezas.
mod laminas;

use anyhow::{Context, bail, ensure};
use app::{
    estudio::Video,
    interfaz::{Hoja, servicios::Ninguno},
    toma::{Plan, Retoque, Toma},
};
use comun::{
    Id as Persona,
    api::{ClaseCapsula, Idioma, Motor, Orden},
};
use eframe::egui::{Id, Key, Vec2, vec2};
use retoques::*;
use std::path::{Path, PathBuf};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("fotos") => {
            let carpeta = PathBuf::from(a.get(1).context("¿en qué carpeta?")?);
            let densidad = a.get(3).map(|d| d.parse()).transpose()?;
            fotos(&carpeta, a.get(2).map_or("", String::as_str), densidad)
        }
        Some("video") => video(&a[1..]),
        _ => bail!(
            "se usa así: pantallas fotos CARPETA [filtro] [densidad] | pantallas video SALIDA.mp4 […]"
        ),
    }
}

// --- Videos ---

fn video(a: &[String]) -> anyhow::Result<()> {
    let salida = PathBuf::from(a.first().context("¿a qué archivo?")?);
    let valor = |que: &str| {
        let i = a.iter().position(|x| x == que)?;
        a.get(i + 1).map(String::as_str)
    };
    let tiene = |que: &str| a.iter().any(|x| x == que);
    let (ancho, alto) = valor("--medida")
        .unwrap_or("1280x720")
        .split_once('x')
        .context("la medida va como 1920x1080")?;
    let medida = vec2(ancho.parse()?, alto.parse()?);
    let densidad: f32 = valor("--densidad").unwrap_or("1").parse()?;
    let mut t = Toma::nueva(Plan {
        escena: valor("--escena").unwrap_or("casa"),
        medida,
        densidad,
        idioma: if tiene("--en") {
            Idioma::En
        } else {
            Idioma::Es
        },
        retoque: portadas,
        servicios: Box::new(Ninguno::default()),
    })?;
    t.estudio.noche = tiene("--noche") as u8 as f32;
    // La escena ya está en calma cuando empieza el video.
    t.correr(2.);
    let mut dura = 0f32;
    for g in valor("--guion").into_iter().flat_map(|g| g.split(',')) {
        let falta = t.mentira.guion(g).with_context(|| {
            format!("no conozco el guion «{g}»: {}", mentira::GUIONES.join(", "))
        })?;
        dura = falta.as_secs_f32();
    }
    if let Some(s) = valor("--segundos") {
        dura = s.parse()?;
    }
    ensure!(dura > 0., "di un --guion o cuántos --segundos");
    let px = medida * densidad;
    let mut v = Video::nuevo(&salida, px.x.round() as u32, px.y.round() as u32, 60)?;
    let cuadros = (dura * 60.).round() as u32;
    for n in 0..cuadros {
        t.cuadro(1. / 60.);
        v.cuadro(&t.estudio.foto())?;
        if n % 120 == 0 {
            println!("{n} de {cuadros}");
        }
    }
    v.terminar()?;
    println!("{}", salida.display());
    Ok(())
}

// --- Fotos ---

struct Pantalla {
    nombre: &'static str,
    escena: &'static str,
    retoque: Retoque,
    actua: fn(&mut Toma) -> anyhow::Result<()>,
    /// Está en el menú Inicio de esta computadora.
    instalada: bool,
    /// Quedó algo que solo un administrador puede quitar.
    quedo: bool,
    /// Se publicó una versión nueva: hasta qué tanto por ciento baja o, si no lo dice, falla.
    version: Option<Option<u8>>,
}
const fn foto(
    nombre: &'static str,
    escena: &'static str,
    actua: fn(&mut Toma) -> anyhow::Result<()>,
) -> Pantalla {
    Pantalla {
        nombre,
        escena,
        retoque: portadas,
        actua,
        instalada: true,
        quedo: true,
        version: None,
    }
}
const fn con(f: Pantalla, retoque: Retoque) -> Pantalla {
    Pantalla { retoque, ..f }
}

/// Deja pasar el tiempo hasta que todo está en su lugar.
fn calma(t: &mut Toma) -> anyhow::Result<()> {
    t.correr(2.2);
    Ok(())
}

fn hoja(t: &mut Toma, h: Hoja) {
    t.correr(1.6);
    t.interfaz.abrir(t.estudio.ctx(), h);
    t.correr(1.);
}

macro_rules! abre {
    ($h:expr) => {
        |t| {
            hoja(t, $h);
            Ok(())
        }
    };
}
use abre;

fn todas() -> Vec<Pantalla> {
    vec![
        foto("01-nacer", "nacer", calma),
        foto("02-nacer-lleno", "nacer", |t| {
            t.correr(1.);
            t.tocar(Id::unique(("figura", "pez")))?;
            t.tocar(Id::unique("nacer-nombre"))?;
            t.estudio.escribir("Camila");
            t.correr(1.5);
            Ok(())
        }),
        foto("03-casa-sola", "casa-sola", calma),
        foto("04-casa", "casa", calma),
        con(foto("05-casa-llena", "casa", calma), multitud),
        foto("06-solicitud", "solicitud", calma),
        foto("07-invitacion", "invitacion", calma),
        foto("08-tres-llaman", "llaman", calma),
        // Contestada la primera, en la ventana chica le toca a otra.
        foto("08b-sigue-otra", "llaman", |t| {
            calma(t)?;
            let e = t.mentira.estado();
            let de = e.solicitudes.first().context("nadie llama")?.de;
            t.mentira
                .mandar(Orden::ContestarSolicitud { de, acepta: false });
            calma(t)
        }),
        foto("09-tocando", "casa", |t| {
            t.correr(1.6);
            let v = amigo(t, "Valentina")?;
            t.mentira.mandar(Orden::Entrar(v));
            t.correr(1.);
            Ok(())
        }),
        foto("10-preparando", "preparando", |t| {
            t.correr(0.9);
            Ok(())
        }),
        foto("11-permiso", "permiso", |t| {
            t.correr(1.);
            Ok(())
        }),
        foto("12-sala-sola", "sala-sola", calma),
        foto("13-sala", "sala", calma),
        foto("14-tocan", "tocan", calma),
        foto("15-dichos", "sala", |t| {
            t.correr(1.6);
            t.mentira
                .mandar(Orden::Decir("Cinco minutos y empezamos".into()));
            t.correr(0.8);
            Ok(())
        }),
        foto("15b-dicho-a-gritos", "sala", |t| {
            t.correr(1.6);
            let gritos = "NO SE VAYAN TODAVÍA QUE ME FALTA MUY POCO PARA TERMINAR DE BAJAR LA ACTUALIZACIÓN \
                          Y LUEGO TENGO QUE REINICIAR LA COMPUTADORA PORQUE QUIERE INSTALAR OTRA COSA MÁS ANTES \
                          DE PODER JUGAR CON TODOS USTEDES";
            t.mentira.mandar(Orden::Decir(gritos.into()));
            t.correr(0.8);
            Ok(())
        }),
        foto("16-decir", "sala", |t| {
            t.correr(1.6);
            t.estudio.tecla(Key::Enter);
            t.correr(0.3);
            t.estudio.escribir("¿Quién falta?");
            t.correr(0.4);
            Ok(())
        }),
        foto("17-juego", "juego", calma),
        con(foto("18-invitado-sin-juego", "sala", calma), invitado),
        con(foto("19-invitado-listo-no", "juego", calma), invitado),
        con(foto("20-invitado-listo", "juego", calma), |e| {
            invitado(e);
            en_sala(e, |s| s.listo = true);
        }),
        con(foto("21-invitado-donde", "juego", calma), |e| {
            invitado(e);
            juego_en_sala(e, |j| j.mio = None);
        }),
        con(foto("22-invitado-abrir", "juego", calma), |e| {
            invitado(e);
            aloja(e, |s| s.anfitrion);
        }),
        foto("23-jugando", "jugando", calma),
        foto("24-sin-tarjeta", "sin-tarjeta", |t| {
            t.correr(1.6);
            Ok(())
        }),
        foto("25-reconectando", "reconectando", calma),
        con(foto("26-sala-ocho", "sala-llena", calma), |e| {
            portadas(e);
            en_sala(e, |s| s.gente.truncate(7));
        }),
        foto("27-sala-dieciseis", "sala-llena", calma),
        con(foto("28-nombres-del-mundo", "casa", calma), del_mundo),
        con(foto("29-sin-internet", "casa", calma), |e| {
            e.red = comun::api::Conexion::SinInternet;
        }),
        foto("30-tocayos", "tocayos", calma),
        foto("31-tocayos-persona", "tocayos", |t| {
            let v = amigo(t, "Marisol")?;
            hoja(t, Hoja::Persona(v));
            Ok(())
        }),
        foto("33-restos", "restos", calma),
        foto("34-atajo", "casa", |t| {
            t.correr(1.6);
            let ruta = carpeta_de_muestras().join("Carrera Lunar.LNK");
            std::fs::write(&ruta, "muestra")?;
            t.interfaz.soltar(&t.estudio.ctx().clone(), ruta);
            t.correr(1.);
            Ok(())
        }),
        foto("35-estorbado", "estorbado", abre!(Hoja::Agregar)),
        foto("36-archivo-ajeno", "casa", |t| {
            t.correr(1.6);
            let ruta = PathBuf::from("vacaciones.mp3");
            t.interfaz.soltar(&t.estudio.ctx().clone(), ruta);
            t.correr(0.8);
            Ok(())
        }),
        foto("40-agregar", "casa", |t| {
            for n in ["4539 1488 0343 6467", "0000 0000 0000 0000"] {
                t.mentira.mandar(Orden::AbrirEnlace(n.into()));
            }
            hoja(t, Hoja::Agregar);
            Ok(())
        }),
        foto("41-agregar-mal", "casa", |t| {
            hoja(t, Hoja::Agregar);
            t.tocar(Id::unique("agregar-campo"))?;
            t.estudio.escribir("4539 1488 0343 6468");
            t.correr(0.1);
            t.estudio.tecla(Key::Enter);
            t.correr(0.6);
            Ok(())
        }),
        foto("42-invitar", "sala", abre!(Hoja::Invitar)),
        foto("43-persona-casa", "casa", |t| {
            let v = amigo(t, "Valentina")?;
            hoja(t, Hoja::Persona(v));
            Ok(())
        }),
        foto("44-persona-despierta", "casa", |t| {
            let v = amigo(t, "Diego")?;
            hoja(t, Hoja::Persona(v));
            Ok(())
        }),
        foto("45-persona-dormida", "casa", |t| {
            let v = amigo(t, "Bruno")?;
            hoja(t, Hoja::Persona(v));
            Ok(())
        }),
        foto("45b-quitar-amigo", "casa", |t| {
            let v = amigo(t, "Bruno")?;
            hoja(t, Hoja::QuitarAmigo(v));
            Ok(())
        }),
        foto("46-persona-sala", "sala", |t| {
            let v = amigo(t, "Bruno")?;
            hoja(t, Hoja::Persona(v));
            Ok(())
        }),
        con(foto("47-lista-larga", "casa", abre!(Hoja::Lista)), multitud),
        foto("50-juegos", "sala", abre!(Hoja::Juegos)),
        con(foto("51-juegos-muchos", "casa", abre!(Hoja::Juegos)), |e| {
            portadas(e);
            muchos_juegos(e);
        }),
        con(
            foto("52-sin-juegos", "casa", |t| {
                hoja(t, Hoja::Juegos);
                t.correr(1.);
                Ok(())
            }),
            |e| e.juegos.clear(),
        ),
        foto("53-un-juego", "casa", |t| {
            hoja(t, Hoja::Juegos);
            t.tocar(Id::unique(("portada", Some(&"isla-de-cubos".to_owned()))))?;
            t.correr(1.);
            Ok(())
        }),
        foto("54-capsulas", "sala", capsulas::pestana),
        foto("54b-quitar-capsula", "sala", |t| {
            let id = capsula(t, ClaseCapsula::Servidor)?;
            capsulas::quitar(t, &id)
        }),
        foto("55-instalar-capsula", "casa", |t| {
            instalar(t, "Rally de Arena.burbuja")
        }),
        foto("55b-capsula-que-abre", "casa", |t| {
            instalar(t, "Fortaleza Polar.BURBUJA")
        }),
        foto("56-programa-capsula", "sala", capsulas::encender),
        foto("57-como-jugar", "sala", capsulas::como_jugar),
        foto("58-pastilla-servidor", "sala", |t| {
            let id = capsula(t, ClaseCapsula::Servidor)?;
            t.mentira.mandar(Orden::UsarCapsula { id, programa: None });
            t.correr(4.);
            Ok(())
        }),
        foto("60-escudo", "escudo", abre!(Hoja::Escudo)),
        foto("61-escudo-abajo", "escudo", |t| {
            hoja(t, Hoja::Escudo);
            t.estudio.raton(590., 400.);
            t.cuadro(1. / 60.);
            rueda(t, -600.);
            t.correr(0.8);
            t.tocar(Id::unique("puertas-cerradas"))?;
            t.estudio.raton(590., 400.);
            t.cuadro(1. / 60.);
            rueda(t, -600.);
            t.correr(0.8);
            Ok(())
        }),
        foto("62-escudo-vacio", "sala", abre!(Hoja::Escudo)),
        foto("70-tu", "casa", abre!(Hoja::Tu)),
        foto("71-tu-mas", "casa", hasta_abajo_en_tu),
        foto("72-antes-de-empezar", "casa", abre!(Hoja::AntesDeEmpezar)),
        foto("73-enlace-burbuja", "casa", |t| {
            t.correr(1.6);
            let de = amigo(t, "Valentina")?;
            let enlace = comun::enlace::de_burbuja(
                &de,
                &[7; 16],
                "Valentina",
                &Default::default(),
                Idioma::Es,
            );
            t.interfaz.enlace_de_fuera(enlace);
            t.correr(1.);
            Ok(())
        }),
        foto("74-enlace-amistad", "casa", |t| {
            t.correr(1.6);
            let enlace = comun::enlace::de_amistad(
                &Persona([9; 32]),
                "Alguien",
                &Default::default(),
                Idioma::Es,
            );
            t.interfaz.enlace_de_fuera(enlace);
            t.correr(1.);
            Ok(())
        }),
        foto("75-quitar", "casa", abre!(Hoja::Quitar)),
        foto("75b-quitar-todo", "casa", |t| {
            hoja(t, Hoja::Quitar);
            // El interruptor, contado desde abajo y desde el centro, que es como se acomoda la hoja.
            let v = t.estudio.ctx().viewport_rect();
            let p = v.center_bottom() + vec2(248., -326.);
            t.estudio.raton(p.x, p.y);
            t.correr(0.05);
            t.estudio.boton(p.x, p.y, true);
            t.correr(0.05);
            t.estudio.boton(p.x, p.y, false);
            t.correr(1.);
            Ok(())
        }),
        foto("76-avisos", "sala", |t| {
            t.correr(1.6);
            t.interfaz
                .soltar(&t.estudio.ctx().clone(), PathBuf::from("no existe.png"));
            t.correr(0.1);
            t.interfaz.enlace_de_fuera("burbuja://roto".into());
            t.correr(0.8);
            Ok(())
        }),
        foto("80-reventar", "sala", |t| {
            t.correr(1.6);
            t.mentira.mandar(Orden::Salir);
            t.correr(0.35);
            Ok(())
        }),
        foto("81-arrastrar", "sala", |t| {
            t.correr(1.6);
            let v = amigo(t, "Valentina")?;
            let clave = u64::from_le_bytes(v.0[..8].try_into()?) | 1 << 63;
            let p = t
                .donde(Id::unique(("burbuja", clave)))
                .context("no se ve")?;
            t.estudio.raton(p.x, p.y);
            t.correr(0.05);
            t.estudio.boton(p.x, p.y, true);
            for n in 0..30 {
                let k = n as f32 / 30.;
                t.estudio.raton(p.x + (590. - p.x) * k * 0.8, p.y + 60. * k);
                t.cuadro(1. / 60.);
            }
            t.correr(0.3);
            Ok(())
        }),
    ]
}

fn fotos(carpeta: &Path, filtro: &str, en_todas: Option<f32>) -> anyhow::Result<()> {
    std::fs::create_dir_all(carpeta)?;
    laminas::fotos(carpeta, filtro)?;
    // Medida, densidad, idioma, si todas o solo las principales, y las dos luces.
    let formatos = [
        ("1180", vec2(1180., 760.), 1., Idioma::Es, true),
        ("1180-en", vec2(1180., 760.), 1., Idioma::En, false),
        ("900", vec2(900., 600.), 1., Idioma::Es, false),
        ("900-en", vec2(900., 600.), 1., Idioma::En, false),
        ("1920", vec2(1920., 1080.), 1., Idioma::Es, false),
        ("1920-en", vec2(1920., 1080.), 1., Idioma::En, false),
        // De «13-sala», de noche, sale la primera imagen de cada README.
        ("1.5x", vec2(1180., 760.), 1.5, Idioma::Es, false),
        ("1.5x-en", vec2(1180., 760.), 1.5, Idioma::En, false),
        // Más bajas que la medida mínima: lo que queda libre en 1366×768 al 125 % y al 150 %, y en otras más chicas.
        ("1093", vec2(1093., 566.), 1., Idioma::Es, false),
        ("1093-en", vec2(1093., 566.), 1., Idioma::En, false),
        ("960", vec2(960., 492.), 1., Idioma::Es, false),
        ("960-en", vec2(960., 492.), 1., Idioma::En, false),
        ("911", vec2(911., 464.), 1., Idioma::Es, false),
        ("911-en", vec2(911., 464.), 1., Idioma::En, false),
        ("853", vec2(853., 432.), 1., Idioma::Es, false),
        ("853-en", vec2(853., 432.), 1., Idioma::En, false),
    ];
    for (marca, medida, densidad, idioma, siempre) in formatos {
        let densidad = en_todas.unwrap_or(densidad);
        let todas = todas().into_iter().chain(situaciones::todas());
        let todas = todas.chain(partida::todas()).chain(juegos::todas());
        for f in todas.chain(capsulas::todas()).chain(emulador::todas()) {
            let principal = [
                "02", "04", "06", "07", "08", "13", "14", "15b", "16", "17", "23", "25", "26",
                "27", "30", "33", "34", "35", "36", "40", "45b", "46", "50", "54", "55", "56",
                "57", "60", "61", "70", "72", "74", "75", "9", "a",
            ];
            // Las de los juegos, las cápsulas y el emulador son muchas: van todas en las dos medidas de siempre y, en las más bajas, las de instalar.
            let de_siempre = ["1180", "900"].iter().any(|m| marca.starts_with(m));
            let de_la_repisa = f.nombre.starts_with(['c', 'd', 'j'])
                && (de_siempre || medida.y < 600. && f.nombre.contains("-instalar-"));
            if !siempre && !de_la_repisa && !principal.iter().any(|p| f.nombre.starts_with(p)) {
                continue;
            }
            for (noche, luz) in [(0., "dia"), (1., "noche")] {
                let archivo = format!("{}-{marca}-{luz}.png", f.nombre);
                if !filtro.split(',').any(|x| archivo.contains(x)) {
                    continue;
                }
                let r = sacar(&f, medida, densidad, idioma, noche, &carpeta.join(&archivo));
                match r {
                    Ok(()) => println!("{archivo}"),
                    Err(e) => println!("{archivo}: {e:#}"),
                }
            }
        }
    }
    Ok(())
}

fn sacar(
    f: &Pantalla,
    medida: Vec2,
    densidad: f32,
    idioma: Idioma,
    noche: f32,
    ruta: &Path,
) -> anyhow::Result<()> {
    let mut t = Toma::nueva(Plan {
        escena: f.escena,
        medida,
        densidad,
        idioma,
        retoque: f.retoque,
        servicios: Box::new(Ninguno {
            instalable: f.instalada,
            con_permiso: f.quedo,
            version: f.version,
            ..Ninguno::default()
        }),
    })?;
    t.estudio.noche = noche;
    (f.actua)(&mut t)?;
    t.estudio.foto().save(ruta)?;
    Ok(())
}

fn rueda(t: &mut Toma, y: f32) {
    t.estudio.evento(eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(0., y),
        phase: eframe::egui::TouchPhase::Move,
        // Así llega en Windows y en Linux: no se pasa del final.
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: Default::default(),
    });
}

/// «Tú», con «Más ajustes» abierto.
fn hasta_abajo_en_tu(t: &mut Toma) -> anyhow::Result<()> {
    hoja(t, Hoja::Tu);
    t.estudio.raton(590., 400.);
    t.cuadro(1. / 60.);
    rueda(t, -600.);
    t.correr(0.8);
    t.tocar(Id::unique("mas-ajustes"))?;
    t.estudio.raton(590., 400.);
    t.cuadro(1. / 60.);
    rueda(t, -900.);
    t.correr(0.8);
    Ok(())
}

fn instalar(t: &mut Toma, archivo: &str) -> anyhow::Result<()> {
    t.correr(1.6);
    let ruta = carpeta_de_muestras().join(archivo);
    std::fs::write(&ruta, "muestra")?;
    t.interfaz.soltar(&t.estudio.ctx().clone(), ruta);
    t.correr(1.);
    Ok(())
}

fn amigo(t: &Toma, nombre: &str) -> anyhow::Result<Persona> {
    let e = t.mentira.estado();
    let a = e.amigos.iter().find(|a| a.nombre == nombre);
    a.map(|a| a.id).with_context(|| format!("no está {nombre}"))
}
fn capsula(t: &Toma, clase: ClaseCapsula) -> anyhow::Result<String> {
    let e = t.mentira.estado();
    let c = e.capsulas.iter().find(|c| c.clase == clase);
    c.map(|c| c.id.clone()).context("no hay de esa clase")
}
