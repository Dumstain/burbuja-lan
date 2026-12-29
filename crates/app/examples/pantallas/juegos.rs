//! Mis juegos: la repisa con uno que no se encuentra y dos que se llaman igual, el «…» de una portada y la hoja de cada uno.
use super::*;
use comun::api::{Estado, Origen};

pub fn todas() -> Vec<Pantalla> {
    let perdido = "juego-perdido";
    vec![
        foto("j01-lista-con-uno-que-falta", perdido, lista),
        foto("j02-el-que-falta-de-cerca", perdido, |t| {
            de_cerca(t, "isla-de-cubos")
        }),
        foto("j03-uno-normal-en-mi-burbuja", perdido, |t| {
            de_cerca(t, "f-brica-de-nubes-1.8")
        }),
        foto("j04-lista-con-su-boton", "sala", |t| {
            lista(t)?;
            encima(t, portada("carrera-lunar"))
        }),
        foto("j04b-lista-con-su-boton-y-el-teclado", "sala", |t| {
            lista(t)?;
            let suya = portada("isla-de-cubos");
            t.estudio.ctx().memory_mut(|m| m.request_focus(suya));
            t.correr(0.1);
            t.estudio.tecla(Key::Tab);
            t.correr(0.5);
            Ok(())
        }),
        con(
            foto("j05-el-de-mi-burbuja", "juego", |t| de_cerca(t, "cometa")),
            |e| e.juegos[0].origen = Origen::Mano,
        ),
        con(
            foto("j05b-el-que-estoy-jugando", "jugando", |t| {
                de_cerca(t, "cometa")
            }),
            |e| e.juegos[0].origen = Origen::Mano,
        ),
        con(
            foto("j06-uno-en-la-de-alguien-mas", "juego", |t| {
                de_cerca(t, "isla-de-cubos")
            }),
            |e| {
                invitado(e);
                juego_en_sala(e, |j| j.mio = None);
            },
        ),
        foto("j07-uno-en-casa", "casa", |t| de_cerca(t, "isla-de-cubos")),
        foto("j08-donde-esta", perdido, calma),
        con(
            foto("j09-dos-con-el-mismo-nombre", "casa", lista),
            dos_dolphin,
        ),
        con(
            foto("j10-el-que-falta-en-casa", "casa", |t| {
                de_cerca(t, "isla-de-cubos")
            }),
            |e| {
                portadas(e);
                for j in &mut e.juegos {
                    j.falta = j.origen == Origen::Mano;
                }
            },
        ),
    ]
}

/// Los dos están en una carpeta que se llama igual: se distinguen por la de más afuera.
fn dos_dolphin(e: &mut Estado) {
    portadas(e);
    for (id, afuera) in [("dolphin", "Emuladores"), ("dolphin-2", "Respaldo")] {
        let mut j = e.juegos[1].clone();
        (j.id, j.nombre) = (id.into(), "Dolphin".into());
        (j.imagen, j.usado) = (None, None);
        j.carpetas = vec![afuera.into(), "Dolphin".into()];
        e.juegos.push(j);
    }
}

fn portada(id: &str) -> Id {
    Id::unique(("portada", Some(&id.to_owned())))
}

/// La repisa, con los instalados ya en su lugar: al terminar de buscarlos entran más y se acomodan.
fn lista(t: &mut Toma) -> anyhow::Result<()> {
    hoja(t, Hoja::Juegos);
    t.correr(2.);
    Ok(())
}

/// Su hoja, con el botón de su portada y el ratón lejos.
fn de_cerca(t: &mut Toma, id: &str) -> anyhow::Result<()> {
    lista(t)?;
    encima(t, portada(id))?;
    t.tocar(portada(id).with("esquina"))?;
    t.estudio.raton(5., 400.);
    t.correr(1.);
    Ok(())
}

/// El ratón encima de esa pieza.
pub fn encima(t: &mut Toma, id: Id) -> anyhow::Result<()> {
    let p = t.donde(id).context("no está en la hoja")?;
    t.estudio.raton(p.x, p.y);
    t.correr(0.6);
    Ok(())
}
