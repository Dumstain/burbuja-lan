//! El motor sin ventana: `consola <carpeta de datos>`, órdenes en JSON por la entrada y lo que pasa por la salida.
use std::process::ExitCode;

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match argumentos.split_first() {
        // Antes que nada: el encerrado no debe heredar nada abierto.
        Some((a, resto)) if a == "--capsula" => ExitCode::from(capsulas::encerrado(resto) as u8),
        Some((datos, [])) => {
            motor::registrar(datos.as_ref());
            match motor::consola(motor::Opciones::nuevas(datos)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e:#}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("Uso: consola <carpeta de datos>");
            ExitCode::from(2)
        }
    }
}
