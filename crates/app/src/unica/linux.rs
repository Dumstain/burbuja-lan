//! Un socket local que solo la misma persona puede abrir.
use super::{Puesto, Recado, TURNO};
use anyhow::{Context, ensure};
use std::{
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{DirBuilderExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub type Sitio = PathBuf;
pub fn sitio(datos: &Path) -> Sitio {
    let sesion = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    en(sesion, datos)
}
/// En la carpeta de la sesión. Si no hay, en una propia dentro de mis datos, y nunca en la temporal de todos: ahí otra
/// cuenta podría ocupar el nombre antes. Corta, porque la ruta de un socket no pasa de 107 letras.
fn en(sesion: Option<PathBuf>, datos: &Path) -> Sitio {
    match sesion.filter(|p| p.is_absolute()) {
        Some(base) => base.join(format!("{}.sock", super::nombre_de(datos))),
        None => datos.join("canal").join("aviso.sock"),
    }
}

/// Si del otro lado está la misma persona, según el núcleo.
fn es_la_misma_persona(s: &UnixStream) -> bool {
    // SAFETY: el núcleo escribe a lo más `largo` bytes en una estructura propia.
    unsafe {
        let mut quien: libc::ucred = std::mem::zeroed();
        let mut largo = size_of::<libc::ucred>() as libc::socklen_t;
        let r = libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut quien).cast(),
            &mut largo,
        );
        r == 0 && quien.uid == libc::getuid()
    }
}

pub struct Oido(UnixListener);
impl Oido {
    pub fn nuevo(sitio: &Sitio) -> anyhow::Result<Self> {
        // La de la sesión ya existe; la mía se crea cerrada para los demás.
        if let Some(carpeta) = sitio.parent() {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(carpeta)?;
        }
        // Tenemos el cerrojo: si quedó un socket, es de una copia que ya murió.
        let _ = std::fs::remove_file(sitio);
        let oido = UnixListener::bind(sitio).context("no se pudo crear el socket")?;
        std::fs::set_permissions(sitio, std::fs::Permissions::from_mode(0o600))?;
        Ok(Oido(oido))
    }

    pub fn siguiente(&self, puesto: &Puesto) -> anyhow::Result<Option<Recado>> {
        let (mut s, _) = self.0.accept()?;
        if !es_la_misma_persona(&s) {
            return Ok(None);
        }
        let hasta = Instant::now() + TURNO;
        let recado = super::desempacar(|b| {
            let mut hechos = 0;
            while hechos < b.len() {
                let queda = hasta.saturating_duration_since(Instant::now());
                s.set_read_timeout(Some(queda.max(Duration::from_millis(1))))?;
                match s.read(&mut b[hechos..])? {
                    0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                    n => hechos += n,
                }
            }
            Ok(())
        });
        let (contesta, recado) = super::acusar(recado, puesto);
        if let Some(c) = contesta {
            let _ = s.set_write_timeout(Some(TURNO));
            let _ = s.write_all(&[c]);
        }
        Ok(recado)
    }
}

pub fn conectar(sitio: &Sitio, plazo: Duration) -> anyhow::Result<UnixStream> {
    let hasta = Instant::now() + plazo;
    loop {
        match UnixStream::connect(sitio) {
            Ok(s) => {
                ensure!(es_la_misma_persona(&s), "del otro lado hay otra persona");
                return Ok(s);
            }
            Err(e) if Instant::now() > hasta => return Err(e).context("la otra copia no contesta"),
            Err(_) => std::thread::sleep(Duration::from_millis(30)),
        }
    }
}

/// Devuelve lo que contestó la otra copia.
pub fn entregar(sitio: &Sitio, recado: &[u8], plazo: Duration) -> anyhow::Result<u8> {
    let mut s = conectar(sitio, plazo)?;
    s.set_write_timeout(Some(plazo))?;
    s.set_read_timeout(Some(plazo))?;
    s.write_all(recado)?;
    let mut contesta = [0u8];
    s.read_exact(&mut contesta)
        .context("la otra copia no aceptó el recado")?;
    Ok(contesta[0])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_carpeta_de_sesion_va_a_una_propia_y_cerrada() {
        let datos = crate::sistema::carpeta_de_prueba("canal");
        let suya = en(Some("/run/user/1000".into()), &datos);
        assert!(suya.starts_with("/run/user/1000"));
        for sesion in [None, Some("relativa".into())] {
            let sitio = en(sesion, &datos);
            assert!(sitio.starts_with(&datos), "{sitio:?}");
            let _oido = Oido::nuevo(&sitio).unwrap();
            let carpeta = std::fs::metadata(sitio.parent().unwrap()).unwrap();
            assert_eq!(carpeta.permissions().mode() & 0o777, 0o700);
        }
    }
}
