//! Tiempo de gráfica por cuadro, por tamaño y calidad, con la sala llena.
//! Uso: cargo run -p escena --release --example medir [cuadros]
use std::time::Instant;

use escena::{AGUA, Calidad, Escena, Hilo, Poner, YO, Zona};
use glow::HasContext as _;
use lienzo::Lienzo;

fn llenar(e: &mut Escena, l: &Lienzo) {
    let foto: Vec<u8> = (0..256 * 256 * 4)
        .map(|i| (i * 7 % 251) as u8 | 128)
        .collect();
    let mut pon = |c, lugar, radio, prof, brillo| {
        let p = Poner {
            lugar: Some(lugar),
            radio: Some(radio),
            prof: Some(prof),
            brillo: Some(brillo),
            ..Default::default()
        };
        e.poner(c, p);
        e.foto(l.gl(), c, Some((&foto, 256)));
    };
    pon(YO, (0., -0.025), 0.078, 7.6, 1.);
    pon(1, (-0.150, 0.075), 0.058, 8., 1.);
    pon(2, (0.155, 0.060), 0.058, 8., 1.);
    pon(3, (0.010, 0.180), 0.052, 8.4, 1.);
    pon(4, (-0.400, -0.140), 0.033, 12., 0.);
    pon(5, (0.395, -0.136), 0.030, 12.5, 0.);
}

fn main() -> anyhow::Result<()> {
    let cuadros: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(90);
    let mut dicho = false;
    for (ancho, alto) in [(1180u32, 760u32), (1920, 1080)] {
        let l = Lienzo::nuevo(ancho, alto)?;
        let gl = l.gl();
        if !dicho {
            println!("{}\n", l.grafica());
            println!("tamaño      calidad  casa (ms)  sala (ms)  p95 sala  procesador sala");
            dicho = true;
        }
        for calidad in [Calidad::Alta, Calidad::Media, Calidad::Baja] {
            let mut e = Escena::nueva(gl, l.cabecera())?;
            e.calidad(calidad);
            e.ventana(ancho as f32, alto as f32);
            llenar(&mut e, &l);
            for _ in 0..120 {
                e.paso(1. / 60.);
            }
            let (casa, _, _) = medir(&mut e, &l, cuadros);
            e.abrir();
            e.anillo(1.);
            for c in [1, 2, 3] {
                e.hilo(
                    c,
                    YO,
                    c,
                    Hilo {
                        fuerza: 1.,
                        trafico: 1.,
                        color: AGUA,
                    },
                );
            }
            for _ in 0..240 {
                e.paso(1. / 60.);
            }
            let (sala, p95, cpu) = medir(&mut e, &l, cuadros);
            let calidad = format!("{calidad:?}");
            println!(
                "{ancho:>4}x{alto:<5}  {calidad:<7}  {casa:>8.2}  {sala:>9.2}  {p95:>8.2}  {cpu:>8.2}"
            );
            e.destruir(gl);
        }
    }
    Ok(())
}

/// Mediana y percentil 95 del tiempo de gráfica, y mediana del tiempo de procesador, en milisegundos.
fn medir(e: &mut Escena, l: &Lienzo, cuadros: usize) -> (f64, f64, f64) {
    let gl = l.gl();
    let zona = Zona {
        x: 0,
        y: 0,
        ancho: l.ancho() as i32,
        alto: l.alto() as i32,
    };
    let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
    // Los primeros cuadros no cuentan: la gráfica apenas está subiendo de velocidad.
    for i in 0..cuadros + 30 {
        e.paso(1. / 60.);
        l.enlazar();
        // SAFETY: el contexto del lienzo está activo en este hilo.
        unsafe {
            let q = gl.create_query().expect("la gráfica no mide tiempos");
            gl.begin_query(glow::TIME_ELAPSED, q);
            let antes = Instant::now();
            e.pintar(gl, zona);
            let tardo = antes.elapsed();
            gl.end_query(glow::TIME_ELAPSED);
            let ns = gl.get_query_parameter_u32(q, glow::QUERY_RESULT);
            gl.delete_query(q);
            if i >= 30 {
                gpu.push(f64::from(ns) / 1e6);
                cpu.push(tardo.as_secs_f64() * 1e3);
            }
        }
    }
    gpu.sort_by(f64::total_cmp);
    cpu.sort_by(f64::total_cmp);
    (
        gpu[gpu.len() / 2],
        gpu[gpu.len() * 95 / 100],
        cpu[cpu.len() / 2],
    )
}
