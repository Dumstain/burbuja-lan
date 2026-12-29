#![windows_subsystem = "windows"]
use app::{
    aplicacion::{self, Falla, Inicio},
    arranque::{self, Etapas, Pedido},
    ayudantes,
    encender::Encender,
    interfaz::servicios::AlCerrar,
    oficina::{Encargo, Oficina},
    registro, sistema, unica,
};
use comun::api::Idioma;
#[cfg(any(feature = "estudio", feature = "completa"))]
use std::sync::Arc;
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

fn main() -> ExitCode {
    let inicio = std::time::Instant::now();
    let argumentos: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    // Los ayudantes van antes que nada: uno corre con permisos y el otro encerrado, y ninguno debe tocar gráficos.
    if let Some(n) = ayudantes::atender(&argumentos) {
        return ExitCode::from(n.clamp(0, 255) as u8);
    }
    let pedido = arranque::leer(argumentos);
    if pedido.version {
        sistema::usar_consola();
        println!("{} {}", comun::NOMBRE, env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    // egui #9286: con el controlador de NVIDIA en Linux la memoria crece sin parar. Antes de crear cualquier hilo.
    #[cfg(target_os = "linux")]
    if std::env::var_os("__GL_THREADED_OPTIMIZATIONS").is_none() {
        // SAFETY: todavía hay un solo hilo.
        unsafe { std::env::set_var("__GL_THREADED_OPTIMIZATIONS", "0") };
    }
    if pedido.mentira.is_some() && (pedido.consola || cfg!(not(feature = "estudio"))) {
        return no_se_puede(
            "Esta Burbuja no trae el modo de muestra (--mentira).\nThis Burbuja doesn't include the sample mode (--mentira).",
        );
    }
    let Some(datos) = pedido.datos.clone().or_else(|| carpeta(&pedido)) else {
        return quejarse("No encuentro tu carpeta de datos.\nI can't find your data folder.");
    };
    if let Err(e) = sistema::crear_carpeta(&datos) {
        return quejarse(&format!(
            "No puedo escribir en {}\nI can't write to that folder.\n\n{e}",
            datos.display()
        ));
    }
    #[cfg(feature = "completa")]
    motor::registrar(&datos);
    if pedido.consola {
        return consola(datos);
    }
    // Solo como la abre cualquiera: con doble clic o con un enlace.
    let sin_mas = Pedido {
        enlace: pedido.enlace.clone(),
        ..Pedido::default()
    };
    let ya_abrio = || unica::contesta(&datos);
    if pedido == sin_mas && registro::pasar_a_la_instalada(pedido.enlace.as_deref(), ya_abrio) {
        return ExitCode::SUCCESS;
    }
    let mut la_cerraron = false;
    let mut primera = loop {
        let abierta = if pedido.quitar {
            unica::abrir_para_quitar(&datos)
        } else {
            unica::abrir(&datos, pedido.enlace.as_deref())
        };
        match abierta {
            Ok(unica::Copia::Entregado) => return ExitCode::SUCCESS,
            Ok(unica::Copia::Primera(p)) => break p,
            Err(e) => tracing::error!("otra copia: {e:#}"),
        }
        la_cerraron = pedir_que_la_cierre();
        if !la_cerraron {
            // Lo decidió la persona: si a esta la abrió una más vieja, que no se lo vuelva a preguntar.
            return ExitCode::SUCCESS;
        }
    };
    // Igual que si le hubiera dejado el lugar: la copia del menú Inicio se cambia sin volver a preguntar.
    primera.relevo |= la_cerraron;
    let encargo = Encargo::default();
    let (de_verdad, pide) = (pedido.mentira.is_none(), encargo.clone());
    let (enciende, suyos) = (encender(&pedido, &datos), datos.clone());
    let inicio = Inicio {
        datos: datos.clone(),
        primera,
        enlace: pedido.enlace,
        quitar: pedido.quitar,
        etapas: Etapas::desde(inicio),
        servicios: Box::new(move |cc| Box::new(Oficina::nueva(cc, de_verdad, suyos, pide))),
    };
    let r = aplicacion::correr(enciende, inicio);
    // El motor ya se apagó y soltó sus archivos.
    if let (true, Some(que)) = (de_verdad, encargo.get())
        && let Err(e) = cumplir(*que, &datos)
    {
        tracing::error!("quitar: {e:#}");
        return quejarse(&format!(
            "No se pudo quitar todo.\nSome parts couldn't be removed.\n\n{e:#}"
        ));
    }
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(Falla::Ventana(e)) => {
            tracing::error!("la ventana no abrió: {e}");
            quejarse(
                "Tu tarjeta gráfica no tiene OpenGL 2 o más nuevo. Actualiza su controlador.\nYour graphics card lacks OpenGL 2 or newer. Update its driver.",
            )
        }
        Err(Falla::Motor(e)) => {
            tracing::error!("el motor no encendió: {e:#}");
            quejarse(&format!(
                "Burbuja no pudo encender.\nBurbuja couldn't start.\n\n{e:#}"
            ))
        }
    }
}

/// Todas las partes se intentan aunque una falle.
fn cumplir(que: AlCerrar, datos: &Path) -> anyhow::Result<()> {
    let programa = match que {
        AlCerrar::Quitar { .. } => registro::quitar(),
        AlCerrar::BorrarPerfil => Ok(()),
    };
    #[cfg(feature = "completa")]
    let programa = programa.and(quitar_bajadas(datos));
    #[cfg(feature = "completa")]
    if que != (AlCerrar::Quitar { perfil: false }) {
        app::perfil::borrar(datos)?;
    }
    #[cfg(not(feature = "completa"))]
    let _ = datos;
    programa
}

/// Lo que se bajó para ponerse al día.
#[cfg(feature = "completa")]
fn quitar_bajadas(datos: &Path) -> anyhow::Result<()> {
    let Some(suya) = app::novedad::quitar(datos, &std::env::current_exe()?)? else {
        return Ok(());
    };
    // Mientras el programa viva ahí, tampoco se pueden borrar las dos carpetas que la contienen.
    let arriba: Vec<&Path> = suya.ancestors().skip(1).take(2).collect();
    registro::borrar_al_terminar(&suya, &arriba)
}

/// El motor de mentira no toca los datos de verdad.
fn carpeta(p: &Pedido) -> Option<PathBuf> {
    if p.mentira.is_some() {
        return Some(std::env::temp_dir().join("burbuja-mentira"));
    }
    sistema::carpeta_de_datos()
}

fn encender(pedido: &Pedido, datos: &Path) -> Encender {
    #[cfg(feature = "estudio")]
    if let Some(escena) = pedido.mentira.clone() {
        return Box::new(move || {
            let m = mentira::Mentira::escena(&escena)
                .map(Arc::new)
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "no conozco «{escena}»; hay: {}",
                        mentira::ESCENAS.join(", ")
                    )
                })?;
            let reloj = m.clone();
            Ok(app::encender::Encendido {
                motor: m,
                reloj: Some(Box::new(move |dt| reloj.avanzar(dt))),
            })
        });
    }
    let _ = pedido;
    let datos = datos.to_owned();
    Box::new(move || {
        #[cfg(feature = "completa")]
        {
            let motor = motor::encender(opciones(datos))?;
            let suyo = Arc::downgrade(&motor);
            let dice = move || {
                let idioma = suyo.upgrade().map(|m| m.estado().ajustes.idioma);
                textos::para(idioma.unwrap_or_default())
                    .guardando_lo_ultimo
                    .into()
            };
            if let Err(e) = motor::cuidar_del_apagon(&motor, dice) {
                tracing::warn!("si el sistema se apaga, no se va a esperar a lo último: {e}");
            }
            Ok(app::encender::Encendido { motor, reloj: None })
        }
        #[cfg(not(feature = "completa"))]
        anyhow::bail!("esta copia no trae motor: {}", datos.display())
    })
}

fn consola(datos: PathBuf) -> ExitCode {
    // Dos motores con la misma llave y los mismos archivos se pisarían lo guardado.
    let _lugar = match unica::a_solas(&datos) {
        Ok(Some(lugar)) => lugar,
        Ok(None) => {
            return no_se_puede(
                "Burbuja ya está abierta. Ciérrala, o usa otra carpeta con --datos.\nBurbuja is already open. Close it, or use another folder with --datos.",
            );
        }
        Err(e) => return no_se_puede(&format!("{}: {e}", datos.display())),
    };
    sistema::usar_consola();
    #[cfg(feature = "completa")]
    let r = motor::consola(opciones(datos));
    #[cfg(not(feature = "completa"))]
    let r: anyhow::Result<()> = Err(anyhow::anyhow!("esta copia no trae motor: {datos:?}"));
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Para quien escribió la orden en una terminal: ahí mismo se le contesta.
fn no_se_puede(texto: &str) -> ExitCode {
    sistema::usar_consola();
    eprintln!("{texto}");
    ExitCode::from(2)
}

/// La que está abierta no contesta, y cerrarla a la fuerza cortaría una partida: le toca a la persona. Dice si quiere seguir.
fn pedir_que_la_cierre() -> bool {
    let dice = [Idioma::Es, Idioma::En].map(|i| textos::para(i).abierta_sin_contestar);
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(comun::NOMBRE)
        .set_description(dice.join("\n\n"))
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        == rfd::MessageDialogResult::Ok
}

/// Sin ventana propia todavía: el aviso lo pone el sistema, en los dos idiomas.
fn quejarse(texto: &str) -> ExitCode {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(comun::NOMBRE)
        .set_description(texto)
        .show();
    ExitCode::FAILURE
}

/// Lo de siempre y, para quien no logre ir directo, el faro de Cloudflare.
#[cfg(feature = "completa")]
fn opciones(datos: PathBuf) -> motor::Opciones {
    motor::Opciones {
        pases: Some(app::faro::pases()),
        ..motor::Opciones::nuevas(datos)
    }
}
