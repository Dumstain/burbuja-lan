//! La firma de cada versión publicada. Burbuja solo avisa de la que viene firmada con la llave de quien publica.
//!
//! ```text
//! cargo run -p app --example firmar -- nueva ARCHIVO                 crea la llave; enseña solo la pública
//! cargo run -p app --example firmar -- firmar release.json ARCHIVO   deja release.json.firma a un lado
//! cargo run -p app --example firmar -- revisar release.json          como la va a revisar Burbuja
//! ```
//! La pública va en `LLAVES`, en `src/novedad/firma.rs`. La privada se queda en la PC de quien publica, con una copia fuera de
//! ella: si se pierde, las versiones que ya están en uso dejan de avisar.
use anyhow::{Context, bail, ensure};
use app::novedad::{Release, Sitio, en_texto, firma};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let Sitio { raiz, llaves, .. } = Sitio::de_verdad();
    match a[..] {
        ["nueva", archivo] => {
            let publica = nueva(Path::new(archivo))?;
            println!(
                "La llave pública, para LLAVES en crates/app/src/novedad/firma.rs:\n{publica}"
            );
        }
        ["firmar", release, llave] => {
            let donde = firmar(Path::new(release), Path::new(llave), &llaves, &raiz)?;
            println!("{}", donde.display());
        }
        ["revisar", release] => {
            let r = revisar(Path::new(release), &llaves, &raiz)?;
            println!("Bien firmada: la versión {}.", en_texto(r.version));
        }
        _ => bail!("se usa así: firmar nueva ARCHIVO | firmar RELEASE LLAVE | revisar RELEASE"),
    }
    Ok(())
}

/// Crea la llave privada en un archivo que no exista y devuelve la pública.
fn nueva(archivo: &Path) -> anyhow::Result<String> {
    let archivo = std::path::absolute(archivo)?;
    let carpeta = archivo.parent().context("falta la carpeta")?;
    let carpeta = carpeta.canonicalize().context("esa carpeta no existe")?;
    ensure!(
        !carpeta.ancestors().any(|c| c.join(".git").exists()),
        "esa carpeta es de un repositorio: la llave se podría publicar por accidente"
    );
    let mut semilla = [0; 32];
    getrandom::fill(&mut semilla).map_err(|e| anyhow::anyhow!("sin azar no hay llave: {e}"))?;
    let mut o = fs::File::options();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(&archivo).context("no se pudo crear el archivo")?;
    writeln!(f, "{}", firma::a_hexa(&semilla))?;
    f.sync_all()?;
    let publica = SigningKey::from_bytes(&semilla).verifying_key();
    Ok(firma::a_hexa(publica.as_bytes()))
}

fn a_un_lado(release: &Path) -> PathBuf {
    let mut p = release.as_os_str().to_owned();
    p.push(".firma");
    p.into()
}

/// `llaves`: las que lleva el programa. Con otra, nadie recibiría el aviso.
fn firmar(
    release: &Path,
    llave: &Path,
    llaves: &[VerifyingKey],
    raiz: &str,
) -> anyhow::Result<PathBuf> {
    let texto = fs::read(release).context("no se pudo leer release.json")?;
    Release::sin_firma(&texto, raiz).context("release.json está mal")?;
    let semilla = fs::read_to_string(llave).context("no se pudo leer la llave")?;
    let semilla = firma::de_hexa(&semilla).context("ese archivo no es una llave")?;
    let llave = SigningKey::from_bytes(&semilla);
    ensure!(
        llaves.contains(&llave.verifying_key()),
        "esa llave no está en LLAVES: ninguna Burbuja le creería"
    );
    let firma = llave.sign(&firma::mensaje(&texto));
    let donde = a_un_lado(release);
    fs::write(&donde, firma::a_hexa(&firma.to_bytes()) + "\n")?;
    revisar(release, llaves, raiz)?;
    Ok(donde)
}

fn revisar(release: &Path, llaves: &[VerifyingKey], raiz: &str) -> anyhow::Result<Release> {
    let firma = fs::read(a_un_lado(release)).context("no se pudo leer la firma")?;
    Release::leer(&fs::read(release)?, &firma, llaves, raiz)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const RAIZ: &str = "https://ejemplo.com/releases";

    /// En la carpeta temporal del sistema: donde se compila puede haber un repositorio más arriba.
    struct Carpeta(PathBuf);
    impl Carpeta {
        fn nueva(nombre: &str) -> Carpeta {
            let c = std::env::temp_dir().join(format!("burbuja-f-{nombre}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&c);
            fs::create_dir_all(&c).unwrap();
            Carpeta(c)
        }
        fn release(&self, version: &str) -> PathBuf {
            let p = self.0.join("release.json");
            let url = format!("{RAIZ}/download/v{version}/Burbuja-LAN.exe");
            let sha256 = "ab".repeat(32);
            let texto = format!(
                r#"{{"version":"{version}","archivos":[{{"sistema":"windows","url":"{url}","bytes":9,"sha256":"{sha256}"}}]}}"#
            );
            fs::write(&p, texto).unwrap();
            p
        }
    }
    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn la_llave_firma_y_burbuja_le_cree() {
        let c = Carpeta::nueva("firma");
        let (privada, release) = (c.0.join("llave"), c.release("1.2.3"));
        let publica = nueva(&privada).unwrap();
        let llaves = [firma::llave(&publica).unwrap()];
        // Lo que se enseña no es lo que se guarda, y la que ya existe no se pisa.
        let guardada = fs::read_to_string(&privada).unwrap();
        assert!(!guardada.contains(&publica));
        assert!(nueva(&privada).is_err());
        assert_eq!(fs::read_to_string(&privada).unwrap(), guardada);

        assert!(revisar(&release, &llaves, RAIZ).is_err());
        firmar(&release, &privada, &llaves, RAIZ).unwrap();
        assert_eq!(revisar(&release, &llaves, RAIZ).unwrap().version, [1, 2, 3]);
        // Si `release.json` cambia después de firmarlo, se nota.
        c.release("1.2.4");
        assert!(revisar(&release, &llaves, RAIZ).is_err());
    }

    #[test]
    fn no_firma_con_otra_llave_ni_lo_que_esta_mal() {
        let c = Carpeta::nueva("mala");
        let release = c.release("1.2.3");
        let (una, otra) = (c.0.join("una"), c.0.join("otra"));
        let llaves = [firma::llave(&nueva(&una).unwrap()).unwrap()];
        nueva(&otra).unwrap();
        assert!(firmar(&release, &otra, &llaves, RAIZ).is_err());
        assert!(firmar(&release, &una, &[], RAIZ).is_err());
        assert!(firmar(&release, &release, &llaves, RAIZ).is_err());
        assert!(firmar(&release, &una, &llaves, "https://otra.com").is_err());
        assert!(!a_un_lado(&release).exists());
    }

    #[test]
    fn dentro_de_un_repositorio_no_crea_la_llave() {
        let c = Carpeta::nueva("repo");
        let adentro = c.0.join("a/b");
        fs::create_dir_all(&adentro).unwrap();
        // En una copia de trabajo, `.git` es un archivo.
        fs::write(c.0.join(".git"), "gitdir: x").unwrap();
        for p in [adentro.join("llave"), c.0.join("llave")] {
            assert!(nueva(&p).is_err() && !p.exists());
        }
        assert!(nueva(Path::new("llave-de-prueba")).is_err());
        assert!(nueva(&c.0.join("no-hay/llave")).is_err());
    }
}
