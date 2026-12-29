//! Con los puentes y los directorios de verdad. Necesitan internet y se piden a mano: `cargo test -p red -- --ignored --nocapture`.
use super::{nuestro::abrir_cable, *};
use crate::{
    directorio::{Directorio, semana},
    puentes::{DIRECTORIO, PUENTE},
};
use std::time::Instant;

#[tokio::test(flavor = "multi_thread")]
#[ignore = "usa internet"]
async fn con_los_puentes_publicos() {
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let abrir = async |l: &Llave, otro: &Llave| {
        let o = OpcionesPuerta::nuevas(
            l.clone(),
            Puentes::Publicos,
            [otro.id()].into_iter().collect(),
        );
        Puerta::abrir(o).await.unwrap()
    };
    let ahora = Instant::now();
    let (a, b) = (abrir(&la, &lb).await, abrir(&lb, &la).await);
    lista(&a).await;
    lista(&b).await;
    println!("las dos puertas listas en {:?}", ahora.elapsed());
    let numero = b.mi_numero().await;
    let ahora = Instant::now();
    hasta("el número está en el directorio", async || {
        a.buscar_numero(numero).await == Ok(lb.id())
    })
    .await;
    println!("número encontrado en {:?}", ahora.elapsed());
    let ahora = Instant::now();
    hilo_entre(&a, &b).await;
    println!("amigo llamado en {:?}", ahora.elapsed());
    por_puente(Puentes::Publicos).await;
}

/// ¿Contesta la máquina de Burbuja, y en cuántos milisegundos? Es lo que usa el programa, sin los de n0 detrás:
/// `cargo test -p red -- --ignored --nocapture el_faro_de_burbuja`. Otro faro se mira con `examples/faro.rs`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "usa internet, y que esté encendida"]
async fn el_faro_de_burbuja() {
    let ahora = Instant::now();
    let contesta = Puentes::Publicos.nuestro_puente().await.is_some();
    assert!(contesta, "{PUENTE} no contesta");
    println!("{PUENTE} contesta en {:?}", ahora.elapsed());
    let solo_el = Puentes::de_ajuste(Some(PUENTE)).unwrap();
    por_puente(solo_el.clone()).await;

    let quien = Llave::nueva();
    let mut o = OpcionesPuerta::nuevas(quien.clone(), solo_el, HashSet::new());
    o.anunciar_numero = false;
    let ahora = Instant::now();
    let p = Puerta::abrir(o).await.unwrap();
    lista(&p).await;
    println!("una puerta, lista en {:?}", ahora.elapsed());
    let d = Directorio::nuevo(p.extremo(), DIRECTORIO, None).unwrap();
    let numero = p.mi_numero().await;
    let ahora = Instant::now();
    assert_eq!(d.publicar(numero, &quien.id()).await, Ok(()));
    println!("{DIRECTORIO} apunta un número en {:?}", ahora.elapsed());
    let ahora = Instant::now();
    assert_eq!(d.buscar_en(semana(), numero).await, Ok(quien.id()));
    println!("y lo encuentra en {:?}", ahora.elapsed());
}

/// A cuánto queda de aquí cada faro público, como lo mide el programa.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "usa internet"]
async fn a_cuanto_quedan() {
    let ahora = Instant::now();
    let v = Puentes::Publicos.medir().await;
    println!("{v:?} en {:?}", ahora.elapsed());
    assert!(v.len() > 3);
}

/// Dos cables con la IP oculta: así no hay que abrir puertos en la PC donde se prueba.
async fn por_puente(puentes: Puentes) {
    let ahora = Instant::now();
    let (ca, sa) = abrir_cable(puentes.clone(), true).await;
    println!("cable listo en {:?}", ahora.elapsed());
    let (cb, sb) = abrir_cable(puentes, true).await;
    ca.permitir(&sb);
    cb.permitir(&sa);
    let (ea, eb) = pronto(async { tokio::join!(ca.llamar(&sb), cb.contestar()) }).await;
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
    println!("por el puente: {:?}, llegaron {llegaron} de 50", ea.vista());
    assert!(llegaron > 40);
}
