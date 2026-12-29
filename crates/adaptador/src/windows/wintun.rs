//! Wintun: solo las funciones que declara su `wintun.h`, sin nada más. Cada pieza conserva la anterior, así que al
//! soltarlas se cierran en el orden que Wintun exige: sesión, adaptador, biblioteca.
use super::nucleo::{ancho, sistema};
use crate::Fallo;
use std::{
    ffi::{CStr, c_void},
    io, mem,
    os::windows::io::BorrowedHandle,
    path::Path,
    ptr::NonNull,
    slice,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Devices::DeviceAndDriverInstallation::CMP_WaitNoPendingInstallEvents,
        Foundation::{ERROR_BAD_EXE_FORMAT, ERROR_NO_MORE_ITEMS, FreeLibrary, HANDLE, HMODULE},
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    },
    core::{GUID, PCWSTR},
};

/// Siempre el mismo: con uno nuevo cada vez, Windows guardaría un perfil de red por sala.
pub const GUID_TARJETA: GUID = GUID::from_u128(0x3f0f6f0e_7c1b_4b7a_9d1e_b0bb0b0a5a1a);
/// Lo que cabe esperando a que alguien lo lea. Potencia de dos, de 128 KiB a 64 MiB.
const ANILLO: u32 = 1024 * 1024;
/// ERROR_INF_IN_USE_BY_DEVICES: otro programa tiene una tarjeta con este controlador.
const CONTROLADOR_EN_USO: i32 = 0xE000_023D_u32 as i32;
/// Windows lo sigue dando por usado un momento después de que se va la última tarjeta.
const PARA_SOLTARLO: Duration = Duration::from_secs(5);
/// Milisegundos que se espera a que Windows termine de instalar. Lo pendiente puede ser de otro aparato.
const PARA_ASENTARSE: u32 = 5_000;

type Crudo = *mut c_void;
struct Funciones {
    crear: unsafe extern "system" fn(PCWSTR, PCWSTR, *const GUID) -> Crudo,
    cerrar: unsafe extern "system" fn(Crudo),
    quitar_controlador: unsafe extern "system" fn() -> i32,
    luid: unsafe extern "system" fn(Crudo, *mut u64),
    empezar: unsafe extern "system" fn(Crudo, u32) -> Crudo,
    terminar: unsafe extern "system" fn(Crudo),
    evento: unsafe extern "system" fn(Crudo) -> HANDLE,
    recibir: unsafe extern "system" fn(Crudo, *mut u32) -> *mut u8,
    soltar: unsafe extern "system" fn(Crudo, *const u8),
    apartar: unsafe extern "system" fn(Crudo, u32) -> *mut u8,
    enviar: unsafe extern "system" fn(Crudo, *const u8),
}

pub struct Dll {
    modulo: HMODULE,
    f: Funciones,
}
impl Dll {
    /// `ruta` debe ser absoluta y estar ya comprobada: ver [`super::carpeta`].
    pub fn cargar(ruta: &Path) -> Result<Self, Fallo> {
        debug_assert!(ruta.is_absolute());
        // SAFETY: la ruta termina en cero. Lo que la DLL necesite sale solo de la carpeta del sistema.
        let modulo = unsafe {
            LoadLibraryExW(
                ancho(ruta).as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        };
        if modulo.is_null() {
            let e = io::Error::last_os_error();
            return Err(match e.raw_os_error() {
                Some(n) if n == ERROR_BAD_EXE_FORMAT as i32 => Fallo::NoCompatible,
                _ => sistema("cargar wintun", e),
            });
        }
        // SAFETY: cada tipo de `Funciones` es la firma que da wintun.h 0.14.1 para ese nombre.
        match unsafe { buscar(modulo) } {
            Some(f) => Ok(Dll { modulo, f }),
            None => {
                // SAFETY: recién cargada y sin usar.
                unsafe { FreeLibrary(modulo) };
                Err(Fallo::Sistema("a wintun le faltan funciones".into()))
            }
        }
    }
    pub fn crear_adaptador(self) -> Result<Arc<Adaptador>, Fallo> {
        let nombre = ancho(comun::NOMBRE);
        // SAFETY: textos terminados en cero y GUID estático.
        let crear = || unsafe { (self.f.crear)(nombre.as_ptr(), nombre.as_ptr(), &GUID_TARJETA) };
        let mut h = crear();
        if h.is_null() {
            h = crear(); // si Windows la quita a medio crear, Wintun la da por perdida
        }
        if h.is_null() {
            Err(sistema("crear la tarjeta", io::Error::last_os_error()))
        } else {
            Ok(Arc::new(Adaptador { dll: self, h }))
        }
    }
    /// Lo desinstala de Windows. `Ok(false)`: otro programa lo sigue usando.
    pub fn quitar_controlador(&self) -> Result<bool, Fallo> {
        con_paciencia(PARA_SOLTARLO, || self.intentar_quitarlo())
    }
    fn intentar_quitarlo(&self) -> Result<bool, Fallo> {
        // SAFETY: sin argumentos.
        if unsafe { (self.f.quitar_controlador)() } != 0 {
            return Ok(true);
        }
        let e = io::Error::last_os_error();
        if e.raw_os_error() == Some(CONTROLADOR_EN_USO) {
            Ok(false)
        } else {
            Err(sistema("quitar el controlador", e))
        }
    }
}

/// Repite mientras conteste que sigue en uso, hasta que se acabe el plazo.
fn con_paciencia(
    plazo: Duration,
    mut intento: impl FnMut() -> Result<bool, Fallo>,
) -> Result<bool, Fallo> {
    let limite = Instant::now() + plazo;
    while !intento()? {
        if Instant::now() >= limite {
            return Ok(false);
        }
        sleep(Duration::from_millis(100));
    }
    Ok(true)
}

impl Drop for Dll {
    fn drop(&mut self) {
        // SAFETY: ya no queda ningún adaptador: son dueños de la biblioteca.
        unsafe { FreeLibrary(self.modulo) };
    }
}

/// # Safety
/// `modulo` tiene que ser wintun.dll.
unsafe fn buscar(modulo: HMODULE) -> Option<Funciones> {
    unsafe fn una<T>(modulo: HMODULE, nombre: &CStr) -> Option<T> {
        const { assert!(size_of::<T>() == size_of::<usize>()) };
        // SAFETY: `T` es un puntero a función (mismo tamaño) con la firma que corresponde a `nombre`.
        unsafe { GetProcAddress(modulo, nombre.as_ptr().cast()).map(|f| mem::transmute_copy(&f)) }
    }
    // SAFETY: lo promete quien llama.
    unsafe {
        Some(Funciones {
            crear: una(modulo, c"WintunCreateAdapter")?,
            cerrar: una(modulo, c"WintunCloseAdapter")?,
            quitar_controlador: una(modulo, c"WintunDeleteDriver")?,
            luid: una(modulo, c"WintunGetAdapterLUID")?,
            empezar: una(modulo, c"WintunStartSession")?,
            terminar: una(modulo, c"WintunEndSession")?,
            evento: una(modulo, c"WintunGetReadWaitEvent")?,
            recibir: una(modulo, c"WintunReceivePacket")?,
            soltar: una(modulo, c"WintunReleaseReceivePacket")?,
            apartar: una(modulo, c"WintunAllocateSendPacket")?,
            enviar: una(modulo, c"WintunSendPacket")?,
        })
    }
}

pub struct Adaptador {
    dll: Dll,
    h: Crudo,
}
// SAFETY: Wintun no cambia lo que guarda de una tarjeta después de crearla, y cerrarla exige ser su último dueño.
unsafe impl Send for Adaptador {}
unsafe impl Sync for Adaptador {}
impl Adaptador {
    pub fn luid(&self) -> u64 {
        let mut n = 0;
        // SAFETY: adaptador vivo; NET_LUID ocupa 8 bytes.
        unsafe { (self.dll.f.luid)(self.h, &mut n) };
        n
    }
    /// La tarjeta nueva pasa unos milisegundos marcada «por reinstalar». Si el servicio de Windows que instala aparatos la mira justo entonces,
    /// la quita y la vuelve a poner, y con ella se muere la sesión: por eso se le deja terminar antes.
    pub fn asentar(&self) {
        // SAFETY: solo espera.
        unsafe { CMP_WaitNoPendingInstallEvents(PARA_ASENTARSE) };
    }
    /// Una sesión a la vez.
    pub fn empezar(self: &Arc<Self>) -> Result<Sesion, Fallo> {
        // SAFETY: adaptador vivo y capacidad dentro de lo permitido.
        let h = unsafe { (self.dll.f.empezar)(self.h, ANILLO) };
        if h.is_null() {
            Err(sistema("encender la tarjeta", io::Error::last_os_error()))
        } else {
            Ok(Sesion {
                adaptador: self.clone(),
                h,
            })
        }
    }
}
impl Drop for Adaptador {
    fn drop(&mut self) {
        // SAFETY: si hubo una sesión, ya terminó: lo conserva mientras vive.
        unsafe { (self.dll.f.cerrar)(self.h) };
    }
}

pub struct Sesion {
    adaptador: Arc<Adaptador>,
    h: Crudo,
}
// SAFETY: wintun.h declara que recibir, soltar, apartar y enviar se pueden llamar desde varios hilos a la vez. Las demás
// solo se llaman al crear y al soltar.
unsafe impl Send for Sesion {}
unsafe impl Sync for Sesion {}
impl Sesion {
    /// Se pone cuando hay algo que recibir.
    pub fn hay_algo(&self) -> BorrowedHandle<'_> {
        // SAFETY: sesión viva; el evento es suyo y no se cierra antes que ella.
        unsafe { BorrowedHandle::borrow_raw((self.adaptador.dll.f.evento)(self.h)) }
    }
    /// Le enseña a `f` el siguiente paquete que sale de esta PC. `false`: no hay ninguno.
    pub fn recibir(&self, f: impl FnOnce(&[u8])) -> Result<bool, Fallo> {
        struct Prestado<'a>(&'a Sesion, NonNull<u8>);
        impl Drop for Prestado<'_> {
            fn drop(&mut self) {
                // SAFETY: es el puntero que dio `recibir`, y se devuelve una sola vez.
                unsafe { (self.0.adaptador.dll.f.soltar)(self.0.h, self.1.as_ptr()) }
            }
        }
        let mut n = 0;
        // SAFETY: sesión viva y salida válida.
        let Some(p) = NonNull::new(unsafe { (self.adaptador.dll.f.recibir)(self.h, &mut n) })
        else {
            let e = io::Error::last_os_error();
            return if e.raw_os_error() == Some(ERROR_NO_MORE_ITEMS as i32) {
                Ok(false)
            } else {
                Err(sistema("leer de la tarjeta", e))
            };
        };
        let p = Prestado(self, p);
        // SAFETY: Wintun garantiza `n` bytes legibles hasta que se devuelva, y `p` se suelta después de `f`.
        f(unsafe { slice::from_raw_parts(p.1.as_ptr(), n as usize) });
        Ok(true)
    }
    /// Si el anillo está lleno, el paquete se pierde.
    pub fn enviar(&self, paquete: &[u8]) {
        // SAFETY: Wintun aparta exactamente `len` bytes, o devuelve nulo; lo apartado se envía siempre.
        unsafe {
            let p = (self.adaptador.dll.f.apartar)(self.h, paquete.len() as u32);
            if !p.is_null() {
                p.copy_from_nonoverlapping(paquete.as_ptr(), paquete.len());
                (self.adaptador.dll.f.enviar)(self.h, p);
            }
        }
    }
}
impl Drop for Sesion {
    fn drop(&mut self) {
        // Al quitar la tarjeta, el controlador ya cerró el asa de la sesión. Terminarla la cerraría otra vez, cuando ese número ya puede ser de
        // otra cosa de este proceso: solo se pierden los 2 MB de sus anillos.
        if self.recibir(|_| {}).is_ok() {
            // SAFETY: nadie más la usa: soltarla exige ser su único dueño.
            unsafe { (self.adaptador.dll.f.terminar)(self.h) };
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        super::{
            carpeta::{Carpeta, SOLO_ADMINISTRADORES, archivos_de_programa},
            nucleo::Evento,
        },
        *,
    };
    use std::{os::windows::io::AsRawHandle, process::Command};
    use windows_sys::Win32::Foundation::GetHandleInformation;

    #[test]
    #[ignore = "enciende una tarjeta de verdad: solo en una máquina desechable, con permisos de administrador"]
    fn una_sesion_muerta_no_cierra_lo_de_otros() {
        let carpeta =
            Carpeta::nueva(&archivos_de_programa().unwrap(), SOLO_ADMINISTRADORES).unwrap();
        let dll = Dll::cargar(&carpeta.dll()).unwrap();
        let sesion = dll.crear_adaptador().unwrap().empezar().unwrap();
        let aparato = r"SWD\Wintun\{3F0F6F0E-7C1B-4B7A-9D1E-B0BB0B0A5A1A}";
        let r = Command::new("pnputil")
            .args(["/restart-device", aparato])
            .output();
        assert!(r.unwrap().status.success() && sesion.recibir(|_| {}).is_err());
        // Alguno toma el número que dejó libre el controlador.
        let nuevos: Vec<_> = (0..1000).map(|_| Evento::suelto().unwrap()).collect();
        drop(sesion);
        let mut n = 0;
        // SAFETY: solo pregunta, con una salida válida.
        let abierto =
            |e: &Evento| unsafe { GetHandleInformation(e.asa().as_raw_handle(), &mut n) } != 0;
        assert_eq!(nuevos.iter().map(abierto).filter(|si| !si).count(), 0);
    }

    #[test]
    fn si_sigue_en_uso_se_espera_un_poco() {
        let veces = |libre_a_la, plazo| {
            let mut n = 0;
            let r = con_paciencia(Duration::from_millis(plazo), || {
                n += 1;
                Ok(n >= libre_a_la)
            });
            (r.unwrap(), n)
        };
        assert_eq!(veces(1, 0), (true, 1));
        assert_eq!(veces(4, 60_000), (true, 4));
        assert_eq!(veces(2, 0), (false, 1), "se acabó el plazo");
        // Un error de verdad no se repite.
        let mut n = 0;
        let r = con_paciencia(Duration::from_secs(60), || {
            n += 1;
            Err(Fallo::PermisoNegado)
        });
        assert!(r.is_err() && n == 1);
    }
}
