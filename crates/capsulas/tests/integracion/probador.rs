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

/// La que se reparte está bien escrita, y a quien la prueba se le dice qué hace Burbuja.
#[test]
fn la_de_dolphin_dice_lo_que_toca_burbuja() {
    let suya = concat!(env!("CARGO_MANIFEST_DIR"), "/ejemplos/gamecube-dolphin");
    let salida = Command::new(EJECUTABLE).arg(suya).output().unwrap();
    let dijo = String::from_utf8(salida.stdout).unwrap();
    assert!(salida.status.success(), "{dijo}");
    for bloque in [
        "It asks to open udp/2626\nIt asks to open Dolphin and press its netplay buttons\n",
        "Host: Burbuja writes the arguments\n",
        "Press Join Ana's match.",
        "use port 2626. [192.168.213.1]\n",
    ] {
        assert!(dijo.contains(bloque), "{bloque}: {dijo}");
    }
}
