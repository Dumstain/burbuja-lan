//! Enterarse de que hay una Burbuja más nueva, bajarla, comprobarla y abrirla. Cuándo, lo decide la interfaz; aquí nada
//! empieza solo, y todo tarda: se llama desde otro hilo.
//!
//! De fuera no se le cree a nadie. `release.json` vale solo con la firma de quien publica ([`firma`]), y el programa solo si
//! mide y suma lo que dice ahí. Lo que quedó en el disco se comprueba otra vez antes de usarlo.
pub mod firma;
pub(crate) mod red;
mod release;

pub use red::Plazos;
pub use release::{Release, en_texto};

use crate::{
    sistema::crear_carpeta,
    unica::{Version, mi_version},
};
use anyhow::{Context, ensure};
use ed25519_dalek::VerifyingKey;
use release::version;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const DIA: u64 = 24 * 60 * 60;
const TOPE_RELEASE: usize = 64 * 1024;
const TOPE_FIRMA: usize = 1024;

/// La carpeta propia, dentro de la de datos: lo último que se supo y, en una por versión, el programa.
const CARPETA: &str = "version-nueva";
const RELEASE: &str = "release.json";
const FIRMA: &str = "release.json.firma";
const VISTO: &str = "visto.json";
const A_MEDIAS: &str = "a-medias";

/// Como se llama también la copia del menú Inicio.
fn programa() -> String {
    format!("{}{}", comun::NOMBRE, std::env::consts::EXE_SUFFIX)
}

/// De dónde se baja y a quién se le cree.
#[derive(Clone)]
pub struct Sitio {
    /// De donde cuelgan las versiones publicadas.
    pub raiz: String,
    /// A qué direcciones se puede ir, también saltando de una a otra.
    pub pasa: fn(&Url) -> bool,
    pub llaves: Vec<VerifyingKey>,
    pub plazos: Plazos,
}
impl Sitio {
    pub fn de_verdad() -> Sitio {
        let s = Duration::from_secs;
        Sitio {
            raiz: format!("{}/releases", comun::CODIGO),
            pasa: red::es_de_github,
            llaves: firma::llaves(),
            plazos: Plazos {
                silencio: s(20),
                corto: s(30),
                largo: s(30 * 60),
            },
        }
    }
}

/// Lo que hay que recordar de una vez para otra. Las horas van en segundos desde 1970.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Visto {
    /// La última vez que contestó el servidor.
    pregunto: u64,
    /// La versión que la persona dejó para después, y cuándo.
    despues: Option<(Version, u64)>,
}

#[derive(Clone)]
pub struct Novedades {
    sitio: Sitio,
    datos: PathBuf,
    mia: Version,
}

impl Novedades {
    /// Nada si esta copia no trae la llave de quien publica: sin ella no hay a quién creerle, y no se pregunta.
    pub fn nuevas(sitio: Sitio, datos: &Path) -> Option<Novedades> {
        let datos = std::path::absolute(datos).ok()?;
        (!sitio.llaves.is_empty()).then(|| Novedades {
            sitio,
            datos,
            mia: mi_version(),
        })
    }

    fn en(&self, archivo: &str) -> PathBuf {
        self.datos.join(CARPETA).join(archivo)
    }
    fn carpeta_de(&self, v: Version) -> PathBuf {
        self.en(&en_texto(v))
    }

    fn visto(&self) -> Visto {
        let texto = fs::read(self.en(VISTO)).unwrap_or_default();
        serde_json::from_slice(&texto).unwrap_or_default()
    }
    fn recordar(&self, v: &Visto) -> anyhow::Result<()> {
        crear_carpeta(&self.datos.join(CARPETA))?;
        guardar(&self.en(VISTO), &serde_json::to_vec(v)?)
    }

    /// La última que se publicó, si es más nueva que esta. Se lee del disco y se comprueba como recién llegada.
    fn publicada(&self) -> Option<Release> {
        let (texto, firma) = (fs::read(self.en(RELEASE)), fs::read(self.en(FIRMA)));
        let Sitio { llaves, raiz, .. } = &self.sitio;
        let r = Release::leer(&texto.ok()?, &firma.ok()?, llaves, raiz).ok()?;
        (r.version > self.mia).then_some(r)
    }

    /// La versión de la que hay que avisar. Le pregunta al servidor a lo más una vez al día, aunque se llame más.
    pub fn buscar(&self, ahora: u64) -> anyhow::Result<Option<Version>> {
        // Un reloj que se atrasó no deja a nadie sin avisos.
        let hace_poco = |cuando: u64| (cuando..cuando.saturating_add(DIA)).contains(&ahora);
        let pregunta = if hace_poco(self.visto().pregunto) {
            Ok(())
        } else {
            red::esperar(self.preguntar(ahora))
        };
        let despues = self.visto().despues;
        let espera = |v| despues.is_some_and(|(cual, desde)| cual == v && hace_poco(desde));
        match self.publicada().map(|r| r.version) {
            Some(v) => Ok((!espera(v)).then_some(v)),
            None => pregunta.map(|()| None),
        }
    }

    async fn preguntar(&self, ahora: u64) -> anyhow::Result<()> {
        let ultima = |archivo| format!("{}/latest/download/{archivo}", self.sitio.raiz);
        let corto = self.sitio.plazos.corto;
        let r = red::pedir(&self.sitio, &ultima(RELEASE), corto).await?;
        // Ya contestó: diga lo que diga, no se le vuelve a preguntar hoy.
        self.recordar(&Visto {
            pregunto: ahora,
            ..self.visto()
        })?;
        let texto = red::todo(r, TOPE_RELEASE).await?;
        let r = red::pedir(&self.sitio, &ultima(FIRMA), corto).await?;
        let firma = red::todo(r, TOPE_FIRMA).await?;
        Release::leer(&texto, &firma, &self.sitio.llaves, &self.sitio.raiz)?;
        guardar(&self.en(RELEASE), &texto)?;
        guardar(&self.en(FIRMA), &firma)
    }

    /// La persona no quiere saber de esta versión por ahora.
    pub fn dejar_para_despues(&self, ahora: u64) -> anyhow::Result<()> {
        let Some(r) = self.publicada() else {
            return Ok(());
        };
        self.recordar(&Visto {
            despues: Some((r.version, ahora)),
            ..self.visto()
        })
    }

    /// Baja el programa y lo comprueba. `va` recibe el porcentaje y dice si se sigue. Lo que no pasa se borra.
    pub fn bajar(&self, va: &mut dyn FnMut(u8) -> bool) -> anyhow::Result<()> {
        let r = self.publicada().context("no hay nada que bajar")?;
        let carpeta = self.carpeta_de(r.version);
        let listo = carpeta.join(programa());
        if es(&listo, &r) {
            return Ok(());
        }
        crear_carpeta(&carpeta)?;
        let a_medias = carpeta.join(A_MEDIAS);
        let baja = red::esperar(self.traer(&r, &a_medias, va));
        let hecho = baja.and_then(|()| Ok(fs::rename(&a_medias, &listo)?));
        if hecho.is_err() {
            self.borrar(r.version);
        }
        hecho
    }

    async fn traer(
        &self,
        r: &Release,
        donde: &Path,
        va: &mut dyn FnMut(u8) -> bool,
    ) -> anyhow::Result<()> {
        let mut archivo = privado(donde)?;
        let viene = red::pedir(&self.sitio, &r.url, self.sitio.plazos.largo).await?;
        red::a_un_archivo(viene, r, &mut archivo, va).await?;
        Ok(archivo.sync_all()?)
    }

    /// Cómo abrir la que se bajó. Se comprueba otra vez: entre bajarla y abrirla pudo pasar un rato.
    pub fn orden(&self) -> anyhow::Result<Command> {
        let r = self.publicada().context("no hay nada que abrir")?;
        let listo = self.carpeta_de(r.version).join(programa());
        ensure!(es(&listo, &r), "no es el archivo que se publicó");
        let mut c = Command::new(listo);
        // Con los mismos datos: es la que le va a pedir el lugar a esta.
        c.arg("--datos").arg(&self.datos);
        Ok(c)
    }

    fn borrar(&self, v: Version) {
        let carpeta = self.carpeta_de(v);
        for archivo in [A_MEDIAS, &programa()] {
            let _ = fs::remove_file(carpeta.join(archivo));
        }
        let _ = fs::remove_dir(carpeta);
    }

    /// Borra los programas que se bajaron, menos el que está corriendo.
    pub fn limpiar(&self, corriendo: &Path) {
        for v in versiones(&self.datos.join(CARPETA)) {
            if !mismo(corriendo, &self.carpeta_de(v).join(programa())) {
                self.borrar(v);
            }
        }
    }
}

/// Las que tienen carpeta. Lo demás que haya ahí no es nuestro.
fn versiones(carpeta: &Path) -> Vec<Version> {
    let hay = fs::read_dir(carpeta).into_iter().flatten().flatten();
    hay.filter_map(|x| version(x.file_name().to_str()?))
        .collect()
}

/// Si ese archivo es, byte por byte, el que se publicó.
fn es(archivo: &Path, r: &Release) -> bool {
    let suma = || -> std::io::Result<bool> {
        let mut f = File::open(archivo)?;
        if f.metadata()?.len() != r.bytes {
            return Ok(false);
        }
        let (mut suma, mut trozo) = (Sha256::new(), vec![0; 1 << 16]);
        loop {
            match f.read(&mut trozo)? {
                0 => return Ok(suma.finalize()[..] == r.sha256),
                n => suma.update(&trozo[..n]),
            }
        }
    };
    suma().unwrap_or(false)
}

/// Al quitar Burbuja: borra todo lo de aquí. Devuelve la carpeta que hay que borrar cuando el programa termine, porque es el
/// que está corriendo.
pub fn quitar(datos: &Path, corriendo: &Path) -> anyhow::Result<Option<PathBuf>> {
    let carpeta = datos.join(CARPETA);
    let mut queda = None;
    for v in versiones(&carpeta) {
        let suya = carpeta.join(en_texto(v));
        borrar(&suya.join(A_MEDIAS))?;
        if mismo(corriendo, &suya.join(programa())) {
            queda = Some(suya);
        } else {
            borrar(&suya.join(programa()))?;
            let _ = fs::remove_dir(suya);
        }
    }
    for archivo in [RELEASE, FIRMA, VISTO] {
        borrar(&carpeta.join(archivo))?;
    }
    // Solo si quedó vacía.
    let _ = fs::remove_dir(carpeta);
    Ok(queda)
}

/// Si las dos rutas llevan al mismo archivo.
fn mismo(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn borrar(archivo: &Path) -> std::io::Result<()> {
    match fs::remove_file(archivo) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// En Linux solo lo lee la persona, como el resto de sus datos.
fn privado(donde: &Path) -> std::io::Result<File> {
    let mut o = File::options();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(donde)
}
fn guardar(donde: &Path, datos: &[u8]) -> anyhow::Result<()> {
    Ok(privado(donde)?.write_all(datos)?)
}

#[cfg(test)]
mod pruebas;
