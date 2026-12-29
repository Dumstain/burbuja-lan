//! Cada código de problema, en palabras.
use crate::{Frases, Lengua};
use comun::api::{Codigo, Problema};

impl Frases {
    pub fn problema(&self, p: &Problema) -> String {
        let en = self.lengua == Lengua::En;
        let t = |es: &str, ingles: &str| String::from(if en { ingles } else { es });
        let dato = p.dato.as_deref().map(str::trim).filter(|d| !d.is_empty());
        // Sin nombre, la frase tiene que seguir leyéndose bien.
        let quien = dato.unwrap_or(if en { "That person" } else { "Esa persona" });
        match p.codigo {
            Codigo::SinInternet => t("No hay internet.", "No internet."),
            Codigo::NumeroMalEscrito => t(
                "A ese número le falta o le sobra algo.",
                "That number doesn’t look right.",
            ),
            Codigo::EnlaceNoSirve => t(
                "Ese enlace no es de Burbuja o ya no sirve.",
                "That link isn’t from Burbuja, or it no longer works.",
            ),
            Codigo::EresTu => t("Ese eres tú.", "That’s you."),
            Codigo::YaSonAmigos => t(
                "Ya se tienen agregados.",
                "You’ve already added each other.",
            ),
            Codigo::AmigoDormido if en => format!("{quien} doesn’t have Burbuja open."),
            Codigo::AmigoDormido => format!("{quien} tiene Burbuja cerrada."),
            Codigo::SalaCerrada => t("Esa burbuja ya se cerró.", "That bubble has closed."),
            Codigo::SalaLlena => t("Esa burbuja está llena.", "That bubble is full."),
            Codigo::NoTeDejaronPasar if en => format!("{quien} didn’t let you in."),
            Codigo::NoTeDejaronPasar => format!("{quien} no te abrió."),
            Codigo::EsperaUnPoco => t(
                "Espera un momento para decir otra cosa.",
                "Wait a moment before saying something else.",
            ),
            Codigo::TeSacaron if en => format!("{quien} removed you from the bubble."),
            Codigo::TeSacaron => format!("{quien} te sacó de la burbuja."),
            Codigo::VersionDistinta if en => {
                format!("{quien} has a different version of Burbuja. You both need to update.")
            }
            Codigo::VersionDistinta => {
                format!("{quien} tiene otra versión de Burbuja. Actualicen los dos.")
            }
            Codigo::PermisoNegado => t(
                "Sin ese permiso los juegos no se ven entre sí.",
                "Without that permission, games can’t see each other.",
            ),
            Codigo::RestosSeQuedan => t(
                "Sin ese permiso la regla se queda donde está.",
                "Without that permission, the rule stays where it is.",
            ),
            Codigo::TarjetaFallo => t(
                "No se pudo crear la red de la burbuja.",
                "Couldn’t create the bubble’s network.",
            ),
            Codigo::RedChoca => t(
                "La red de tu casa usa los mismos números que esta burbuja. Hay que cerrarla y abrir otra.",
                "Your home network uses the same numbers as this bubble. Close it and open another one.",
            ),
            Codigo::NoHayCamino if en => {
                format!("Couldn’t reach {}.", dato.unwrap_or("that person"))
            }
            Codigo::NoHayCamino => {
                format!("No se pudo llegar a {}.", dato.unwrap_or("esa persona"))
            }
            Codigo::NombreVacio => t("Escribe un nombre.", "Type a name."),
            Codigo::FotoNoSirve => t(
                "Esa imagen no se pudo leer.",
                "That image couldn’t be read.",
            ),
            Codigo::JuegoNoEsta => t(
                "No encuentro ese juego. Dime dónde está.",
                "Can’t find that game. Show me where it is.",
            ),
            Codigo::JuegoNoAbrio if en => format!("{} didn’t open.", dato.unwrap_or("The game")),
            Codigo::JuegoNoAbrio => format!("{} no abrió.", dato.unwrap_or("El juego")),
            Codigo::JuegoSinPermiso if en => format!(
                "{} didn’t open because you said no to the permission.",
                dato.unwrap_or("The game")
            ),
            Codigo::JuegoSinPermiso => format!(
                "{} no abrió porque dijiste que no al permiso.",
                dato.unwrap_or("El juego")
            ),
            Codigo::YaAlojan if en => format!("{} got there first.", dato.unwrap_or("Someone")),
            Codigo::YaAlojan => format!("{} llegó primero.", dato.unwrap_or("Alguien")),
            Codigo::JuegoTarda if en => format!(
                "{} is taking a while to open. Meanwhile, someone else can host.",
                dato.unwrap_or("The game")
            ),
            Codigo::JuegoTarda => format!(
                "{} tarda en abrir. Mientras tanto, puede alojar otra persona.",
                dato.unwrap_or("El juego")
            ),
            Codigo::ArchivoNoSirve => t(
                "Ese archivo no es de un juego que se pueda abrir, o ya no está.",
                "That file isn’t from a game that can be opened, or it’s gone.",
            ),
            Codigo::NoEmpezo if en => {
                format!("It didn’t start: {} is missing.", dato.unwrap_or("someone"))
            }
            Codigo::NoEmpezo => format!("No empezó: falta {}.", dato.unwrap_or("alguien")),
            Codigo::CerroLaPartida if en => format!("{quien} closed the match."),
            Codigo::CerroLaPartida => format!("{quien} cerró la partida."),
            Codigo::SeCortoLaPartida if en => {
                format!("You lost the connection to {quien}’s match.")
            }
            Codigo::SeCortoLaPartida => {
                format!("Se cortó la conexión con la partida de {quien}.")
            }
            Codigo::OtroJuego => t(
                "Ese no es el juego de esta partida, o es de otra región.",
                "That isn’t this match’s game, or it’s from another region.",
            ),
            Codigo::CapsulaNoSirve => match dato {
                Some(d) if en => format!("That capsule has a problem: {d}."),
                Some(d) => format!("Esa cápsula tiene un error: {d}."),
                None => t("Esa cápsula tiene un error.", "That capsule has a problem."),
            },
            Codigo::CapsulaPesada => t(
                "Esa cápsula pesa más de 250 KB y así no se puede mandar.",
                "That capsule is larger than 250 KB, too big to send.",
            ),
            Codigo::CapsulaFallo => t(
                "El servidor de la cápsula se cayó.",
                "The capsule’s server crashed.",
            ),
            Codigo::PuenteNoSirve => {
                t("Ese faro no contesta.", "That lighthouse isn’t responding.")
            }
            Codigo::NoSeGuarda => t(
                "No se pudo guardar en el disco. Lo sigo intentando.",
                "Couldn’t save to disk. Still trying.",
            ),
            // `dato` lleva detalle técnico: no es para la pantalla.
            Codigo::Interno => t(
                "Algo salió mal. Vuelve a intentarlo.",
                "Something went wrong. Try again.",
            ),
        }
    }
}
