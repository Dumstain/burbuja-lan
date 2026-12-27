//! Secuencias para grabar videos. Pensadas para ir una detrás de otra, empezando en la escena «casa».
use crate::{
    agenda::Accion,
    datos::{DIEGO, INES, MARISOL},
    mundo::Mundo,
};
use comun::api::Orden;
use std::time::Duration;

pub const GUIONES: [&str; 4] = ["abrir-sala", "invitar", "entra-gente", "a-jugar"];

/// Los pasos con su momento en milisegundos, y cuánto dura el guion entero.
fn pasos(nombre: &str) -> Option<(Vec<(u64, Accion)>, u64)> {
    let abrir = || Accion::Mandar(Orden::AbrirSala);
    Some(match nombre {
        "abrir-sala" => (vec![(600, abrir())], 3_500),
        "invitar" => (
            vec![
                (0, abrir()),
                (900, Accion::Invitado(MARISOL.id())),
                (1_900, Accion::Invitado(DIEGO.id())),
            ],
            3_000,
        ),
        "entra-gente" => (
            vec![
                (500, Accion::Entra(MARISOL.id())),
                (2_200, Accion::Entra(DIEGO.id())),
                (3_500, Accion::Dice(MARISOL.id(), "Ya estoy", "I'm in")),
                (4_200, Accion::Despierta(INES.id())),
                (5_200, Accion::Toca(INES.id())),
                (
                    6_800,
                    Accion::Mandar(Orden::ContestarToque {
                        de: INES.id(),
                        pasa: true,
                    }),
                ),
            ],
            9_000,
        ),
        "a-jugar" => (
            vec![
                (
                    500,
                    Accion::Mandar(Orden::ElegirJuego("carrera-lunar".into())),
                ),
                (5_500, Accion::Dice(DIEGO.id(), "Dale", "Let's go")),
                (6_500, Accion::Mandar(Orden::Jugar)),
            ],
            11_000,
        ),
        _ => return None,
    })
}

pub(crate) fn empezar(mundo: &mut Mundo, nombre: &str) -> Option<Duration> {
    let (pasos, dura) = pasos(nombre)?;
    let desde = mundo.fin_guion.max(mundo.ahora);
    for (ms, accion) in pasos {
        mundo
            .agenda
            .poner(desde + Duration::from_millis(ms), accion);
    }
    mundo.fin_guion = desde + Duration::from_millis(dura);
    Some(mundo.fin_guion - mundo.ahora)
}
