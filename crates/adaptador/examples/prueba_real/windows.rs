use adaptador::{Aviso, Config, MODO, Tarjeta, abrir, ayudante, hay_que_quitar};
use bytes::Bytes;
use comun::{
    NOMBRE,
    paquete::{Vista, cambiar, nuevo_udp},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    net::{Ipv4Addr, SocketAddrV4, ToSocketAddrs},
    os::windows::process::CommandExt,
    process::{Command, Stdio, exit},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::UdpSocket,
    sync::mpsc::unbounded_channel,
    time::{sleep, timeout},
};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::{
        GAA_FLAG_INCLUDE_ALL_INTERFACES, GAA_FLAG_INCLUDE_GATEWAYS, GetAdaptersAddresses,
        GetIpInterfaceEntry, IP_ADAPTER_ADDRESSES_LH, MIB_IPINTERFACE_ROW,
    },
    Networking::WinSock::{
        AF_INET, AF_INET6, AF_UNSPEC, RouterDiscoveryDisabled, SOCKADDR_IN, SOCKADDR_IN6,
        gethostname,
    },
};

mod controlador;
mod cortes;
mod lento;
mod otras;
mod oyente;
mod quitada;
mod reglas;
mod repetir;

const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
const OTRO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 9);
const GRUPO: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);
const MTU: u16 = 1400;
/// Modo del proceso que hace de app y se deja matar.
const APP: &str = "--app-que-muere";

#[derive(Debug, Clone)]
struct Placa {
    nombre: String,
    luid: u64,
    metrica: u32,
    encendida: bool,
    ipv4: Vec<(Ipv4Addr, u8)>,
    ipv6: usize,
    /// Le hace caso a los anuncios de router por IPv6.
    oye_routers: bool,
    dns: usize,
    /// Sus puertas de enlace.
    puertas: Vec<Ipv4Addr>,
}
fn placas() -> Vec<Placa> {
    let mut b = vec![0u64; 64 * 1024];
    let mut n = (b.len() * 8) as u32;
    let mut v = vec![];
    // SAFETY: Windows arma en `b` una lista enlazada que solo se recorre mientras `b` existe.
    unsafe {
        let r = GetAdaptersAddresses(
            AF_UNSPEC as u32,
            GAA_FLAG_INCLUDE_ALL_INTERFACES | GAA_FLAG_INCLUDE_GATEWAYS,
            std::ptr::null(),
            b.as_mut_ptr().cast(),
            &mut n,
        );
        assert_eq!(r, 0, "GetAdaptersAddresses");
        let mut p: *const IP_ADAPTER_ADDRESSES_LH = b.as_ptr().cast();
        while let Some(a) = p.as_ref() {
            let largo = (0..).take_while(|i| *a.FriendlyName.add(*i) != 0).count();
            let nombre =
                String::from_utf16_lossy(std::slice::from_raw_parts(a.FriendlyName, largo));
            let (mut ipv4, mut ipv6, mut dns) = (vec![], 0, 0);
            let mut u = a.FirstUnicastAddress;
            while let Some(x) = u.as_ref() {
                match (*x.Address.lpSockaddr).sa_family {
                    AF_INET => {
                        let s = *x.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                        ipv4.push((
                            s.sin_addr.S_un.S_addr.to_ne_bytes().into(),
                            x.OnLinkPrefixLength,
                        ));
                    }
                    AF_INET6 => ipv6 += 1,
                    _ => {}
                }
                u = x.Next;
            }
            let mut d = a.FirstDnsServerAddress;
            while let Some(x) = d.as_ref() {
                // Sin servidores puestos, Windows enseña tres de adorno: fec0:0:0:ffff::1, ::2 y ::3.
                let de_adorno = (*x.Address.lpSockaddr).sa_family == AF_INET6 && {
                    let s = *x.Address.lpSockaddr.cast::<SOCKADDR_IN6>();
                    s.sin6_addr
                        .u
                        .Byte
                        .starts_with(&[0xfe, 0xc0, 0, 0, 0, 0, 0xff, 0xff])
                };
                dns += !de_adorno as usize;
                d = x.Next;
            }
            let mut puertas = vec![];
            let mut g = a.FirstGatewayAddress;
            while let Some(x) = g.as_ref() {
                if (*x.Address.lpSockaddr).sa_family == AF_INET {
                    let s = *x.Address.lpSockaddr.cast::<SOCKADDR_IN>();
                    puertas.push(s.sin_addr.S_un.S_addr.to_ne_bytes().into());
                }
                g = x.Next;
            }
            let mut seis = MIB_IPINTERFACE_ROW {
                Family: AF_INET6,
                InterfaceLuid: a.Luid,
                ..Default::default()
            };
            let oye_routers = GetIpInterfaceEntry(&mut seis) == 0
                && seis.RouterDiscoveryBehavior != RouterDiscoveryDisabled;
            v.push(Placa {
                nombre,
                luid: a.Luid.Value,
                metrica: a.Ipv4Metric,
                encendida: a.OperStatus == 1,
                ipv4,
                ipv6,
                oye_routers,
                dns,
                puertas,
            });
            p = a.Next;
        }
    }
    v
}
fn la_nuestra() -> Option<Placa> {
    placas().into_iter().find(|p| p.nombre == NOMBRE)
}
/// Una dirección por la que la PC sale de verdad: la de menor métrica que no sea la nuestra.
fn fisica() -> Option<(Ipv4Addr, u8)> {
    let mut v: Vec<_> = placas()
        .into_iter()
        .filter(|p| p.encendida && p.nombre != NOMBRE)
        .collect();
    v.sort_by_key(|p| p.metrica);
    v.iter()
        .flat_map(|p| p.ipv4.clone())
        .find(|(ip, _)| !ip.is_loopback() && !ip.is_link_local() && ip.octets()[0] != 26)
}
/// Radmin VPN y otras parecidas le ponen a su tarjeta la prioridad 1. Aquí hacen de rivales las que ya tenga la máquina, que es
/// desechable. Devuelve sus direcciones.
fn volver_rivales() -> Vec<Ipv4Addr> {
    let otras = placas()
        .into_iter()
        .filter(|p| p.encendida && p.nombre != NOMBRE);
    let mut v = vec![];
    for p in otras {
        let suyas = p.ipv4.iter().map(|(ip, _)| *ip);
        let suyas: Vec<_> = suyas
            .filter(|ip| !ip.is_loopback() && !ip.is_link_local())
            .collect();
        if !suyas.is_empty() {
            let args = [
                "interface",
                "ipv4",
                "set",
                "interface",
                &p.nombre,
                "metric=1",
            ];
            assert!(sistema("netsh.exe", &args).0, "netsh no quiso");
            v.extend(suyas);
        }
    }
    v
}
/// Las direcciones de esta PC, en el orden en que Windows se las da a quien pregunta con `getaddrinfo`: por prioridad. Los juegos
/// viejos preguntan con `gethostbyname`, que no la mira: pone primero las Ethernet, luego las de Wintun y al final el Wi-Fi.
fn mis_direcciones() -> Vec<Ipv4Addr> {
    let mut nombre = [0u8; 256];
    // SAFETY: se le dice el largo real, y lo que escribe acaba en cero.
    if unsafe { gethostname(nombre.as_mut_ptr(), 255) } != 0 {
        return vec![];
    }
    let largo = nombre.iter().position(|b| *b == 0).unwrap_or(0);
    let nombre = String::from_utf8_lossy(&nombre[..largo]);
    (nombre.as_ref(), 0)
        .to_socket_addrs()
        .into_iter()
        .flatten()
        .filter_map(|s| match s.ip() {
            std::net::IpAddr::V4(ip) => Some(ip),
            _ => None,
        })
        .collect()
}
/// Lo que manda un programa que no eligió tarjeta, ¿desde qué dirección sale?
async fn sale_desde(para: Ipv4Addr) -> Option<Ipv4Addr> {
    let s = enchufe(Ipv4Addr::UNSPECIFIED, 0).await;
    s.connect((para, 50001)).await.ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) => Some(ip),
        _ => None,
    }
}
/// Lo que contesta un programa del sistema, y si dijo que sí.
fn sistema(programa: &str, args: &[&str]) -> (bool, String) {
    let ruta = format!(
        r"{}\System32\{programa}",
        std::env::var("SystemRoot").unwrap()
    );
    let r = Command::new(ruta)
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .unwrap();
    (
        r.status.success(),
        String::from_utf8_lossy(&r.stdout).into_owned(),
    )
}
fn carpetas_nuestras() -> usize {
    let base = std::env::var("ProgramFiles").unwrap();
    std::fs::read_dir(base)
        .unwrap()
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with(&format!("{NOMBRE}-adaptador-"))
        })
        .count()
}

#[derive(Default)]
struct Informe(Vec<Value>);
impl Informe {
    fn paso(&mut self, nombre: &str, r: Result<Value, String>) {
        let (bien, detalle) = r.map_or_else(|e| (false, json!(e)), |d| (true, d));
        println!(
            "{} {nombre}: {detalle}",
            if bien { "BIEN " } else { "FALLO" }
        );
        self.0
            .push(json!({ "paso": nombre, "bien": bien, "detalle": detalle }));
    }
    fn acabar(self) -> ! {
        let bien = !self.0.is_empty() && self.0.iter().all(|p| p["bien"] == true);
        let archivo = std::env::args()
            .nth(1)
            .unwrap_or_else(|| "informe-adaptador.json".into());
        let todo = json!({ "bien": bien, "pasos": self.0 });
        std::fs::write(&archivo, serde_json::to_string_pretty(&todo).unwrap()).unwrap();
        println!(
            "{} ({archivo})",
            if bien { "TODO BIEN" } else { "HUBO FALLOS" }
        );
        exit(!bien as i32)
    }
}
fn que(bien: bool, detalle: impl Into<Value>) -> Result<Value, String> {
    let detalle = detalle.into();
    if bien {
        Ok(detalle)
    } else {
        Err(detalle.to_string())
    }
}

/// Todos los paquetes con esos datos que salen por la tarjeta en ese rato.
async fn oir(t: &Arc<dyn Tarjeta>, datos: &[u8], rato: Duration) -> Vec<Bytes> {
    let (mut v, fin) = (vec![], Instant::now() + rato);
    while let Ok(Some(p)) =
        timeout(fin.saturating_duration_since(Instant::now()), t.siguiente()).await
    {
        if Vista::leer(&p).and_then(|v| v.datos_udp()) == Some(datos) {
            v.push(p);
        }
    }
    v
}
async fn enchufe(ip: Ipv4Addr, puerto: u16) -> UdpSocket {
    let s = UdpSocket::bind((ip, puerto)).await.unwrap();
    s.set_broadcast(true).unwrap();
    s
}
/// Manda un aviso y exige que salga por la tarjeta exactamente una vez, con mi dirección y hacia `queda`.
async fn aviso_sale(
    t: &Arc<dyn Tarjeta>,
    desde: Ipv4Addr,
    para: Ipv4Addr,
    queda: Ipv4Addr,
    datos: &[u8],
) -> Result<Value, String> {
    let s = enchufe(desde, 0).await;
    s.send_to(datos, (para, 50001))
        .await
        .map_err(|e| e.to_string())?;
    let v = oir(t, datos, Duration::from_millis(900)).await;
    let vistos: Vec<_> = v
        .iter()
        .filter_map(|p| Vista::leer(p))
        .map(|v| (v.de == YO, v.para == queda, v.puerto_para))
        .collect();
    que(
        vistos == [(true, true, 50001)],
        format!(
            "{} llegaron; (mi dirección, destino correcto, puerto) = {vistos:?}",
            v.len()
        ),
    )
}
async fn recibe(s: &UdpSocket, datos: &[u8]) -> Result<Value, String> {
    let mut b = [0; 2048];
    match timeout(Duration::from_secs(3), s.recv_from(&mut b)).await {
        Ok(Ok((n, de))) => que(
            &b[..n] == datos && de.ip() == OTRO,
            format!("{n} bytes, de quien debía: {}", de.ip() == OTRO),
        ),
        r => Err(format!("no llegó: {r:?}")),
    }
}
fn desde_otro(para: Ipv4Addr, puerto: u16, datos: &[u8]) -> Bytes {
    nuevo_udp(
        SocketAddrV4::new(OTRO, 7777),
        SocketAddrV4::new(para, puerto),
        datos,
    )
    .into()
}

async fn velocidad(t: Arc<dyn Tarjeta>) -> Result<Value, String> {
    let s = enchufe(YO, 0).await;
    s.connect((OTRO, 9000)).await.unwrap();
    let eco = tokio::spawn(async move {
        while let Some(p) = t.siguiente().await {
            if Vista::leer(&p).is_some_and(|v| v.puerto_para == 9000) {
                let mut p = p.to_vec();
                cambiar(&mut p, OTRO, YO);
                p.swap(20, 22);
                p.swap(21, 23);
                t.escribir(p.into());
            }
        }
    });
    let (mut tiempos, mut b) = (vec![], [0; 2048]);
    for _ in 0..2000 {
        let t0 = Instant::now();
        s.send(&[1; 100]).await.map_err(|e| e.to_string())?;
        if timeout(Duration::from_millis(500), s.recv(&mut b))
            .await
            .is_ok_and(|r| r.is_ok())
        {
            tiempos.push(t0.elapsed().as_micros() as u64);
        }
    }
    tiempos.sort();
    let (t0, mut vuelven) = (Instant::now(), 0);
    for _ in 0..1000 {
        for _ in 0..32 {
            let _ = s.send(&[2; 1200]).await;
        }
        while s.try_recv(&mut b).is_ok() {
            vuelven += 1;
        }
    }
    while timeout(Duration::from_millis(200), s.recv(&mut b))
        .await
        .is_ok_and(|r| r.is_ok())
    {
        vuelven += 1;
    }
    let segundos = t0.elapsed().as_secs_f64() - 0.2;
    eco.abort();
    let de = |x: f64| tiempos.get((tiempos.len() as f64 * x) as usize).copied();
    que(
        tiempos.len() > 1900 && de(0.5) < Some(3000),
        json!({
            "ida_y_vuelta_us": { "mitad": de(0.5), "p99": de(0.99) }, "perdidos_de_2000": 2000 - tiempos.len(),
            "rafaga_de_32000_de_1200_bytes": { "volvieron": vuelven, "por_segundo": (vuelven as f64 / segundos) as u64 },
        }),
    )
}

fn config() -> Config {
    Config {
        ip: YO,
        mtu: MTU,
        grupos: vec![GRUPO],
    }
}

async fn todo() {
    let mut i = Informe::default();
    let t0 = Instant::now();
    let algo = hay_que_quitar();
    i.paso(
        "quien nunca abrió una burbuja no tiene nada que quitar",
        que(
            !algo,
            json!({ "milisegundos": t0.elapsed().as_millis() as u64 }),
        ),
    );
    i.paso("una rival como la de Radmin", otras::poner_rival());
    let rivales = volver_rivales();
    let t0 = Instant::now();
    let (avisos, mut oye) = unbounded_channel();
    let t = match abrir(config(), avisos).await {
        Ok(t) => t,
        Err(f) => {
            i.paso("crear la tarjeta", Err(f.to_string()));
            i.acabar()
        }
    };
    i.paso(
        "crear la tarjeta",
        Ok(json!({ "milisegundos": t0.elapsed().as_millis() as u64 })),
    );

    let p = la_nuestra();
    i.paso(
        "existe y está encendida",
        que(p.as_ref().is_some_and(|p| p.encendida), p.is_some()),
    );
    if let Some(p) = p {
        i.paso(
            "solo tiene su dirección, /24",
            que(p.ipv4 == [(YO, 24)], p.ipv4.len()),
        );
        i.paso("la prioridad más alta", que(p.metrica == 0, p.metrica));
        i.paso(
            "sin IPv6 ni DNS",
            que(p.ipv6 == 0 && p.dns == 0, json!([p.ipv6, p.dns])),
        );
        i.paso(
            "no oye anuncios de router",
            que(!p.oye_routers, !p.oye_routers),
        );
    }
    let desde = sale_desde(Ipv4Addr::BROADCAST).await;
    i.paso(
        "un aviso a todos prefiere la burbuja aunque otra tarjeta tenga la prioridad de Radmin",
        que(!rivales.is_empty() && desde == Some(YO), rivales.len()),
    );
    let vistas = mis_direcciones();
    let lugar = |ip: &Ipv4Addr| vistas.iter().position(|v| v == ip);
    i.paso(
        "entre las direcciones de esta PC, la de la burbuja va primero",
        que(
            lugar(&YO) == Some(0),
            json!({ "la nuestra": lugar(&YO), "las rivales": rivales.iter().map(lugar).collect::<Vec<_>>() }),
        ),
    );
    i.paso(
        "las dos reglas del firewall puestas",
        que(reglas::cuantas() == 2, reglas::cuantas()),
    );
    i.paso("ninguna regla abre de más", reglas::estrechas());

    // Lo que no cabe en la tarjeta sale partido por Windows, nunca en un paquete más grande que el MTU.
    let s = enchufe(YO, 0).await;
    s.send_to(&[7; 3000], (OTRO, 6000)).await.unwrap();
    let (mut largos, fin) = (vec![], Instant::now() + Duration::from_millis(500));
    while let Ok(Some(p)) =
        timeout(fin.saturating_duration_since(Instant::now()), t.siguiente()).await
    {
        if Vista::leer(&p).is_some_and(|v| v.para == OTRO && v.trozo) {
            largos.push(p.len());
        }
    }
    i.paso(
        "lo grande sale partido al MTU",
        que(
            largos.len() == 3 && largos.iter().all(|n| *n <= MTU as usize),
            json!(largos),
        ),
    );

    // Un programa habla con otra persona y recibe su respuesta.
    let s = enchufe(YO, 0).await;
    let puerto = s.local_addr().unwrap().port();
    s.send_to(b"hola", (OTRO, 6000)).await.unwrap();
    let v = oir(&t, b"hola", Duration::from_millis(500)).await;
    let bien =
        v.len() == 1 && Vista::leer(&v[0]).is_some_and(|v| v.para == OTRO && v.puerto_de == puerto);
    i.paso("sale un paquete para una persona", que(bien, v.len()));
    t.escribir(desde_otro(YO, puerto, b"que tal"));
    i.paso("entra su respuesta", recibe(&s, b"que tal").await);

    oyente::probar(&mut i, &t).await;
    otras::probar(&mut i, &t).await;
    // Lo que sigue se prueba ya con la tarjeta reinstalada.
    quitada::con_la_burbuja_abierta(&mut i, &t, &mut oye).await;

    let (libre, todos, red) = (
        Ipv4Addr::UNSPECIFIED,
        Ipv4Addr::BROADCAST,
        Ipv4Addr::new(192, 168, 213, 255),
    );
    i.paso(
        "aviso a todos sin elegir tarjeta",
        aviso_sale(&t, libre, todos, todos, b"aviso libre").await,
    );
    i.paso(
        "aviso al final de la burbuja",
        aviso_sale(&t, libre, red, red, b"aviso de red").await,
    );
    i.paso(
        "aviso a un grupo",
        aviso_sale(&t, libre, GRUPO, GRUPO, b"aviso de grupo").await,
    );
    match fisica() {
        None => i.paso(
            "hay otra tarjeta",
            Err("esta máquina no tiene otra: no se pudo probar la captura".into()),
        ),
        Some((ip, prefijo)) => {
            i.paso(
                "aviso a todos atado a otra tarjeta",
                aviso_sale(&t, ip, todos, todos, b"aviso atado").await,
            );
            let fin =
                Ipv4Addr::from(ip.to_bits() | (u32::MAX.checked_shr(prefijo as u32).unwrap_or(0)));
            i.paso(
                "aviso al final de la otra red",
                aviso_sale(&t, ip, fin, red, b"aviso de casa").await,
            );
            // Un juego que avisa por todas las tarjetas a la vez. Cada máquina tiene puertos apartados: que Windows elija uno libre.
            let a = enchufe(ip, 0).await;
            let b = enchufe(YO, a.local_addr().unwrap().port()).await;
            let _ = (
                a.send_to(b"por todas", (todos, 50001)).await,
                b.send_to(b"por todas", (todos, 50001)).await,
            );
            let n = oir(&t, b"por todas", Duration::from_millis(900))
                .await
                .len();
            i.paso(
                "el mismo aviso por dos tarjetas llega una vez",
                que(n == 1, n),
            );
            let ruido = enchufe(ip, 0).await;
            let _ = ruido.send_to(b"ruido", (todos, 1900)).await;
            let n = oir(&t, b"ruido", Duration::from_millis(700)).await.len();
            i.paso("el ruido del sistema no se captura", que(n == 0, n));
        }
    }
    i.paso("velocidad", velocidad(t.clone()).await);

    let c = std::env::current_exe().unwrap();
    let otra = Command::new(&c)
        .arg(APP)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let r = tokio::task::spawn_blocking(move || primera_linea(otra).1)
        .await
        .unwrap();
    i.paso(
        "una segunda Burbuja no puede",
        que(r.contains("otra Burbuja"), r),
    );

    let t0 = Instant::now();
    t.cerrar().await;
    let tardo = t0.elapsed().as_millis() as u64;
    i.paso(
        "se cierra sin decir que se murió",
        que(
            !matches!(
                std::iter::from_fn(|| oye.try_recv().ok()).last(),
                Some(Aviso::Murio(_))
            ),
            tardo,
        ),
    );
    i.paso("después de cerrar no queda nada", limpio().await);
    otras::despues(&mut i).await;
    i.paso(
        "con la sala cerrada no queda ninguna regla guardada",
        que(reglas::guardadas().is_empty(), json!(reglas::guardadas())),
    );

    // La app muere de golpe: el ayudante limpia solo.
    let (mut app, linea) = tokio::task::spawn_blocking(move || {
        primera_linea(
            Command::new(c)
                .arg(APP)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        )
    })
    .await
    .unwrap();
    i.paso(
        "se puede volver a abrir",
        que(linea.trim() == "lista" && la_nuestra().is_some(), linea),
    );
    let _ = (app.kill(), app.wait());
    i.paso("si matan la app no queda nada", limpio().await);
    quitada::mientras_se_abre(&mut i).await;
    cortes::probar(&mut i).await;
    controlador::probar(&mut i).await;
    i.acabar()
}
fn primera_linea(mut c: std::process::Child) -> (std::process::Child, String) {
    let mut s = String::new();
    let _ = BufReader::new(c.stdout.take().unwrap()).read_line(&mut s);
    (c, s)
}
/// Ni tarjeta, ni regla, ni carpeta. Le da unos segundos a Windows para enterarse.
async fn limpio() -> Result<Value, String> {
    let t0 = Instant::now();
    loop {
        let quedan = (
            la_nuestra().is_some(),
            reglas::cuantas(),
            carpetas_nuestras(),
        );
        if quedan == (false, 0, 0) {
            return Ok(json!({ "milisegundos": t0.elapsed().as_millis() as u64 }));
        }
        if t0.elapsed() > Duration::from_secs(20) {
            return Err(format!("quedan (tarjeta, reglas, carpetas) = {quedan:?}"));
        }
        sleep(Duration::from_millis(100)).await;
    }
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == MODO) {
        exit(ayudante(&args[1..]));
    }
    if args.first().is_some_and(|a| a == oyente::MODO) {
        return oyente::oir();
    }
    if args.first().is_some_and(|a| a == otras::MODO) {
        return otras::preguntar(&args[1]);
    }
    let r = tokio::runtime::Runtime::new().unwrap();
    if args.first().is_some_and(|a| a == APP) {
        match r.block_on(abrir(config(), unbounded_channel().0)) {
            Ok(_t) => {
                println!("lista");
                std::thread::sleep(Duration::from_secs(60));
            }
            Err(f) => println!("{f}"),
        }
        return;
    }
    match &args[..] {
        [_, modo, veces] if modo == repetir::MODO => {
            r.block_on(repetir::probar(veces.parse().unwrap()))
        }
        _ => r.block_on(todo()),
    }
}
