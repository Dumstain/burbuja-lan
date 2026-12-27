//! Guarda los sonidos como WAV de 24 bits en estéreo:
//! `cargo run --release -p sonido --example guardar_wav -- [carpeta] [segundos de ambiente] [frecuencia]`.
//! Las variantes quedan en `carpeta/variantes`; los ambientes, solo si se piden sus segundos. No toca la tarjeta de sonido.
use sonido::{Ambiente, Sonido, mar, muestras};
use std::{fs, io, path::PathBuf, time::Instant};

/// WAV estéreo de 24 bits: cabecera de 44 bytes y las muestras.
fn wav(muestras: &[[f32; 2]], frecuencia: u32) -> Vec<u8> {
    let datos = muestras.len() as u32 * 6;
    let mut v = Vec::with_capacity(44 + datos as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + datos).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&2u16.to_le_bytes()); // canales
    v.extend_from_slice(&frecuencia.to_le_bytes());
    v.extend_from_slice(&(frecuencia * 6).to_le_bytes()); // bytes por segundo
    v.extend_from_slice(&6u16.to_le_bytes()); // bytes por cuadro
    v.extend_from_slice(&24u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&datos.to_le_bytes());
    for m in muestras.iter().flatten() {
        let entero = (f64::from(m.clamp(-1.0, 1.0)) * 8_388_607.0).round() as i32;
        v.extend_from_slice(&entero.to_le_bytes()[..3]);
    }
    v
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let carpeta = args.next().map_or_else(|| "sonidos".into(), PathBuf::from);
    let segundos: Option<f32> = args.next().and_then(|a| a.parse().ok());
    let frecuencia: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(48_000);
    let variantes = carpeta.join("variantes");
    fs::create_dir_all(&variantes)?;
    for s in Sonido::TODOS {
        let t = Instant::now();
        let m = muestras(s, 0, frecuencia);
        println!(
            "{:<15} {:>4.2} s  hecho en {:>5.1} ms",
            s.nombre(),
            s.segundos(),
            t.elapsed().as_secs_f32() * 1000.0
        );
        fs::write(
            carpeta.join(format!("{}.wav", s.nombre())),
            wav(&m, frecuencia),
        )?;
        for v in 1..s.variantes() {
            let ruta = variantes.join(format!("{}-{}.wav", s.nombre(), v + 1));
            fs::write(ruta, wav(&muestras(s, v, frecuencia), frecuencia))?;
        }
    }
    if let Some(segundos) = segundos {
        for (nombre, noche, hondo) in [("dia", 0.0, 0.0), ("noche", 1.0, 0.0), ("hondo", 0.0, 1.0)]
        {
            let t = Instant::now();
            let m = mar(Ambiente { noche, hondo }, segundos, frecuencia);
            let gasta = t.elapsed().as_secs_f32() / segundos * 100.0;
            println!("ambiente-{nombre:<6} {segundos:>4.0} s  {gasta:.2} % de un núcleo");
            fs::write(
                carpeta.join(format!("ambiente-{nombre}.wav")),
                wav(&m, frecuencia),
            )?;
        }
    }
    Ok(())
}
