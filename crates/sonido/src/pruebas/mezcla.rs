//! Lo que corre en el hilo de audio: voces, limitador y mar.
use super::{alto, db, mono, por_encima};
use crate::{
    Ambiente, Sonido,
    filtros::sonoridad,
    mar,
    mezcla::{CALLA, Mezclador, TOPE, VOCES},
    muestras,
};
use std::time::Instant;

fn llenar(mezclador: &mut Mezclador, cuadros: usize) -> (Vec<[f32; 2]>, usize) {
    let (mut datos, mut acabadas) = (vec![[0.0; 2]; cuadros], 0);
    // Tamaños raros, como los pide un equipo de verdad.
    for trozo in datos.chunks_mut(441) {
        mezclador.llenar(trozo, |_| acabadas += 1);
    }
    (datos, acabadas)
}

#[test]
fn uno_solo_sale_tal_cual_y_se_devuelve() {
    let mut mezclador = Mezclador::nuevo(48_000, 1);
    let m = muestras(Sonido::Listo, 0, 48_000);
    assert!(mezclador.pedir(m.clone(), 0.0).is_ok());
    let (salida, acabadas) = llenar(&mut mezclador, m.len() + 480);
    let atraso = (0.0025 * 48_000.0) as usize;
    for (a, b) in salida[atraso..].iter().zip(&m) {
        assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    }
    assert_eq!((acabadas, mezclador.sonando()), (1, 0));
}

#[test]
fn quien_entra_por_la_izquierda_suena_a_la_izquierda() {
    for (lado, mayor) in [(-1.0, 0), (1.0, 1)] {
        let mut mezclador = Mezclador::nuevo(48_000, 1);
        assert!(
            mezclador
                .pedir(muestras(Sonido::Gota, 0, 48_000), lado)
                .is_ok()
        );
        let (salida, _) = llenar(&mut mezclador, 9_600);
        let fuerza = [0, 1].map(|l| salida.iter().map(|m| m[l] * m[l]).sum::<f32>());
        let gana = 10.0 * (fuerza[mayor] / fuerza[1 - mayor]).log10();
        // Un poco: nunca desaparece del otro lado.
        assert!((3.0..8.0).contains(&gana), "{gana} dB");
    }
}

#[test]
fn muchos_a_la_vez_con_mar_ni_saturan_ni_bombean() {
    let mut mezclador = Mezclador::nuevo(48_000, 1);
    mezclador.ambiente(Some(Ambiente::default()));
    llenar(&mut mezclador, 48_000 * 4);
    // El mismo mar sin nadie encima.
    let mut solo = Mezclador::nuevo(48_000, 1);
    solo.ambiente(Some(Ambiente::default()));
    llenar(&mut solo, 48_000 * 4);

    let m = muestras(Sonido::Toque, 0, 48_000);
    for _ in 0..VOCES {
        assert!(mezclador.pedir(m.clone(), 0.0).is_ok());
    }
    assert!(mezclador.pedir(m.clone(), 0.0).is_err(), "ya no cabe otro");
    let (salida, acabadas) = llenar(&mut mezclador, 96_000);
    let (mar, _) = llenar(&mut solo, 96_000);
    assert_eq!(acabadas, VOCES);
    assert!(alto(&salida) <= TOPE + 0.04, "{}", db(alto(&salida)));
    assert!(
        alto(&salida) > TOPE * 0.8,
        "bajó de más: {}",
        db(alto(&salida))
    );
    // Bajar no recorta: recortar pondría agudos donde no había.
    assert!(por_encima(&salida, 17_000.0, 48_000) < TOPE * 0.012);
    // Cuando acaban, el mar está exactamente donde estaría.
    assert_eq!(salida[80_000..], mar[80_000..]);
}

#[test]
fn callar_baja_sin_cortar_y_todo_vuelve() {
    let mut mezclador = Mezclador::nuevo(48_000, 1);
    let m = muestras(Sonido::Inflar, 0, 48_000);
    assert!(mezclador.pedir(m, 0.0).is_ok());
    // Justo cuando se abre el acorde.
    let (antes, _) = llenar(&mut mezclador, 36_000);
    mezclador.callar(true);
    let (baja, _) = llenar(&mut mezclador, 4_800);
    let callado = (CALLA * 48_000.0) as usize + 1;
    assert_eq!(alto(&baja[callado..]), 0.0);
    assert!(alto(&antes[33_000..]) > 0.05 && alto(&baja[..960]) > 0.03);
    let todo: Vec<_> = antes.into_iter().chain(baja).collect();
    assert!(por_encima(&todo, 17_000.0, 48_000) < alto(&todo) * 0.012);

    mezclador.callar(false);
    let (vuelve, _) = llenar(&mut mezclador, 9_600);
    assert!(alto(&vuelve[..48]) < 0.001 && alto(&vuelve[callado..]) > 0.02);
}

#[test]
fn el_mar_entra_en_tres_segundos_y_sale_en_uno() {
    let mut mezclador = Mezclador::nuevo(48_000, 3);
    assert_eq!(alto(&llenar(&mut mezclador, 4_800).0), 0.0);
    mezclador.ambiente(Some(Ambiente::default()));
    let (entra, _) = llenar(&mut mezclador, 48_000 * 6);
    let trozo = |s: f32| alto(&entra[(s * 48_000.0) as usize..][..12_000]);
    assert!(
        trozo(0.0) < trozo(4.0) * 0.1,
        "{} {}",
        trozo(0.0),
        trozo(4.0)
    );
    mezclador.ambiente(None);
    let (sale, _) = llenar(&mut mezclador, 48_000 * 2);
    assert!(alto(&sale[..4_800]) > 0.001);
    assert_eq!(alto(&sale[48_100..]), 0.0);
}

#[test]
fn el_mar_va_bajito_no_se_repite_y_debajo_del_agua_se_ahoga() {
    for f in [44_100, 48_000] {
        for (noche, hondo) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.5, 0.0)] {
            let m = mar(Ambiente { noche, hondo }, 12.0, f);
            let suena = sonoridad(&m, f as f32);
            assert!(
                (-44.5..-38.0).contains(&suena),
                "noche {noche} hondo {hondo}: {suena} LUFS"
            );
            assert!(db(alto(&m)) < -24.0);
        }
    }
    let arriba = mar(Ambiente::default(), 12.0, 48_000);
    let abajo = mar(
        Ambiente {
            noche: 0.0,
            hondo: 1.0,
        },
        12.0,
        48_000,
    );
    assert!(por_encima(&abajo, 1_500.0, 48_000) < por_encima(&arriba, 1_500.0, 48_000) * 0.2);
    // Lo que suena ahora no es lo que sonó hace cuatro segundos.
    let m = mono(&arriba);
    let (a, b) = (&m[..96_000], &m[192_000..288_000]);
    let junto: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let solo: f32 = a.iter().map(|a| a * a).sum();
    assert!((junto / solo).abs() < 0.2, "{}", junto / solo);
}

#[test]
fn el_trozo_de_mar_empalma_con_su_principio() {
    let m = mono(&mar(Ambiente::default(), 5.0, 48_000));
    assert_eq!(m.len(), 240_000);
    let paso = m
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f32::max);
    assert!((m[0] - m[m.len() - 1]).abs() <= paso);
}

/// A mano, optimizada: `cargo test --release -p sonido -- --ignored --nocapture gasta`.
#[test]
#[ignore = "mide el procesador de esta computadora"]
fn cuanto_gasta_el_mar() {
    for (noche, hondo) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)] {
        let mut mezclador = Mezclador::nuevo(48_000, 1);
        mezclador.ambiente(Some(Ambiente { noche, hondo }));
        let mut datos = vec![[0.0; 2]; 480];
        // Cuánto de cada diez milisegundos se va en hacerlos. La décima parte más rápida es la que nadie estorbó.
        let mut veces: Vec<f32> = (0..6_000)
            .map(|_| {
                let t = Instant::now();
                mezclador.llenar(&mut datos, drop);
                t.elapsed().as_secs_f32() / 0.01 * 100.0
            })
            .collect();
        veces.sort_by(f32::total_cmp);
        let (limpio, normal) = (veces[600], veces[3_000]);
        println!(
            "noche {noche} hondo {hondo}: {limpio:.2} % de un núcleo; con todo lo demás abierto, {normal:.2} %"
        );
        assert!(limpio < 0.6);
    }
}
