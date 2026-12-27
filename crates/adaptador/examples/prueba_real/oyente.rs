//! Un programa que no es Burbuja, para saber qué le deja pasar el firewall a un juego. Burbuja tiene su propia regla, así que
//! lo que oiga este mismo ejecutable no demuestra nada: por eso se copia a otra ruta, con otro nombre.
use super::{GRUPO, Informe, OTRO, YO, desde_otro, que};
use adaptador::Tarjeta;
use bytes::Bytes;
use comun::paquete::{Vista, arreglar_sumas};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, unbounded_channel},
    time::timeout,
};

/// Modo en el que solo escucha y cuenta lo que oye, un renglón por cosa. El primero son sus puertos.
pub const MODO: &str = "--solo-oye";
const TCP: u8 = 6;
const SYN: u8 = 2;
const ACK: u8 = 16;

pub fn oir() {
    let udp = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    let tcp = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    udp.join_multicast_v4(&GRUPO, &Ipv4Addr::UNSPECIFIED)
        .unwrap();
    println!(
        "{} {}",
        udp.local_addr().unwrap().port(),
        tcp.local_addr().unwrap().port()
    );
    let de_quien = |a: SocketAddr| if a.ip() == OTRO { "" } else { "de otro: " };
    thread::spawn(move || {
        while let Ok((_, de)) = tcp.accept() {
            println!("{}tcp", de_quien(de));
        }
    });
    let mut b = [0; 2048];
    while let Ok((n, de)) = udp.recv_from(&mut b) {
        println!("{}{}", de_quien(de), String::from_utf8_lossy(&b[..n]));
    }
}

struct Otro {
    hijo: Child,
    ruta: PathBuf,
    dice: UnboundedReceiver<String>,
}
impl Otro {
    fn lanzar() -> Self {
        let ruta = std::env::temp_dir().join(format!("un-juego-{}.exe", std::process::id()));
        std::fs::copy(std::env::current_exe().unwrap(), &ruta).unwrap();
        let mut hijo = Command::new(&ruta)
            .arg(MODO)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let salida = BufReader::new(hijo.stdout.take().unwrap());
        let (da, dice) = unbounded_channel();
        thread::spawn(move || {
            salida
                .lines()
                .map_while(Result::ok)
                .all(|l| da.send(l).is_ok())
        });
        Otro { hijo, ruta, dice }
    }
    async fn renglon(&mut self, rato: Duration) -> Option<String> {
        timeout(rato, self.dice.recv()).await.ok().flatten()
    }
    /// Se lo manda varias veces, como un juego que anuncia su partida, hasta que diga que lo oyó.
    async fn oye(&mut self, esto: &str, mandar: impl AsyncFn()) -> Result<Value, String> {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(3) {
            mandar().await;
            let fin = Instant::now() + Duration::from_millis(250);
            while let Some(l) = self
                .renglon(fin.saturating_duration_since(Instant::now()))
                .await
            {
                if l == esto {
                    return Ok(json!({ "milisegundos": t0.elapsed().as_millis() as u64 }));
                }
            }
        }
        Err("no le llegó".into())
    }
}
impl Drop for Otro {
    fn drop(&mut self) {
        let _ = (self.hijo.kill(), self.hijo.wait());
        let _ = std::fs::remove_file(&self.ruta);
    }
}

/// Un paquete TCP sin datos, de la otra persona hacia mí.
fn tcp(puerto: u16, bandera: u8, numero: u32, confirma: u32) -> Bytes {
    let mut p = vec![0u8; 40];
    (p[0], p[3], p[8], p[9]) = (0x45, 40, 64, TCP);
    p[12..16].copy_from_slice(&OTRO.octets());
    p[16..20].copy_from_slice(&YO.octets());
    p[20..22].copy_from_slice(&7777u16.to_be_bytes());
    p[22..24].copy_from_slice(&puerto.to_be_bytes());
    p[24..28].copy_from_slice(&numero.to_be_bytes());
    p[28..32].copy_from_slice(&confirma.to_be_bytes());
    (p[32], p[33], p[34]) = (0x50, bandera, 0x20);
    arreglar_sumas(&mut p);
    p.into()
}
/// Pide una conexión y, si Windows contesta, la termina de abrir.
async fn conectar(t: &Arc<dyn Tarjeta>, puerto: u16) {
    t.escribir(tcp(puerto, SYN, 1000, 0));
    let fin = Instant::now() + Duration::from_millis(250);
    while let Ok(Some(p)) =
        timeout(fin.saturating_duration_since(Instant::now()), t.siguiente()).await
    {
        let contesta = Vista::leer(&p)
            .is_some_and(|v| (v.proto, v.puerto_de, v.banderas) == (TCP, puerto, SYN | ACK));
        if contesta {
            let suyo = u32::from_be_bytes([p[24], p[25], p[26], p[27]]);
            t.escribir(tcp(puerto, ACK, 1001, suyo.wrapping_add(1)));
            return;
        }
    }
}

pub async fn probar(i: &mut Informe, t: &Arc<dyn Tarjeta>) {
    let mut otro = Otro::lanzar();
    let puertos = otro
        .renglon(Duration::from_secs(10))
        .await
        .unwrap_or_default();
    let numeros = puertos
        .split_once(' ')
        .and_then(|(u, t)| Some((u.parse().ok()?, t.parse().ok()?)));
    i.paso(
        "otro programa se pone a escuchar",
        que(numeros.is_some(), puertos),
    );
    let Some((udp, puerto_tcp)) = numeros else {
        return;
    };
    for (nombre, para) in [
        ("directo", YO),
        ("a 255.255.255.255", Ipv4Addr::BROADCAST),
        ("al final de la red", Ipv4Addr::new(192, 168, 213, 255)),
        ("a un grupo", GRUPO),
    ] {
        let mandar = async || _ = t.escribir(desde_otro(para, udp, nombre.as_bytes()));
        let r = otro.oye(nombre, mandar).await;
        i.paso(&format!("a otro programa le llega un UDP {nombre}"), r);
    }
    let r = otro
        .oye("tcp", async || conectar(t, puerto_tcp).await)
        .await;
    i.paso("a otro programa le llega una conexión TCP", r);
}
