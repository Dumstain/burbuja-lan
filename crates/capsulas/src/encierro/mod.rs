//! Procesos que no pueden quedar sueltos, y el encierro del que corre código de una cápsula.
//!
//! Todo proceso que se crea aquí muere con la sala, con Burbuja y con sus propios hijos. El encerrado, además, no
//! tiene disco, red, otros procesos ni ventanas, su memoria tiene tope y el procesador lo pide después que el juego.
use std::{ffi::OsString, io, path::PathBuf, sync::Arc, thread, time::Duration};
use tokio::sync::oneshot;

#[cfg(unix)]
mod linux;
#[cfg(windows)]
mod permisos;
#[cfg(windows)]
mod windows;
#[cfg(unix)]
use linux as sistema;
#[cfg(windows)]
use windows as sistema;

#[cfg(windows)]
pub(crate) use permisos::abierto_a_toda_caja;
pub(crate) use sistema::{carpeta_neutra, encerrarse, salida_directa};

pub(crate) struct Orden {
    /// Ruta completa: nunca se busca en la carpeta actual.
    pub programa: PathBuf,
    pub argumentos: Vec<OsString>,
    pub carpeta: PathBuf,
    /// Se suman a las de Burbuja. El encerrado no recibe ni unas ni otras.
    pub ambiente: Vec<(&'static str, &'static str)>,
    pub entrada: Option<io::PipeReader>,
    pub salida: io::PipeWriter,
    /// Bytes que puede usar. Con `Some`, va encerrado.
    pub encierro: Option<usize>,
    /// Solo para comprobar la red: en Windows, una caja común en vez de la estrecha.
    #[cfg_attr(unix, allow(dead_code))]
    pub caja_comun: bool,
}

/// Cómo terminó un proceso.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fin {
    pub codigo: Option<i32>,
    /// Chocó con su tope de memoria.
    pub sin_memoria: bool,
}

/// Un proceso en marcha. Al soltarlo, muere junto con todo lo que haya abierto.
pub(crate) struct Proceso {
    control: Arc<sistema::Control>,
    pub fin: oneshot::Receiver<Fin>,
}
impl Drop for Proceso {
    fn drop(&mut self) {
        self.control.matar();
    }
}

impl Proceso {
    /// El hilo que lo crea se queda esperándolo hasta que termina. En Linux es obligatorio: la señal de «murió tu
    /// padre» se manda cuando muere el *hilo* que lo creó, y los de tokio van y vienen.
    pub async fn crear(orden: Orden) -> io::Result<Proceso> {
        let (nace, nacio) = oneshot::channel();
        let (termina, fin) = oneshot::channel();
        thread::Builder::new().name("capsula-espera".into()).spawn(
            move || match sistema::crear(orden) {
                Ok((control, espera)) => {
                    let control = Arc::new(control);
                    // Si ya nadie lo quiere, el propio envío fallido suelta el Proceso y lo mata.
                    let _ = nace.send(Ok(Proceso { control, fin }));
                    let _ = termina.send(espera.esperar());
                }
                Err(e) => {
                    let _ = nace.send(Err(e));
                }
            },
        )?;
        nacio
            .await
            .map_err(|_| io::Error::other("no se pudo crear el proceso"))?
    }

    /// Tiempo de procesador que ha usado en toda su vida, entre todos sus hilos.
    pub fn procesador(&self) -> Option<Duration> {
        self.control.procesador()
    }

    /// Lo mata y espera a que ya no esté.
    pub async fn terminar(mut self) -> Option<Fin> {
        self.control.matar();
        (&mut self.fin).await.ok()
    }
}
