//! Las de la pantalla de cápsulas: cuántas tengo, cuál está puesta y quién la puso, y las que me ofrecen.
use super::*;
use comun::api::Capsula;

/// La de ejemplo con ese id.
fn una(id: &str) -> Option<Capsula> {
    capsulas::todas(false).into_iter().find(|c| c.id == id)
}

/// Tengo estas cápsulas, y casi todos sus juegos.
fn con(mut m: Mundo, mias: Vec<Capsula>) -> Mundo {
    m.estado.juegos = capsulas::juegos(&mias);
    m.estado.capsulas = mias;
    m
}

/// Está puesta en la burbuja, con su juego y con su servidor ya listo.
fn puesta(mut m: Mundo, capsula: Capsula) -> Mundo {
    let mut mios = m.estado.juegos.iter();
    let suyo = mios.find(|j| j.capsula.as_ref() == Some(&capsula.id));
    let juego = suyo.map_or(&capsula.nombre, |j| &j.nombre).clone();
    m.juego_de_sala(&juego);
    m.poner_en_sala(capsula);
    let suya = m.estado.sala.as_mut().and_then(|s| s.capsula.as_mut());
    if let Some(servidor) = suya.and_then(|c| c.servidor.as_mut()) {
        *servidor = EstadoServidor::Listo;
    }
    m
}

pub(super) fn montar(nombre: &str) -> Option<Mundo> {
    let ocho = |m| con(m, capsulas::ocho(false));
    let m = match nombre {
        // Así llega una Burbuja que no trae ninguna: juegos sí, cápsulas todavía no.
        "sin-capsulas" => con(casa(), Vec::new()),
        "una-capsula" => con(sala(), vec![una("left-4-dead-2")?]),
        "cinco-capsulas" => {
            let mut cinco = capsulas::ocho(false);
            cinco.retain(|c| c.incluida);
            con(sala(), cinco)
        }
        "ocho-capsulas" => ocho(sala()),
        "ocho-en-casa" => ocho(casa()),
        "ocho-en-uso" => listos(puesta(ocho(sala()), una("left-4-dead-2")?)),
        "ocho-sin-juego" => puesta(ocho(sala()), una("cod4")?),
        // La puso Valentina, y la tengo.
        "ocho-ajena" => puesta(ocho(con_valentina()), una("gamecube-dolphin")?),
        "muchas-capsulas" => {
            let m = con(sala(), capsulas::veinticuatro(false));
            puesta(m, una("left-4-dead-2")?)
        }
        // Dos ya la tenían. A Bruno le puede llegar o, con una Burbuja vieja, no.
        "por-compartir" => la_tienen_dos(puesta(ocho(sala()), una("ascension-r")?), false, &[]),
        "por-compartir-vieja" => {
            let m = puesta(ocho(sala()), una("ascension-r")?);
            la_tienen_dos(m, false, &[BRUNO])
        }
        "oferta-servidor" => me_ofrece(puesta(ocho(con_valentina()), una("isla-de-cubos")?)),
        "oferta-reemplaza" => {
            let vieja = capsulas::ascension_vieja(false);
            let tengo = |c: Capsula| if c.id == vieja.id { vieja.clone() } else { c };
            let mias = capsulas::ocho(false).into_iter().map(tengo).collect();
            me_ofrece(puesta(con(con_valentina(), mias), una("ascension-r")?))
        }
        "oferta-tramposa" => me_ofrece(puesta(ocho(con_valentina()), una("al-tope")?)),
        "capsulas-tramposas" => puesta(con(sala(), capsulas::tramposas(false)), una("al-tope")?),
        _ => return None,
    };
    Some(m)
}
