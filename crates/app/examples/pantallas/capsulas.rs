//! La pantalla de cápsulas: la pestaña según cuántas tengo y cuál está puesta, una de cerca en cada estado, y las hojas de instalar,
//! quitar, encender y jugar.
use super::juegos::encima;
use super::*;
use app::piezas::{Fingir, fingir};
use eframe::egui::HoveredFile;
use partida::{leida, ver_la_oferta};

pub fn todas() -> Vec<Pantalla> {
    vec![
        // Cuántas tengo.
        foto("c01-capsulas-ninguna", "sin-capsulas", pestana),
        foto("c02-capsulas-una", "una-capsula", pestana),
        foto("c02b-capsulas-una-en-uso", "una-capsula", en_uso),
        foto("c03-capsulas-cinco", "cinco-capsulas", pestana),
        foto("c03b-capsulas-cinco-en-uso", "cinco-capsulas", en_uso),
        // Lo primero que ve quien no tiene ninguno de los juegos de las que vienen.
        con(
            foto(
                "c03c-capsulas-cinco-sin-sus-juegos",
                "cinco-capsulas",
                pestana,
            ),
            |e| {
                e.juegos.clear();
                e.capsulas.iter_mut().for_each(|c| c.falta_juego = true);
            },
        ),
        foto("c04-capsulas-ocho", "ocho-capsulas", pestana),
        foto("c04b-capsulas-ocho-abajo", "ocho-capsulas", pestana_abajo),
        foto("c05-capsulas-en-casa", "ocho-en-casa", pestana),
        foto("c06-capsulas-muchas", "muchas-capsulas", pestana),
        foto(
            "c06b-capsulas-muchas-abajo",
            "muchas-capsulas",
            pestana_abajo,
        ),
        foto("c06c-capsulas-muchas-a-la-mitad", "muchas-capsulas", |t| {
            pestana(t)?;
            baja(t, 150.);
            Ok(())
        }),
        foto("c06d-capsulas-muchas-buscando", "muchas-capsulas", |t| {
            pestana(t)?;
            t.tocar(Id::unique("juegos-buscar"))?;
            t.estudio.escribir("an");
            t.estudio.raton(5., 400.);
            t.correr(1.);
            Ok(())
        }),
        foto(
            "c06e-capsulas-muchas-nada-se-llama-asi",
            "muchas-capsulas",
            |t| {
                pestana(t)?;
                t.tocar(Id::unique("juegos-buscar"))?;
                t.estudio.escribir("zelda");
                t.estudio.raton(5., 400.);
                t.correr(1.);
                Ok(())
            },
        ),
        foto("c07-capsulas-tramposas", "capsulas-tramposas", pestana),
        foto(
            "c07b-capsulas-tramposas-abajo",
            "capsulas-tramposas",
            pestana_abajo,
        ),
        // Cuál está puesta, y quién la puso.
        foto("c10-capsulas-en-uso", "ocho-en-uso", pestana),
        foto("c10b-capsulas-en-uso-abajo", "ocho-en-uso", pestana_abajo),
        foto(
            "c10c-capsulas-el-mismo-encabezado",
            "ocho-en-uso",
            abre!(Hoja::Juegos),
        ),
        foto("c11-capsulas-sin-el-juego", "ocho-sin-juego", pestana),
        foto("c12-capsulas-por-compartir", "por-compartir", pestana),
        foto(
            "c12b-capsulas-por-compartir-pasos",
            "por-compartir",
            abre!(Hoja::ComoJugar),
        ),
        foto(
            "c13-capsulas-a-uno-no-le-llega",
            "por-compartir-vieja",
            pestana,
        ),
        foto(
            "c13b-capsulas-a-uno-no-le-llega-pasos",
            "por-compartir-vieja",
            abre!(Hoja::ComoJugar),
        ),
        // A Bruno le llegó y todavía no contesta.
        foto("c14-capsulas-recien-compartida", "por-compartir", |t| {
            t.mentira.mandar(Orden::CompartirCapsula);
            pestana(t)
        }),
        foto("c14b-capsulas-la-tienen-todos", "por-compartir", |t| {
            t.mentira.mandar(Orden::CompartirCapsula);
            t.correr(6.);
            pestana(t)
        }),
        foto("c15-capsulas-ajena", "ocho-ajena", pestana),
        foto("c16-capsulas-ajena-ahora-no", "oferta-servidor", |t| {
            t.mentira.mandar(Orden::RechazarOferta);
            pestana(t)
        }),
        foto("c17-capsulas-ajena-que-me-falta", "falta-capsula", pestana),
        // Una de cerca: lo que se puede hacer con ella depende de dónde estoy y de cómo está.
        foto("c40-capsulas-cerca-en-casa", "ocho-en-casa", |t| {
            de_cerca(t, "gamecube-dolphin")
        }),
        foto(
            "c40b-capsulas-cerca-en-casa-incluida",
            "ocho-en-casa",
            |t| de_cerca(t, "minecraft-java"),
        ),
        foto("c41-capsulas-cerca-sin-el-juego", "ocho-capsulas", |t| {
            de_cerca(t, "cod4")
        }),
        foto(
            "c41b-capsulas-cerca-en-casa-sin-el-juego",
            "ocho-en-casa",
            |t| de_cerca(t, "cod4"),
        ),
        foto("c42-capsulas-cerca-en-mi-burbuja", "ocho-capsulas", |t| {
            de_cerca(t, "left-4-dead-2")
        }),
        foto("c43-capsulas-cerca-en-uso", "por-compartir", |t| {
            de_cerca(t, "ascension-r")
        }),
        foto("c43b-capsulas-cerca-en-uso-incluida", "ocho-en-uso", |t| {
            de_cerca(t, "left-4-dead-2")
        }),
        foto(
            "c43c-capsulas-cerca-en-uso-sin-el-juego",
            "ocho-sin-juego",
            |t| {
                pestana(t)?;
                t.tocar(la_puesta(t)?)?;
                t.estudio.raton(5., 400.);
                t.correr(1.);
                Ok(())
            },
        ),
        foto(
            "c44-capsulas-cerca-recien-compartida",
            "por-compartir",
            |t| {
                t.mentira.mandar(Orden::CompartirCapsula);
                de_cerca(t, "ascension-r")
            },
        ),
        foto(
            "c44b-capsulas-cerca-la-tienen-todos",
            "por-compartir",
            |t| {
                t.mentira.mandar(Orden::CompartirCapsula);
                t.correr(6.);
                de_cerca(t, "ascension-r")
            },
        ),
        foto(
            "c45-capsulas-cerca-a-uno-no-le-llega",
            "por-compartir-vieja",
            |t| de_cerca(t, "ascension-r"),
        ),
        foto(
            "c45b-capsulas-cerca-con-la-burbuja-llena",
            "sala-llena",
            |t| {
                let id = con_servidor(t)?;
                de_cerca(t, &id)
            },
        ),
        foto("c46-capsulas-cerca-en-la-de-otro", "ocho-ajena", |t| {
            de_cerca(t, "gamecube-dolphin")
        }),
        foto("c46b-capsulas-cerca-ajena-sin-usar", "ocho-ajena", |t| {
            de_cerca(t, "blur")
        }),
        foto("c47-capsulas-cerca-al-tope", "capsulas-tramposas", |t| {
            de_cerca(t, "al-tope")
        }),
        foto(
            "c48-capsulas-cerca-quitada-de-la-burbuja",
            "por-compartir",
            |t| {
                de_cerca(t, "ascension-r")?;
                t.mentira.mandar(Orden::SoltarCapsula);
                t.correr(1.5);
                Ok(())
            },
        ),
        foto("c49-capsulas-con-el-teclado", "ocho-en-casa", |t| {
            pestana(t)?;
            let blur = Id::unique(("capsula", "blur"));
            t.estudio.ctx().memory_mut(|m| m.request_focus(blur));
            fingir(t.estudio.ctx(), blur, Fingir::Foco);
            t.correr(0.5);
            Ok(())
        }),
        // Antes de instalar una.
        foto("c20-capsulas-me-comparten", "oferta-servidor", leida),
        foto(
            "c20b-capsulas-me-comparten-al-tope",
            "oferta-tramposa",
            leida,
        ),
        foto(
            "c21-capsulas-instalar-servidor",
            "oferta-servidor",
            ver_la_oferta,
        ),
        foto(
            "c22-capsulas-instalar-reemplaza",
            "oferta-reemplaza",
            ver_la_oferta,
        ),
        // El botón de bajar, con el teclado: una pantalla en cada toque.
        foto(
            "c22a-capsulas-instalar-reemplaza-un-toque",
            "oferta-reemplaza",
            |t| {
                ver_la_oferta(t)?;
                for tecla in [Key::Tab, Key::Enter] {
                    t.estudio.tecla(tecla);
                    t.correr(1.);
                }
                Ok(())
            },
        ),
        foto(
            "c22b-capsulas-instalar-reemplaza-abajo",
            "oferta-reemplaza",
            |t| {
                ver_la_oferta(t)?;
                hasta_abajo(t);
                Ok(())
            },
        ),
        foto("c23-capsulas-instalar-programa", "ocho-en-casa", |t| {
            instalar(t, "Fortaleza Polar.burbuja")
        }),
        foto(
            "c23b-capsulas-instalar-programa-abajo",
            "ocho-en-casa",
            |t| {
                instalar(t, "Fortaleza Polar.burbuja")?;
                hasta_abajo(t);
                Ok(())
            },
        ),
        foto("c24-capsulas-ya-la-tengo", "ocho-en-casa", |t| {
            instalar(t, "n64-gopher64.burbuja")
        }),
        foto(
            "c25-capsulas-instalar-al-tope",
            "oferta-tramposa",
            ver_la_oferta,
        ),
        foto(
            "c25b-capsulas-instalar-al-tope-abajo",
            "oferta-tramposa",
            |t| {
                ver_la_oferta(t)?;
                hasta_abajo(t);
                Ok(())
            },
        ),
        foto("c26-capsulas-instalar-sin-espacios", "ocho-en-casa", |t| {
            instalar(t, "sin-espacios.burbuja")
        }),
        foto("c27-capsulas-instalar-en-blanco", "ocho-en-casa", |t| {
            instalar(t, "en-blanco.burbuja")
        }),
        foto("c28-capsulas-instalar-otras-letras", "ocho-en-casa", |t| {
            instalar(t, "otras-letras.burbuja")
        }),
        foto("c29-capsulas-instalar-impostora", "ocho-en-casa", |t| {
            instalar(t, "impostora.burbuja")
        }),
        // Lo demás.
        foto("c30-capsulas-soltando", "ocho-en-casa", |t| {
            calma(t)?;
            t.estudio.en_el_aire = vec![HoveredFile {
                path: Some("Fortaleza Polar.burbuja".into()),
                ..Default::default()
            }];
            calma(t)
        }),
        foto("c31-capsulas-quitar", "ocho-capsulas", |t| {
            quitar(t, "n64-gopher64")
        }),
        foto("c31b-capsulas-quitar-al-tope", "capsulas-tramposas", |t| {
            quitar(t, "al-tope")
        }),
        foto("c32-capsulas-encender", "sala", encender),
        foto(
            "c32b-capsulas-encender-al-tope",
            "capsulas-tramposas",
            encender,
        ),
        // El basurero de las que instaló la persona, con el ratón, con el teclado y en la que está puesta.
        foto("c34-capsulas-basurero", "ocho-en-casa", |t| {
            pestana(t)?;
            encima(t, Id::unique(("capsula", "gamecube-dolphin")))
        }),
        foto(
            "c34b-capsulas-basurero-con-el-teclado",
            "ocho-en-casa",
            |t| {
                pestana(t)?;
                let suya = Id::unique(("capsula", "n64-gopher64"));
                t.estudio.ctx().memory_mut(|m| m.request_focus(suya));
                t.correr(0.1);
                t.estudio.tecla(Key::Tab);
                t.correr(0.5);
                Ok(())
            },
        ),
        foto("c34c-capsulas-basurero-en-uso", "por-compartir", |t| {
            pestana(t)?;
            encima(t, la_puesta(t)?)
        }),
        // Usarla, cuadro por cuadro.
        foto("c50a-capsulas-usar-000", USAR, |t| usar(t, 0.)),
        foto("c50b-capsulas-usar-008", USAR, |t| usar(t, 0.08)),
        foto("c50c-capsulas-usar-022", USAR, |t| usar(t, 0.22)),
        foto("c50d-capsulas-usar-034", USAR, |t| usar(t, 0.34)),
        foto("c50e-capsulas-usar-048", USAR, |t| usar(t, 0.48)),
        foto("c50f-capsulas-usar-058", USAR, |t| usar(t, 0.58)),
        foto("c50g-capsulas-usar-072", USAR, |t| usar(t, 0.72)),
        foto("c50h-capsulas-usar-095", USAR, |t| usar(t, 0.95)),
        // Y de la repisa a su hoja.
        foto("c51a-capsulas-viaja-007", USAR, |t| viajar(t, 0.07)),
        foto("c51b-capsulas-viaja-016", USAR, |t| viajar(t, 0.16)),
        // Y de la hoja de instalar a la suya, donde usarla queda a un toque.
        foto("c52a-capsulas-instalada-012", "ocho-en-casa", |t| {
            instalada(t, 0.12)
        }),
        foto("c52b-capsulas-instalada-022", "ocho-en-casa", |t| {
            instalada(t, 0.22)
        }),
        foto("c52c-capsulas-instalada", "ocho-en-casa", |t| {
            instalada(t, 2.)
        }),
        foto("c33-capsulas-como-jugar", "sala", como_jugar),
        con(
            foto("c33a-capsulas-como-jugar-cerrado", "sala", |t| {
                con_servidor(t)?;
                hoja(t, Hoja::ComoJugar);
                Ok(())
            }),
            |e| {
                portadas(e);
                en_sala(e, |s| {
                    let puesta = s.capsula.as_mut();
                    if let Some(r) = puesta.and_then(|c| c.reparto.as_mut()) {
                        r.tienen = s.gente.iter().take(2).map(|m| m.id).collect();
                    }
                });
            },
        ),
        foto(
            "c33b-capsulas-como-jugar-al-tope",
            "capsulas-tramposas",
            abre!(Hoja::ComoJugar),
        ),
        foto(
            "c33c-capsulas-como-jugar-con-la-burbuja-llena",
            "sala-llena",
            |t| {
                con_servidor(t)?;
                hoja(t, Hoja::ComoJugar);
                Ok(())
            },
        ),
    ]
}

/// La pestaña Cápsulas, con el ratón lejos.
pub fn pestana(t: &mut Toma) -> anyhow::Result<()> {
    hoja(t, Hoja::Juegos);
    t.tocar(Id::unique("pestana-juegos").with(1usize))?;
    t.estudio.raton(5., 400.);
    t.correr(1.);
    Ok(())
}

/// Esa, de cerca, con el ratón lejos.
pub fn de_cerca(t: &mut Toma, id: &str) -> anyhow::Result<()> {
    pestana(t)?;
    // Si es la única, la pestaña ya es su hoja.
    if t.mentira.estado().capsulas.len() > 1 {
        tocar_en_la_hoja(t, Id::unique(("capsula", id)))?;
    }
    t.estudio.raton(5., 400.);
    t.correr(1.);
    Ok(())
}

/// Lo toca, bajando antes la hoja si ahí no se ve: en la ventana chica no cabe todo.
fn tocar_en_la_hoja(t: &mut Toma, id: Id) -> anyhow::Result<()> {
    let donde = t.donde(id).context("no está en la hoja")?;
    let falta = donde.y - (t.estudio.medida().y - 200.);
    if falta > 0. {
        baja(t, falta);
    }
    t.tocar(id)
}

fn la_puesta(t: &Toma) -> anyhow::Result<Id> {
    let e = t.mentira.estado();
    let puesta = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    Ok(Id::unique((
        "capsula",
        &puesta.context("no hay ninguna puesta")?.id,
    )))
}

/// Con la de Left 4 Dead 2 puesta en mi burbuja.
fn en_uso(t: &mut Toma) -> anyhow::Result<()> {
    let id = "left-4-dead-2".into();
    t.mentira.mandar(Orden::UsarCapsula { id, programa: None });
    pestana(t)
}

const USAR: &str = "ocho-capsulas";

/// La de Left 4 Dead 2, a tantos segundos de haberla usado.
fn usar(t: &mut Toma, segundos: f32) -> anyhow::Result<()> {
    de_cerca(t, "left-4-dead-2")?;
    if segundos == 0. {
        return Ok(());
    }
    tocar_en_la_hoja(t, Id::unique(("de-cerca-gel", "left-4-dead-2")))?;
    ya_van(t, segundos);
    Ok(())
}

/// Blur, la que está más lejos de su lugar, a tantos segundos de haberla tocado en la repisa.
fn viajar(t: &mut Toma, segundos: f32) -> anyhow::Result<()> {
    pestana(t)?;
    tocar_en_la_hoja(t, Id::unique(("capsula", "blur")))?;
    ya_van(t, segundos);
    Ok(())
}

/// La de un archivo, a tantos segundos de haber dicho que sí.
fn instalada(t: &mut Toma, segundos: f32) -> anyhow::Result<()> {
    instalar(t, "Fortaleza Polar.burbuja")?;
    hasta_abajo(t);
    t.tocar(Id::unique("instalar-gel"))?;
    ya_van(t, segundos);
    Ok(())
}

/// Hasta que pasen tantos segundos de haber tocado algo.
fn ya_van(t: &mut Toma, segundos: f32) {
    t.estudio.raton(5., 400.);
    // Al soltarlo pasaron dos cuadros.
    let mut falta = segundos - 2. / 60.;
    while falta > 1e-4 {
        t.cuadro(falta.min(1. / 60.));
        falta -= 1. / 60.;
    }
}

fn pestana_abajo(t: &mut Toma) -> anyhow::Result<()> {
    pestana(t)?;
    hasta_abajo(t);
    Ok(())
}

/// Hasta el final de la hoja, con el ratón lejos otra vez.
fn hasta_abajo(t: &mut Toma) {
    baja(t, 1e6);
}

fn baja(t: &mut Toma, cuanto: f32) {
    let centro = t.estudio.ctx().viewport_rect().center();
    t.estudio.raton(centro.x, centro.y);
    t.cuadro(1. / 60.);
    rueda(t, -cuanto);
    t.correr(0.8);
    t.estudio.raton(5., 400.);
    t.correr(0.5);
}

pub fn quitar(t: &mut Toma, id: &str) -> anyhow::Result<()> {
    de_cerca(t, id)?;
    tocar_en_la_hoja(t, Id::unique("quitar-de-esta-pc"))?;
    t.estudio.raton(5., 400.);
    t.correr(1.);
    Ok(())
}

/// La orden exacta, antes de encender un programa.
pub fn encender(t: &mut Toma) -> anyhow::Result<()> {
    t.correr(1.6);
    let id = capsula(t, ClaseCapsula::Programa)?;
    t.interfaz
        .preguntar_programa(id, PathBuf::from(r"D:\Servidores\polar\servidor.exe"));
    t.correr(1.);
    Ok(())
}

/// Pone en mi burbuja una que enciende un servidor, y espera a que esté listo.
fn con_servidor(t: &mut Toma) -> anyhow::Result<String> {
    let id = capsula(t, ClaseCapsula::Servidor)?;
    t.mentira.mandar(Orden::UsarCapsula {
        id: id.clone(),
        programa: None,
    });
    t.correr(2.);
    Ok(id)
}

/// Los pasos y lo que dice el servidor.
pub fn como_jugar(t: &mut Toma) -> anyhow::Result<()> {
    con_servidor(t)?;
    hoja(t, Hoja::ComoJugar);
    tocar_en_la_hoja(t, Id::unique("registro"))?;
    t.estudio.raton(5., 400.);
    t.correr(1.);
    Ok(())
}
