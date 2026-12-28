//! Lo que `check-capsule` le enseña a quien hace una cápsula.
use crate::apoyo::{Carpeta, EJECUTABLE};
use std::{fs, process::Command};

#[test]
fn cada_quien_ve_sus_propios_datos() {
    let c = Carpeta::nueva();
    let toml = r#"
        format = 1
        id = "prueba"
        name = "Prueba"
        author = "A"
        version = "1"
        license = "MIT"
        kind = "recipe"
        summary = { en = "x" }
        launch = { host = ["{my_name}", "{my_ip}"], guest = ["{my_name}", "{host_ip}"] }
        steps = [{ who = "everyone", en = "I am {my_name}, with {host}.", copy = "{my_ip}" }]
    "#;
    fs::write(c.0.join("capsule.toml"), toml).unwrap();
    let salida = Command::new(EJECUTABLE).arg(&c.0).output().unwrap();
    let dijo = String::from_utf8(salida.stdout).unwrap();
    for bloque in [
        "Host: arguments [\"Ana\", \"192.168.213.1\"]\n  1. I am Ana, with Ana. [192.168.213.1]\n",
        "Guest: arguments [\"Beto\", \"192.168.213.1\"]\n  1. I am Beto, with Ana. [192.168.213.2]\n",
    ] {
        assert!(dijo.contains(bloque), "{dijo}");
    }
}
