//! La tubería. La app la crea con tokio; el ayudante la usa con esperas propias, sin tokio, para mover paquetes en el
//! mismo hilo que los saca de la tarjeta.
use super::nucleo::{Evento, Permisos, ancho, esperar, sistema};
use crate::{Fallo, mensaje::LOTE};
use std::{
    io,
    os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle},
    ptr::null,
    time::{Duration, Instant},
};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::{
    Foundation::{ERROR_IO_PENDING, ERROR_PIPE_BUSY, HANDLE, INVALID_HANDLE_VALUE},
    Security::Cryptography::ProcessPrng,
    Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, ReadFile, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT, WriteFile,
    },
    System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
};

const PRINCIPIO: &str = "burbuja-";
/// Leer y escribir, sin poder crear otra instancia de la tubería (`GENERIC_WRITE` sí lo permitiría).
const LEER_Y_ESCRIBIR: u32 = 0x0012_019B;

/// 32 cifras hexadecimales al azar.
pub fn azar() -> Result<String, Fallo> {
    let mut b = [0u8; 16];
    // SAFETY: escribe exactamente los 16 bytes de `b`.
    if unsafe { ProcessPrng(b.as_mut_ptr(), b.len()) } == 0 {
        return Err(Fallo::Sistema("Windows no dio números al azar".into()));
    }
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn nombre_al_azar() -> Result<String, Fallo> {
    Ok(PRINCIPIO.to_string() + &azar()?)
}
/// Solo el nombre que arma [`nombre_al_azar`]: nada que pueda apuntar a otra computadora ni a otro objeto.
pub fn nombre_valido(n: &str) -> bool {
    n.strip_prefix(PRINCIPIO)
        .is_some_and(|r| r.len() == 32 && r.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}
fn ruta(nombre: &str) -> String {
    format!(r"\\.\pipe\{nombre}")
}

/// Solo entran esta persona y los administradores (por si el permiso lo da otra cuenta), nunca desde la red.
pub fn crear(nombre: &str) -> io::Result<NamedPipeServer> {
    let yo = super::quien::mi_sid()?;
    let permisos = Permisos::de(&format!(
        "D:P(A;;{LEER_Y_ESCRIBIR:#x};;;{yo})(A;;{LEER_Y_ESCRIBIR:#x};;;BA)"
    ))?;
    let mut atributos = permisos.atributos();
    let mut opciones = ServerOptions::new();
    opciones
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .max_instances(1);
    opciones
        .in_buffer_size(LOTE as u32)
        .out_buffer_size(LOTE as u32);
    // SAFETY: `atributos` es un SECURITY_ATTRIBUTES válido y vive durante la llamada, igual que `permisos`.
    unsafe {
        opciones.create_with_security_attributes_raw(ruta(nombre), (&raw mut atributos).cast())
    }
}

/// El extremo del ayudante.
pub struct Tubo(OwnedHandle);
impl Tubo {
    /// Si está ocupada insiste: puede ser un intruso al que la app está echando.
    pub fn conectar(nombre: &str) -> Result<Self, Fallo> {
        let (ruta, limite) = (
            ancho(ruta(nombre)),
            Instant::now() + Duration::from_secs(15),
        );
        // SQOS con «identificación»: el dueño de la tubería puede saber quién soy, no actuar con mis permisos.
        let banderas = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
        loop {
            // SAFETY: la ruta termina en cero; el resultado se comprueba antes de adueñarse de él.
            let h = unsafe {
                CreateFileW(
                    ruta.as_ptr(),
                    LEER_Y_ESCRIBIR,
                    0,
                    null(),
                    OPEN_EXISTING,
                    banderas,
                    std::ptr::null_mut(),
                )
            };
            if h != INVALID_HANDLE_VALUE {
                // SAFETY: recién abierto y sin otro dueño.
                return Ok(Tubo(unsafe { OwnedHandle::from_raw_handle(h) }));
            }
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_PIPE_BUSY as i32) || Instant::now() > limite {
                return Err(sistema("abrir la tubería", e));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    pub fn crudo(&self) -> HANDLE {
        self.0.as_raw_handle()
    }
    /// Una mano para leer o escribir. Cada hilo necesita la suya. `cortes`: si se pone alguno, lo pendiente se abandona.
    pub fn mano<'a>(&'a self, cortes: &'a [BorrowedHandle<'a>]) -> io::Result<Mano<'a>> {
        Ok(Mano {
            tubo: self,
            listo: Evento::fijo()?,
            cortes,
        })
    }
}

pub struct Mano<'a> {
    tubo: &'a Tubo,
    listo: Evento,
    cortes: &'a [BorrowedHandle<'a>],
}
impl Mano<'_> {
    /// Cuántos bytes llegaron: nunca 0. Un error es que se cortó, o que alguien pidió terminar.
    pub fn leer(&mut self, en: &mut [u8]) -> io::Result<usize> {
        let (p, n) = (en.as_mut_ptr(), en.len() as u32);
        // SAFETY: `operar` no vuelve hasta que Windows terminó con la memoria y con el OVERLAPPED.
        match self.operar(|h, o| unsafe { ReadFile(h, p, n, std::ptr::null_mut(), o) })? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            n => Ok(n),
        }
    }
    pub fn escribir(&mut self, mut datos: &[u8]) -> io::Result<()> {
        while !datos.is_empty() {
            let (p, n) = (datos.as_ptr(), datos.len() as u32);
            // SAFETY: igual que en `leer`.
            let n = self.operar(|h, o| unsafe { WriteFile(h, p, n, std::ptr::null_mut(), o) })?;
            datos = datos.get(n..).unwrap_or_default();
        }
        Ok(())
    }
    /// Empieza una operación y espera a que termine o a que haya que cortar.
    fn operar(
        &mut self,
        empezar: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32,
    ) -> io::Result<usize> {
        let h = self.tubo.crudo();
        let mut o = OVERLAPPED {
            hEvent: self.listo.asa().as_raw_handle(),
            ..Default::default()
        };
        if empezar(h, &mut o) == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Err(e);
            }
            // Primero lo que ya llegó, y solo si no hay nada, los cortes.
            let esperas: Vec<_> = [self.listo.asa()]
                .into_iter()
                .chain(self.cortes.iter().copied())
                .collect();
            if esperar(&esperas, None) != Some(0) {
                // SAFETY: `o` es la operación en curso; abajo se espera a que Windows la suelte.
                unsafe { CancelIoEx(h, &o) };
            }
        }
        let mut n = 0;
        // SAFETY: espera (último argumento) a que la operación termine de verdad, aunque se haya cancelado.
        if unsafe { GetOverlappedResult(h, &o, &mut n, 1) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(n as usize)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        let (a, b) = (nombre_al_azar().unwrap(), nombre_al_azar().unwrap());
        assert!(nombre_valido(&a) && nombre_valido(&b) && a != b);
        for n in [
            "",
            "burbuja-",
            r"..\x",
            r"\\otra\pipe\burbuja-0123456789abcdef0123456789abcdef",
            &a[..39],
            &(a.clone() + "0"),
            &a.to_uppercase(),
            &a.replace("burbuja-", "burbuja_"),
        ] {
            assert!(!nombre_valido(n), "{n}");
        }
    }
}
