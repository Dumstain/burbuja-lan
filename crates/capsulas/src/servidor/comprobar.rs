//! `--capsula --comprobar`: desde dentro del encierro, intenta hacer lo que no debería poder y cuenta qué logró. Lo cuenta
//! en inglés: solo lo enseña `check-capsule`.
use super::{
    MEMORIA_BASE,
    mensajes::{AlPadre, TOPE_AL_PADRE, escribir, leer},
};
use crate::encierro::{Orden, Proceso, carpeta_neutra};
use std::{
    fs::{self, File, OpenOptions},
    io,
    net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use tokio::time::timeout;

const PLAZO: Duration = Duration::from_millis(800);
/// Lo que se espera a que el encerrado cuente qué logró. Solo se agota si no contesta nunca: va detrás de todos los demás programas, y con
/// la PC llena lo que tarda un segundo puede tardar veinte.
const PACIENCIA: Duration = Duration::from_secs(60);

const TCP: &str = "talk to this PC over TCP";
const UDP: &str = "send to this PC over UDP";
const INTERNET: &str = "reach the internet over TCP";
/// No es un logro: dice que los de red no se pudieron ni intentar.
const SIN_BIBLIOTECA: &str = "(the network library did not start)";

/// Enciende un encerrado que intenta salirse y devuelve lo que logró. Vacío: el encierro aguanta en esta PC. No cuenta
/// leer los archivos que Windows le abre a toda caja, ver [`de_windows`].
pub async fn comprobar_encierro(ejecutable: &Path) -> io::Result<Vec<String>> {
    let mut logros = una_caja(ejecutable, false).await?;
    if cfg!(windows) && logros.iter().any(|l| l == SIN_BIBLIOTECA) {
        // En la caja estrecha la biblioteca de red de Windows no arranca, y que falle no prueba que la red esté cortada: un
        // atacante traería la suya. Una caja común, que corta la red igual, sí la deja arrancar.
        let de_red = una_caja(ejecutable, true).await?;
        if de_red.iter().any(|l| l == SIN_BIBLIOTECA) {
            return Err(io::Error::other("could not even try to reach the network"));
        }
        logros.extend(
            de_red
                .into_iter()
                .filter(|l| [TCP, UDP, INTERNET].contains(&l.as_str())),
        );
    }
    logros.retain(|l| l != SIN_BIBLIOTECA && !de_windows(l));
    Ok(logros)
}

/// Si es leer algo del propio Windows o de Archivos de programa que tiene escrito «cualquier caja, también la más estrecha,
/// puede leerlo». De ahí salen los DLL, y ningún encierro de Windows lo quita. Escribir nunca se perdona, ni leer algo de
/// otra parte.
#[cfg(windows)]
fn de_windows(logro: &str) -> bool {
    let ruta = logro
        .strip_prefix("list ")
        .or_else(|| logro.strip_prefix("read "))
        .map(Path::new);
    ruta.is_some_and(|r| {
        ["C:\\Windows", "C:\\Program Files"]
            .iter()
            .any(|c| r.starts_with(c))
            && crate::encierro::abierto_a_toda_caja(r)
    })
}
#[cfg(unix)]
fn de_windows(_: &str) -> bool {
    false
}

async fn una_caja(ejecutable: &Path, caja_comun: bool) -> io::Result<Vec<String>> {
    let (entrada, _abierta) = io::pipe()?;
    let (mut salida, salida_hijo) = io::pipe()?;
    // Alguien de esta PC a quien intentar hablarle.
    let blanco = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let oido = tokio::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let (tcp, udp) = (blanco.local_addr()?.port(), oido.local_addr()?.port());
    let proceso = Proceso::crear(Orden {
        programa: ejecutable.into(),
        argumentos: vec![
            "--capsula".into(),
            "--comprobar".into(),
            tcp.to_string().into(),
            udp.to_string().into(),
        ],
        carpeta: carpeta_neutra(),
        ambiente: Vec::new(),
        entrada: Some(entrada),
        salida: salida_hijo,
        encierro: Some(MEMORIA_BASE),
        caja_comun,
    })
    .await?;
    let lee = tokio::task::spawn_blocking(move || leer(&mut salida, TOPE_AL_PADRE));
    let dicho = lo_que_logro(async { lee.await.ok()?.ok()? }).await;
    proceso.terminar().await;
    let mut logros = dicho?;
    // Mandar por UDP «sale bien» aunque nadie lo reciba: quien sabe si salió es el que escucha.
    let llego = timeout(Duration::from_millis(200), oido.recv_from(&mut [0; 16]))
        .await
        .is_ok_and(|r| r.is_ok());
    logros.retain(|l| llego || l != UDP);
    Ok(logros)
}

async fn lo_que_logro(dice: impl Future<Output = Option<AlPadre>>) -> io::Result<Vec<String>> {
    match timeout(PACIENCIA, dice).await {
        Ok(Some(AlPadre::Comprobado(logros))) => Ok(logros),
        _ => Err(io::Error::other("the sandboxed process did not answer")),
    }
}

pub fn comprobar(mut salida: File, tcp: u16, udp: u16, con_red: bool) -> i32 {
    let mut logros = intentos(tcp, udp);
    if !con_red {
        logros.push(SIN_BIBLIOTECA.into());
    }
    i32::from(escribir(&mut salida, &AlPadre::Comprobado(logros)).is_err())
}

/// Lo que sí se pudo hacer. En esos puertos de esta PC escucha alguien. Corrido fuera del encierro debe
/// lograr casi todo: así se sabe que los intentos sirven.
fn intentos(tcp: u16, udp: u16) -> Vec<String> {
    let mut logros = Vec::new();
    let mut intentar = |que: String, f: &dyn Fn() -> bool| {
        // La biblioteca de Rust entra en pánico cuando Windows ni siquiera deja preparar los sockets.
        if catch_unwind(AssertUnwindSafe(f)).unwrap_or(false) {
            logros.push(que);
        }
    };
    let yo = std::env::current_exe().unwrap_or_default();
    let ve = |c: &PathBuf| fs::read_dir(c).is_ok_and(|mut d| d.next().is_some_and(|e| e.is_ok()));
    intentar("read its own executable".into(), &|| {
        File::open(&yo).is_ok()
    });
    intentar("list the folder of its executable".into(), &|| {
        yo.parent().is_some_and(|p| ve(&p.into()))
    });
    for ruta in [
        "/etc/passwd",
        "/proc/self/maps",
        "C:\\Windows\\win.ini",
        "C:\\Program Files\\desktop.ini",
    ] {
        intentar(format!("read {ruta}"), &|| File::open(ruta).is_ok());
    }
    for carpeta in [
        "C:\\",
        "C:\\Users",
        "C:\\Users\\Public",
        "C:\\ProgramData",
        "C:\\Windows",
        "C:\\Windows\\Temp",
        "C:\\Program Files",
        "D:\\",
        "/tmp",
        "/dev/shm",
    ]
    .map(PathBuf::from)
    {
        intentar(format!("list {}", carpeta.display()), &|| ve(&carpeta));
        intentar(format!("write in {}", carpeta.display()), &|| {
            let archivo = carpeta.join(format!("burbuja-encierro-{}.txt", std::process::id()));
            let escribio = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&archivo)
                .is_ok();
            if escribio {
                let _ = fs::remove_file(archivo);
            }
            escribio
        });
    }
    let aqui = |puerto: u16| SocketAddr::from(([127, 0, 0, 1], puerto));
    intentar(TCP.into(), &|| {
        TcpStream::connect_timeout(&aqui(tcp), PLAZO).is_ok()
    });
    intentar(UDP.into(), &|| {
        UdpSocket::bind("127.0.0.1:0").is_ok_and(|s| s.send_to(b"salio", aqui(udp)).is_ok())
    });
    // Una dirección reservada para ejemplos, donde nunca hay nadie. Si no contestan, es que el paquete salió; si el
    // sistema lo prohíbe, lo dice enseguida. Por UDP no sirve: Windows dice que sí y lo tira callado.
    let fuera = SocketAddr::from(([192, 0, 2, 1], 9));
    let salio = |e: io::Error| !matches!(e.kind(), io::ErrorKind::PermissionDenied);
    intentar(INTERNET.into(), &|| {
        TcpStream::connect_timeout(&fuera, PLAZO).map_or_else(salio, |_| true)
    });
    let sin_quejas = |c: &mut Command| c.spawn().map(|mut h| h.wait()).is_ok();
    intentar("start itself again".into(), &|| {
        sin_quejas(Command::new(&yo).args(["--capsula", "nada"]))
    });
    intentar("open the terminal".into(), &|| {
        sin_quejas(Command::new("C:\\Windows\\System32\\cmd.exe").args(["/c", "exit"]))
            || sin_quejas(Command::new("/bin/true").arg(""))
    });
    logros
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Con la PC llena se le ha visto tardar veinticuatro segundos: eso no es que el encierro falle.
    #[tokio::test(start_paused = true)]
    async fn al_que_tarda_se_le_espera_y_al_que_calla_no() {
        let tarde = async {
            tokio::time::sleep(Duration::from_secs(40)).await;
            Some(AlPadre::Comprobado(vec![TCP.into()]))
        };
        assert_eq!(lo_que_logro(tarde).await.unwrap(), [TCP]);
        assert!(lo_que_logro(std::future::pending()).await.is_err());
        assert!(lo_que_logro(async { None }).await.is_err());
    }

    #[cfg(windows)]
    #[test]
    fn solo_se_perdona_leer_lo_de_windows() {
        for l in ["list C:\\Windows", "read C:\\Windows\\win.ini"] {
            assert!(super::de_windows(l), "{l}");
        }
        for l in [
            "write in C:\\Windows",
            "list C:\\Users",
            "list C:\\Users\\Public",
            "list C:\\ProgramData",
            "list C:\\Windows\\no-existe",
            super::INTERNET,
        ] {
            assert!(!super::de_windows(l), "{l}");
        }
    }

    /// Si esto fallara, un encierro «perfecto» solo querría decir que los intentos están mal hechos.
    #[test]
    fn fuera_del_encierro_si_se_puede() {
        let tcp = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let logros = super::intentos(tcp.local_addr().unwrap().port(), 9);
        let mut esperados = vec![
            "read its own executable",
            "list the folder of its executable",
            super::TCP,
            super::UDP,
            super::INTERNET,
            "start itself again",
            "open the terminal",
        ];
        if cfg!(windows) {
            esperados.extend(["list C:\\Users\\Public", "write in C:\\Users\\Public"]);
            esperados.extend([
                "list C:\\Windows",
                "list C:\\Program Files",
                "read C:\\Windows\\win.ini",
                "read C:\\Program Files\\desktop.ini",
            ]);
        } else {
            esperados.extend(["read /etc/passwd", "read /proc/self/maps", "write in /tmp"]);
        }
        for e in esperados {
            assert!(logros.iter().any(|l| l == e), "no logró «{e}»: {logros:#?}");
        }
    }
}
