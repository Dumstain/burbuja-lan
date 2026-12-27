//! Permiso en el firewall para lo que llega por la tarjeta, mientras dura la sala. Quién entra ya lo decidieron
//! `puro::puede_entrar` y el escudo de la app; aquí solo se evita que el firewall de la PC calle a los juegos.
//!
//! Nada de esto se guarda en el disco. Si el ayudante muere de golpe, las reglas que queden hablan de una tarjeta que ya
//! no existe, y la siguiente sala las quita.
use super::puro::{Cadena, MARCA, TARJETA, cadenas_de_entrada, reglas_nuestras};
use std::{
    ffi::OsStr,
    io::{self, Read},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const PACIENCIA: Duration = Duration::from_secs(15);
const MAX_TEXTO: u64 = 1 << 20;
/// Donde solo el administrador escribe. La última es la de NixOS.
const CARPETAS: [&str; 5] = [
    "/usr/sbin",
    "/usr/bin",
    "/sbin",
    "/bin",
    "/run/current-system/sw/bin",
];

/// Los permisos existen mientras exista esto.
pub struct Reglas;
impl Reglas {
    /// Antes quita los que hayan quedado de otra vez. Lo que no se pudo vuelve como aviso: la tarjeta sirve a medias.
    pub fn poner() -> (Self, Vec<String>) {
        quitar();
        let mut notas = vec![];
        if hay_firewalld() {
            intentar(&mut notas, "firewall-cmd", &firewalld("--change-interface"));
            return (Reglas, notas);
        }
        let con_iptables = intentar(
            &mut notas,
            "iptables",
            &["-w", "5", "-I", "INPUT", "1", "-i", TARJETA, "-j", "ACCEPT"],
        );
        for [familia, tabla, cadena] in cadenas() {
            // La de iptables, vista por nftables: ya tiene la suya.
            if con_iptables && (&*familia, &*tabla, &*cadena) == ("ip", "filter", "INPUT") {
                continue;
            }
            let (tarjeta, marca) = (format!("\"{TARJETA}\""), format!("\"{MARCA}\""));
            intentar(
                &mut notas,
                "nft",
                &[
                    "insert", "rule", &familia, &tabla, &cadena, "iifname", &tarjeta, "accept",
                    "comment", &marca,
                ],
            );
        }
        (Reglas, notas)
    }
}
impl Drop for Reglas {
    fn drop(&mut self) {
        quitar();
    }
}

/// `true` si lo hizo. Si el programa no está, no hay nada que pedirle.
fn intentar(notas: &mut Vec<String>, programa: &str, args: &[impl AsRef<OsStr>]) -> bool {
    match correr(programa, args) {
        Ok((true, _)) => return true,
        Ok(_) => notas.push(format!("{programa} no aceptó el permiso de la sala")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => notas.push(format!("no se pudo correr {programa}: {e}")),
    }
    false
}

/// Quita todo permiso de Burbuja, sea de esta vez o de otra. Que no haya ninguno está bien.
pub fn quitar() {
    if hay_firewalld() {
        let _ = correr("firewall-cmd", &firewalld("--remove-interface"));
    }
    for _ in 0..16 {
        let una = ["-w", "5", "-D", "INPUT", "-i", TARJETA, "-j", "ACCEPT"];
        if !correr("iptables", &una).is_ok_and(|(bien, _)| bien) {
            break;
        }
    }
    for [familia, tabla, cadena] in cadenas() {
        let lista = correr("nft", &["-a", "list", "chain", &familia, &tabla, &cadena]);
        for n in lista.map_or(vec![], |(_, texto)| reglas_nuestras(&texto)) {
            let n = n.to_string();
            let _ = correr(
                "nft",
                &["delete", "rule", &familia, &tabla, &cadena, "handle", &n],
            );
        }
    }
}

fn hay_firewalld() -> bool {
    correr("firewall-cmd", &["--state"]).is_ok_and(|(bien, _)| bien)
}
/// Sin `--permanent`, el cambio dura hasta que se quite o se reinicie firewalld.
fn firewalld(que: &str) -> [String; 2] {
    ["--zone=trusted".into(), format!("{que}={TARJETA}")]
}
fn cadenas() -> Vec<Cadena> {
    correr("nft", &["list", "chains"]).map_or(vec![], |(_, texto)| cadenas_de_entrada(&texto))
}

/// Corre un programa del sistema sin nada del entorno. Devuelve si dijo que sí, y lo que escribió.
pub fn correr(programa: &str, args: &[impl AsRef<OsStr>]) -> io::Result<(bool, String)> {
    let ruta = CARPETAS
        .iter()
        .map(|c| PathBuf::from(c).join(programa))
        .find(|r| r.is_file())
        .ok_or(io::ErrorKind::NotFound)?;
    let mut hijo = Command::new(ruta)
        .args(args)
        .env_clear()
        .env("PATH", CARPETAS.join(":"))
        .env("LC_ALL", "C")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let salida = hijo.stdout.take();
    let lee = thread::spawn(move || {
        let mut b = vec![];
        let _ = salida.map(|s| s.take(MAX_TEXTO).read_to_end(&mut b));
        String::from_utf8_lossy(&b).into_owned()
    });
    let limite = Instant::now() + PACIENCIA;
    loop {
        if let Some(r) = hijo.try_wait()? {
            return Ok((r.success(), lee.join().unwrap_or_default()));
        }
        if Instant::now() > limite {
            let _ = hijo.kill();
            let _ = hijo.wait();
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corre_programas_del_sistema_y_no_otros() {
        assert_eq!(correr("echo", &["hola"]).unwrap(), (true, "hola\n".into()));
        assert!(!correr("false", &[""; 0]).unwrap().0);
        let nada = correr("esto-no-existe", &[""; 0]).unwrap_err();
        assert_eq!(nada.kind(), io::ErrorKind::NotFound);
        let entorno = correr("env", &[""; 0]).unwrap().1;
        assert!(
            entorno
                .lines()
                .all(|l| l.starts_with("PATH=/usr/sbin:") || l == "LC_ALL=C")
        );
    }
}
