//! Enseña lo que el escudo dejaría ver de esta PC y mide lo que cuesta cada cosa.
//! `cargo run --release -p escudo --example esta_pc`
use comun::paquete::{Vista, nuevo_udp};
use escudo::{Escudo, Veredicto};
use std::{hint::black_box, time::Instant};

fn main() {
    let yo = "192.168.213.2".parse().unwrap();
    let antes = Instant::now();
    let escudo = Escudo::nuevo(yo);
    println!("crear el escudo: {:?}", antes.elapsed());
    for p in escudo.vista().puertas {
        let (protocolo, estado) = (
            if p.udp { "udp" } else { "tcp" },
            if p.abierta { "ABIERTA" } else { "cerrada" },
        );
        println!(
            "{protocolo} {:5}  {estado}  {:?}  {}",
            p.puerto, p.motivo, p.programa
        );
    }
    println!(
        "bloqueados por el Firewall de Windows: {}",
        escudo.vista().bloqueados_por_windows.len()
    );

    // Lecturas pedidas por un paquete: lo que tarda uno que toca un puerto vacío.
    let vacio = nuevo_udp(
        "192.168.213.1:9".parse().unwrap(),
        "192.168.213.2:9".parse().unwrap(),
        b"",
    );
    let mut tiempos: Vec<_> = (0..12)
        .map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(260));
            let antes = Instant::now();
            escudo.entra(&Vista::leer(&vacio).unwrap(), antes);
            antes.elapsed()
        })
        .collect();
    tiempos.sort();
    println!(
        "leer los puertos: mediana {:?}, peor {:?}",
        tiempos[6], tiempos[11]
    );
    let antes = Instant::now();
    escudo.refrescar(antes + std::time::Duration::from_secs(60));
    println!(
        "leer también las reglas del Firewall: {:?}",
        antes.elapsed()
    );

    escudo.a_mano(50001, true, true);
    let entra = nuevo_udp(
        "192.168.213.1:50001".parse().unwrap(),
        "192.168.213.2:50001".parse().unwrap(),
        &[7; 200],
    );
    let sale = nuevo_udp(
        "192.168.213.2:50001".parse().unwrap(),
        "192.168.213.1:50001".parse().unwrap(),
        &[7; 200],
    );
    const VUELTAS: u32 = 2_000_000;
    let medir = |nombre: &str, f: &dyn Fn(Instant) -> Veredicto| {
        let ahora = Instant::now();
        for _ in 0..VUELTAS {
            assert_eq!(black_box(f(ahora)), Veredicto::Pasa);
        }
        println!(
            "{nombre}: {} ns por paquete",
            ahora.elapsed().as_nanos() / VUELTAS as u128
        );
    };
    medir("entra", &|t| {
        escudo.entra(&Vista::leer(black_box(&entra)).unwrap(), t)
    });
    medir("sale", &|t| {
        escudo.sale(&Vista::leer(black_box(&sale)).unwrap(), t)
    });
}
