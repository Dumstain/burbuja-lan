//! Linux. La app crea una pareja de sockets, le da uno a `pkexec` como entrada estándar y se queda con el otro; `pkexec`
//! pide la contraseña y se convierte en el ayudante, que comprueba que quien lo llamó es la app.
//!
//! Lo que se pensó como atacante, siendo otro programa de la misma persona y sin permisos de administrador:
//! - **Meterse en la conversación**: el socket no tiene nombre ni ruta. Solo lo tienen la app y lo que lanzó `pkexec`.
//! - **Lanzar el ayudante por su cuenta**: hace falta la contraseña (o que se acabe de dar), y quien creó el socket tiene
//!   que ser su padre, este mismo ejecutable y de la misma cuenta que pidió el permiso. Si aun así logra hablarle, solo
//!   puede pedir lo que hay en `mensaje::Orden`.
//! - **Cambiar el ejecutable desde otra cuenta**: si alguien más puede escribirlo, no se lanza ni atiende.
//! - **Dejar el ayudante colgado**: vive mientras viva el otro extremo del socket, y el núcleo lo cierra si la app muere.
//!
//! Lo que esto no puede evitar: un programa de la misma persona puede meterse dentro de la app, o cambiar el ejecutable si
//! no se instaló con un paquete. Por eso el ayudante no se fía de la app.
mod ayudante;
mod caminos;
mod cortafuegos;
mod puro;
mod quien;
mod real;
mod red;

#[cfg(test)]
mod pruebas;

use crate::{Aviso, Avisos, Config, Fallo, Tarjeta, cliente};
use puro::{Codigo, por_que_salio};
use std::{
    io::{self, Read},
    net::Ipv4Addr,
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Child, Stdio},
    sync::Arc,
};
use tokio::{io::AsyncReadExt, sync::oneshot};

/// Lo único que acepta el ayudante además de atender una tarjeta.
const QUITAR: &str = "quitar";
/// Lo primero que manda el ayudante, antes que el protocolo: ya hubo permiso.
const SALUDO: u8 = 0xB5;

/// `que`: lo que se intentaba, para el registro.
fn sistema(que: &str, e: io::Error) -> Fallo {
    Fallo::Sistema(format!("no se pudo {que}: {e}"))
}

pub fn ayudante(argumentos: &[String]) -> i32 {
    let codigo = match argumentos {
        [] => {
            real::al_empezar();
            ayudante::atender(real::Real::abrir)
        }
        [q] if q == QUITAR => real::quitar(),
        _ => Codigo::MalLlamado,
    };
    codigo as i32
}

pub fn direcciones() -> Vec<(Ipv4Addr, u8)> {
    let todas = red::direcciones(true).unwrap_or_default().into_iter();
    todas.map(|(_, ip, prefijo)| (ip, prefijo)).collect()
}

pub async fn abrir(config: Config, avisos: Avisos) -> Result<Arc<dyn Tarjeta>, Fallo> {
    abrir_con(config, avisos, |suyo| {
        quien::lanzar_con_permisos(&[], suyo.into())
    })
    .await
}

/// `lanzar` recibe el extremo del ayudante, que va como entrada estándar; las pruebas ponen uno que no pide permisos.
async fn abrir_con<F>(config: Config, avisos: Avisos, lanzar: F) -> Result<Arc<dyn Tarjeta>, Fallo>
where
    F: FnOnce(OwnedFd) -> Result<Child, Fallo> + Send + 'static,
{
    let hablar = |e| sistema("hablar con el ayudante", e);
    let (mio, suyo) = UnixStream::pair().map_err(hablar)?;
    mio.set_nonblocking(true).map_err(hablar)?;
    let mio = tokio::net::UnixStream::from_std(mio).map_err(hablar)?;
    let _ = avisos.send(Aviso::PidiendoPermiso);
    let fin = en_su_hilo(move || lanzar(suyo.into()))?;
    let (mut leer, escribir) = mio.into_split();
    // Sin prisa: la persona está escribiendo su contraseña. Si el proceso termina, el socket se corta.
    match leer.read_u8().await {
        Ok(SALUDO) => {}
        Ok(_) => return Err(Fallo::Sistema("el ayudante no se presentó bien".into())),
        Err(_) => {
            return Err(match fin.await {
                Ok(Ok((codigo, queja))) => por_que_salio(codigo, &queja),
                Ok(Err(f)) => f,
                Err(_) => Fallo::Sistema("se cayó el hilo del ayudante".into()),
            });
        }
    }
    let _ = avisos.send(Aviso::Preparando);
    cliente::preparar(leer, escribir, config, avisos).await
}

/// Con qué código salió el ayudante (`None`: lo mató una señal) y qué escribió.
type Fin = Result<(Option<i32>, String), Fallo>;
/// Lanza el ayudante en un hilo que vive tanto como él: `pkexec` muere con el hilo que lo creó, y los de tokio van y vienen.
fn en_su_hilo(
    lanzar: impl FnOnce() -> Result<Child, Fallo> + Send + 'static,
) -> Result<oneshot::Receiver<Fin>, Fallo> {
    let (da, toma) = oneshot::channel();
    std::thread::Builder::new()
        .name("ayudante".into())
        .spawn(move || {
            let fin = lanzar().and_then(|mut hijo| {
                let mut queja = vec![];
                if let Some(e) = hijo.stderr.take() {
                    let _ = e.take(4096).read_to_end(&mut queja);
                }
                let fin = hijo.wait().map_err(|e| sistema("esperar al ayudante", e))?;
                Ok((fin.code(), String::from_utf8_lossy(&queja).into_owned()))
            });
            let _ = da.send(fin); // casi siempre ya nadie pregunta
        })
        .map_err(|e| sistema("crear un hilo", e))?;
    Ok(toma)
}

pub async fn quitar() -> Result<(), Fallo> {
    let fin = en_su_hilo(|| quien::lanzar_con_permisos(&[QUITAR], Stdio::null()))?;
    match fin.await {
        Ok(Ok((Some(0), _))) => Ok(()),
        Ok(Ok((codigo, queja))) => Err(por_que_salio(codigo, &queja)),
        Ok(Err(f)) => Err(f),
        Err(_) => Err(Fallo::Sistema("se cayó el hilo del ayudante".into())),
    }
}
