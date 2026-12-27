//! Cuánto cuesta pasar por el cable, comparado con mandar lo mismo por UDP a secas dentro de esta PC.
use super::{cable::par_directo, hasta};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

const MUESTRAS: usize = 1500;
/// Que las dos mediciones no se estorben entre sí.
static DE_UNA_EN_UNA: Mutex<()> = Mutex::const_new(());

fn resumen(que: &str, mut us: Vec<f64>) -> (f64, f64) {
    us.sort_by(f64::total_cmp);
    let (m, p) = (us[us.len() / 2], us[us.len() * 99 / 100]);
    println!(
        "{que}: mediana {m:.0} us, p99 {p:.0} us, de {} paquetes",
        us.len()
    );
    (m, p)
}

/// Un paquete por milisegundo desde un hilo aparte, con la hora de salida dentro.
fn goteo(base: Instant, mut mandar: impl FnMut(&[u8]) + Send + 'static) {
    std::thread::spawn(move || {
        let inicio = Instant::now();
        for i in 0..MUESTRAS as u32 {
            // El reloj de Windows duerme de 15 en 15 ms: para algo tan corto hay que esperar girando.
            while inicio.elapsed() < Duration::from_millis(1) * i {
                std::hint::spin_loop();
            }
            let mut d = [0u8; 200];
            d[..8].copy_from_slice(&(base.elapsed().as_nanos() as u64).to_le_bytes());
            mandar(&d);
        }
    });
}
fn tardo(base: Instant, d: &[u8]) -> f64 {
    let salio = u64::from_le_bytes(d[..8].try_into().unwrap());
    (base.elapsed().as_nanos() as u64).saturating_sub(salio) as f64 / 1000.0
}

#[tokio::test(flavor = "multi_thread")]
async fn cuanto_retraso_agrega() {
    let _turno = DE_UNA_EN_UNA.lock().await;
    let (_e, _a, _b, ea, eb) = par_directo().await;
    let (ea, base) = (Arc::new(ea), Instant::now());

    let (va, viene) = (
        std::net::UdpSocket::bind("127.0.0.1:0").unwrap(),
        tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap(),
    );
    let para = viene.local_addr().unwrap();
    goteo(base, move |d| drop(va.send_to(d, para)));
    let mut us = Vec::new();
    let mut b = [0u8; 256];
    while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(500), viene.recv(&mut b)).await
    {
        us.push(tardo(base, &b[..n]));
    }
    let (udp, _) = resumen("UDP a secas, 200 bytes, un sentido", us);

    let e2 = ea.clone();
    goteo(base, move |d| assert!(e2.mandar_paquete(0, false, d)));
    let mut us = Vec::new();
    while let Ok(p) = tokio::time::timeout(Duration::from_millis(500), eb.recibir_paquete()).await {
        us.push(tardo(base, &p.unwrap().datos));
    }
    let llegaron = us.len();
    let (cable, _) = resumen("por el cable, 200 bytes, un sentido", us);
    println!("el cable agrega {:.0} us de mediana", cable - udp);
    assert!(llegaron > MUESTRAS * 95 / 100, "solo llegaron {llegaron}");
    assert!(cable < 20_000.0, "un cuadro de juego dura 16 ms");
}

#[tokio::test(flavor = "multi_thread")]
async fn cuantos_paquetes_por_segundo() {
    let _turno = DE_UNA_EN_UNA.lock().await;
    let (_e, _a, _b, ea, eb) = par_directo().await;
    let ea = Arc::new(ea);
    // El MTU de la tarjeta es 1400: por un cable directo tiene que caber sin partirse, y pronto.
    let abierto = Instant::now();
    hasta("caben 1400 bytes en un datagrama", async || {
        ea.control()
            .conexion()
            .max_datagram_size()
            .is_some_and(|c| c >= 1402)
    })
    .await;
    println!(
        "caben 1400 bytes en un datagrama a los {} ms",
        abierto.elapsed().as_millis()
    );
    for n in [200usize, 1400] {
        let (e2, dura) = (ea.clone(), Duration::from_secs(2));
        let manda = std::thread::spawn(move || {
            let (d, inicio, mut salieron) = (vec![1u8; n], Instant::now(), 0u32);
            while inicio.elapsed() < dura {
                // De a 16, con un respiro para no medir solo cuánto se tira.
                (0..16).for_each(|_| salieron += e2.mandar_paquete(0, false, &d) as u32);
                std::thread::yield_now();
            }
            salieron
        });
        let (inicio, mut llegaron) = (Instant::now(), 0u32);
        while inicio.elapsed() < dura {
            if let Ok(p) =
                tokio::time::timeout(Duration::from_millis(100), eb.recibir_paquete()).await
            {
                p.unwrap();
                llegaron += 1;
            }
        }
        let salieron = manda.join().unwrap();
        let s = inicio.elapsed().as_secs_f64();
        println!(
            "{n} bytes: llegan {:.0} paquetes/s ({:.0} Mbit/s); se intentaron {:.0}/s y lo que sobra se tira",
            llegaron as f64 / s,
            llegaron as f64 * n as f64 * 8.0 / s / 1e6,
            salieron as f64 / s
        );
        // Un juego manda entre 30 y 130 por segundo y persona. El piso es bajo a propósito: mientras se compila en
        // la misma PC la cifra baja mucho.
        assert!(llegaron as f64 / s > 300.0);
    }
}
