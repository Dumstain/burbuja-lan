//! Lo que dice `release.json`, ya con su firma comprobada.
use super::firma;
use crate::unica::Version;
use anyhow::{Context, ensure};
use ed25519_dalek::VerifyingKey;
use serde::Deserialize;

/// Lo más que puede pesar un programa.
pub const TOPE_PROGRAMA: u64 = 100_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// El programa de Windows. En Linux lo pone el paquete.
    pub url: String,
    pub bytes: u64,
    pub sha256: [u8; 32],
}

#[derive(Deserialize)]
struct Escrito {
    version: String,
    archivos: Vec<Archivo>,
}
#[derive(Deserialize)]
struct Archivo {
    sistema: String,
    url: String,
    bytes: u64,
    sha256: String,
}

impl Release {
    /// Primero la firma: de lo que no firmó quien publica no se lee nada. `raiz`: de donde cuelgan las descargas.
    pub fn leer(
        texto: &[u8],
        firma: &[u8],
        llaves: &[VerifyingKey],
        raiz: &str,
    ) -> anyhow::Result<Release> {
        firma::revisar(texto, firma, llaves)?;
        Release::sin_firma(texto, raiz)
    }

    pub fn sin_firma(texto: &[u8], raiz: &str) -> anyhow::Result<Release> {
        let e: Escrito = serde_json::from_slice(texto)?;
        let version = version(&e.version).context("la versión está mal escrita")?;
        let a = e.archivos.into_iter().find(|a| a.sistema == "windows");
        let a = a.context("no trae el programa de Windows")?;
        // La versión tal como se escribe: una firma vieja no puede apuntar a otra parte del repositorio.
        let de_aqui = format!("{raiz}/download/v{}/", en_texto(version));
        let archivo = a.url.strip_prefix(&de_aqui);
        let limpio = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        ensure!(
            archivo.is_some_and(|n| !n.is_empty() && !n.starts_with('.') && n.chars().all(limpio)),
            "la dirección no es de esa versión"
        );
        ensure!(
            (1..=TOPE_PROGRAMA).contains(&a.bytes),
            "pesa lo que no debe"
        );
        Ok(Release {
            version,
            url: a.url,
            bytes: a.bytes,
            sha256: firma::de_hexa(&a.sha256).context("la huella está mal escrita")?,
        })
    }
}

pub fn en_texto([a, b, c]: Version) -> String {
    format!("{a}.{b}.{c}")
}

/// Solo como la escribe [`en_texto`].
pub fn version(texto: &str) -> Option<Version> {
    let n: Vec<u16> = texto.split('.').map_while(|n| n.parse().ok()).collect();
    let v = Version::try_from(n).ok()?;
    (en_texto(v) == texto).then_some(v)
}
