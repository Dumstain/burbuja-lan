//! Salir de una burbuja y abrir otra enseguida, muchas veces: la tarjeta nueva tiene que quedarse puesta y servir siempre.
#[cfg(windows)]
use super::lento;
use super::{Informe, OTRO, YO, config, enchufe, oir, que};
use adaptador::{Aviso, Fallo, abrir};
use serde_json::json;
use std::{
    hint::spin_loop,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread::{self, available_parallelism},
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc::unbounded_channel,
    time::{sleep, timeout},
};

pub const MODO: &str = "--repetir";
/// Lo que se la mira después de abrirla. La que Windows quita recién puesta se muere en las primeras décimas de segundo.
const MIRAR: Duration = Duration::from_secs(3);
/// Segundos entre quitar una y pedir la otra.
const PAUSAS: [u64; 4] = [0, 1, 2, 5];

/// Los milisegundos que tardó en abrir, o qué salió mal.
pub async fn una_vez() -> Result<u64, String> {
    let (avisos, mut oye) = unbounded_channel();
    let t0 = Instant::now();
    let t = match abrir(config(), avisos).await {
        Ok(t) => t,
        Err(f) => return Err(format!("no abrió: {f}")),
    };
    let (tardo, lista) = (t0.elapsed().as_millis() as u64, Instant::now());
    let muerte = async {
        loop {
            match oye.recv().await {
                Some(Aviso::Murio(f)) => return f,
                Some(_) => {}
                None => return Fallo::Sistema("se cerró sola".into()),
            }
        }
    };
    let r = match timeout(MIRAR, muerte).await {
        Ok(f) => Err(format!(
            "se murió a los {} ms: {f}",
            lista.elapsed().as_millis()
        )),
        // Y lo que va a otra persona sale por ella.
        Err(_) => {
            let _ = enchufe(YO, 0).await.send_to(b"hola", (OTRO, 9000)).await;
            let v = oir(&t, b"hola", Duration::from_millis(500)).await;
            if v.is_empty() {
                Err("no deja salir nada".into())
            } else {
                Ok(tardo)
            }
        }
    };
    t.cerrar().await;
    r
}

static CARGADA: AtomicBool = AtomicBool::new(false);
/// Con todos los núcleos ocupados, como cuando hay un juego abierto.
fn cargar(si: bool) {
    CARGADA.store(si, Relaxed);
    if si {
        for _ in 0..available_parallelism().map_or(4, |n| n.get()) {
            thread::spawn(|| {
                while CARGADA.load(Relaxed) {
                    spin_loop();
                }
            });
        }
    }
}

pub async fn probar(veces: u32) {
    let mut i = Informe::default();
    let r = una_vez().await;
    i.paso("la primera, que pone el controlador", r.map(|ms| json!(ms)));
    #[cfg(windows)]
    let antes = lento::instalaciones();
    for cargada in [false, true] {
        cargar(cargada);
        for pausa in PAUSAS {
            let (mut tardaron, mut mal) = (vec![], vec![]);
            for _ in 0..veces {
                sleep(Duration::from_secs(pausa)).await;
                #[cfg(windows)]
                let instalador = lento::frenar();
                match una_vez().await {
                    Ok(ms) => tardaron.push(ms),
                    Err(f) => mal.push(f),
                }
                #[cfg(windows)]
                instalador.join().unwrap();
            }
            i.paso(
                &format!(
                    "otra burbuja a los {pausa} s, con el procesador {}",
                    if cargada { "ocupado" } else { "libre" }
                ),
                que(
                    mal.is_empty(),
                    json!({ "veces": veces, "fallaron": mal, "milisegundos": tardaron }),
                ),
            );
        }
    }
    // Las que sin esperar a Windows se habrían podido morir. Con ninguna, esto no probó nada.
    #[cfg(windows)]
    i.paso(
        "veces que Windows la reinstaló",
        Ok(json!(lento::instalaciones() - antes)),
    );
    i.acabar()
}
