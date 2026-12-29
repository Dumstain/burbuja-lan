//! Medir a cuánto queda cada puente, y abrir un cable que espera solo en el que se escogió.
use super::{
    cable::enlazar,
    nuestro::{MUDO, Nombres, de_n0, encendido, nuestro, sordo},
    *,
};
use crate::enlace::por_donde;
use comun::api::Camino;
use iroh::{RelayUrl, dns::DnsResolver};
use std::{net::Ipv4Addr, time::Instant};

async fn abrir(e: &Escenario, solo_en: &str, ocultar_ip: bool) -> (Cable, Senas) {
    let o = OpcionesCable {
        puentes: e.puentes(),
        ocultar_ip,
        solo_en: Some(solo_en.into()),
        ..OpcionesCable::default()
    };
    let c = Cable::abrir(o).await.unwrap();
    let s = pronto(c.senas()).await.unwrap();
    (c, s)
}

/// El que está mudo no sale, ni el que abre la conexión y no atiende, y por ellos no se espera más que el plazo. De tres veces vale la mejor, para no medir lo
/// ocupada que está esta PC.
#[tokio::test(flavor = "multi_thread")]
async fn se_mide_a_los_que_atienden() {
    let (e, _apagar) = encendido().await;
    let mut hay = [nuestro(&e), de_n0(&e)].map(|u| u.to_string());
    hay.sort();
    let (_oye, trabado) = sordo().await;
    for u in [MUDO.parse().unwrap(), trabado] {
        e.local.mapa.insert(u.clone(), Arc::new(u.into()));
    }
    let mut mejor = Duration::MAX;
    for _ in 0..3 {
        let desde = Instant::now();
        let mut v = e.puentes().medir().await;
        v.sort();
        if v.iter().map(|(u, _)| u).eq(&hay) {
            mejor = mejor.min(desde.elapsed());
        }
    }
    println!("con uno mudo y otro trabado se mide en {mejor:?}");
    assert!(mejor < Duration::from_millis(2500));

    // Quien puso el suyo ya eligió, y nadie tiene por qué saber cuál es.
    let (_oye, suyo) = sordo().await;
    let propio = Puentes::de_ajuste(Some(suyo.as_str())).unwrap();
    assert!(propio.medir().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn lo_que_tarda_su_nombre_no_cuenta() {
    let mut e = Escenario::nuevo().await;
    let u: RelayUrl = format!("https://lento.test.:{}/", de_n0(&e).port().unwrap())
        .parse()
        .unwrap();
    e.local.mapa = u.clone().into();
    e.local.dns = DnsResolver::custom(Nombres(|_: &str| {
        std::thread::sleep(Duration::from_millis(150));
        vec![Ipv4Addr::LOCALHOST]
    }));
    hasta("no llega a lo que tarda su nombre", async || {
        let v = e.puentes().medir().await;
        matches!(&v[..], [(de, ms)] if de == u.as_str() && *ms < 150)
    })
    .await;
}

/// Por su cuenta esperaría en el de cerca, y uno que no es de los suyos no cambia nada.
#[tokio::test(flavor = "multi_thread")]
async fn espera_en_el_que_se_escogio() {
    let (e, [cerca, lejos]) = Escenario::con_uno_lejos().await;
    for ocultar_ip in [true, false] {
        for u in [&lejos, &cerca] {
            let (_c, s) = abrir(&e, u, ocultar_ip).await;
            assert_eq!(s.donde_espera().as_ref(), Some(u));
        }
        // Casi siempre a la primera: esta PC pudo distraerse justo al medir.
        hasta("espera en el de cerca", async || {
            let (_c, s) = abrir(&e, "https://malo.org/", ocultar_ip).await;
            s.donde_espera().as_ref() == Some(&cerca)
        })
        .await;
    }
}

/// En su mapa solo estaba ese. Da igual si era el nuestro o uno de n0.
#[tokio::test(flavor = "multi_thread")]
async fn si_se_apaga_el_escogido_se_busca_otro() {
    let se_muda = async |c: &Cable, antes: &Senas, a: RelayUrl| {
        let ahora = || c.senas_si_cambio(antes)?.puente();
        hasta("espera en el otro", async || ahora() == Some(a.clone())).await;
    };
    let (e, apagar) = encendido().await;
    let (c, s) = abrir(&e, nuestro(&e).as_str(), true).await;
    apagar().await;
    se_muda(&c, &s, de_n0(&e)).await;

    let (e, _apagar) = encendido().await;
    let (c, s) = abrir(&e, de_n0(&e).as_str(), true).await;
    let otro = nuestro(&e);
    e.apagar().await;
    se_muda(&c, &s, otro).await;
}

/// El escogido es de n0, contesta y no deja entrar. A la segunda se prueba con el nuestro, que no está en su mapa: si se creyera que sí, se le quitaría en
/// vez de ponérselo, y habría que esperar otra vuelta.
#[tokio::test(flavor = "multi_thread")]
async fn si_el_escogido_no_deja_entrar_queda_el_nuestro() {
    let (mut e, _apagar) = encendido().await;
    let (_oye, u) = sordo().await;
    e.local.mapa = u.clone().into();
    let desde = Instant::now();
    let c = Cable::abrir(OpcionesCable {
        puentes: e.puentes(),
        ocultar_ip: true,
        solo_en: Some(u.to_string()),
        ..OpcionesCable::default()
    });
    let c = c.await.unwrap();
    pronto(c.extremo().online()).await;
    println!("en el nuestro a los {:?}", desde.elapsed());
    assert!(desde.elapsed() < Duration::from_secs(30));
    assert_eq!(c.senas().await.unwrap().puente(), Some(nuestro(&e)));
}

/// De uno público, el nombre corto. De cualquier otro, nada: podría ser el de alguien.
#[tokio::test(flavor = "multi_thread")]
async fn el_registro_dice_por_cual_se_va() {
    let mut e = Escenario::nuevo().await;
    e.local.dns = DnsResolver::custom(Nombres(|_: &str| vec![Ipv4Addr::LOCALHOST]));
    let puerto = de_n0(&e).port().unwrap();
    for (nombre, dice) in [
        ("usw1-1.relay.n0.iroh.link.", "por un faro lejano (usw1-1)"),
        ("mx1.faros.burbujalan.com.", "por un faro lejano (mx1)"),
        ("faro.casa.test.", "por un faro lejano"),
    ] {
        let u = format!("https://{nombre}:{puerto}/");
        e.local.mapa = u.parse::<RelayUrl>().unwrap().into();
        let [(a, _), (b, _)] = [abrir(&e, &u, true).await, abrir(&e, &u, true).await];
        let (ea, _eb) = enlazar(&a, &b).await;
        hasta("tiene camino", async || ea.vista().ida_y_vuelta.is_some()).await;
        assert_eq!(
            por_donde(ea.control().conexion(), Camino::Puente),
            dice,
            "{nombre}"
        );
    }
}
