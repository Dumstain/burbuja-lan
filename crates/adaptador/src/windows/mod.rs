//! Windows. La app crea la tubería, lanza el ayudante con UAC y comprueba que quien se conecta es él; el ayudante
//! comprueba que quien lo espera es la app.
//!
//! Lo que se pensó como atacante, siendo otro programa de la misma persona y sin permisos de administrador:
//! - **Conectarse antes que el ayudante**: la app compara el PID del que llega con el proceso que ella misma lanzó y al
//!   intruso lo desconecta. Solo puede estorbar.
//! - **Crear antes la tubería**: el nombre lleva 128 bits al azar y se exige ser la primera instancia.
//! - **Lanzar el ayudante por su cuenta**: aparece el permiso de Windows, y el dueño de la tubería tiene que ser este
//!   mismo ejecutable. Si aun así logra hablarle, solo puede pedir lo que hay en `mensaje::Orden`.
//! - **Reciclar un PID**: cada lado conserva abierto el proceso del otro, y mientras tanto su PID no se reutiliza.
//! - **Plantar la DLL o su carpeta**: se escribe en una carpeta nueva dentro de Archivos de programa, donde hace falta ser
//!   administrador, y se comprueba con el archivo ya bloqueado contra cambios.
//! - **Hacerse pasar por el ayudante ante Windows**: el ayudante abre la tubería sin prestar su identidad.
//!
//! - **Dejar una DLL junto al ejecutable**, que suele estar en Descargas: se enlaza para que Windows solo las busque en
//!   System32, y si no se enlazó así no se pide permiso.
//! - **Cambiar el ejecutable mientras la persona contesta**: queda fijo desde antes de preguntar.
//!
//! Lo que esto no puede evitar: un programa de la misma persona puede meterse dentro de la app, o cambiar el ejecutable antes
//! de que la abra. Por eso el ayudante no se fía de la app y no acepta rutas, comandos ni nada que no sea una burbuja.
mod apagado;
mod ayudante;
mod caminos;
mod captura;
mod carpeta;
mod cortafuegos;
mod nucleo;
mod politica;
mod quien;
mod real;
mod red;
mod registro;
mod tubo;
mod wintun;

#[cfg(test)]
mod pruebas;

use crate::{Aviso, Avisos, Config, Fallo, Tarjeta, cliente};
use nucleo::{Codigo, sistema};
use std::{
    io,
    net::Ipv4Addr,
    os::windows::io::{AsRawHandle, OwnedHandle},
    sync::Arc,
    time::Duration,
};
use tokio::{net::windows::named_pipe::NamedPipeServer, sync::oneshot, time::sleep};

/// Lo único que acepta el ayudante además de atender una tarjeta.
const QUITAR: &str = "quitar";
/// Desde que hay permiso hasta que el ayudante se presenta. Un antivirus puede demorar el arranque.
const LLEGADA: Duration = Duration::from_secs(20);

pub fn ayudante(argumentos: &[String]) -> i32 {
    match argumentos {
        [q] if q == QUITAR => real::quitar(),
        [tubo, pid] => {
            real::al_empezar();
            ayudante::atender(tubo, pid, real::Real::abrir)
        }
        _ => Codigo::MalLlamado as i32,
    }
}

pub async fn abrir(config: Config, avisos: Avisos) -> Result<Arc<dyn Tarjeta>, Fallo> {
    abrir_con(config, avisos, quien::lanzar_con_permisos).await
}

/// `lanzar` recibe los argumentos y devuelve el proceso; las pruebas ponen uno que no pide permisos.
async fn abrir_con<F>(config: Config, avisos: Avisos, lanzar: F) -> Result<Arc<dyn Tarjeta>, Fallo>
where
    F: FnOnce(&[&str]) -> Result<OwnedHandle, Fallo> + Send + 'static,
{
    let nombre = tubo::nombre_al_azar()?;
    let mut servidor = tubo::crear(&nombre).map_err(|e| sistema("crear la tubería", e))?;
    let _ = avisos.send(Aviso::PidiendoPermiso);
    let pid = std::process::id().to_string();
    let proceso = en_su_hilo(move || lanzar(&[&nombre, &pid])).await??;
    let _ = avisos.send(Aviso::Preparando);
    tokio::select! {
        r = esperar_al_nuestro(&mut servidor, &proceso) => r?,
        codigo = que_termine(&proceso) => return Err(Codigo::a_fallo(codigo)),
        _ = sleep(LLEGADA) => return Err(Fallo::Sistema("el ayudante no se presentó".into())),
    }
    let (leer, escribir) = tokio::io::split(servidor);
    cliente::preparar(leer, escribir, config, avisos).await
}

/// Atiende la tubería hasta que se conecte el proceso que lanzamos. A cualquier otro lo echa.
async fn esperar_al_nuestro(
    servidor: &mut NamedPipeServer,
    proceso: &OwnedHandle,
) -> Result<(), Fallo> {
    loop {
        servidor
            .connect()
            .await
            .map_err(|e| sistema("esperar al ayudante", e))?;
        if quien::es_el_hijo(servidor.as_raw_handle(), proceso) {
            return Ok(());
        }
        tracing::warn!("un programa ajeno se conectó a la tubería del ayudante; se le echó");
        servidor
            .disconnect()
            .map_err(|e| sistema("echar a un intruso", e))?;
    }
}

async fn que_termine(proceso: &OwnedHandle) -> u32 {
    loop {
        if let Some(codigo) = quien::codigo_de_salida(proceso) {
            return codigo;
        }
        sleep(Duration::from_millis(50)).await;
    }
}

/// El permiso de Windows puede tardar lo que tarde la persona. En un hilo aparte no estorba ni para apagar la app.
async fn en_su_hilo<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, Fallo> {
    let (da, toma) = oneshot::channel();
    std::thread::Builder::new()
        .name("permiso".into())
        .spawn(move || _ = da.send(f()))
        .map_err(|e| sistema("crear un hilo", e))?;
    toma.await
        .map_err(|_| sistema("lanzar el ayudante", io::Error::other("el hilo se cayó")))
}

pub fn direcciones() -> Vec<(Ipv4Addr, u8)> {
    let de_todas = red::direcciones_encendidas()
        .unwrap_or_default()
        .into_iter();
    de_todas.map(|(_, ip, prefijo)| (ip, prefijo)).collect()
}

/// Sin permisos: solo mira. Con un ayudante trabajando, lo que hay no son restos.
pub fn hay_restos() -> bool {
    !real::hay_ayudante()
        && (cortafuegos::quedan()
            || carpeta::archivos_de_programa().is_ok_and(|b| carpeta::quedan(&b)))
}

/// Sin permisos: solo mira.
pub fn hay_que_quitar() -> bool {
    registro::controlador_nuestro() || registro::recuerda_la_tarjeta() || hay_restos()
}

pub async fn quitar() -> Result<(), Fallo> {
    let proceso = en_su_hilo(|| quien::lanzar_con_permisos(&[QUITAR])).await??;
    match que_termine(&proceso).await {
        0 => Ok(()),
        codigo => Err(Codigo::a_fallo(codigo)),
    }
}
