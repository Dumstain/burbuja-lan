//! Para quien hace cápsulas: `probar-capsula <carpeta o .burbuja>` dice si está bien escrita y, si trae servidor, lo
//! enciende encerrado en 127.0.0.1 y enseña su registro. Ctrl+C para terminar.
use capsulas::{Clase, DatosSala, Falla, Paquete, Persona};
use comun::api::{EstadoServidor, Idioma};
use std::{net::Ipv4Addr, path::Path, process::ExitCode, time::Duration};

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match argumentos.split_first() {
        // Antes que nada: si tokio ya estuviera andando, el encerrado heredaría sus puertas a la red.
        Some((a, resto)) if a == "--capsula" => ExitCode::from(capsulas::encerrado(resto) as u8),
        Some((a, [])) if a == "--encierro" => encierro(),
        Some((ruta, [])) => match capsulas::leer(Path::new(ruta)) {
            Ok(p) => probar(&p).map_or_else(fallo, |()| ExitCode::SUCCESS),
            Err(e) => fallo(e),
        },
        _ => {
            eprintln!(
                "Uso: probar-capsula <carpeta o archivo .burbuja>\n     probar-capsula --encierro   (comprueba que en esta PC no se pueda salir de él)"
            );
            ExitCode::from(2)
        }
    }
}

fn fallo(e: Falla) -> ExitCode {
    eprintln!("{e}");
    ExitCode::FAILURE
}

#[tokio::main(flavor = "current_thread")]
async fn encierro() -> ExitCode {
    let yo = std::env::current_exe().unwrap_or_default();
    match capsulas::comprobar_encierro(&yo).await {
        Ok(logros) if logros.is_empty() => {
            println!("El encierro aguanta.");
            if cfg!(windows) {
                println!(
                    "(Windows le deja leer, a toda caja, sus propios archivos y los de Archivos de programa.)"
                );
            }
            ExitCode::SUCCESS
        }
        Ok(logros) => {
            println!("Desde el encierro se pudo:\n  {}", logros.join("\n  "));
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn probar(p: &Paquete) -> Result<(), Falla> {
    let ficha = p.manifiesto.para_mostrar(Idioma::Es, false);
    println!(
        "{} {} — {}\n{}\nPide: {:?}",
        ficha.nombre, ficha.version, ficha.autor, ficha.resumen, ficha.permisos
    );
    for (soy_anfitrion, titulo) in [(true, "Anfitrión"), (false, "Invitado")] {
        let sala = DatosSala {
            soy_anfitrion,
            anfitrion: "Ana".into(),
            ip_anfitrion: [192, 168, 213, 1].into(),
            mi_nombre: "Beto".into(),
            mi_ip: [192, 168, 213, 2].into(),
        };
        println!(
            "\n{titulo}: argumentos {:?}",
            p.manifiesto.argumentos(&sala)
        );
        for (i, paso) in p.manifiesto.pasos(&sala, Idioma::Es).iter().enumerate() {
            println!(
                "  {}. {} {}",
                i + 1,
                paso.texto,
                paso.copiar
                    .as_ref()
                    .map(|c| format!("[{c}]"))
                    .unwrap_or_default()
            );
        }
    }
    if !matches!(p.manifiesto.clase, Clase::Servidor(_)) {
        return Ok(());
    }
    println!("\nEncendiendo en 127.0.0.1…");
    let yo = std::env::current_exe()
        .map_err(|e| Falla::nueva("probar-capsula", e.to_string(), e.to_string()))?;
    let gente = vec![Persona {
        nombre: "Ana".into(),
        ip: Ipv4Addr::LOCALHOST,
        anfitrion: true,
    }];
    let mut marcha = capsulas::encender(p, &yo, Ipv4Addr::LOCALHOST, gente).await?;
    let mut vistos = 0;
    loop {
        let cambio = tokio::time::timeout(Duration::from_millis(200), marcha.cambio()).await;
        for renglon in marcha.registro_desde(&mut vistos) {
            println!("  | {renglon}");
        }
        if let Ok(estado) = cambio {
            println!(
                "{estado:?} {}",
                marcha
                    .motivo()
                    .filter(|_| estado != EstadoServidor::Listo)
                    .map(|m| format!("({m:?})"))
                    .unwrap_or_default()
            );
            if estado == EstadoServidor::Cayo {
                return Ok(());
            }
        }
    }
}
