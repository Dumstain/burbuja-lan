//! Lo que el motor le pide a esta PC. Son rasgos para poder probarlo entero sin tarjeta de red, sin permisos y sin juegos.
use crate::redes::{self, Red};
use adaptador::{Avisos, Config, Fallo, Futuro, Tarjeta};
pub(crate) use comun::paquete::PUERTO_SALUDO;
use escudo::Escudo;
use juegos::{Ademas, ErrorAbrir, ErrorAgregar, Juego, Sitio, Vigia};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::net::UdpSocket;

/// La red de esta PC.
pub trait Equipo: Send + Sync {
    fn abrir_tarjeta(
        &self,
        config: Config,
        avisos: Avisos,
    ) -> Futuro<'_, Result<Arc<dyn Tarjeta>, Fallo>>;
    /// Las redes que ya usa. Puede tardar unos milisegundos.
    fn redes(&self) -> Vec<Red>;
    /// Las direcciones de sus tarjetas, contando la de la burbuja.
    fn direcciones(&self) -> Vec<Red> {
        vec![]
    }
    /// Un filtro nuevo para esa dirección. Lee quién escucha: puede tardar.
    fn escudo(&self, ip: Ipv4Addr) -> Escudo;
    /// Un socket de los de cualquier programa, para probar la red por el mismo camino que un juego.
    fn oreja(&self, ip: Ipv4Addr) -> Futuro<'_, io::Result<Arc<dyn Oreja>>>;
    /// Dónde abre sus puertos el servidor de una cápsula, si mi dirección en la burbuja es `ip`.
    fn ip_de_servidores(&self, ip: Ipv4Addr) -> Ipv4Addr {
        ip
    }
    /// Si un corte dejó puesto algo de Burbuja. Puede tardar décimas de segundo.
    fn hay_restos(&self) -> bool;
    /// Lo quita. Pide permiso a la persona, y no se puede con la tarjeta puesta.
    fn quitar_restos(&self) -> Futuro<'_, Result<(), Fallo>>;
}

pub trait Oreja: Send + Sync {
    /// Le grita a toda la burbuja.
    fn gritar<'a>(&'a self, datos: &'a [u8]) -> Futuro<'a, io::Result<()>>;
    /// Lo siguiente que se oyó, y de quién. Un error es el final.
    fn oir(&self) -> Futuro<'_, io::Result<(Ipv4Addr, Vec<u8>)>>;
}

/// Los juegos de esta PC. Todo puede tardar: se llama desde un hilo aparte.
pub trait Ludoteca: Send + Sync {
    fn buscar(&self) -> Vec<Juego>;
    fn agregar(&self, archivo: &Path, nombre: Option<&str>) -> Result<Juego, ErrorAgregar>;
    /// Si el programa de uno puesto a mano sigue en su sitio.
    fn sitio(&self, _: &Juego) -> Sitio {
        Sitio::Esta
    }
    fn abrir(&self, juego: &Juego, extra: &[String]) -> Result<Option<u32>, ErrorAbrir>;
    /// Lo mismo con un emulador, que además tiene que poder leer esas carpetas.
    fn abrir_emulador(
        &self,
        programa: &Juego,
        argumentos: &[String],
        _ve: &[&Path],
    ) -> Result<Option<u32>, ErrorAbrir> {
        self.abrir(programa, argumentos)
    }
    fn abierto(&self, juego: &Juego) -> bool;
    /// Cuáles de todos estos lo están sin duda, por su identificador.
    fn abiertos(&self, juegos: &[Juego]) -> Vec<String> {
        let abiertos = juegos.iter().filter(|j| self.abierto(j));
        abiertos.map(|j| j.id.clone()).collect()
    }
    /// Guarda en `destino` el icono de un programa. Falso si no tiene.
    fn icono(&self, programa: &Path, destino: &Path) -> bool;
}

pub(crate) struct EstaPc;
impl Equipo for EstaPc {
    fn abrir_tarjeta(
        &self,
        config: Config,
        avisos: Avisos,
    ) -> Futuro<'_, Result<Arc<dyn Tarjeta>, Fallo>> {
        Box::pin(adaptador::abrir(config, avisos))
    }
    fn redes(&self) -> Vec<Red> {
        redes::de_esta_pc()
    }
    fn direcciones(&self) -> Vec<Red> {
        adaptador::direcciones()
    }
    fn escudo(&self, ip: Ipv4Addr) -> Escudo {
        Escudo::nuevo(ip)
    }
    fn oreja(&self, ip: Ipv4Addr) -> Futuro<'_, io::Result<Arc<dyn Oreja>>> {
        Box::pin(async move {
            // En Linux, un socket atado a una sola dirección no oye los avisos a todos.
            let donde = if cfg!(windows) {
                ip
            } else {
                Ipv4Addr::UNSPECIFIED
            };
            let mut intentos = 0;
            let socket = loop {
                match UdpSocket::bind((donde, PUERTO_SALUDO)).await {
                    Ok(s) => break s,
                    // Recién puesta, la tarjeta tarda un poco en tener su dirección.
                    Err(e) if intentos == 20 => return Err(e),
                    Err(_) => tokio::time::sleep(Duration::from_millis(250)).await,
                }
                intentos += 1;
            };
            socket.set_broadcast(true)?;
            Ok(Arc::new(DeVerdad { socket, ip }) as Arc<dyn Oreja>)
        })
    }
    fn hay_restos(&self) -> bool {
        adaptador::hay_restos()
    }
    fn quitar_restos(&self) -> Futuro<'_, Result<(), Fallo>> {
        Box::pin(adaptador::quitar_de_esta_pc())
    }
}

struct DeVerdad {
    socket: UdpSocket,
    ip: Ipv4Addr,
}
impl Oreja for DeVerdad {
    fn gritar<'a>(&'a self, datos: &'a [u8]) -> Futuro<'a, io::Result<()>> {
        Box::pin(async {
            let [a, b, c, _] = self.ip.octets();
            self.socket
                .send_to(datos, (Ipv4Addr::new(a, b, c, 255), PUERTO_SALUDO))
                .await
                .map(drop)
        })
    }
    fn oir(&self) -> Futuro<'_, io::Result<(Ipv4Addr, Vec<u8>)>> {
        Box::pin(async {
            let mut b = [0u8; 64];
            loop {
                match self.socket.recv_from(&mut b).await {
                    Ok((n, SocketAddr::V4(de)))
                        if de.ip().octets()[..3] == self.ip.octets()[..3] =>
                    {
                        return Ok((*de.ip(), b.get(..n).unwrap_or_default().to_vec()));
                    }
                    Ok(_) => {}
                    // Windows avisa aquí de que un envío anterior no llegó, o de que el mensaje no cabía: el socket sigue bien.
                    Err(e)
                        if matches!(e.raw_os_error(), Some(10040 | 10052 | 10054))
                            && cfg!(windows) => {}
                    Err(e) => return Err(e),
                }
            }
        })
    }
}

#[derive(Default)]
pub(crate) struct MisJuegos {
    vigia: Mutex<Vigia>,
}
impl MisJuegos {
    fn vigia(&self) -> MutexGuard<'_, Vigia> {
        self.vigia.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
impl Ludoteca for MisJuegos {
    fn buscar(&self) -> Vec<Juego> {
        juegos::buscar()
    }
    fn agregar(&self, archivo: &Path, nombre: Option<&str>) -> Result<Juego, ErrorAgregar> {
        juegos::agregar(archivo, nombre)
    }
    fn sitio(&self, juego: &Juego) -> Sitio {
        let programa = juego.programa.as_deref();
        programa.map_or(Sitio::Esta, juegos::sitio)
    }
    fn abrir(&self, juego: &Juego, extra: &[String]) -> Result<Option<u32>, ErrorAbrir> {
        juegos::abrir(juego, extra)
    }
    fn abrir_emulador(
        &self,
        programa: &Juego,
        argumentos: &[String],
        ve: &[&Path],
    ) -> Result<Option<u32>, ErrorAbrir> {
        let ademas = Ademas {
            argumentos,
            ambiente: &[piloto::dolphin::AMBIENTE],
            carpetas: ve,
        };
        juegos::abrir_con(programa, &ademas)
    }
    fn abierto(&self, juego: &Juego) -> bool {
        self.vigia().abierto(juego)
    }
    fn abiertos(&self, juegos: &[Juego]) -> Vec<String> {
        self.vigia().abiertos(juegos)
    }
    fn icono(&self, programa: &Path, destino: &Path) -> bool {
        juegos::icono(programa, destino).unwrap_or(false)
    }
}
