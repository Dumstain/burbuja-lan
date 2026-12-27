//! Lo que el escudo ve en un Linux de verdad de los programas de otros procesos.
#![cfg(target_os = "linux")]
use escudo::del_sistema;
use std::{
    io::{BufRead, BufReader, Read},
    net::{Ipv4Addr, TcpListener},
    process::{Command, Stdio},
};

const ESCUCHAR: &str = "BURBUJA_PRUEBA_ESCUCHAR";
const AQUI: &str = "ESCUCHA EN ";

/// No es una prueba: es el proceso que las otras miran. Escucha hasta que le cierren la entrada.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_que_escucha() {
    if std::env::var_os(ESCUCHAR).is_some() {
        let s = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        println!("{AQUI}{}", s.local_addr().unwrap().port());
        let _ = std::io::stdin().read(&mut [0]);
    }
}

/// Sin privilegios nuevos y con topes, como corren los servidores de las cápsulas, un proceso de la persona se sigue
/// reconociendo: el escudo sabe quién es el dueño del puerto y no lo toma por ajeno.
#[test]
fn reconoce_a_un_proceso_recortado() {
    // `prlimit` y `setpriv` vienen con util-linux, en todas las distribuciones, y no dejan otro proceso en medio.
    let mut hijo = Command::new("prlimit")
        .args(["--core=0", "--fsize=0", "setpriv", "--no-new-privs"])
        .arg(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "--nocapture", "proceso_que_escucha"])
        .env(ESCUCHAR, "si")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let puerto: u16 = BufReader::new(hijo.stdout.take().unwrap())
        .lines()
        .find_map(|l| l.unwrap().split_once(AQUI)?.1.trim().parse().ok())
        .expect("no dijo en qué puerto escucha");
    let escuchas = del_sistema().leer().unwrap();
    let suya = escuchas.iter().find(|e| !e.udp && e.puerto == puerto);
    let visto = suya.map(|e| (e.programa.pid, e.programa.ruta.clone()));
    let esperado = (hijo.id(), Some(std::env::current_exe().unwrap()));
    drop(hijo.stdin.take());
    hijo.wait().unwrap();
    assert_eq!(visto, Some(esperado));
}
