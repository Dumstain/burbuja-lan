//! Pruebas entre extremos de verdad, con puente y directorio dentro de esta PC.
use crate::*;
use iroh::{Endpoint, EndpointAddr, TransportAddr, endpoint::QuicTransportConfig};
use std::{
    collections::HashSet,
    future::Future,
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};
use tokio::net::UdpSocket;

mod atajo;
mod cable;
mod distancias;
mod medicion;
mod nuestro;
mod numeros;
mod publicos;
mod puerta;
mod retraso;

/// Que ninguna prueba se quede colgada. Amplio, porque solo cuenta cuando algo falla: con la PC llena se ha visto al puente de mentira tardar 28 s en
/// contestar.
const PLAZO: Duration = Duration::from_secs(90);
#[track_caller]
fn pronto<T>(f: impl Future<Output = T>) -> impl Future<Output = T> {
    let aqui = std::panic::Location::caller();
    async move {
        match tokio::time::timeout(PLAZO, f).await {
            Ok(r) => r,
            Err(_) => panic!("tardó demasiado: {aqui}"),
        }
    }
}

/// Espera a que algo se cumpla.
async fn hasta(que: &str, mut f: impl AsyncFnMut() -> bool) {
    let desde = std::time::Instant::now();
    while desde.elapsed() < PLAZO {
        if f().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no pasó: {que}");
}

fn opciones(llave: &Llave, e: &Escenario, amigos: &[Id]) -> OpcionesPuerta {
    OpcionesPuerta {
        anunciar_numero: false,
        ..OpcionesPuerta::nuevas(llave.clone(), e.puentes(), amigos.iter().copied().collect())
    }
}

/// Espera a que la puerta esté en un puente.
async fn lista(p: &Puerta) {
    let mut c = p.conexion();
    pronto(c.wait_for(|c| *c == comun::api::Conexion::Lista))
        .await
        .unwrap();
}

/// Abre una puerta y espera a que esté en el directorio.
async fn abrir_puerta(o: OpcionesPuerta) -> Puerta {
    let p = Puerta::abrir(o).await.unwrap();
    lista(&p).await;
    let yo = p.extremo().id();
    hasta("se anuncia en el directorio", async || {
        p.directorio()
            .puentes_de(yo)
            .await
            .is_some_and(|v| !v.is_empty())
    })
    .await;
    p
}

/// Dos amigos ya conversando: (quien llamó, quien contestó).
async fn hilo_entre(a: &Puerta, b: &Puerta) -> (Hilo, Hilo) {
    let (ha, hb) = pronto(async { tokio::join!(a.llamar(b.id()), b.contestar()) }).await;
    (ha.unwrap(), hb.unwrap())
}

/// Un programa ajeno que habla QUIC pero hace lo que quiere.
async fn intruso(e: &Escenario, protocolo: &[u8], con_ip: bool) -> Endpoint {
    let q = QuicTransportConfig::builder().build();
    let (p, llave) = (e.puentes(), Llave::nueva());
    let b = p.constructor(&llave, protocolo, q, p.mapa(None));
    let b = if con_ip {
        b.clear_ip_transports().bind_addr("127.0.0.1:0").unwrap()
    } else {
        b.clear_ip_transports()
    };
    let ep = b
        .portmapper_config(iroh::endpoint::PortmapperConfig::Disabled)
        .bind()
        .await
        .unwrap();
    pronto(ep.online()).await;
    ep
}

fn solo_puente(ep: &Endpoint) -> EndpointAddr {
    let a = ep.addr();
    EndpointAddr::from_parts(a.id, a.relay_urls().cloned().map(TransportAddr::Relay))
}

/// Un tramo de red entre quien llama y un cable. Quien llama habla con `dir`; al cable le llega desde otra dirección.
struct Tramo {
    dir: SocketAddr,
    cortado: Arc<AtomicBool>,
}

/// `lados`: dónde se pone de cara a quien llama y de cara al cable. Sin `vuelve`, lo que contesta el cable se pierde,
/// como cuando el origen es falso.
async fn tramo(lados: [&str; 2], hacia: SocketAddr, vuelve: bool) -> Tramo {
    let [fuera, dentro] = [
        Arc::new(UdpSocket::bind(lados[0]).await.unwrap()),
        Arc::new(UdpSocket::bind(lados[1]).await.unwrap()),
    ];
    let dir = fuera.local_addr().unwrap();
    let cortado = Arc::new(AtomicBool::new(false));
    let quien = Arc::new(Mutex::new(None));
    let (f, d, c, q) = (
        fuera.clone(),
        dentro.clone(),
        cortado.clone(),
        quien.clone(),
    );
    tokio::spawn(async move {
        let mut b = [0u8; 2000];
        loop {
            let Ok((largo, de)) = f.recv_from(&mut b).await else {
                continue;
            };
            *q.lock().unwrap() = Some(de);
            if c.load(Relaxed) {
                continue;
            }
            let _ = d.send_to(&b[..largo], hacia).await;
        }
    });
    let c = cortado.clone();
    tokio::spawn(async move {
        let mut b = [0u8; 2000];
        loop {
            let Ok((largo, _)) = dentro.recv_from(&mut b).await else {
                continue;
            };
            let a_quien = *quien.lock().unwrap();
            if let (true, false, Some(a)) = (vuelve, c.load(Relaxed), a_quien) {
                let _ = fuera.send_to(&b[..largo], a).await;
            }
        }
    });
    Tramo { dir, cortado }
}

type Conocidos = HashSet<Id>;
use comun::Id;
