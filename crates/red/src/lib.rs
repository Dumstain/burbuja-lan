//! Conexiones entre personas, cifradas de punta a punta con [iroh](https://iroh.computer).
//!
//! Hay dos extremos y conviene no confundirlos:
//!
//! | | [`Puerta`] | [`Cable`] |
//! |---|---|---|
//! | Para qué | amistad, presencia, invitaciones, «déjame entrar» | la sala: control y paquetes del juego |
//! | Llave | la de identidad, siempre la misma | nueva en cada sala |
//! | Camino | solo por puente: no tiene IP que enseñar | directo, con respaldo por puente |
//! | Quién entra | cualquiera, con límites si no es amigo | solo las llaves permitidas |
//! | Da | [`Hilo`] | [`Enlace`] = un [`Hilo`] de control + paquetes |
//!
//! # Uso
//!
//! ```no_run
//! # use red::*; use std::collections::HashSet; use serde::{Serialize, Deserialize};
//! # #[derive(Serialize, Deserialize)] enum Mensaje { Hola, Aqui(Senas) }
//! # async fn f(llave: Llave, amigos: HashSet<comun::Id>, amigo: comun::Id) -> Result<(), Box<dyn std::error::Error>> {
//! // Al arrancar el programa.
//! let puerta = Puerta::abrir(OpcionesPuerta::nuevas(llave, Puentes::Publicos, amigos)).await?;
//! let id = puerta.buscar_numero("4242 4242 4242 4242".parse()?).await?;
//! let hilo = puerta.llamar(id).await?;
//! hilo.mandar(&Mensaje::Hola).await?;
//!
//! // Al entrar a una sala: cada lado abre su cable y se pasan las señas por la puerta.
//! let cable = Cable::abrir(OpcionesCable::default()).await?;
//! hilo.mandar(&Mensaje::Aqui(cable.senas().await?)).await?;
//! let Mensaje::Aqui(suyas) = hilo.recibir().await? else { return Ok(()) };
//! cable.permitir(&suyas);
//! let enlace = if cable.me_toca_llamar(suyas.id()) {
//!     cable.llamar(&suyas).await?
//! } else {
//!     cable.contestar().await.ok_or("se cerró el cable")?
//! };
//! enlace.mandar_paquete(0, false, b"un paquete IP");
//! let paquete = enlace.recibir_paquete().await?;
//! # Ok(()) }
//! ```
//!
//! # Lo que hay que saber
//!
//! - **Soltar es cortar.** Un [`Hilo`], un [`Enlace`], la [`Puerta`] o el [`Cable`] se cierran al soltarlos. Para que
//!   lo último que se mandó alcance a llegar, llama antes a su `cerrar().await`.
//! - **Se comparten con `Arc`.** Todos los métodos piden `&self`, y cancelar cualquier espera (`select!`) es seguro.
//! - **[`ErrorHilo::NoSeEntiende`] no es el final**: llegó un mensaje de una versión más nueva y se puede seguir.
//!   `postcard` no sabe rellenar variantes desconocidas; esto es lo que hace que una versión nueva no rompa a la vieja.
//! - **Quien llama espera a que el otro lo acepte.** Si `llamar` da `Ok`, el otro lado ya nos dejó pasar.
//! - **Si los dos se llaman a la vez** por la puerta quedan dos hilos: quédate con el que diga [`gana_mi_llamada`].
//! - **`permitir` antes de intercambiar señas.** Si el que llama se adelanta, recibe [`Error::NoPermitido`] y hay que
//!   reintentar al cabo de un momento.
//! - **La IP.** [`Senas`] la lleva. Aparte de eso, nada de lo que devuelve este crate contiene direcciones: errores y
//!   cierres se pueden registrar. Los registros propios de iroh sí las escriben: apágalos (`iroh=off,noq=off,…`).
//!
//! Para probar sin internet, la característica `pruebas` trae `Escenario`: un puente y un directorio dentro de la PC.

mod cable;
mod cierre;
mod directorio;
mod enlace;
#[cfg(any(test, feature = "pruebas"))]
mod escenario;
mod freno;
mod hilo;
mod llave;
mod numero;
mod prestada;
mod puentes;
mod puerta;
mod registro;
mod senas;
mod trozos;

#[cfg(test)]
mod pruebas;

pub use cable::{Cable, OpcionesCable};
pub use cierre::{Cierre, Error, ErrorHilo, ErrorNumero, Motivo};
pub use enlace::{Enlace, EstadoEnlace, Vista};
#[cfg(any(test, feature = "pruebas"))]
pub use escenario::{Escenario, Local};
pub use hilo::Hilo;
pub use llave::Llave;
pub use numero::{Numero, NumeroMalo};
pub use prestada::{Pase, Pases};
pub use puentes::{Distancias, PuenteMalo, PuentePropio, Puentes, mejor_para_los_dos};
pub use puerta::{OpcionesPuerta, Puerta};
pub use registro::Limites;
pub use senas::Senas;
pub use trozos::{PAQUETE_MAXIMO, Paquete};

use comun::Id;

/// Si dos personas se llamaron a la vez, las dos se quedan con la conexión que inició la llave menor. Con
/// [`Hilo::llame_yo`], cada lado sabe cuál de sus dos hilos soltar sin ponerse de acuerdo.
pub fn gana_mi_llamada(yo: Id, otro: Id) -> bool {
    yo < otro
}

/// Al soltar sin haber cerrado, iroh dejaría a los demás esperando a que se agote el tiempo.
fn cerrar_al_soltar(ep: &iroh::Endpoint) {
    if let (false, Ok(r)) = (ep.is_closed(), tokio::runtime::Handle::try_current()) {
        let ep = ep.clone();
        r.spawn(async move { ep.close().await });
    }
}
