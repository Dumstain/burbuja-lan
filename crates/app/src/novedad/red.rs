//! Pedir por HTTPS, con todo medido: a dónde se puede ir, cuánto se recibe y cuánto se espera.
use super::{Release, Sitio};
use anyhow::{Context, ensure};
use reqwest::{Client, Response, Url, redirect::Policy};
use sha2::{Digest, Sha256};
use std::{future::Future, io::Write, time::Duration};

/// Lo más que se sigue a un servidor que manda a otra dirección.
const SALTOS: usize = 5;

/// Cuánto se espera cada cosa.
#[derive(Clone, Copy, Debug)]
pub struct Plazos {
    /// A que conteste el servidor, y a que siga hablando.
    pub silencio: Duration,
    /// A tener `release.json` completo, o su firma.
    pub corto: Duration,
    /// A tener el programa completo.
    pub largo: Duration,
}

/// Las de verdad: GitHub y el lugar donde guarda los archivos.
pub fn es_de_github(u: &Url) -> bool {
    let suyo = |h: &str| h == "github.com" || h.ends_with(".githubusercontent.com");
    u.scheme() == "https"
        && u.host_str().is_some_and(suyo)
        && u.port().is_none()
        && u.username().is_empty()
        && u.password().is_none()
}

pub fn esperar<T>(que: impl Future<Output = anyhow::Result<T>>) -> anyhow::Result<T> {
    let turnos = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    turnos.block_on(que)
}

/// Vuelve en cuanto el servidor empieza a contestar.
pub async fn pedir(sitio: &Sitio, url: &str, plazo: Duration) -> anyhow::Result<Response> {
    let (url, pasa) = (Url::parse(url)?, sitio.pasa);
    ensure!(pasa(&url), "esa dirección no es de quien publica Burbuja");
    // El mismo cifrado que usa todo lo demás. Si ya está puesto, se queda.
    let _ = (*iroh::tls::default_provider()).clone().install_default();
    let saltos = Policy::custom(move |a| {
        if a.previous().len() > SALTOS {
            a.error("demasiados saltos")
        } else if pasa(a.url()) {
            a.follow()
        } else {
            a.error("salta a otro servidor")
        }
    });
    let cliente = Client::builder()
        .user_agent("Burbuja-LAN")
        .referer(false)
        .redirect(saltos)
        .https_only(url.scheme() == "https")
        .connect_timeout(sitio.plazos.silencio)
        .read_timeout(sitio.plazos.silencio)
        .timeout(plazo)
        .build()?;
    Ok(cliente.get(url).send().await?)
}

/// Algo chico, completo en memoria.
pub async fn todo(mut r: Response, tope: usize) -> anyhow::Result<Vec<u8>> {
    ensure!(r.status().is_success(), "contestó {}", r.status());
    let mut v = vec![];
    while let Some(trozo) = r.chunk().await? {
        ensure!(
            v.len() + trozo.len() <= tope,
            "es más grande de lo que debe"
        );
        v.extend_from_slice(&trozo);
    }
    Ok(v)
}

/// El programa: justo lo que mide y suma el que se publicó. `va` recibe el porcentaje cada vez que cambia y dice si se sigue.
pub async fn a_un_archivo(
    mut r: Response,
    dice: &Release,
    donde: &mut dyn Write,
    va: &mut dyn FnMut(u8) -> bool,
) -> anyhow::Result<()> {
    ensure!(r.status().is_success(), "contestó {}", r.status());
    let (mut van, mut dicho, mut suma) = (0u64, 0, Sha256::new());
    while let Some(trozo) = r.chunk().await? {
        van += trozo.len() as u64;
        ensure!(van <= dice.bytes, "es más grande de lo que dice");
        donde.write_all(&trozo).context("no se pudo guardar")?;
        suma.update(&trozo);
        let ciento = (van * 100 / dice.bytes) as u8;
        if ciento != dicho {
            dicho = ciento;
            ensure!(va(ciento), "la persona ya no quiso");
        }
    }
    ensure!(van == dice.bytes, "llegó cortado");
    ensure!(
        suma.finalize()[..] == dice.sha256,
        "no es el archivo que se publicó"
    );
    Ok(())
}
