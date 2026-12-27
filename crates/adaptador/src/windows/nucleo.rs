//! Lo que usan las demás piezas de Windows: textos anchos, esperas, permisos escritos y códigos de salida.
use crate::Fallo;
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    ptr::{null, null_mut},
    sync::Once,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{LocalFree, WAIT_OBJECT_0},
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    },
    System::{
        Com::CoIncrementMTAUsage,
        SystemInformation::GetSystemDirectoryW,
        Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects},
    },
};

/// Con qué número sale el ayudante. Solo importa si murió antes de poder hablar por la tubería.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Codigo {
    Bien = 0,
    MalLlamado = 2,
    /// Quien espera al otro lado no es Burbuja, o ya no está.
    AppAjena = 3,
    YaHayOtra = 4,
    NoCompatible = 5,
    RedOcupada = 6,
    Sistema = 7,
    /// Otro programa (una VPN, por ejemplo) está usando el mismo controlador.
    ControladorEnUso = 8,
    /// Alguna regla del firewall sigue puesta, o no se pudo mirar.
    ReglasPuestas = 9,
}
impl Codigo {
    pub fn de(f: &Fallo) -> Self {
        match f {
            Fallo::YaHayOtra => Codigo::YaHayOtra,
            Fallo::NoCompatible => Codigo::NoCompatible,
            Fallo::RedOcupada => Codigo::RedOcupada,
            Fallo::PermisoNegado | Fallo::Sistema(_) => Codigo::Sistema,
        }
    }
    pub fn a_fallo(n: u32) -> Fallo {
        match n {
            4 => Fallo::YaHayOtra,
            5 => Fallo::NoCompatible,
            6 => Fallo::RedOcupada,
            8 => Fallo::Sistema("otro programa está usando el mismo controlador de red; ciérralo y vuelve a intentar".into()),
            9 => Fallo::Sistema(format!("no se pudo comprobar que se quitaran las reglas del Firewall de Windows; puede que siga alguna «{}»", super::cortafuegos::nombre())),
            n => Fallo::Sistema(format!("el ayudante salió con el código {n}")),
        }
    }
}

/// `que`: lo que se intentaba, para el registro.
pub fn sistema(que: &str, e: io::Error) -> Fallo {
    Fallo::Sistema(format!("no se pudo {que}: {e}"))
}
/// Para las funciones que devuelven el error en vez de dejarlo en `GetLastError`.
pub fn sin_error(n: u32) -> io::Result<()> {
    if n == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(n as i32))
    }
}

pub fn ancho(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

/// System32, preguntado a Windows y no a una variable de entorno.
pub fn carpeta_del_sistema() -> io::Result<PathBuf> {
    let mut b = [0u16; 512];
    // SAFETY: se le dice el tamaño real de `b`; devuelve lo escrito, o lo que haría falta si no cupo.
    let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
    match b.get(..n) {
        Some(r) if n > 0 => Ok(OsString::from_wide(r).into()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Deja COM abierto para todo el proceso. No se cierra nunca: otros hilos (iroh, al preguntar por WMI) usan el que haya sin
/// abrir el suyo, y si alguien lo cierra a media pregunta el proceso se cae.
pub fn com_para_siempre() {
    static UNA: Once = Once::new();
    UNA.call_once(|| {
        let mut cuenta = null_mut();
        // SAFETY: la salida es válida. Si falla, quien use COM recibirá su propio error.
        unsafe { CoIncrementMTAUsage(&mut cuenta) };
    });
}

/// Un interruptor de Windows que se puede esperar junto con otras cosas.
pub struct Evento(OwnedHandle);
impl Evento {
    /// Se queda puesto hasta el final: sirve para avisar a varios hilos.
    pub fn fijo() -> io::Result<Self> {
        Self::nuevo(true)
    }
    /// Se quita solo al despertar a alguien.
    pub fn suelto() -> io::Result<Self> {
        Self::nuevo(false)
    }
    fn nuevo(fijo: bool) -> io::Result<Self> {
        // SAFETY: sin nombre ni atributos; el resultado se comprueba antes de adueñarse de él.
        unsafe {
            let h = CreateEventW(null(), fijo as i32, 0, null());
            if h.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(Evento(OwnedHandle::from_raw_handle(h)))
            }
        }
    }
    pub fn poner(&self) {
        // SAFETY: el evento vive mientras viva `self`.
        unsafe { SetEvent(self.0.as_raw_handle()) };
    }
    pub fn puesto(&self) -> bool {
        esperar(&[self.asa()], Some(Duration::ZERO)).is_some()
    }
    pub fn asa(&self) -> BorrowedHandle<'_> {
        self.0.as_handle()
    }
}

/// Espera a que se ponga alguno y dice cuál: si hay varios, el primero de la lista. `None`: se acabó el tiempo.
pub fn esperar(cuales: &[BorrowedHandle], tope: Option<Duration>) -> Option<usize> {
    let ms = tope.map_or(INFINITE, |t| t.as_millis().min(INFINITE as u128 - 1) as u32);
    // SAFETY: un BorrowedHandle está abierto y se guarda igual que un HANDLE; el largo de la lista es el que se dice.
    let r = unsafe { WaitForMultipleObjects(cuales.len() as u32, cuales.as_ptr().cast(), 0, ms) };
    let i = r.wrapping_sub(WAIT_OBJECT_0) as usize;
    // Un proceso que era dueño de un mutex y murió cuenta como que ya terminó (WAIT_ABANDONED).
    [i, r.wrapping_sub(0x80) as usize]
        .into_iter()
        .find(|i| *i < cuales.len())
}

/// Quién puede tocar un objeto, escrito en SDDL.
pub struct Permisos(PSECURITY_DESCRIPTOR);
impl Permisos {
    pub fn de(sddl: &str) -> io::Result<Self> {
        let mut p = null_mut();
        // SAFETY: el texto termina en cero y `p` recibe memoria que se libera en `Drop`.
        let bien = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                ancho(sddl).as_ptr(),
                SDDL_REVISION_1,
                &mut p,
                null_mut(),
            )
        };
        if bien == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(Permisos(p))
        }
    }
    /// Vale mientras viva `self`.
    pub fn atributos(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0,
            bInheritHandle: 0,
        }
    }
}
impl Drop for Permisos {
    fn drop(&mut self) {
        // SAFETY: lo reservó Windows con LocalAlloc y nadie más lo tiene.
        unsafe { LocalFree(self.0) };
    }
}
