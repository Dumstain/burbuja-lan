//! Las direcciones que la gente de la sala tiene en otras tarjetas, con una rival puesta como la de Radmin VPN: su red es 26.0.0.0/8.
use super::{Informe, YO, placas, que, sale_desde};
use adaptador::Tarjeta;
use comun::paquete::{Vista, nuevo_udp};
use serde_json::json;
use std::{
    io::Read,
    net::{Ipv4Addr, SocketAddrV4, UdpSocket},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::time::{sleep, timeout};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::{
        CreateUnicastIpAddressEntry, InitializeUnicastIpAddressEntry, MIB_UNICASTIPADDRESS_ROW,
    },
    Networking::WinSock::{AF_INET, IpDadStatePreferred},
};

/// Modo en el que le pregunta algo a una dirección y cuenta quién contestó.
pub const MODO: &str = "--pregunta";
const RIVAL: Ipv4Addr = Ipv4Addr::new(26, 0, 0, 5);
/// La de otra persona en Radmin VPN, y la de su casa.
const RADMIN: Ipv4Addr = Ipv4Addr::new(26, 10, 20, 30);
const SU_CASA: Ipv4Addr = Ipv4Addr::new(192, 168, 77, 9);
const PUERTO: u16 = 6000;

/// Le agrega la dirección a una red interna de la máquina, donde no contesta nadie; si no hay, a la de sí misma. No se guarda en el disco
/// ni toca la que use para salir a internet.
pub fn poner_rival() -> Result<serde_json::Value, String> {
    let v = placas();
    let interna = v
        .iter()
        .find(|p| p.encendida && p.nombre.starts_with("vEthernet"));
    let de_si = || {
        v.iter()
            .find(|p| p.ipv4.iter().any(|(ip, _)| ip.is_loopback()))
    };
    let p = interna.or_else(de_si).ok_or("no hay dónde ponerla")?;
    let mut r = MIB_UNICASTIPADDRESS_ROW::default();
    // SAFETY: fila preparada por Windows y completada antes de usarla.
    let n = unsafe {
        InitializeUnicastIpAddressEntry(&mut r);
        r.InterfaceLuid.Value = p.luid;
        r.Address.Ipv4.sin_family = AF_INET;
        r.Address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(RIVAL.octets());
        r.OnLinkPrefixLength = 8;
        r.DadState = IpDadStatePreferred;
        CreateUnicastIpAddressEntry(&r)
    };
    que(n == 0, json!({ "tarjeta": p.nombre, "error": n }))
}

/// Lo que hace el programa que juega: insiste hasta que le contesten.
pub fn preguntar(a: &str) {
    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    s.set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let mut b = [0; 100];
    for _ in 0..20 {
        let _ = s.send_to(b"quiero entrar", (a, PUERTO));
        if let Ok((n, de)) = s.recv_from(&mut b) {
            return print!("{de} {}", String::from_utf8_lossy(&b[..n]));
        }
    }
    print!("nadie");
}

/// Espera a que lo que va a `para` salga por la burbuja, o deje de hacerlo.
async fn hasta_que(para: Ipv4Addr, por_la_burbuja: bool) -> Result<serde_json::Value, String> {
    let t0 = Instant::now();
    loop {
        let desde = sale_desde(para).await;
        let ms = t0.elapsed().as_millis() as u64;
        if (desde == Some(YO)) == por_la_burbuja {
            return Ok(json!({ "milisegundos": ms }));
        }
        if ms > 20_000 {
            return Err("sigue saliendo por donde no".into());
        }
        sleep(Duration::from_millis(100)).await;
    }
}

pub async fn probar(i: &mut Informe, t: &Arc<dyn Tarjeta>) {
    i.paso(
        "sin pedirlo, lo de Radmin va por Radmin",
        que(sale_desde(RADMIN).await != Some(YO), json!(null)),
    );
    let de_internet = t.poner_otras(vec![Ipv4Addr::new(8, 8, 8, 8)]);
    i.paso(
        "una dirección de internet no se acepta",
        que(de_internet.is_err(), json!(null)),
    );
    let v = placas();
    let ajenas = v
        .iter()
        .filter(|p| p.encendida && !p.ipv4.contains(&(YO, 24)));
    let puertas: Vec<_> = ajenas.clone().flat_map(|p| p.puertas.clone()).collect();
    let mias = ajenas.flat_map(|p| p.ipv4.iter().map(|x| x.0));
    let prohibidas: Vec<_> = mias
        .filter(|ip| ip.is_private() || *ip == RIVAL)
        .chain(puertas.iter().copied().filter(Ipv4Addr::is_private))
        .collect();
    let todas = [vec![RADMIN, SU_CASA], prohibidas.clone()].concat();
    let pedido = t.poner_otras(todas).map_err(|f| f.to_string());
    i.paso(
        "se piden las de los demás",
        pedido.map(|()| json!(prohibidas.len())),
    );
    for (nombre, ip) in [("de Radmin", RADMIN), ("de su casa", SU_CASA)] {
        let r = hasta_que(ip, true).await;
        i.paso(
            &format!("lo que va a su dirección {nombre} sale por la burbuja"),
            r,
        );
    }
    let mut mal = 0;
    for ip in &prohibidas {
        mal += (*ip != YO && sale_desde(*ip).await == Some(YO)) as usize;
    }
    i.paso(
        "las de esta PC y su puerta de enlace no se tocan",
        que(
            mal == 0 && !puertas.is_empty(),
            json!({ "probadas": prohibidas.len(), "mal": mal }),
        ),
    );
    i.paso("a otro programa le contestan desde ahí", conversa(t).await);

    let _ = t.poner_otras(vec![SU_CASA]);
    i.paso(
        "se quita la que ya no se pide",
        hasta_que(RADMIN, false).await,
    );
    i.paso(
        "y las demás se quedan",
        que(sale_desde(SU_CASA).await == Some(YO), json!(null)),
    );
}
/// Después de que Windows reinstala la tarjeta.
pub async fn siguen() -> Result<serde_json::Value, String> {
    hasta_que(SU_CASA, true).await
}
/// Con la tarjeta cerrada.
pub async fn despues(i: &mut Informe) {
    i.paso(
        "sus rutas se fueron con la tarjeta",
        hasta_que(SU_CASA, false).await,
    );
}

/// Un programa que no es Burbuja, así que el firewall de la PC lo trata como a cualquier juego.
async fn conversa(t: &Arc<dyn Tarjeta>) -> Result<serde_json::Value, String> {
    let ruta = std::env::temp_dir().join(format!("otro-juego-{}.exe", std::process::id()));
    std::fs::copy(std::env::current_exe().unwrap(), &ruta).unwrap();
    let mut hijo = Command::new(&ruta)
        .args([MODO, &RADMIN.to_string()])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let fin = Instant::now() + Duration::from_secs(10);
    let mut preguntas = 0;
    while hijo.try_wait().is_ok_and(|r| r.is_none()) && Instant::now() < fin {
        let Ok(Some(p)) = timeout(Duration::from_millis(100), t.siguiente()).await else {
            continue;
        };
        let Some(v) = Vista::leer(&p).filter(|v| (v.de, v.para) == (YO, RADMIN)) else {
            continue;
        };
        if v.puerto_para == PUERTO {
            preguntas += 1;
            let (de, para) = (
                SocketAddrV4::new(RADMIN, PUERTO),
                SocketAddrV4::new(YO, v.puerto_de),
            );
            t.escribir(nuevo_udp(de, para, b"pasa").into());
        }
    }
    let _ = (hijo.kill(), hijo.wait());
    let mut dijo = String::new();
    let _ = hijo.stdout.take().unwrap().read_to_string(&mut dijo);
    let _ = std::fs::remove_file(&ruta);
    let bien = dijo == format!("{RADMIN}:{PUERTO} pasa");
    que(bien, json!({ "preguntas": preguntas, "oyó": dijo }))
}
