//! Los sonidos en sí. Lo que oye una persona lo mide mejor `herramientas/sonidos.py`; aquí, lo que no puede romperse.
use crate::{
    Sonido,
    filtros::{Filtro, sonoridad},
    muestras,
};
use std::f64::consts::TAU;

mod control;
mod mezcla;

fn alto(m: &[[f32; 2]]) -> f32 {
    m.iter().flatten().fold(0.0, |a, x| a.max(x.abs()))
}

fn mono(m: &[[f32; 2]]) -> Vec<f32> {
    m.iter().map(|[a, b]| (a + b) * 0.5).collect()
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Lo más alto que queda por encima de una frecuencia.
fn por_encima(m: &[[f32; 2]], hz: f32, f: u32) -> f32 {
    let mut filtros = [0.52, 0.71, 1.93].map(|q| Filtro::nuevo(hz, q, f as f32));
    m.iter().fold(0.0, |a, x| {
        a.max(filtros.iter_mut().fold(x[0], |x, paso| paso.altos(x)).abs())
    })
}

/// Cada sonido, sin más variantes que las que hacen falta: sin optimizar esto tarda.
fn todos() -> impl Iterator<Item = (Sonido, u32, u32)> {
    let de_todas = Sonido::TODOS.into_iter().map(|s| (s, 1, 44_100));
    let variantes = Sonido::TODOS.into_iter().flat_map(|s| {
        (0..s.variantes())
            .step_by(if s == Sonido::Gota { 5 } else { 1 })
            .map(move |v| (s, v, 48_000))
    });
    variantes.chain(de_todas).chain([
        (Sonido::Reventar, 0, 96_000),
        (Sonido::Toque, 0, 96_000),
        (Sonido::Hoja, 0, 96_000),
    ])
}

#[test]
fn cada_uno_en_su_nivel_limpio_y_entero() {
    for (s, v, f) in todos() {
        let m = muestras(s, v, f);
        let quien = format!("{} {v} a {f}", s.nombre());
        assert!(
            (m.len() as f32 / f as f32 - s.segundos()).abs() < 0.001,
            "{quien}"
        );
        assert!(m.iter().flatten().all(|x| x.is_finite()), "{quien}");

        let (lufs, tope) = s.nivel();
        let suena = sonoridad(&m, f as f32);
        assert!((suena - lufs).abs() < 0.8, "{quien}: {suena} LUFS");
        assert!(
            db(alto(&m)) <= tope + 0.01,
            "{quien}: {} dBFS",
            db(alto(&m))
        );

        // Empieza y termina en silencio, y la cola se apagó sola antes del final.
        assert_eq!((m[0], m[m.len() - 1]), ([0.0; 2], [0.0; 2]), "{quien}");
        let fin = &m[m.len() - (0.06 * f as f32) as usize..];
        assert!(alto(fin) < alto(&m) * 0.002, "{quien}: la cola se corta");
        // Un chasquido lo llena todo hasta arriba; el vidrio y el agua no.
        assert!(
            por_encima(&m, 17_000.0, f) < alto(&m) * 0.012,
            "{quien}: truena"
        );
        let continua = m.iter().map(|x| x[0]).sum::<f32>() / m.len() as f32;
        assert!(continua.abs() < alto(&m) * 0.003, "{quien}: {continua}");
    }
}

#[test]
fn en_mono_no_se_pierde() {
    for s in Sonido::TODOS {
        let m = muestras(s, 0, 48_000);
        let (mut ab, mut aa, mut bb) = (0.0f64, 0.0, 0.0);
        for [a, b] in m.iter().map(|x| x.map(f64::from)) {
            (ab, aa, bb) = (ab + a * b, aa + a * a, bb + b * b);
        }
        let correlacion = ab / (aa * bb).sqrt();
        assert!(correlacion > 0.2, "{}: {correlacion}", s.nombre());
        assert!(
            (aa / bb).log10().abs() < 0.3,
            "{}: cargado a un lado",
            s.nombre()
        );
        let junto: Vec<[f32; 2]> = mono(&m).into_iter().map(|x| [x; 2]).collect();
        let pierde = sonoridad(&m, 48_000.0) - sonoridad(&junto, 48_000.0);
        assert!(pierde < 2.5, "{}: pierde {pierde} dB", s.nombre());
    }
}

#[test]
fn sale_igual_siempre_y_cada_variante_es_otra() {
    for s in Sonido::TODOS {
        assert_eq!(muestras(s, 1, 44_100), muestras(s, 1, 44_100));
        assert_ne!(
            muestras(s, 1, 44_100),
            muestras(s, 0, 44_100),
            "{}",
            s.nombre()
        );
        // Pasarse de variantes da la vuelta.
        assert_eq!(muestras(s, s.variantes(), 44_100), muestras(s, 0, 44_100));
    }
    let nombres: std::collections::HashSet<_> = Sonido::TODOS.iter().map(|s| s.nombre()).collect();
    assert_eq!(nombres.len(), Sonido::TODOS.len());
}

#[test]
fn frecuencias_absurdas_no_rompen_nada() {
    for f in [0, 1, 7_999, u32::MAX] {
        let m = muestras(Sonido::Gota, 0, f);
        assert!(!m.is_empty() && m.len() < 400_000);
        assert!(m.iter().flatten().all(|x| x.is_finite()) && alto(&m) < 0.3);
    }
}

/// Fuerza de una frecuencia en un trozo (Goertzel).
fn fuerza(m: &[f32], hz: f64) -> f64 {
    let k = 2.0 * (TAU * hz / 48_000.0).cos();
    let (mut a, mut b) = (0.0, 0.0);
    for &x in m {
        (a, b) = (f64::from(x) + k * a - b, a);
    }
    a * a + b * b - k * a * b
}

/// La nota que más suena entre dos momentos.
fn nota(sonido: Sonido, variante: u32, desde: f32, hasta: f32) -> f64 {
    let m = mono(&muestras(sonido, variante, 48_000));
    let trozo = &m[(desde * 48_000.0) as usize..(hasta * 48_000.0) as usize];
    (50..1_000)
        .map(|i| f64::from(i) * 4.0)
        .max_by(|&a, &b| fuerza(trozo, a).total_cmp(&fuerza(trozo, b)))
        .unwrap_or(0.0)
}

/// Distancia en semitonos a la nota más cercana de Mi mayor con novena, en cualquier octava.
fn fuera_del_acorde(hz: f64) -> f64 {
    let desde_mi = (12.0 * (hz / 164.814).log2()).rem_euclid(12.0);
    [0.0, 2.0, 4.0, 7.0, 12.0]
        .iter()
        .map(|n| (desde_mi - n).abs())
        .fold(f64::MAX, f64::min)
}

#[test]
fn los_que_tienen_notas_estan_afinados_entre_si() {
    use Sonido::*;
    for s in [
        Entrar,
        Salir,
        Toque,
        Invitacion,
        Listo,
        Jugar,
        Inflar,
        Superficie,
        Cambio(true),
    ] {
        let fin = s.segundos() * 0.6;
        let hz = nota(s, 0, fin - 0.25, fin);
        assert!(fuera_del_acorde(hz) < 0.35, "{}: {hz} Hz", s.nombre());
    }
}

#[test]
fn unos_suben_otros_bajan_y_el_error_es_grave() {
    for (s, corte, sube) in [
        (Sonido::Entrar, 0.14, true),
        (Sonido::Salir, 0.15, false),
        (Sonido::Cambio(true), 0.055, true),
        (Sonido::Cambio(false), 0.055, false),
        (Sonido::Mensaje, 0.105, true),
    ] {
        let (antes, despues) = (
            nota(s, 0, 0.0, corte),
            nota(s, 0, corte + 0.01, corte * 2.5),
        );
        assert_eq!(
            despues > antes * 1.1,
            sube,
            "{}: {antes} → {despues}",
            s.nombre()
        );
        assert_eq!(
            despues < antes * 0.9,
            !sube,
            "{}: {antes} → {despues}",
            s.nombre()
        );
    }
    // Grave, pero no tanto que una bocina de laptop se lo coma.
    assert!((250.0..400.0).contains(&nota(Sonido::Error, 0, 0.0, 0.3)));
}

#[test]
fn los_ocho_pasos_de_la_gota_son_una_escala_que_sube() {
    let notas: Vec<f64> = (0..8)
        .map(|paso| nota(Sonido::Gota, paso, 0.03, 0.12))
        .collect();
    assert!(notas.windows(2).all(|n| n[1] > n[0] * 1.05), "{notas:?}");
}
