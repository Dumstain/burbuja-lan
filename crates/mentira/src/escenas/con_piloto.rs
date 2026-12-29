//! Las de GameCube y Wii: lo que ve quien aloja, lo que ve quien entra, y los tropiezos de cada quien.
use super::*;
use crate::piloto::ARCHIVO;
use comun::api::{ComoVa, PasoPiloto, Ronda, Tropiezo};

/// La cápsula de Dolphin puesta, y Dolphin entre mis juegos.
fn con_dolphin(mut m: Mundo, archivo: Option<&str>) -> Mundo {
    let capsula = capsulas::dolphin(false);
    let mut mio = datos::juego("Dolphin", Origen::Mano);
    mio.capsula = Some(capsula.id.clone());
    m.estado.juegos.insert(0, mio);
    m.estado.capsulas.push(capsula.clone());
    m.juego_de_sala("Dolphin");
    m.poner_en_sala(capsula);
    m.archivo_de_juego = archivo.map(Into::into);
    m.publicar();
    m
}

/// En mi burbuja, con Marisol y Diego.
fn mia() -> Mundo {
    let mut m = sala_sola();
    for p in [MARISOL, DIEGO] {
        m.sentar(p);
    }
    con_dolphin(m, Some(ARCHIVO))
}

fn en(mut m: Mundo, paso: PasoPiloto) -> Mundo {
    if let Some(p) = m.piloto() {
        p.paso = paso;
    }
    m
}

/// Esa persona ya tiene su sala abierta. Si soy yo, estoy en ella.
fn abierta(m: Mundo, quien: Id, ronda: Ronda) -> Mundo {
    let mut m = aloja(m, quien, true);
    m.sala_del_emulador(ronda);
    m.como_va(quien, true, ComoVa::Bien);
    if quien == m.estado.yo.id {
        m.abrir_juego();
        let mut m = en(m, PasoPiloto::EnSala);
        if let Some(p) = m.piloto() {
            p.solo_ese = true;
        }
        return m;
    }
    m
}

/// La mía, con lo que trae cada quien y si ya entró.
fn alojo(ronda: Ronda, marisol: (bool, ComoVa), diego: (bool, ComoVa)) -> Mundo {
    let m = mia();
    let yo = m.estado.yo.id;
    let mut m = abierta(m, yo, ronda);
    m.como_va(MARISOL.id(), marisol.0, marisol.1);
    m.como_va(DIEGO.id(), diego.0, diego.1);
    m
}
fn alojo_y_estan_todos(ronda: Ronda) -> Mundo {
    alojo(ronda, (true, ComoVa::Bien), (true, ComoVa::Bien))
}

/// La de Valentina, en su burbuja. Mateo ya entró.
fn aloja_valentina(ronda: Ronda) -> Mundo {
    let m = con_dolphin(con_valentina(), None);
    let mut m = abierta(m, VALENTINA.id(), ronda);
    m.como_va(MATEO.id(), true, ComoVa::Bien);
    m
}
fn estoy(mut m: Mundo, como: ComoVa) -> Mundo {
    let yo = m.estado.yo.id;
    m.como_va(yo, true, como);
    m.abrir_juego();
    en(m, PasoPiloto::EnSala)
}
fn otra_version(suya: &str, de_quien_aloja: &str) -> ComoVa {
    ComoVa::OtraVersion {
        suya: suya.into(),
        de_quien_aloja: de_quien_aloja.into(),
    }
}
/// Abrí la sala, y Burbuja no pudo seguir.
fn tropiezo(m: Mundo, t: Tropiezo) -> Mundo {
    let yo = m.estado.yo.id;
    en(aloja(m, yo, false), PasoPiloto::Tropezo(t))
}

pub(super) fn montar(nombre: &str) -> Option<Mundo> {
    let afuera = || (false, ComoVa::SinSaber);
    let m = match nombre {
        // La primera vez: todavía no digo cuál es mi juego.
        "dolphin-alojar" => {
            let mut m = mia();
            m.archivo_de_juego = None;
            m
        }
        "dolphin-abriendo" => {
            let m = mia();
            let yo = m.estado.yo.id;
            en(aloja(m, yo, false), PasoPiloto::Abriendo)
        }
        "dolphin-esperando" => alojo(Ronda::PorEmpezar, afuera(), afuera()),
        "dolphin-falta" => alojo(
            Ronda::PorEmpezar,
            (true, ComoVa::FaltaJuego),
            (false, otra_version("2609b", "2612")),
        ),
        "dolphin-otra-region" => alojo(
            Ronda::PorEmpezar,
            (true, ComoVa::OtraRegion),
            (true, ComoVa::Comparando),
        ),
        "dolphin-sin-saber" => alojo(
            Ronda::PorEmpezar,
            (true, ComoVa::Bien),
            (true, ComoVa::SinSaber),
        ),
        "dolphin-listos" => alojo_y_estan_todos(Ronda::PorEmpezar),
        "dolphin-empezando" => en(
            alojo_y_estan_todos(Ronda::PorEmpezar),
            PasoPiloto::Empezando,
        ),
        "dolphin-jugando" => alojo_y_estan_todos(Ronda::Jugando),
        "dolphin-otra-vez" => alojo_y_estan_todos(Ronda::Termino),
        "dolphin-pregunta" => tropiezo(
            mia(),
            Tropiezo::Pregunta("¿Quieres dejar de emular el juego actual?".into()),
        ),
        "dolphin-a-mano" => tropiezo(mia(), Tropiezo::NoPudo),
        "dolphin-no-se-deja" => tropiezo(mia(), Tropiezo::SinPermiso),
        // Diego llegó después, desde lejos, y el retraso de la sala no se dejó subir.
        "dolphin-lejos" => {
            let mut m = alojo_y_estan_todos(Ronda::PorEmpezar);
            m.piloto()?.lejos = Some(DIEGO.id());
            m
        }
        // El Firewall de Windows de Valentina no deja entrar a nadie.
        "dolphin-bloqueada" => {
            let mut m = aloja_valentina(Ronda::PorEmpezar);
            m.piloto()?.partida.as_mut()?.bloqueada = true;
            m.estado.sala.as_mut()?.aloja.as_mut()?.lista = false;
            m
        }

        "dolphin-entrar" => aloja_valentina(Ronda::PorEmpezar),
        "dolphin-entrando" => en(aloja_valentina(Ronda::PorEmpezar), PasoPiloto::Abriendo),
        "dolphin-dentro" => estoy(aloja_valentina(Ronda::PorEmpezar), ComoVa::Bien),
        "dolphin-me-falta" => {
            let mut m = estoy(aloja_valentina(Ronda::PorEmpezar), ComoVa::FaltaJuego);
            m.piloto()?.falta_archivo = true;
            m
        }
        "dolphin-mi-version" => {
            let mut m = aloja_valentina(Ronda::PorEmpezar);
            let yo = m.estado.yo.id;
            m.como_va(yo, false, otra_version("2609b", "2612"));
            m
        }
        // Llego con el juego andando.
        "dolphin-tarde" => aloja_valentina(Ronda::Jugando),
        "dolphin-cerro" => {
            let mut m = con_dolphin(con_valentina(), None);
            m.abrir_juego();
            let p = Problema::con(Codigo::CerroLaPartida, VALENTINA.nombre);
            m.estado.problema = Some(p);
            m
        }
        // Volvió a alojar, y sigo con la ventana de la sala que cerró.
        "dolphin-sala-de-antes" => {
            let mut m = aloja_valentina(Ronda::PorEmpezar);
            m.abrir_juego();
            en(m, PasoPiloto::Tropezo(Tropiezo::SalaDeAntes))
        }
        _ => return None,
    };
    Some(m)
}
