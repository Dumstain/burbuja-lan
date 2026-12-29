//! Windows quita la tarjeta para reinstalarla y la devuelve enseguida. La burbuja sigue, sin pedir otro permiso.
use super::{
    Informe, OTRO, YO, desde_otro, enchufe, la_nuestra, lento, oir, otras, oyente, que, recibe,
    reglas, repetir, sistema,
};
use adaptador::{Aviso, Tarjeta};
use serde_json::{Value, json};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{net::UdpSocket, sync::mpsc::UnboundedReceiver};

const APARATO: &str = r"SWD\Wintun\{3F0F6F0E-7C1B-4B7A-9D1E-B0BB0B0A5A1A}";

pub async fn con_la_burbuja_abierta(
    i: &mut Informe,
    t: &Arc<dyn Tarjeta>,
    oye: &mut UnboundedReceiver<Aviso>,
) {
    let de_antes = enchufe(YO, 0).await;
    let (bien, dice) = sistema("pnputil.exe", &["/restart-device", APARATO]);
    i.paso("Windows reinstala la tarjeta", que(bien, dice.trim()));
    i.paso("vuelve a salir lo de esta PC", vuelve(t, oye).await);
    let p = la_nuestra().map(|p| (p.ipv4, p.metrica, p.ipv6, p.dns, p.oye_routers));
    i.paso(
        "queda con los mismos ajustes",
        que(
            p == Some((vec![(YO, 24)], 0, 0, 0, false)),
            format!("{p:?}"),
        ),
    );
    i.paso(
        "con sus dos reglas del firewall",
        que(reglas::cuantas() == 2, reglas::cuantas()),
    );
    i.paso("con las rutas que ya tenía", otras::siguen().await);
    t.escribir(desde_otro(
        YO,
        de_antes.local_addr().unwrap().port(),
        b"de antes",
    ));
    i.paso(
        "un programa que ya escuchaba sigue oyendo",
        recibe(&de_antes, b"de antes").await,
    );
    let mut otra = Informe::default();
    oyente::probar(&mut otra, t).await;
    i.paso(
        "a otro programa le sigue llegando todo",
        que(otra.0.iter().all(|p| p["bien"] == true), json!(otra.0)),
    );
}
/// Cuánto tarda en volver a servir.
async fn vuelve(t: &Arc<dyn Tarjeta>, oye: &mut UnboundedReceiver<Aviso>) -> Result<Value, String> {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(15) {
        while let Ok(a) = oye.try_recv() {
            if let Aviso::Murio(f) = a {
                return Err(f.to_string());
            }
        }
        // Sin tarjeta tampoco hay dirección a la que atarse.
        if let Ok(s) = UdpSocket::bind((YO, 0)).await {
            let _ = s.send_to(b"de vuelta", (OTRO, 6000)).await;
        }
        let rato = Duration::from_millis(50);
        if !oir(t, b"de vuelta", rato).await.is_empty() {
            return Ok(json!({ "milisegundos": t0.elapsed().as_millis() as u64 }));
        }
    }
    Err("no volvió".into())
}

/// En distintos momentos: mientras se crea, justo antes de encenderla y recién encendida.
pub async fn mientras_se_abre(i: &mut Informe) {
    let mut fueron = vec![];
    for ms in (0..100).step_by(10) {
        let windows = lento::quitar(Duration::from_millis(ms));
        let r = repetir::una_vez().await;
        fueron.push((ms, windows.join().unwrap(), r));
    }
    let bien = fueron.iter().all(|(.., r)| r.is_ok());
    let se_la_llevo = fueron.iter().any(|(_, quitada, _)| *quitada);
    i.paso(
        "si Windows la quita mientras se abre, abre igual",
        que(bien && se_la_llevo, format!("{fueron:?}")),
    );
}
