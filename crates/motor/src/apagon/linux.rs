//! `kill`, cerrar la sesión y Ctrl+C mandan una señal. Quien la recibe casi no puede hacer nada, así que solo la apunta en una tubería, y un hilo la
//! lee, apaga el motor y termina el programa con esa misma señal, como si nadie la hubiera atendido.
use std::{
    io::{self, Read},
    os::{fd::IntoRawFd, unix::net::UnixStream},
    sync::atomic::{AtomicI32, Ordering},
    thread,
};

const SENALES: [libc::c_int; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];
static TUBERIA: AtomicI32 = AtomicI32::new(-1);

extern "C" fn apuntar(cual: libc::c_int) {
    let byte = cual as u8;
    // SAFETY: aquí solo se vale lo que aguanta una señal: `write` sí, y se deja `errno` como estaba. La tubería no se cierra nunca.
    unsafe {
        let errno = libc::__errno_location();
        let antes = *errno;
        libc::write(TUBERIA.load(Ordering::Relaxed), (&raw const byte).cast(), 1);
        *errno = antes;
    }
}

pub fn atender(
    apagar: impl Fn() + Send + 'static,
    _dice: impl Fn() -> String + Send + 'static,
) -> io::Result<()> {
    let (mut lee, escribe) = UnixStream::pair()?;
    // Si se llenara, apuntar otra señal no debe quedarse esperando.
    escribe.set_nonblocking(true)?;
    TUBERIA.store(escribe.into_raw_fd(), Ordering::Relaxed);
    thread::Builder::new()
        .name("apagon".into())
        .spawn(move || {
            let mut cual = [0];
            if lee.read_exact(&mut cual).is_err() {
                return;
            }
            let cual = libc::c_int::from(cual[0]);
            // Si la persona insiste, la segunda señal ya no espera.
            for s in SENALES {
                // SAFETY: volver a lo de fábrica.
                unsafe { libc::signal(s, libc::SIG_DFL) };
            }
            apagar();
            // SAFETY: una señal a este mismo proceso.
            unsafe { libc::kill(libc::getpid(), cual) };
        })?;
    for s in SENALES {
        // SAFETY: estructuras propias y una función que cumple lo que se le pide a quien atiende una señal. Los programas que se abran no la heredan.
        unsafe {
            let mut hoy: libc::sigaction = std::mem::zeroed();
            // Con `nohup` se pidió que no hiciera caso: se respeta.
            if libc::sigaction(s, std::ptr::null(), &mut hoy) == 0
                && hoy.sa_sigaction == libc::SIG_IGN
            {
                continue;
            }
            let mut nueva: libc::sigaction = std::mem::zeroed();
            nueva.sa_sigaction = apuntar as extern "C" fn(libc::c_int) as usize;
            nueva.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut nueva.sa_mask);
            if libc::sigaction(s, &nueva, std::ptr::null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{
        io::BufRead,
        os::unix::process::ExitStatusExt,
        process::{Command, Stdio},
    };

    const HIJO: &str = "BURBUJA_PRUEBA_APAGON";

    /// La otra mitad de la prueba de abajo, en su propio proceso.
    #[test]
    fn hijo_que_recibe_la_senal() {
        let Some(archivo) = std::env::var_os(HIJO) else {
            return;
        };
        let guardar = move || {
            thread::sleep(std::time::Duration::from_millis(400));
            std::fs::write(&archivo, "guardado").unwrap();
        };
        atender(guardar, String::new).unwrap();
        println!("\nlisto");
        thread::sleep(std::time::Duration::from_secs(60));
    }

    #[test]
    fn un_kill_espera_a_que_todo_se_guarde() {
        for senal in SENALES {
            let c = crate::pruebas::Carpeta::nueva("apagon");
            let archivo = c.ruta().join("dicho");
            let mut hijo = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("apagon::aviso::pruebas::hijo_que_recibe_la_senal")
                .env(HIJO, &archivo)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut renglones = io::BufReader::new(hijo.stdout.take().unwrap()).lines();
            assert!(renglones.any(|r| r.unwrap() == "listo"));
            // SAFETY: una señal a un hijo que sigue ahí.
            unsafe { libc::kill(hijo.id() as libc::pid_t, senal) };
            let fin = hijo.wait().unwrap();
            assert_eq!(fin.signal(), Some(senal), "{fin}");
            assert_eq!(std::fs::read_to_string(&archivo).unwrap(), "guardado");
        }
    }
}
