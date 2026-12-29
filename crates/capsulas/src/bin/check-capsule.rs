//! Para quien hace cápsulas: `check-capsule <carpeta o .burbuja>` dice si está bien escrita y, si trae servidor, lo
//! enciende encerrado en 127.0.0.1 y enseña su registro. Ctrl+C para terminar. Habla en inglés, como el formato.
use capsulas::{Clase, DatosSala, Falla, Motivo, Paquete, Persona, Tienda};
use comun::api::{EstadoServidor, Idioma, Permiso};
use std::{net::Ipv4Addr, path::Path, process::ExitCode, time::Duration};

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match argumentos.split_first() {
        // Antes que nada: si tokio ya estuviera andando, el encerrado heredaría sus puertas a la red.
        Some((a, resto)) if a == "--capsula" => ExitCode::from(capsulas::encerrado(resto) as u8),
        Some((a, [])) if a == "--sandbox" => encierro(),
        Some((ruta, [])) => match capsulas::leer(Path::new(ruta)) {
            Ok(p) => probar(&p).map_or_else(fallo, |()| ExitCode::SUCCESS),
            Err(e) => fallo(e),
        },
        _ => {
            eprintln!(
                "Usage: check-capsule <folder or .burbuja file>\n       check-capsule --sandbox   (checks that nothing gets out of the sandbox on this PC)"
            );
            ExitCode::from(2)
        }
    }
}

fn fallo(e: Falla) -> ExitCode {
    eprintln!("{}", e.texto(Idioma::En));
    ExitCode::FAILURE
}

#[tokio::main(flavor = "current_thread")]
async fn encierro() -> ExitCode {
    let yo = std::env::current_exe().unwrap_or_default();
    match capsulas::comprobar_encierro(&yo).await {
        Ok(logros) if logros.is_empty() => {
            println!("The sandbox holds.");
            if cfg!(windows) {
                println!(
                    "(Windows lets every sandbox read its own files and the ones in Program Files.)"
                );
            }
            ExitCode::SUCCESS
        }
        Ok(logros) => {
            println!(
                "From inside the sandbox it could:\n  {}",
                logros.join("\n  ")
            );
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn pide(p: &Permiso) -> String {
    match p {
        Permiso::Escuchar { puertos } => format!("open {}", puertos.join(", ")),
        Permiso::CodigoEncerrado => "run its server, sealed off".into(),
        Permiso::Argumentos { lineas } => format!("open the game with {}", lineas.join(" or ")),
        Permiso::AbrirPrograma {
            nombre,
            busca,
            linea,
        } => format!(
            "start {nombre} ({}) with {}",
            busca.join(" or "),
            linea.as_deref().unwrap_or("no arguments")
        ),
        Permiso::Manejar(e) => format!("open {} and press its netplay buttons", e.nombre()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn probar(p: &Paquete) -> Result<(), Falla> {
    let ficha = p.manifiesto.para_mostrar(Idioma::En, false);
    println!(
        "{} {} — {}\n{}",
        ficha.nombre, ficha.version, ficha.autor, ficha.resumen
    );
    // Se avisa y no se rechaza: quien propone un cambio a una de las incluidas también la prueba aquí.
    if Tienda::abrir("").dar(&ficha.id).is_some() {
        println!(
            "Note: \"{}\" already comes with Burbuja, so this one won't install. Use another id.",
            ficha.id
        );
    }
    for permiso in &ficha.permisos {
        println!("It asks to {}", pide(permiso));
    }
    for (soy_anfitrion, titulo, nombre, lugar) in
        [(true, "Host", "Ana", 1), (false, "Guest", "Beto", 2)]
    {
        let sala = DatosSala {
            soy_anfitrion,
            anfitrion: "Ana".into(),
            ip_anfitrion: [192, 168, 213, 1].into(),
            mi_nombre: nombre.into(),
            mi_ip: [192, 168, 213, lugar].into(),
        };
        match p.manifiesto.asistencia {
            Some(_) => println!("\n{titulo}: Burbuja writes the arguments"),
            None => println!("\n{titulo}: arguments {:?}", p.manifiesto.argumentos(&sala)),
        }
        for (i, paso) in p.manifiesto.pasos(&sala, Idioma::En).iter().enumerate() {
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
    println!("\nStarting on 127.0.0.1…");
    let yo = std::env::current_exe()
        .map_err(|e| Falla::nueva("check-capsule", e.to_string(), e.to_string()))?;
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
        let motivo = match marcha.motivo() {
            Some(Motivo::Lento) => "it was too slow",
            Some(Motivo::Memoria) => "it ran out of memory",
            Some(Motivo::Guion) => "its script has an error",
            Some(Motivo::Cayo) => "it closed",
            None => "",
        };
        match cambio {
            Ok(EstadoServidor::Listo) => println!("Ready"),
            Ok(EstadoServidor::Encendiendo) => println!("Starting again: {motivo}"),
            // Una falla, para que también lo note quien solo mira el código de salida.
            Ok(EstadoServidor::Cayo) => return Err(Falla::nueva("Stopped", motivo, motivo)),
            Err(_) => {}
        }
    }
}
