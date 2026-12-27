//! Linux: sin privilegios nuevos, topes de recursos y, antes de tocar código ajeno, un filtro de llamadas al núcleo
//! que solo deja leer y escribir lo ya abierto, pedir memoria y ver la hora. Todo lo demás (archivos, red,
//! procesos) contesta «no permitido».
use super::{Fin, Orden};
use std::{
    fs::File,
    io,
    os::{
        fd::AsFd,
        unix::process::{CommandExt, ExitStatusExt},
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// El grupo de procesos, mientras su número siga siendo suyo.
type Grupo = Arc<Mutex<Option<i32>>>;

pub struct Control(Grupo);
impl Control {
    pub fn matar(&self) {
        if let Some(g) = *self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            unsafe { libc::kill(-g, libc::SIGKILL) };
        }
    }
    pub fn procesador(&self) -> Option<Duration> {
        let grupo = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut reloj, mut t): (libc::clockid_t, libc::timespec) = unsafe { std::mem::zeroed() };
        // El que encabeza el grupo es el propio proceso, y mientras `grupo` lo nombre nadie más tiene su número.
        let bien = unsafe {
            libc::clock_getcpuclockid((*grupo)?, &mut reloj) == 0
                && libc::clock_gettime(reloj, &mut t) == 0
        };
        bien.then(|| Duration::new(t.tv_sec as u64, t.tv_nsec as u32))
    }
}

pub struct Espera {
    hijo: Child,
    grupo: Grupo,
    encerrado: bool,
}
impl Espera {
    pub fn esperar(mut self) -> Fin {
        let pid = self.hijo.id();
        // Esperar sin recogerlo: mientras sea un zombi, nadie más puede tener su número y es seguro matar a su grupo.
        loop {
            let mut datos: libc::siginfo_t = unsafe { std::mem::zeroed() };
            let r = unsafe {
                libc::waitid(libc::P_PID, pid, &mut datos, libc::WEXITED | libc::WNOWAIT)
            };
            if r == 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                break;
            }
        }
        {
            let mut grupo = self.grupo.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(g) = grupo.take() {
                unsafe { libc::kill(-g, libc::SIGKILL) };
            }
        }
        let fin = self.hijo.wait().ok();
        // Rust aborta cuando no le dan memoria, y casi nada más hace abortar a este proceso.
        let sin_memoria = self.encerrado && fin.and_then(|f| f.signal()) == Some(libc::SIGABRT);
        Fin {
            codigo: fin.and_then(|f| f.code()),
            sin_memoria,
        }
    }
}

pub fn crear(orden: Orden) -> io::Result<(Control, Espera)> {
    let mut c = Command::new(&orden.programa);
    c.args(&orden.argumentos)
        .current_dir(&orden.carpeta)
        .process_group(0);
    c.stdin(orden.entrada.map_or_else(Stdio::null, Stdio::from));
    if orden.encierro.is_some() {
        c.env_clear().stderr(Stdio::null());
    } else {
        c.envs(orden.ambiente.iter().copied())
            .stderr(Stdio::from(orden.salida.try_clone()?));
    }
    c.stdout(Stdio::from(orden.salida));
    let (tope, padre) = (orden.encierro, std::process::id());
    // Entre fork y exec solo se pueden hacer llamadas directas al núcleo: nada de memoria ni candados.
    unsafe {
        c.pre_exec(move || {
            let bien = |r: i32| {
                if r == 0 {
                    Ok(())
                } else {
                    Err(io::Error::last_os_error())
                }
            };
            bien(libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL))?;
            if libc::getppid() as u32 != padre {
                libc::_exit(1); // el padre murió justo antes de poner la señal
            }
            if let Some(tope) = tope {
                // Primero el juego. Sin privilegios, el encerrado no puede volver a subírsela.
                libc::setpriority(libc::PRIO_PROCESS, 0, 10);
                bien(libc::prctl(
                    libc::PR_SET_NO_NEW_PRIVS,
                    1 as libc::c_ulong,
                    0 as libc::c_ulong,
                    0 as libc::c_ulong,
                    0 as libc::c_ulong,
                ))?;
                for (cual, n) in [
                    (libc::RLIMIT_DATA, tope as libc::rlim_t),
                    (libc::RLIMIT_CORE, 0),
                    (libc::RLIMIT_FSIZE, 0),
                ] {
                    bien(libc::setrlimit(
                        cual,
                        &libc::rlimit {
                            rlim_cur: n,
                            rlim_max: n,
                        },
                    ))?;
                }
            }
            Ok(())
        });
    }
    let hijo = c.spawn()?;
    let grupo: Grupo = Arc::new(Mutex::new(i32::try_from(hijo.id()).ok()));
    Ok((
        Control(grupo.clone()),
        Espera {
            hijo,
            grupo,
            encerrado: orden.encierro.is_some(),
        },
    ))
}

pub fn carpeta_neutra() -> PathBuf {
    "/".into()
}

/// Dentro del hijo: a partir de aquí el núcleo rechaza todo lo que no esté en la lista, en todos los hilos.
pub fn encerrarse() -> io::Result<()> {
    // Si se le acaba la pila, Rust lo cuenta y aborta, igual que cuando no hay memoria. Sin su aviso, el núcleo lo mata con
    // otra señal y se distinguen.
    for senal in [libc::SIGSEGV, libc::SIGBUS] {
        if unsafe { libc::signal(senal, libc::SIG_DFL) } == libc::SIG_ERR {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(target_os = "linux")]
    {
        filtro().map_err(io::Error::other)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn filtro() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
        SeccompRule,
    };
    let libres = [
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_close,
        libc::SYS_futex,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_sched_yield,
        libc::SYS_nanosleep,
        libc::SYS_clock_nanosleep,
        libc::SYS_clock_gettime,
        libc::SYS_getrandom,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_rt_sigreturn,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigaction,
        libc::SYS_sigaltstack,
        libc::SYS_restart_syscall,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ];
    let mut reglas: std::collections::BTreeMap<i64, Vec<SeccompRule>> =
        libres.into_iter().map(|n| (n, vec![])).collect();
    // Memoria nueva sí, pero nunca ejecutable.
    for n in [libc::SYS_mmap, libc::SYS_mprotect] {
        let sin_ejecutar = SeccompCondition::new(
            2,
            SeccompCmpArgLen::Dword,
            SeccompCmpOp::MaskedEq(libc::PROT_EXEC as u64),
            0,
        )?;
        reglas.insert(n, vec![SeccompRule::new(vec![sin_ejecutar])?]);
    }
    // `abort` se manda una señal a sí mismo; a nadie más.
    let a_mi = SeccompCondition::new(
        0,
        SeccompCmpArgLen::Dword,
        SeccompCmpOp::Eq,
        u64::from(std::process::id()),
    )?;
    reglas.insert(libc::SYS_tgkill, vec![SeccompRule::new(vec![a_mi])?]);
    let filtro = SeccompFilter::new(
        reglas,
        SeccompAction::Errno(libc::EPERM as u32),
        SeccompAction::Allow,
        std::env::consts::ARCH.try_into()?,
    )?;
    let programa: BpfProgram = filtro.try_into()?;
    seccompiler::apply_filter_all_threads(&programa)?;
    Ok(())
}

pub fn salida_directa() -> io::Result<File> {
    Ok(File::from(io::stdout().as_fd().try_clone_to_owned()?))
}
