//! Los pases del faro de Cloudflare. Se piden solo cuando con alguien no hubo camino directo, y nunca con la conexión en Oculta.
use crate::novedad::red::todo;
use red::{Pase, Pases};
use reqwest::{Client, redirect::Policy};
use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, SystemTime},
};

const PASES: &str = "https://faro.burbujalan.com/pase";
/// Quien cambia de burbuja a cada rato no pide otro cada vez. Con la hora del reloj, porque en Linux `Instant` no cuenta el rato que la PC
/// estuvo suspendida.
static GUARDADO: Mutex<Option<(Pase, SystemTime)>> = Mutex::new(None);

pub fn pases() -> Pases {
    Pases::de(|| async {
        let guardado = GUARDADO
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(pase) = guardado.and_then(|(pase, desde)| lo_que_queda(pase, desde)) {
            return Some(pase);
        }
        let pase = pedir().await?;
        *GUARDADO.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((pase.clone(), SystemTime::now()));
        Some(pase)
    })
}

/// A media vida ya no se usa: es cuando la partida pide el que sigue. Tampoco si el reloj se movió hacia atrás.
fn lo_que_queda(mut pase: Pase, desde: SystemTime) -> Option<Pase> {
    let lleva = desde.elapsed().ok().filter(|t| *t < pase.dura / 2)?;
    pase.dura -= lleva;
    Some(pase)
}

/// Sin pase no pasa nada: la partida sigue por los faros de siempre.
async fn pedir() -> Option<Pase> {
    // El mismo cifrado que usa todo lo demás. Si ya está puesto, se queda.
    let _ = (*iroh::tls::default_provider()).clone().install_default();
    let cliente = Client::builder()
        .user_agent("Burbuja-LAN")
        .referer(false)
        .redirect(Policy::none())
        .https_only(true)
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let r = cliente.post(PASES).body("").send().await.ok()?;
    Pase::leer(std::str::from_utf8(&todo(r, 2048).await.ok()?).ok()?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_pase_viejo_no_se_usa() {
        let (ahora, minuto) = (SystemTime::now(), Duration::from_secs(60));
        let queda = |desde| {
            let pase = Pase::leer("turn.ejemplo.org:3478\nana\nclave\n1200").unwrap();
            lo_que_queda(pase, desde).map(|p| p.dura.as_secs())
        };
        let a_los_cinco = queda(ahora - minuto * 5).unwrap();
        assert!((840..=900).contains(&a_los_cinco), "{a_los_cinco}");
        assert_eq!(queda(ahora - minuto * 11), None);
        assert_eq!(queda(ahora + minuto * 60), None, "el reloj se movió");
    }
}
