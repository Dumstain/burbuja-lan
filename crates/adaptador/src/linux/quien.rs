//! Quién es el proceso del otro lado, y cómo se lanza el nuestro.
use super::{
    puro::{Codigo, de_confianza},
    sistema,
};
use crate::{Fallo, MODO};
use std::{
    fs::{self, Metadata},
    io,
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::{fs::MetadataExt, net::UnixStream, process::parent_id},
    },
    path::Path,
    process::{Child, Command, Stdio},
};

/// `pkexec` tiene permisos propios: solo se usa el del sistema, nunca el primero que aparezca en `$PATH`.
const PKEXEC: [&str; 2] = ["/usr/bin/pkexec", "/run/wrappers/bin/pkexec"];
/// Donde `pkexec` dice quién pidió el permiso.
pub const QUIEN_PIDIO: &str = "PKEXEC_UID";

/// Lanza este mismo ejecutable como administrador. No espera a que la persona conteste.
///
/// `pkexec` pide que lo maten si muere el *hilo* que lo creó: quien llame a esto tiene que seguir vivo hasta que el
/// proceso termine.
pub fn lanzar_con_permisos(argumentos: &[&str], entrada: Stdio) -> Result<Child, Fallo> {
    let programa = std::env::current_exe().map_err(|e| sistema("saber dónde está Burbuja", e))?;
    let meta = fs::metadata(&programa).map_err(|e| sistema("mirar el archivo de Burbuja", e))?;
    // SAFETY: no reciben nada y no fallan.
    let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
    if !confiable(&meta, uid, gid) {
        return Err(Fallo::Sistema(
            "otra cuenta de esta PC puede cambiar el archivo de Burbuja; no es seguro darle permisos".into(),
        ));
    }
    let Some(pkexec) = PKEXEC.iter().find(|p| Path::new(p).exists()) else {
        return Err(Fallo::Sistema(
            "falta pkexec, el programa que pide la contraseña (paquete «pkexec» o «polkit»)".into(),
        ));
    };
    // Sin entorno: `pkexec` se niega si alguna variable le parece rara, y no necesita ninguna.
    Command::new(pkexec)
        .arg("--disable-internal-agent")
        .arg(programa)
        .arg(MODO)
        .args(argumentos)
        .env_clear()
        .stdin(entrada)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| sistema("lanzar pkexec", e))
}

fn confiable(m: &Metadata, uid: u32, gid: u32) -> bool {
    de_confianza(m.uid(), m.gid(), m.mode(), uid, gid)
}

/// El ayudante: ¿quien creó este socket es la app que me lanzó, es este mismo ejecutable, y es de quien dio el permiso?
pub fn comprobar_app(canal: &UnixStream) -> Result<(), Codigo> {
    let app = credenciales(canal).map_err(|_| Codigo::MalLlamado)?;
    let pidio = std::env::var(QUIEN_PIDIO).ok().and_then(|u| u.parse().ok());
    // Si es mi padre, está vivo y su número no pudo pasar a otro.
    let es_mi_padre = u32::try_from(app.pid).is_ok_and(|p| p != 0 && p == parent_id());
    let mismo_programa = || -> io::Result<bool> {
        let yo = fs::metadata("/proc/self/exe")?;
        let el = fs::metadata(format!("/proc/{}/exe", app.pid))?;
        Ok((yo.dev(), yo.ino()) == (el.dev(), el.ino()) && confiable(&yo, app.uid, app.gid))
    };
    if pidio == Some(app.uid) && es_mi_padre && mismo_programa().unwrap_or(false) {
        Ok(())
    } else {
        Err(Codigo::AppAjena)
    }
}

/// Quién creó la pareja de sockets, según el núcleo.
fn credenciales(s: &UnixStream) -> io::Result<libc::ucred> {
    let mut quien = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: u32::MAX,
    };
    let mut largo = size_of_val(&quien) as libc::socklen_t;
    // SAFETY: el núcleo escribe a lo más `largo` bytes en una estructura propia.
    let r = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut quien).cast(),
            &mut largo,
        )
    };
    if r == 0 {
        Ok(quien)
    } else {
        Err(io::Error::last_os_error())
    }
}

/// La entrada estándar de este proceso, que es el socket hacia la app.
pub fn canal() -> io::Result<UnixStream> {
    use std::os::fd::AsFd;
    let copia: OwnedFd = io::stdin().as_fd().try_clone_to_owned()?;
    Ok(copia.into())
}
