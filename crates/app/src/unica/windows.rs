//! Una tubería con nombre que solo la misma persona puede abrir, y nunca desde otra computadora.
use super::{PLAZO, Puesto, Recado, TURNO};
use anyhow::{Context, ensure};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE,
        GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    },
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            SDDL_REVISION_1,
        },
        EqualSid, GetTokenInformation, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    },
    Storage::FileSystem::{
        CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
        SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
    },
    System::{
        Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
            PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
            PeekNamedPipe, WaitNamedPipeW,
        },
        Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
    UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, GetForegroundWindow, GetWindowThreadProcessId,
    },
};

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// La ruta de la tubería, terminada en cero.
pub type Sitio = Vec<u16>;
pub fn sitio(datos: &Path) -> Sitio {
    ancho(&format!(r"\\.\pipe\{}", super::nombre_de(datos)))
}
fn fallo() -> io::Error {
    io::Error::last_os_error()
}

/// A nombre de quién corre un proceso. Guarda el bloque completo porque el SID apunta hacia adentro de él.
struct Dueno(Vec<u64>);
impl Dueno {
    fn de(proceso: HANDLE) -> io::Result<Dueno> {
        // SAFETY: cada llamada recibe un búfer propio con su largo real; el testigo se cierra al soltar `t`.
        unsafe {
            let mut t: HANDLE = null_mut();
            if OpenProcessToken(proceso, TOKEN_QUERY, &mut t) == 0 {
                return Err(fallo());
            }
            let t = OwnedHandle::from_raw_handle(t);
            let mut largo = 0;
            GetTokenInformation(t.as_raw_handle(), TokenUser, null_mut(), 0, &mut largo);
            // De 8 en 8 bytes para que la estructura quede alineada.
            let mut v = vec![
                0u64;
                (largo as usize)
                    .div_ceil(8)
                    .max(size_of::<TOKEN_USER>().div_ceil(8))
            ];
            if GetTokenInformation(
                t.as_raw_handle(),
                TokenUser,
                v.as_mut_ptr().cast(),
                (v.len() * 8) as u32,
                &mut largo,
            ) == 0
            {
                return Err(fallo());
            }
            Ok(Dueno(v))
        }
    }
    fn yo() -> io::Result<Dueno> {
        // SAFETY: devuelve un seudoidentificador constante que no hay que cerrar.
        Self::de(unsafe { GetCurrentProcess() })
    }
    fn sid(&self) -> PSID {
        // SAFETY: `de` solo construye bloques que el sistema llenó con un TOKEN_USER.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }
    fn texto(&self) -> io::Result<String> {
        // SAFETY: el SID es válido; la cadena la reserva el sistema, termina en cero y se libera aquí.
        unsafe {
            let mut p: *mut u16 = null_mut();
            if ConvertSidToStringSidW(self.sid(), &mut p) == 0 {
                return Err(fallo());
            }
            let largo = (0..).take_while(|&i| *p.add(i) != 0).count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, largo));
            LocalFree(p.cast());
            Ok(s)
        }
    }
}

pub struct Oido(OwnedHandle);

impl Oido {
    pub fn nuevo(sitio: &Sitio) -> anyhow::Result<Self> {
        // Protegida, sin herencia, y con permiso solo para la propia persona.
        let sddl = ancho(&format!("D:P(A;;GA;;;{})", Dueno::yo()?.texto()?));
        // SAFETY: las cadenas terminan en cero y viven hasta el final; el descriptor se libera después de usarse.
        let t = unsafe {
            let mut permisos = null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                SDDL_REVISION_1,
                &mut permisos,
                null_mut(),
            ) == 0
            {
                return Err(fallo()).context("no se pudieron armar los permisos");
            }
            let sa = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: permisos,
                bInheritHandle: 0,
            };
            // La primera instancia o nada: si alguien ya puso una tubería con este nombre, no se comparte con él.
            let modo = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
            let t = CreateNamedPipeW(
                sitio.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                modo,
                1,
                16,
                4096,
                0,
                &sa,
            );
            let error = fallo();
            LocalFree(permisos);
            if t == INVALID_HANDLE_VALUE {
                return Err(error).context("no se pudo crear la tubería");
            }
            OwnedHandle::from_raw_handle(t)
        };
        Ok(Oido(t))
    }

    /// Espera a la siguiente copia y lee su recado.
    pub fn siguiente(&self, puesto: &Puesto) -> anyhow::Result<Option<Recado>> {
        let t = self.0.as_raw_handle();
        // SAFETY: tubería propia y viva, sin operaciones traslapadas.
        unsafe {
            if ConnectNamedPipe(t, null_mut()) == 0 {
                match GetLastError() {
                    ERROR_PIPE_CONNECTED => {}
                    // Se conectó y se fue antes de que la atendiéramos.
                    ERROR_NO_DATA => {
                        DisconnectNamedPipe(t);
                        return Ok(None);
                    }
                    _ => return Err(fallo().into()),
                }
            }
        }
        let hasta = Instant::now() + TURNO;
        let recado = super::desempacar(|b| leer(t, b, hasta));
        let (contesta, recado) = super::acusar(recado, puesto);
        if contesta.is_some_and(|c| escribir(t, &[c]).is_ok()) {
            // Al desconectar se pierde lo que no haya leído: se espera a que cuelgue ella.
            let _ = leer(t, &mut [0u8], Instant::now() + TURNO);
        }
        // SAFETY: como arriba.
        unsafe { DisconnectNamedPipe(t) };
        Ok(recado)
    }
}

/// Llena `b` o falla al cumplirse el plazo. Mira antes de leer para no quedarse esperando a quien no habla.
fn leer(t: HANDLE, b: &mut [u8], hasta: Instant) -> io::Result<()> {
    let mut hechos = 0;
    while hechos < b.len() {
        let mut hay = 0;
        // SAFETY: solo pide la cuenta de bytes disponibles.
        if unsafe { PeekNamedPipe(t, null_mut(), 0, null_mut(), &mut hay, null_mut()) } == 0 {
            return Err(fallo());
        }
        if hay == 0 {
            if Instant::now() >= hasta {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(4));
            continue;
        }
        let resto = &mut b[hechos..];
        let mut leidos = 0;
        // SAFETY: el búfer es propio y se pasa su largo.
        if unsafe {
            ReadFile(
                t,
                resto.as_mut_ptr(),
                resto.len() as u32,
                &mut leidos,
                null_mut(),
            )
        } == 0
        {
            return Err(fallo());
        }
        hechos += leidos as usize;
    }
    Ok(())
}

fn escribir(t: HANDLE, b: &[u8]) -> io::Result<()> {
    let mut escritos = 0;
    // SAFETY: el búfer es propio y se pasa su largo.
    let bien = unsafe { WriteFile(t, b.as_ptr(), b.len() as u32, &mut escritos, null_mut()) };
    if bien == 0 || escritos as usize != b.len() {
        Err(fallo())
    } else {
        Ok(())
    }
}

/// Con la primera copia. Devuelve también su proceso.
pub fn conectar(sitio: &Sitio) -> anyhow::Result<(OwnedHandle, u32)> {
    let hasta = Instant::now() + Duration::from_millis(100);
    // Con «identificación» quien esté del otro lado puede saber quién soy, pero no actuar en mi nombre.
    // SAFETY: la ruta termina en cero.
    let t = unsafe {
        loop {
            let t = CreateFileW(
                sitio.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                null(),
                OPEN_EXISTING,
                SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                null_mut(),
            );
            // Atiende de una en una: si está con otra, se le espera un momento.
            let ocupada = t == INVALID_HANDLE_VALUE && GetLastError() == ERROR_PIPE_BUSY;
            if !ocupada || Instant::now() >= hasta {
                break t;
            }
            WaitNamedPipeW(sitio.as_ptr(), 100);
        }
    };
    if t == INVALID_HANDLE_VALUE {
        return Err(fallo()).context("la otra copia no contesta");
    }
    let mut pid = 0;
    // SAFETY: tubería recién abierta y sin otro dueño; el proceso se cierra al soltar `p`; los dos SID viven durante la
    // comparación.
    let t = unsafe {
        let t = OwnedHandle::from_raw_handle(t);
        if GetNamedPipeServerProcessId(t.as_raw_handle(), &mut pid) == 0 {
            return Err(fallo().into());
        }
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return Err(fallo()).context("no se sabe quién está del otro lado");
        }
        let p = OwnedHandle::from_raw_handle(p);
        ensure!(
            EqualSid(Dueno::de(p.as_raw_handle())?.sid(), Dueno::yo()?.sid()) != 0,
            "del otro lado hay otra persona"
        );
        t
    };
    Ok((t, pid))
}

/// Devuelve lo que contestó la otra copia, y su proceso.
pub fn entregar(sitio: &Sitio, recado: &[u8]) -> anyhow::Result<(u8, u32)> {
    let (t, pid) = conectar(sitio)?;
    // Windows solo deja pasar al frente a quien tiene el turno; se lo cedemos a la primera copia.
    // SAFETY: no recibe punteros.
    unsafe { AllowSetForegroundWindow(pid) };
    escribir(t.as_raw_handle(), recado)?;
    let mut contesta = [0u8];
    leer(t.as_raw_handle(), &mut contesta, Instant::now() + PLAZO)
        .context("la otra copia no aceptó el recado")?;
    Ok((contesta[0], pid))
}

/// Si la ventana que la persona tiene al frente es de ese proceso.
pub fn al_frente(proceso: u32) -> bool {
    let mut suya = 0;
    // SAFETY: el número es propio, y si no hay ninguna ventana al frente se queda en cero.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut suya) };
    suya == proceso
}

#[cfg(test)]
mod pruebas {
    use super::super::{Modo, RECIBIDO, empacar};
    use super::*;
    use std::{sync::Mutex, thread};

    const ENLACE: &str = "burbuja://sala/x";

    fn oido(nombre: &str) -> (Sitio, Oido, Puesto) {
        let sitio = sitio(&crate::sistema::carpeta_de_prueba(nombre));
        let oido = Oido::nuevo(&sitio).unwrap();
        let puesto = Puesto {
            modo: Mutex::new(Modo::Abierta),
            version: [0, 1, 0],
        };
        (sitio, oido, puesto)
    }
    fn recado() -> Vec<u8> {
        empacar([0, 1, 0], Some(ENLACE))
    }

    /// Con la PC cargada, entre un paso y otro de la segunda copia puede pasar un segundo.
    #[test]
    fn una_copia_lenta_recibe_su_respuesta_y_su_enlace_llega() {
        let (sitio, oido, puesto) = oido("unica-lenta");
        let lenta = thread::spawn(move || {
            let (t, _) = conectar(&sitio).unwrap();
            let un_rato = || thread::sleep(Duration::from_secs(1));
            un_rato();
            escribir(t.as_raw_handle(), &recado()).unwrap();
            un_rato();
            let mut contesta = [0u8];
            leer(t.as_raw_handle(), &mut contesta, Instant::now() + PLAZO).map(|()| contesta[0])
        });
        let llega = oido.siguiente(&puesto).unwrap();
        assert_eq!(llega, Some(Recado::Enlace(ENLACE.into())));
        assert_eq!(lenta.join().unwrap().unwrap(), RECIBIDO);
    }

    #[test]
    fn quien_no_cuelga_no_deja_afuera_a_los_demas() {
        let (sitio, oido, puesto) = oido("unica-no-cuelga");
        let (pegada, _) = conectar(&sitio).unwrap();
        escribir(pegada.as_raw_handle(), &recado()).unwrap();
        let otra = thread::spawn(move || {
            loop {
                match entregar(&sitio, &recado()) {
                    Ok((dice, _)) => return dice,
                    Err(_) => thread::sleep(Duration::from_millis(30)),
                }
            }
        });
        for _ in 0..2 {
            assert!(oido.siguiente(&puesto).unwrap().is_some());
        }
        assert_eq!(otra.join().unwrap(), RECIBIDO);
        drop(pegada);
    }
}
