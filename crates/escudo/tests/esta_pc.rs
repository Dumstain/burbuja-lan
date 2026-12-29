//! Con las tablas de verdad de esta computadora. Los sockets se abren solo hacia dentro (127.0.0.1 y ::1) para que el
//! Firewall de Windows no pregunte nada.
mod ayuda;
use ayuda::{ip, tcp, udp};
use comun::{
    api::Motivo,
    paquete::{Vista, bandera::SYN},
};
use escudo::{Causa, Escudo, Marca, Veredicto, del_sistema};
use std::{
    io::{BufRead, BufReader, Read},
    net::{TcpListener, UdpSocket},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

#[test]
fn encuentra_sus_propios_sockets() {
    let tcps = ["127.0.0.1:0", "[::1]:0"].map(|d| TcpListener::bind(d).unwrap());
    let udps = ["127.0.0.1:0", "[::1]:0"].map(|d| UdpSocket::bind(d).unwrap());
    let direcciones = tcps
        .iter()
        .map(|s| (false, s.local_addr().unwrap()))
        .chain(udps.iter().map(|s| (true, s.local_addr().unwrap())));
    let mut sistema = del_sistema();
    // La segunda vez usa lo que recuerda de la primera.
    for _ in 0..2 {
        let escuchas = sistema.leer().expect("el sistema da sus tablas");
        for (es_udp, d) in direcciones.clone() {
            let mia = escuchas
                .iter()
                .find(|e| (e.udp, e.ip, e.puerto) == (es_udp, d.ip(), d.port()));
            let programa = &mia
                .unwrap_or_else(|| panic!("falta un socket (udp: {es_udp}, IPv6: {})", d.is_ipv6()))
                .programa;
            assert_eq!(programa.pid, std::process::id());
            let mismo = |p: &std::path::Path| std::fs::canonicalize(p).unwrap();
            assert_eq!(
                mismo(programa.ruta.as_deref().unwrap()),
                mismo(&std::env::current_exe().unwrap())
            );
        }
    }
    let puerto = tcps[0].local_addr().unwrap().port();
    drop(tcps);
    let mut sigue = || {
        let escuchas = sistema.leer().unwrap();
        escuchas
            .iter()
            .any(|e| !e.udp && e.puerto == puerto && e.ip.is_loopback())
    };
    // En Linux, el programa que otra prueba esté abriendo lo tiene también por un instante.
    let limite = Instant::now() + Duration::from_secs(5);
    while sigue() {
        assert!(Instant::now() < limite, "sigue ahí después de cerrarlo");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn sabe_cuando_nacio_un_proceso() {
    let mut sistema = del_sistema();
    let yo = sistema.nacio(std::process::id());
    assert!(yo.is_some_and(|n| n > 0));
    assert_eq!(sistema.nacio(std::process::id()), yo);
    assert_eq!(sistema.nacio(u32::MAX), None, "nadie tiene ese número");
}

/// El camino completo: un socket que nace después se encuentra solo, al llegarle el primer paquete.
#[test]
fn de_punta_a_punta() {
    let ahora = Instant::now();
    // Como si la burbuja fuera 127.0.0.0/24: es la única dirección en la que se puede escuchar sin molestar.
    let escudo = Escudo::con_origen(ip("127.0.0.1"), del_sistema(), ahora);
    let (t, u) = (
        TcpListener::bind("127.0.0.1:0").unwrap(),
        UdpSocket::bind("127.0.0.1:0").unwrap(),
    );
    let (pt, pu) = (
        t.local_addr().unwrap().port(),
        u.local_addr().unwrap().port(),
    );
    let (syn, dato) = (
        tcp("127.0.0.2", 5, "127.0.0.1", pt, SYN),
        udp("127.0.0.2", 5, "127.0.0.1", pu),
    );
    let entra =
        |p: &[u8], ms| escudo.entra(&Vista::leer(p).unwrap(), ahora + Duration::from_millis(ms));
    // La prueba es, para el escudo, Burbuja misma.
    assert_eq!(entra(&syn, 300), Veredicto::Detenido(Causa::Tunel));
    escudo.marcar(vec![
        Marca::Puerto {
            puerto: pt,
            udp: false,
        },
        Marca::Puerto {
            puerto: pu,
            udp: true,
        },
    ]);
    assert_eq!(entra(&syn, 301), Veredicto::Pasa);
    assert_eq!(entra(&dato, 302), Veredicto::Pasa);
    drop((t, u));
    escudo.refrescar(ahora + Duration::from_secs(1));
    assert_eq!(entra(&dato, 1001), Veredicto::Detenido(Causa::Nadie));
}

const ESCUCHAR: &str = "BURBUJA_PRUEBA_PROGRAMA";
const AQUI: &str = "ESCUCHA EN ";

/// No es una prueba: es el programa que abre la de abajo. Escucha hasta que le cierren la entrada.
#[test]
#[ignore = "lo abre otra prueba"]
fn programa_que_escucha() {
    if std::env::var_os(ESCUCHAR).is_some() {
        let s = TcpListener::bind("127.0.0.1:0").unwrap();
        println!("{AQUI}{}", s.local_addr().unwrap().port());
        let _ = std::io::stdin().read(&mut [0]);
    }
}

/// Se cierra al soltarlo.
struct Abierto {
    hijo: Child,
    puerto: u16,
    /// Sin quien lo lea, se quejaría al terminar.
    _dice: BufReader<ChildStdout>,
}
impl Abierto {
    fn nuevo(ruta: &Path) -> Self {
        let mut hijo = Command::new(ruta)
            .args([
                "--ignored",
                "--exact",
                "--nocapture",
                "programa_que_escucha",
            ])
            .env(ESCUCHAR, "si")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut dice = BufReader::new(hijo.stdout.take().unwrap());
        let puerto = dice
            .by_ref()
            .lines()
            .find_map(|l| l.ok()?.split_once(AQUI)?.1.trim().parse().ok())
            .expect("no dijo en qué puerto escucha");
        Abierto {
            hijo,
            puerto,
            _dice: dice,
        }
    }
}
impl Drop for Abierto {
    fn drop(&mut self) {
        drop(self.hijo.stdin.take());
        let _ = self.hijo.wait();
    }
}

/// Copias de esta prueba: con otra ruta ya no son, para el escudo, Burbuja misma.
struct Copias(PathBuf);
impl Copias {
    fn nuevas() -> Self {
        let c = std::env::temp_dir().join(format!("burbuja-escudo-{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        // Windows puede dar la carpeta temporal con nombres cortos (`ANAMAR~1`).
        Copias(std::fs::canonicalize(c).unwrap())
    }
    fn una(&self, carpeta: &str) -> PathBuf {
        let ruta = self.0.join(carpeta).join("prueba.exe");
        std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), &ruta).unwrap();
        ruta
    }
}
impl Drop for Copias {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// En la sesión 0 de Windows, donde corren los servicios, ningún programa cuenta como de la persona.
fn sin_persona() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
        let mut s = 0;
        // SAFETY: `s` vive durante la llamada.
        let bien = unsafe { ProcessIdToSessionId(std::process::id(), &mut s) };
        bien == 0 || s == 0
    }
    #[cfg(not(windows))]
    false
}

/// Dos programas iguales: uno ya escuchaba al crear el escudo y el otro se abre después.
#[test]
fn lo_que_ya_corria_y_lo_que_se_abre_despues() {
    if sin_persona() {
        return eprintln!("sin sesión de una persona no se puede probar");
    }
    let copias = Copias::nuevas();
    let (uno, otro) = (copias.una("uno"), copias.una("uno mas"));
    let antes = Abierto::nuevo(&uno);
    // El reloj de los procesos avanza a saltos de hasta 16 ms.
    let salto = || std::thread::sleep(Duration::from_millis(50));
    salto();
    let ahora = Instant::now();
    let escudo = Escudo::con_origen(ip("127.0.0.1"), del_sistema(), ahora);
    salto();
    let despues = Abierto::nuevo(&otro);
    let otra_vez = Abierto::nuevo(&uno);
    escudo.refrescar(Instant::now());

    let entra = |a: &Abierto| {
        let p = tcp("127.0.0.2", 5, "127.0.0.1", a.puerto, SYN);
        escudo.entra(&Vista::leer(&p).unwrap(), Instant::now())
    };
    let puerta = |a: &Abierto| {
        let v = escudo.vista().puertas;
        let p = v.into_iter().find(|p| !p.udp && p.puerto == a.puerto);
        p.map(|p| (p.programa, p.abierta, p.motivo, p.tocada))
            .unwrap()
    };
    let como = |abierta, motivo, tocada| ("prueba (uno)".to_string(), abierta, motivo, tocada);
    assert_eq!(puerta(&antes), como(false, Motivo::Antes, false));
    let el_otro = "prueba (uno mas)".to_string();
    assert_eq!(puerta(&despues), (el_otro, true, Motivo::Programa, false));
    assert_eq!(puerta(&otra_vez), como(false, Motivo::Antes, false));
    let callado = Veredicto::Detenido(Causa::Programa(Motivo::Antes));
    assert_eq!(entra(&antes), callado);
    assert_eq!(entra(&despues), Veredicto::Pasa);
    escudo.refrescar(Instant::now());
    assert_eq!(puerta(&antes), como(false, Motivo::Antes, true));

    // La carpeta de al lado empieza igual y no cuenta. Si es de mis juegos, da igual cuándo se abrió.
    let real = |r: &Path| std::fs::canonicalize(r).unwrap();
    escudo.mis_juegos(vec![real(otro.parent().unwrap())], vec![]);
    assert_eq!(entra(&antes), callado);
    escudo.mis_juegos(vec![real(uno.parent().unwrap())], vec![]);
    assert_eq!(entra(&antes), Veredicto::Pasa);
    escudo.mis_juegos(vec![], vec![]);
    assert_eq!(entra(&otra_vez), callado);
    assert!(escudo.dejar_pasar("prueba (uno)"));
    assert_eq!(entra(&antes), Veredicto::Pasa);
    assert_eq!(entra(&otra_vez), Veredicto::Pasa);
}
