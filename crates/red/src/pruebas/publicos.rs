use super::*;
use comun::api::Conexion;

/// Con los puentes y el directorio de verdad. Necesita internet: `cargo test -p red -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "usa internet"]
async fn con_los_puentes_publicos() {
    let espera = Duration::from_secs(60);
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let abrir = async |l: &Llave, otro: &Llave| {
        let o = OpcionesPuerta::nuevas(
            l.clone(),
            Puentes::Publicos,
            [otro.id()].into_iter().collect(),
        );
        Puerta::abrir(o).await.unwrap()
    };
    let ahora = std::time::Instant::now();
    let (a, b) = (abrir(&la, &lb).await, abrir(&lb, &la).await);
    for p in [&a, &b] {
        tokio::time::timeout(espera, p.conexion().wait_for(|c| *c == Conexion::Lista))
            .await
            .unwrap()
            .unwrap();
    }
    println!("las dos puertas listas en {:?}", ahora.elapsed());
    let numero = b.mi_numero().await;
    let ahora = std::time::Instant::now();
    let hallado = tokio::time::timeout(espera, async {
        loop {
            match a.buscar_numero(numero).await {
                Ok(id) => return id,
                Err(e) => println!("todavía no: {e:?}"),
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(hallado, lb.id());
    println!("número encontrado en {:?}", ahora.elapsed());
    let ahora = std::time::Instant::now();
    let (ha, hb) = tokio::time::timeout(espera, async {
        tokio::join!(a.llamar(hallado), b.contestar())
    })
    .await
    .unwrap();
    let (ha, hb) = (ha.unwrap(), hb.unwrap());
    println!("amigo llamado en {:?}", ahora.elapsed());

    // Con la IP oculta: así no hay que abrir puertos en la PC donde se prueba.
    let opciones = || OpcionesCable {
        ocultar_ip: true,
        ..OpcionesCable::default()
    };
    let (ca, cb) = (
        Cable::abrir(opciones()).await.unwrap(),
        Cable::abrir(opciones()).await.unwrap(),
    );
    ha.mandar(&ca.senas().await.unwrap()).await.unwrap();
    hb.mandar(&cb.senas().await.unwrap()).await.unwrap();
    let (sa, sb): (Senas, Senas) = (hb.recibir().await.unwrap(), ha.recibir().await.unwrap());
    ca.permitir(&sb);
    cb.permitir(&sa);
    let (ea, eb) = tokio::time::timeout(espera, async {
        tokio::join!(ca.llamar(&sb), cb.contestar())
    })
    .await
    .unwrap();
    let (ea, eb) = (ea.unwrap(), eb.unwrap());
    println!(
        "cables enlazados; ida y vuelta {:?}",
        ea.vista().ida_y_vuelta
    );
    let mut llegaron = 0;
    for i in 0..50u8 {
        assert!(ea.mandar_paquete(0, false, &[i; 1300]));
        llegaron += tokio::time::timeout(Duration::from_secs(1), eb.recibir_paquete())
            .await
            .is_ok() as u32;
    }
    println!(
        "por el puente público: {:?}, llegaron {llegaron} de 50",
        ea.vista()
    );
    assert!(llegaron > 40);
}
