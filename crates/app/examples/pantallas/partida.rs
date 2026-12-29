//! Quién aloja la partida, y la cápsula que se comparte con todos.
use super::*;
use comun::api::{Entrada, Estado};
use eframe::egui::Key;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub fn todas() -> Vec<Pantalla> {
    vec![
        foto("a01-nadie-aloja", "alojar", calma),
        foto("a01b-nadie-aloja-en-la-mia", "alojar-mia", calma),
        foto("a02-ya-estoy-listo", "alojar", |t| {
            calma(t)?;
            t.tocar(Id::unique("orilla-listo"))?;
            t.estudio.raton(5., 400.);
            t.correr(0.8);
            Ok(())
        }),
        foto("a02b-con-el-teclado", "alojar", |t| {
            calma(t)?;
            let chico = Id::unique("orilla-listo");
            t.estudio.ctx().memory_mut(|m| m.request_focus(chico));
            t.estudio.tecla(Key::ArrowDown);
            t.correr(0.5);
            Ok(())
        }),
        foto("a03-la-esta-creando", "creando", calma),
        // Su juego ya se ve abierto, y todavía no contesta.
        con(
            foto("a03b-se-tarda", "creando", |t| {
                calma(t)?;
                t.cuadro(61.);
                calma(t)
            }),
            |e| {
                portadas(e);
                en_sala(e, |s| {
                    let quien = s.aloja.map(|a| a.quien);
                    let suyo = s.gente.iter_mut().filter(|m| Some(m.id) == quien);
                    suyo.for_each(|m| m.jugando = true);
                });
            },
        ),
        foto("a04-entrar", "creada", calma),
        foto("a04b-quien-aloja", "creada", |t| {
            let e = t.mentira.estado();
            let aloja = e.sala.as_ref().and_then(|s| s.aloja);
            hoja(t, Hoja::Persona(aloja.context("nadie aloja")?.quien));
            Ok(())
        }),
        foto("a05-abrir-por-pasos", "creada-por-pasos", calma),
        con(
            foto("a05b-ya-juego-con-ella", "creada-por-pasos", calma),
            |e| {
                portadas(e);
                juego_en_sala(e, |j| j.abierto = true);
            },
        ),
        con(foto("a05c-antes-lo-cierro", "alojar", calma), |e| {
            portadas(e);
            juego_en_sala(e, |j| j.abierto = true);
            en_sala(e, |s| {
                (s.puedo_alojar, s.cierra_para_alojar) = (false, true)
            });
        }),
        foto("a06-alojo-yo", "alojo", calma),
        con(foto("a06b-alojo-sin-la-capsula", "alojo", calma), |e| {
            portadas(e);
            falta(e);
        }),
        // Tocó «Alojar» sin saber que Marisol ya la estaba creando.
        con(
            foto("a07-llego-primero", "creando", |t| {
                SE_SABE.store(false, Relaxed);
                t.correr(1.6);
                t.tocar(Id::unique("orilla-juego"))?;
                SE_SABE.store(true, Relaxed);
                t.estudio.raton(5., 400.);
                t.correr(1.);
                Ok(())
            }),
            |e| {
                portadas(e);
                if !SE_SABE.load(Relaxed) {
                    en_sala(e, |s| (s.aloja, s.puedo_alojar) = (None, true));
                }
            },
        ),
        con(foto("a08-burbuja-vieja", "alojar", calma), |e| {
            portadas(e);
            en_sala(e, |s| s.puedo_alojar = false);
        }),
        foto("a09-me-comparten", "oferta", leida),
        foto("a10-instalar-la-que-comparten", "oferta", ver_la_oferta),
        foto("a11-la-que-no-quise", "oferta", |t| {
            t.correr(1.);
            t.mentira.mandar(Orden::RechazarOferta);
            hoja(t, Hoja::ComoJugar);
            Ok(())
        }),
        foto("a12-compartir", "alojar-mia", abre!(Hoja::ComoJugar)),
        foto("a12b-compartida", "comparto", abre!(Hoja::ComoJugar)),
        foto(
            "a12c-a-uno-no-le-llega",
            "comparto-vieja",
            abre!(Hoja::ComoJugar),
        ),
        foto("a12d-la-tienen-todos", "alojar-mia", |t| {
            t.mentira.mandar(Orden::CompartirCapsula);
            t.correr(6.);
            hoja(t, Hoja::ComoJugar);
            Ok(())
        }),
        // Lo que dijo ya se fue: queda el aviso.
        foto("a12e-me-la-piden", "alojar-mia", |t| {
            t.correr(1.6);
            let (de, e) = (amigo(t, "Diego")?, t.mentira.estado());
            let suya = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
            let dice = textos::para(e.ajustes.idioma)
                .me_la_compartes(&suya.context("no hay cápsula")?.nombre);
            t.mentira.dice(de, dice);
            t.correr(12.);
            Ok(())
        }),
        foto(
            "a13-los-pasos-si-nadie-aloja",
            "alojar",
            abre!(Hoja::ComoJugar),
        ),
        con(foto("a20-largo-la-esta-creando", "creando", calma), largo),
        con(foto("a21-largo-entrar", "creada", calma), largo),
        con(
            foto("a22-largo-por-pasos", "creada-por-pasos", calma),
            largo,
        ),
        con(foto("a23-largo-me-comparten", "oferta", leida), largo),
        con(foto("a24-largo-instalar", "oferta", ver_la_oferta), largo),
        con(
            foto(
                "a25-largo-la-que-no-quise",
                "oferta",
                abre!(Hoja::ComoJugar),
            ),
            largo,
        ),
        con(foto("a26-largo-me-falta", "alojar", calma), |e| {
            largo(e);
            falta(e);
        }),
        con(
            foto("a27-largo-pedirla", "alojar", abre!(Hoja::ComoJugar)),
            |e| {
                largo(e);
                falta(e);
            },
        ),
        con(
            foto(
                "a28-largo-compartir",
                "comparto-vieja",
                abre!(Hoja::ComoJugar),
            ),
            |e| {
                largo(e);
                en_sala(e, |s| {
                    let r = s.capsula.as_mut().and_then(|c| c.reparto.as_mut());
                    r.into_iter().for_each(|r| r.ofrecida = false);
                });
            },
        ),
    ]
}

static SE_SABE: AtomicBool = AtomicBool::new(false);

/// Con la tarjeta ya puesta el tiempo que tarda en contestar.
pub fn leida(t: &mut Toma) -> anyhow::Result<()> {
    t.correr(3.2);
    Ok(())
}

/// La tarjeta de quien comparte es la única que hay.
pub fn ver_la_oferta(t: &mut Toma) -> anyhow::Result<()> {
    leida(t)?;
    t.tocar(Id::unique(("visita", 1u64)).with("si"))?;
    t.estudio.raton(5., 400.);
    t.correr(2.);
    Ok(())
}

/// El nombre más largo que puede tener quien aloja, comparte o abrió la burbuja, y el de un juego y su cápsula.
fn largo(e: &mut Estado) {
    portadas(e);
    let persona = "Maximiliano Alejandro R.";
    let juego = "Reinos de Arena II: Edición Completa del Décimo Aniversario";
    let Some(s) = &mut e.sala else { return };
    let quien = s.aloja.map_or(s.anfitrion, |a| a.quien);
    let suyos = s.gente.iter_mut().filter(|m| m.id == quien);
    suyos.for_each(|m| m.nombre = persona.into());
    let suyos = e.amigos.iter_mut().filter(|a| a.id == quien);
    suyos.for_each(|a| a.nombre = persona.into());
    if s.anfitrion == quien {
        s.nombre_anfitrion = persona.into();
    }
    s.juego.iter_mut().for_each(|j| j.nombre = juego.into());
    s.capsula.iter_mut().for_each(|c| c.nombre = juego.into());
    s.oferta.iter_mut().for_each(|o| o.nombre = juego.into());
}

fn falta(e: &mut Estado) {
    en_sala(e, |s| {
        (s.capsula.iter_mut()).for_each(|c| c.entrada = Entrada::FaltaCapsula);
    });
}
