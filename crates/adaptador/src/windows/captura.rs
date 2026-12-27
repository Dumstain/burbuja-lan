//! Avisos que un juego manda por otra tarjeta: porque se ató a ella, o porque Windows la eligió. Se leen con un socket
//! crudo por cada dirección de la PC, sin controlador y sin modo promiscuo.
use super::{
    nucleo::{Evento, esperar},
    red,
};
use crate::avisos::Fisica;
use std::{
    io,
    os::windows::io::AsRawHandle,
    ptr::null_mut,
    sync::Once,
    time::{Duration, Instant},
};
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, FD_READ, INVALID_SOCKET, IPPROTO_IP, IPPROTO_UDP, RCVALL_IPLEVEL, SIO_RCVALL,
    SO_RCVBUF, SOCK_RAW, SOCKADDR_IN, SOCKET, SOL_SOCKET, WSADATA, WSAEventSelect, WSAIoctl,
    WSAStartup, bind, closesocket, recv, setsockopt, socket,
};

/// Cada cuánto se mira si la PC cambió de red.
const REPASO: Duration = Duration::from_secs(3);
const MAX_TARJETAS: usize = 16;
/// Cuántos paquetes se leen de una tarjeta antes de atender a las demás.
const TURNO: usize = 128;

struct Crudo {
    s: SOCKET,
    de: Fisica,
}
impl Drop for Crudo {
    fn drop(&mut self) {
        // SAFETY: es nuestro y se cierra una sola vez.
        unsafe { closesocket(self.s) };
    }
}
impl Crudo {
    fn abrir(de: Fisica, hay_algo: &Evento) -> io::Result<Self> {
        // Pidiendo solo UDP se evita copiar aquí todas las descargas de la PC. Si alguna versión de Windows no deja
        // capturar así, se pide todo: el filtro es el mismo.
        Self::con(de, hay_algo, IPPROTO_UDP).or_else(|_| Self::con(de, hay_algo, IPPROTO_IP))
    }
    fn con(de: Fisica, hay_algo: &Evento, protocolo: i32) -> io::Result<Self> {
        let bien = |r: i32| {
            if r == 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        };
        let mut lugar = SOCKADDR_IN {
            sin_family: AF_INET,
            ..Default::default()
        };
        lugar.sin_addr.S_un.S_addr = u32::from_ne_bytes(de.ip.octets());
        let (modo, cola, mut n) = (RCVALL_IPLEVEL, 256 * 1024i32, 0);
        // SAFETY: cada puntero va con el tamaño de lo que apunta, y todo vive durante su llamada.
        unsafe {
            let s = socket(AF_INET as i32, SOCK_RAW, protocolo);
            if s == INVALID_SOCKET {
                return Err(io::Error::last_os_error());
            }
            let c = Crudo { s, de };
            bien(bind(
                s,
                (&raw const lugar).cast(),
                size_of_val(&lugar) as i32,
            ))?;
            setsockopt(s, SOL_SOCKET, SO_RCVBUF, (&raw const cola).cast(), 4);
            bien(WSAIoctl(
                s,
                SIO_RCVALL,
                (&raw const modo).cast(),
                4,
                null_mut(),
                0,
                &mut n,
                null_mut(),
                None,
            ))?;
            bien(WSAEventSelect(
                s,
                hay_algo.asa().as_raw_handle() as isize,
                FD_READ as i32,
            ))?;
            Ok(c)
        }
    }
    /// `Ok(None)`: por ahora no hay más. Un error es que esa tarjeta ya no sirve y hay que volver a abrirla.
    fn leer<'a>(&self, en: &'a mut [u8]) -> io::Result<Option<&'a [u8]>> {
        // SAFETY: se le dice el tamaño real de `en`.
        let n = unsafe { recv(self.s, en.as_mut_ptr(), en.len() as i32, 0) };
        if let Ok(n) = usize::try_from(n) {
            return Ok(en.get(..n));
        }
        let e = io::Error::last_os_error();
        if e.kind() == io::ErrorKind::WouldBlock {
            Ok(None)
        } else {
            Err(e)
        }
    }
}

fn encender_winsock() {
    static UNA: Once = Once::new();
    UNA.call_once(|| {
        let mut d = WSADATA::default();
        // SAFETY: salida válida. No se apaga nunca: dura lo que dura el proceso.
        unsafe { WSAStartup(0x0202, &mut d) };
    });
}

/// Le enseña a `cada` todo el UDP que pasa por las demás tarjetas, hasta que se ponga `fin`. Quien recibe filtra.
/// Si no se puede capturar en una tarjeta, se sigue con las otras y se insiste en el siguiente repaso.
pub fn vigilar(nuestra: u64, fin: &Evento, cada: &mut dyn FnMut(&[u8], Fisica)) {
    encender_winsock();
    let Ok(hay_algo) = Evento::suelto() else {
        return;
    };
    let mut abiertos: Vec<Crudo> = vec![];
    let mut repaso = Instant::now();
    let mut b = vec![0u8; 64 * 1024];
    loop {
        if Instant::now() >= repaso {
            repaso = Instant::now() + REPASO;
            let ahora = red::fisicas(nuestra);
            abiertos.retain(|c| ahora.contains(&c.de));
            for f in ahora {
                if abiertos.len() < MAX_TARJETAS && !abiertos.iter().any(|c| c.de == f) {
                    abiertos.extend(Crudo::abrir(f, &hay_algo));
                }
            }
        }
        let mut quedan = false;
        abiertos.retain(|c| {
            for _ in 0..TURNO {
                match c.leer(&mut b) {
                    Ok(Some(p)) => cada(p, c.de),
                    Ok(None) => return true,
                    Err(_) => return false,
                }
            }
            quedan = true;
            true
        });
        let tope = if quedan {
            Duration::ZERO
        } else {
            repaso.saturating_duration_since(Instant::now())
        };
        if esperar(&[fin.asa(), hay_algo.asa()], Some(tope)) == Some(0) {
            return;
        }
    }
}

/// Si ahora mismo se puede capturar en alguna tarjeta. Para contarlo en el registro.
pub fn se_puede(nuestra: u64) -> Result<(), io::Error> {
    encender_winsock();
    let hay_algo = Evento::suelto()?;
    let mut ultimo = Ok(());
    for f in red::fisicas(nuestra) {
        match Crudo::abrir(f, &hay_algo) {
            Ok(_) => return Ok(()),
            Err(e) => ultimo = Err(e),
        }
    }
    ultimo
}
