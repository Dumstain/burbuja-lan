//! Un puente que tarda, y lo que eso le hace al camino directo.
use super::{
    cable::{enlazar, hasta_ir_directos},
    nuestro::{encendido, nuestro},
    *,
};
use crate::{escenario::Apagar, puentes::Nuestro};
use comun::api::Camino;
use iroh::{RelayConfig, RelayUrl};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::mpsc::unbounded_channel,
    time::{Instant, sleep, sleep_until},
};

/// Pasa todo de un lado al otro, y tarda eso.
async fn pasar(
    mut de: impl AsyncRead + Unpin,
    mut a: impl AsyncWrite + Unpin,
    tarda: impl Fn() -> Duration,
) -> std::io::Result<()> {
    let (sale, mut llega) = unbounded_channel();
    let lee = async move {
        loop {
            let mut b = vec![0; 16 * 1024];
            let n = de.read(&mut b).await?;
            b.truncate(n);
            if n == 0 || sale.send((Instant::now() + tarda(), b)).is_err() {
                return Ok(());
            }
        }
    };
    let escribe = async move {
        while let Some((cuando, b)) = llega.recv().await {
            sleep_until(cuando).await;
            a.write_all(&b).await?;
        }
        Ok(())
    };
    tokio::try_join!(lee, escribe).map(drop)
}

/// Al puente de Burbuja solo se llega con ese retraso en cada sentido, según el rato que lleve encendido.
pub(super) async fn con_el_nuestro_lento(
    tarda: impl Fn(Duration) -> Duration + Copy + Send + 'static,
) -> (Escenario, RelayUrl, Apagar) {
    let (mut e, apagar) = encendido().await;
    let puerto = nuestro(&e).port().unwrap();
    let oye = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let u: RelayUrl = format!("https://{}/", oye.local_addr().unwrap())
        .parse()
        .unwrap();
    let desde = Instant::now();
    let tarda = move || tarda(desde.elapsed());
    tokio::spawn(async move {
        while let Ok((de, _)) = oye.accept().await {
            tokio::spawn(async move {
                let a = TcpStream::connect(("127.0.0.1", puerto)).await?;
                let ((r1, w1), (r2, w2)) = (de.into_split(), a.into_split());
                tokio::try_join!(pasar(r1, w2, tarda), pasar(r2, w1, tarda))
            });
        }
    });
    e.local.nuestro = Some(Nuestro {
        puente: Arc::new(RelayConfig::new(u.clone(), None)),
        pkarr: e.local.pkarr.clone(),
    });
    (e, u, apagar)
}

pub(super) async fn abrir(e: &Escenario, solo_en: Option<&RelayUrl>) -> Cable {
    let o = OpcionesCable {
        puentes: e.puentes(),
        solo_en: solo_en.map(|u| u.to_string()),
        ..OpcionesCable::default()
    };
    Cable::abrir(o).await.unwrap()
}

/// Por el puente se llega cada vez un poco antes: es lo que peor le va, porque los acuses le ganan siempre a la pregunta de si el directo sigue ahí.
#[tokio::test(flavor = "multi_thread")]
async fn callados_no_se_pierde_el_camino_directo() {
    let tarda = |lleva: Duration| Duration::from_millis(400).saturating_sub(lleva / 25);
    let (e, lento, _apagar) = con_el_nuestro_lento(tarda).await;
    let (a, b) = (abrir(&e, None).await, abrir(&e, Some(&lento)).await);
    let (ea, eb) = hasta_ir_directos(async || enlazar(&a, &b).await).await;
    for _ in 0..60 {
        sleep(Duration::from_millis(100)).await;
        assert_eq!([&ea, &eb].map(|e| e.vista().camino), [Camino::Directo; 2]);
    }
}
