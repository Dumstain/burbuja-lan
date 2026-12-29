use adaptador::{Aviso, Config, Fallo, MODO, Tarjeta, abrir, ayudante, quitar_de_esta_pc};
use bytes::Bytes;
use comun::paquete::{Vista, cambiar, nuevo_udp};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader},
    net::{Ipv4Addr, SocketAddrV4},
    process::{Child, Command, Stdio, exit},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    net::UdpSocket,
    sync::mpsc::unbounded_channel,
    time::{sleep, timeout},
};

mod repetir;

const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
const OTRO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 9);
const FIN_DE_RED: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 255);
const GRUPO: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);
const OTRO_GRUPO: Ipv4Addr = Ipv4Addr::new(239, 7, 7, 7);
const MTU: u16 = 1400;
/// La de otra persona en Radmin VPN, y la de su casa.
const RADMIN: Ipv4Addr = Ipv4Addr::new(26, 10, 20, 30);
const SU_CASA: Ipv4Addr = Ipv4Addr::new(192, 168, 77, 9);
/// Modo del proceso que hace de app y se deja matar.
const APP: &str = "--app-que-muere";
const NOMBRE: &str = "burbuja0";
/// Puertos que un firewall de mentira cierra: uno con iptables y otro con nftables.
const CERRADO_IPTABLES: u16 = 45_998;
const CERRADO_NFT: u16 = 45_999;

/// Lo que escribe un programa del sistema, y si dijo que sí.
fn sistema(programa: &str, args: &[&str]) -> (bool, String) {
    let r = Command::new(programa)
        .args(args)
        .stdin(Stdio::null())
        .output();
    r.map_or((false, String::new()), |r| {
        (
            r.status.success(),
            String::from_utf8_lossy(&r.stdout).into_owned(),
        )
    })
}
fn ip_json(args: &[&str]) -> Value {
    let (_, texto) = sistema("ip", &[&["-j"], args].concat());
    serde_json::from_str(&texto).unwrap_or(Value::Null)
}
fn la_nuestra() -> Option<Value> {
    let v = ip_json(&["-d", "address", "show", "dev", NOMBRE]);
    v.get(0).filter(|p| p["ifname"] == NOMBRE).cloned()
}
/// Una dirección de esta PC en otra tarjeta.
fn fisica() -> Option<Ipv4Addr> {
    let v = ip_json(&["route", "get", "192.0.2.1"]);
    v[0]["prefsrc"].as_str()?.parse().ok()
}
/// Cuántas reglas del firewall hablan de la tarjeta, las haya puesto quien las haya puesto.
fn reglas() -> usize {
    let nft = sistema("nft", &["list", "ruleset"]).1;
    let iptables = sistema("iptables", &["-S", "INPUT"]).1;
    let zona = sistema("firewall-cmd", &["--zone=trusted", "--list-interfaces"]).1;
    [nft, iptables, zona]
        .iter()
        .map(|t| t.matches(NOMBRE).count())
        .sum()
}
fn rutas() -> usize {
    let v = ip_json(&["route", "show", "table", "all", "dev", NOMBRE]);
    v.as_array().map_or(0, Vec::len)
}
/// Los ayudantes vivos: su orden es este ejecutable y el modo.
fn ayudantes() -> Vec<String> {
    let yo = std::env::current_exe().unwrap();
    let orden = [
        yo.as_os_str().as_encoded_bytes(),
        b"\0",
        MODO.as_bytes(),
        b"\0",
    ]
    .concat();
    fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter(|e| fs::read(e.path().join("cmdline")).is_ok_and(|o| o == orden))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}
fn matar(senal: &str) -> usize {
    let a = ayudantes();
    a.iter()
        .filter(|pid| sistema("kill", &[senal, pid]).0)
        .count()
}

/// Un firewall que cierra dos puertos, puesto antes que la tarjeta: el permiso de la sala se le tiene que adelantar.
fn cerrar_puertos() -> (bool, bool) {
    let p = CERRADO_IPTABLES.to_string();
    let i = sistema(
        "iptables",
        &["-A", "INPUT", "-p", "udp", "--dport", &p, "-j", "DROP"],
    )
    .0;
    let guion = format!(
        "add table inet prueba_burbuja; add chain inet prueba_burbuja entra {{ type filter hook input priority 10; }}; \
         add rule inet prueba_burbuja entra udp dport {CERRADO_NFT} drop"
    );
    (i, sistema("nft", &[&guion]).0)
}
fn abrir_puertos() {
    let p = CERRADO_IPTABLES.to_string();
    sistema(
        "iptables",
        &["-D", "INPUT", "-p", "udp", "--dport", &p, "-j", "DROP"],
    );
    sistema("nft", &["delete table inet prueba_burbuja"]);
}

/// Otra tarjeta con una red como la de Radmin VPN, en la que no contesta nadie.
fn poner_rival() -> bool {
    [
        &["link", "add", "rival0", "type", "dummy"][..],
        &["address", "add", "26.0.0.5/8", "dev", "rival0"],
        &["link", "set", "rival0", "up"],
    ]
    .iter()
    .all(|args| sistema("ip", args).0)
}
fn sale_por(para: Ipv4Addr) -> String {
    let v = ip_json(&["route", "get", &para.to_string()]);
    v[0]["dev"].as_str().unwrap_or("ninguna").into()
}
/// Espera a que lo que va a `para` salga por la burbuja, o deje de hacerlo.
async fn hasta_que(para: Ipv4Addr, por_la_burbuja: bool) -> Result<Value, String> {
    let t0 = Instant::now();
    loop {
        let por = sale_por(para);
        if (por == NOMBRE) == por_la_burbuja {
            return Ok(json!({ "milisegundos": t0.elapsed().as_millis() as u64 }));
        }
        if t0.elapsed() > Duration::from_secs(20) {
            return Err(format!("sigue saliendo por {por}"));
        }
        sleep(Duration::from_millis(50)).await;
    }
}
/// Las direcciones que la gente de la sala tiene en otras tarjetas.
async fn probar_otras(i: &mut Informe, t: &Arc<dyn Tarjeta>) {
    i.paso(
        "una rival como la de Radmin",
        que(poner_rival(), sale_por(RADMIN)),
    );
    let rival = Ipv4Addr::new(26, 0, 0, 5);
    // La mía, mi puerta de enlace y una de una red en la que ya estoy, que en Linux nunca se toca.
    let v = ip_json(&["route", "show", "default"]);
    let puerta = v[0]["gateway"].as_str().and_then(|s| s.parse().ok());
    let vecina = fisica().map(|ip| Ipv4Addr::from(ip.to_bits() ^ 2));
    let ajenas = [Some(rival), fisica(), puerta, vecina]
        .into_iter()
        .flatten();
    let ajenas: Vec<_> = ajenas
        .filter(|ip| ip.is_private() || *ip == rival)
        .collect();
    let pedido = t.poner_otras([vec![RADMIN, SU_CASA], ajenas.clone()].concat());
    i.paso(
        "se piden las de los demás",
        pedido
            .map(|()| json!(ajenas.len()))
            .map_err(|f| f.to_string()),
    );
    for (nombre, ip) in [("de Radmin", RADMIN), ("de su casa", SU_CASA)] {
        let r = hasta_que(ip, true).await;
        i.paso(
            &format!("lo que va a su dirección {nombre} sale por la burbuja"),
            r,
        );
    }
    let mal = ajenas.iter().filter(|ip| sale_por(**ip) == NOMBRE).count();
    i.paso(
        "las de esta PC, su puerta y sus vecinas no se tocan",
        que(
            mal == 0 && ajenas.len() > 1,
            json!({ "probadas": ajenas.len(), "mal": mal }),
        ),
    );

    let s = enchufe(Ipv4Addr::UNSPECIFIED, 0).await;
    let puerto = s.local_addr().unwrap().port();
    let _ = s.send_to(b"quiero entrar", (RADMIN, 6000)).await;
    let v = oir(t, b"quiero entrar", Duration::from_millis(500)).await;
    let vistos: Vec<_> = v.iter().filter_map(|p| Vista::leer(p)).collect();
    let bien = vistos.len() == 1 && (vistos[0].de, vistos[0].para) == (YO, RADMIN);
    i.paso("un juego le habla a esa dirección", que(bien, vistos.len()));
    let (de, para) = (
        SocketAddrV4::new(RADMIN, 6000),
        SocketAddrV4::new(YO, puerto),
    );
    t.escribir(nuevo_udp(de, para, b"pasa").into());
    let mut b = [0; 100];
    let r = timeout(Duration::from_secs(3), s.recv_from(&mut b)).await;
    let bien = matches!(&r, Ok(Ok((4, quien))) if *quien == de.into());
    i.paso("y le contestan desde ahí", que(bien, format!("{r:?}")));

    let _ = t.poner_otras(vec![SU_CASA]);
    i.paso(
        "se quita la que ya no se pide",
        hasta_que(RADMIN, false).await,
    );
    i.paso(
        "y las demás se quedan",
        que(sale_por(SU_CASA) == NOMBRE, sale_por(SU_CASA)),
    );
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
        abrir_puertos();
        let bien = !self.0.is_empty() && self.0.iter().all(|p| p["bien"] == true);
        let archivo = std::env::args()
            .nth(1)
            .unwrap_or_else(|| "informe-adaptador.json".into());
        let todo = json!({ "bien": bien, "pasos": self.0 });
        fs::write(&archivo, serde_json::to_string_pretty(&todo).unwrap()).unwrap();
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
/// Manda un aviso sin elegir tarjeta y exige que salga por la nuestra exactamente una vez, con mi dirección.
async fn aviso_sale(t: &Arc<dyn Tarjeta>, para: Ipv4Addr, datos: &[u8]) -> Result<Value, String> {
    let s = enchufe(Ipv4Addr::UNSPECIFIED, 0).await;
    s.send_to(datos, (para, 50001))
        .await
        .map_err(|e| e.to_string())?;
    let v = oir(t, datos, Duration::from_millis(500)).await;
    let vistos: Vec<_> = v
        .iter()
        .filter_map(|p| Vista::leer(p))
        .map(|v| (v.de == YO, v.para == para, v.puerto_para))
        .collect();
    que(
        vistos == [(true, true, 50001)],
        format!("(mi dirección, destino correcto, puerto) = {vistos:?}"),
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
    let (de, para) = (
        SocketAddrV4::new(OTRO, 7777),
        SocketAddrV4::new(para, puerto),
    );
    nuevo_udp(de, para, datos).into()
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
        let vuelta = timeout(Duration::from_millis(500), s.recv(&mut b)).await;
        if vuelta.is_ok_and(|r| r.is_ok()) {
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

fn revisar_tarjeta(i: &mut Informe) {
    let Some(p) = la_nuestra() else {
        return i.paso("existe", Err("no aparece en la lista de tarjetas".into()));
    };
    let encendida = p["flags"]
        .as_array()
        .is_some_and(|f| f.contains(&json!("UP")));
    i.paso(
        "existe y está encendida",
        que(encendida, p["flags"].clone()),
    );
    let direcciones: Vec<_> = p["addr_info"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| json!([a["family"], a["local"], a["prefixlen"], a["broadcast"]]))
        .collect();
    let esperadas = [json!(["inet", YO.to_string(), 24, FIN_DE_RED.to_string()])];
    i.paso(
        "solo tiene su dirección, /24, y nada de IPv6",
        que(direcciones == esperadas, direcciones.len()),
    );
    i.paso("MTU", que(p["mtu"] == MTU, p["mtu"].clone()));
    for (que_es, para) in [("todos", Ipv4Addr::BROADCAST), ("el grupo", GRUPO)] {
        let r = ip_json(&["route", "get", &para.to_string()]);
        let bien = r[0]["dev"] == NOMBRE && r[0]["prefsrc"] == YO.to_string();
        i.paso(
            &format!("ruta para {que_es}"),
            que(bien, r[0]["dev"].clone()),
        );
    }
    i.paso("permiso en el firewall", que(reglas() > 0, reglas()));
}

async fn probar_paquetes(i: &mut Informe, t: &Arc<dyn Tarjeta>, cerro: (bool, bool)) {
    // Un programa habla con otra persona y recibe su respuesta.
    let s = enchufe(YO, 0).await;
    let puerto = s.local_addr().unwrap().port();
    s.send_to(b"hola", (OTRO, 6000)).await.unwrap();
    let v = oir(t, b"hola", Duration::from_millis(500)).await;
    let bien =
        v.len() == 1 && Vista::leer(&v[0]).is_some_and(|v| v.para == OTRO && v.puerto_de == puerto);
    i.paso("sale un paquete para una persona", que(bien, v.len()));
    t.escribir(desde_otro(YO, puerto, b"que tal"));
    i.paso("entra su respuesta", recibe(&s, b"que tal").await);

    let servidor = enchufe(Ipv4Addr::UNSPECIFIED, 0).await;
    let puerto = servidor.local_addr().unwrap().port();
    // No se une al grupo: el ayudante ya lo hizo, y así también le llega a quien se unió por otra tarjeta.
    for (nombre, para) in [
        ("entra algo que nadie pidió", YO),
        ("entra un aviso a 255.255.255.255", Ipv4Addr::BROADCAST),
        ("entra un aviso al final de la red", FIN_DE_RED),
        ("entra multidifusión", GRUPO),
    ] {
        t.escribir(desde_otro(para, puerto, nombre.as_bytes()));
        i.paso(nombre, recibe(&servidor, nombre.as_bytes()).await);
    }
    for (con, se_pudo, puerto) in [
        ("iptables", cerro.0, CERRADO_IPTABLES),
        ("nftables", cerro.1, CERRADO_NFT),
    ] {
        let nombre = format!("entra aunque {con} cierre ese puerto");
        if !se_pudo {
            i.paso(
                &nombre,
                Err(format!("no se pudo cerrar un puerto con {con}")),
            );
            continue;
        }
        let servidor = enchufe(Ipv4Addr::UNSPECIFIED, puerto).await;
        t.escribir(desde_otro(YO, puerto, b"pasa"));
        i.paso(&nombre, recibe(&servidor, b"pasa").await);
    }

    for (nombre, para) in [
        ("aviso a todos sin elegir tarjeta", Ipv4Addr::BROADCAST),
        ("aviso al final de la burbuja", FIN_DE_RED),
        ("aviso a un grupo", GRUPO),
    ] {
        i.paso(nombre, aviso_sale(t, para, nombre.as_bytes()).await);
    }
    t.poner_grupos(vec![OTRO_GRUPO]).unwrap();
    sleep(Duration::from_millis(200)).await;
    i.paso(
        "cambiar de grupo",
        aviso_sale(t, OTRO_GRUPO, b"grupo nuevo").await,
    );
    let viejo = aviso_sale(t, GRUPO, b"grupo viejo").await;
    i.paso(
        "el grupo de antes ya no sale",
        que(viejo.is_err(), viejo.is_err()),
    );

    match fisica() {
        None => i.paso("hay otra tarjeta", Err("esta máquina no tiene otra".into())),
        Some(ip) => {
            // Lo que de verdad va a internet no debe pasar por la burbuja.
            let s = enchufe(ip, 0).await;
            let _ = s
                .send_to(b"afuera", ("192.0.2.1".parse::<Ipv4Addr>().unwrap(), 9))
                .await;
            let n = oir(t, b"afuera", Duration::from_millis(300)).await.len();
            i.paso("lo demás sigue saliendo por su tarjeta", que(n == 0, n));
        }
    }
    i.paso("velocidad", velocidad(t.clone()).await);
}

async fn todo() {
    let mut i = Informe::default();
    let cerro = cerrar_puertos();
    let t0 = Instant::now();
    let (avisos, mut oye) = unbounded_channel();
    let t = match abrir(config(), avisos).await {
        Ok(t) => t,
        Err(f) => {
            i.paso("crear la tarjeta", Err(f.to_string()));
            i.acabar()
        }
    };
    let tardo = t0.elapsed().as_millis() as u64;
    i.paso("crear la tarjeta", Ok(json!({ "milisegundos": tardo })));
    revisar_tarjeta(&mut i);
    probar_paquetes(&mut i, &t, cerro).await;
    probar_otras(&mut i, &t).await;

    let (_otra, r) = app().await;
    i.paso(
        "una segunda Burbuja no puede",
        que(r.contains("otra Burbuja"), r),
    );

    let t0 = Instant::now();
    t.cerrar().await;
    let tardo = t0.elapsed().as_millis() as u64;
    let murio = std::iter::from_fn(|| oye.try_recv().ok()).any(|a| matches!(a, Aviso::Murio(_)));
    i.paso("se cierra sin decir que se murió", que(!murio, tardo));
    i.paso("después de cerrar no queda nada", limpio().await);

    // Una red que esta PC ya usa. La dirección se quita al final.
    let casa = "192.168.213.77/24";
    let puso = sistema("ip", &["address", "add", casa, "dev", "lo"]).0;
    let r = abrir(config(), unbounded_channel().0).await.err();
    sistema("ip", &["address", "del", casa, "dev", "lo"]);
    i.paso(
        "avisa si otra tarjeta ya usa esa red",
        que(puso && r == Some(Fallo::RedOcupada), format!("{r:?}")),
    );
    i.paso("y no deja nada puesto", limpio().await);

    // La app muere de golpe: el ayudante limpia solo.
    let (mut app_viva, linea) = app().await;
    i.paso(
        "se puede volver a abrir",
        que(linea.trim() == "lista" && la_nuestra().is_some(), linea),
    );
    let _ = (app_viva.kill(), app_viva.wait());
    i.paso("si matan la app no queda nada", limpio().await);

    // El sistema se apaga con la sala abierta.
    let (avisos, mut oye) = unbounded_channel();
    match abrir(config(), avisos).await {
        Err(f) => i.paso("abrir otra vez", Err(f.to_string())),
        Ok(t) => {
            let n = matar("-TERM");
            i.paso("si el sistema se apaga no queda nada", limpio().await);
            let murio =
                async { while !matches!(oye.recv().await, Some(Aviso::Murio(_)) | None) {} };
            let supo = timeout(Duration::from_secs(5), murio).await.is_ok();
            // Lo que el sistema mandó antes de apagarse (al unirse a un grupo avisa por IGMP, el protocolo 2) se entrega
            // igual; el final es lo que viene después.
            let resto = async {
                let mut protocolos = vec![];
                while let Some(p) = t.siguiente().await {
                    protocolos.push(p.get(9).copied());
                }
                protocolos
            };
            let resto = timeout(Duration::from_secs(5), resto).await.ok();
            i.paso(
                "y la app se entera",
                que(
                    n == 1 && supo && resto.is_some(),
                    json!({ "ayudantes": n, "aviso": supo, "se_acabo": resto.is_some(), "quedaban": resto }),
                ),
            );
        }
    }

    // Lo peor: matan al ayudante sin aviso. La tarjeta se va con él; las reglas no, y para eso está «Quitar».
    match abrir(config(), unbounded_channel().0).await {
        Err(f) => i.paso("abrir otra vez", Err(f.to_string())),
        Ok(_t) => {
            let n = matar("-KILL");
            sleep(Duration::from_millis(500)).await;
            let queda = (la_nuestra().is_some(), rutas());
            i.paso(
                "si matan al ayudante la tarjeta se va con él",
                que(n == 1 && queda == (false, 0), n),
            );
        }
    }
    let r = quitar_de_esta_pc().await;
    i.paso(
        "quitar de esta PC",
        r.map(|_| json!("hecho")).map_err(|f| f.to_string()),
    );
    i.paso("y ya no queda nada", limpio().await);
    i.acabar()
}

/// Lanza otra Burbuja y espera su primer renglón: «lista», o por qué no pudo.
async fn app() -> (Child, String) {
    let lanzar = || {
        let mut c = Command::new(std::env::current_exe().unwrap())
            .arg(APP)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut s = String::new();
        let _ = BufReader::new(c.stdout.take().unwrap()).read_line(&mut s);
        (c, s)
    };
    tokio::task::spawn_blocking(lanzar).await.unwrap()
}
/// Ni tarjeta, ni rutas, ni reglas, ni ayudante.
async fn limpio() -> Result<Value, String> {
    let t0 = Instant::now();
    loop {
        let quedan = (la_nuestra().is_some(), rutas(), reglas(), ayudantes().len());
        if quedan == (false, 0, 0, 0) {
            return Ok(json!({ "milisegundos": t0.elapsed().as_millis() as u64 }));
        }
        if t0.elapsed() > Duration::from_secs(10) {
            return Err(format!(
                "quedan (tarjeta, rutas, reglas, ayudantes) = {quedan:?}"
            ));
        }
        sleep(Duration::from_millis(100)).await;
    }
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == MODO) {
        exit(ayudante(&args[1..]));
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
