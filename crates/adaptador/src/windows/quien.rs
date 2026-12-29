//! Quién es el proceso del otro lado, y cómo se lanza el nuestro.
use super::nucleo::{ancho, carpeta_del_sistema, com_para_siempre, sin_error, sistema};
use crate::{Fallo, MODO};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    slice,
    thread::{Builder, sleep},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_CANCELLED, ERROR_ELEVATION_REQUIRED, ERROR_SHARING_VIOLATION, FILETIME, HANDLE,
        LocalFree, WAIT_OBJECT_0,
    },
    Security::{
        ACL,
        Authorization::{
            ConvertSidToStringSidW, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetSecurityInfo,
            SE_KERNEL_OBJECT, SetEntriesInAclW, SetSecurityInfo, TRUSTEE_IS_GROUP, TRUSTEE_IS_SID,
            TRUSTEE_W,
        },
        CreateWellKnownSid, DACL_SECURITY_INFORMATION, GetTokenInformation, NO_INHERITANCE,
        SECURITY_MAX_SID_SIZE, TOKEN_QUERY, TOKEN_USER, TokenUser, WinBuiltinAdministratorsSid,
    },
    Storage::FileSystem::FILE_SHARE_READ,
    System::{
        Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
        Diagnostics::Debug::IMAGE_LOAD_CONFIG_DIRECTORY64,
        LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32,
        Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PeekNamedPipe},
        Threading::{
            GetCurrentProcess, GetExitCodeProcess, GetProcessId, GetProcessTimes, OpenProcess,
            OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
    UI::{
        Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput},
        Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::{
            GetForegroundWindow, GetWindowPlacement, GetWindowThreadProcessId, IsIconic, SW_HIDE,
            SW_RESTORE, SW_SHOWMAXIMIZED, SetForegroundWindow, ShowWindowAsync, WINDOWPLACEMENT,
            WPF_RESTORETOMAXIMIZED,
        },
    },
};

/// El SID de quien corre este proceso, en texto.
pub fn mi_sid() -> io::Result<String> {
    // SAFETY: cada resultado se comprueba; `datos` está alineado y es del tamaño que se le dice a Windows; el texto lo
    // reserva Windows y se libera aquí.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = OwnedHandle::from_raw_handle(token);
        let (mut datos, mut n) = ([0u64; 32], 0);
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            datos.as_mut_ptr().cast(),
            size_of_val(&datos) as u32,
            &mut n,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut texto = null_mut();
        if ConvertSidToStringSidW((*datos.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut texto) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let largo = (0..).take_while(|i| *texto.add(*i) != 0).count();
        let s = String::from_utf16_lossy(slice::from_raw_parts(texto, largo));
        LocalFree(texto.cast());
        Ok(s)
    }
}

/// La ruta del ejecutable de un proceso, como la da el sistema: siempre escrita de la misma forma.
fn ruta(proceso: HANDLE) -> io::Result<Vec<u16>> {
    let mut b = vec![0u16; 32 * 1024];
    let mut n = b.len() as u32;
    // SAFETY: `n` entra con el tamaño de `b` y sale con lo escrito.
    if unsafe { QueryFullProcessImageNameW(proceso, 0, b.as_mut_ptr(), &mut n) } == 0 {
        return Err(io::Error::last_os_error());
    }
    b.truncate(n as usize);
    Ok(b)
}
fn yo() -> HANDLE {
    // SAFETY: no falla; devuelve un seudohandle que no se cierra.
    unsafe { GetCurrentProcess() }
}
/// Cuándo nació, en centésimas de microsegundo.
fn nacio(proceso: HANDLE) -> io::Result<u64> {
    let [mut c, mut a, mut b, mut d] = [FILETIME::default(); 4];
    // SAFETY: cuatro salidas válidas.
    if unsafe { GetProcessTimes(proceso, &mut c, &mut a, &mut b, &mut d) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64)
}

/// `None` mientras siga vivo.
pub fn codigo_de_salida(proceso: &OwnedHandle) -> Option<u32> {
    let mut n = u32::MAX;
    // SAFETY: el proceso está abierto mientras viva la referencia.
    unsafe {
        if WaitForSingleObject(proceso.as_raw_handle(), 0) != WAIT_OBJECT_0 {
            return None;
        }
        GetExitCodeProcess(proceso.as_raw_handle(), &mut n);
    }
    Some(n)
}

/// La app: ¿quien se conectó es el proceso que lancé? Como `hijo` sigue abierto, su PID no pudo pasar a otro.
pub fn es_el_hijo(tubo: HANDLE, hijo: &OwnedHandle) -> bool {
    let (mut pid, h) = (0, hijo.as_raw_handle());
    // SAFETY: los dos handles están abiertos; `pid` es una salida válida.
    let suyo = unsafe {
        GetNamedPipeClientProcessId(tubo, &mut pid) != 0 && pid != 0 && pid == GetProcessId(h)
    };
    // Si el permiso lo dio otra cuenta, Windows puede negarme la ruta. El PID ya bastaba: el proceso lo creé yo.
    suyo && ruta(h).map_or(true, |r| ruta(yo()).is_ok_and(|y| y == r))
}

/// El ayudante: ¿el dueño de la tubería es la app que dijo llamarme, y es este mismo ejecutable? Devuelve su proceso
/// abierto, para notar cuándo muere.
pub fn comprobar_padre(tubo: HANDLE, pid: u32) -> Result<OwnedHandle, Fallo> {
    let ajena = || Fallo::Sistema("quien llamó al ayudante no es Burbuja".into());
    let mut dueño = 0;
    // SAFETY: tubería abierta y salida válida.
    if unsafe { GetNamedPipeServerProcessId(tubo, &mut dueño) } == 0 || dueño != pid || pid == 0 {
        return Err(ajena());
    }
    // SAFETY: se comprueba antes de adueñarse de él.
    let p = unsafe {
        let h = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if h.is_null() {
            return Err(sistema("mirar quién llamó", io::Error::last_os_error()));
        }
        OwnedHandle::from_raw_handle(h)
    };
    // Entre preguntar el PID y abrirlo pudo morir la app y reciclarse su número. Pero si la tubería sigue viva, su
    // dueño también lo estaba, y el proceso abierto es él.
    // SAFETY: sin memoria de salida: solo pregunta si la tubería sigue conectada.
    let viva =
        unsafe { PeekNamedPipe(tubo, null_mut(), 0, null_mut(), null_mut(), null_mut()) } != 0;
    let h = p.as_raw_handle();
    let misma = || Ok::<_, io::Error>(ruta(h)? == ruta(yo())? && nacio(h)? <= nacio(yo())?);
    if viva && misma().unwrap_or(false) {
        Ok(p)
    } else {
        Err(ajena())
    }
}

/// ¿Este programa se enlazó con `/DEPENDENTLOADFLAG:0x800`? Windows carga las DLL que pide un ejecutable antes de llegar a su
/// `main`, y si no se le dice otra cosa las busca primero en su carpeta. Con permisos de administrador, una que alguien haya
/// dejado en Descargas correría con ellos.
pub fn enlazado_seguro() -> bool {
    unsafe extern "C" {
        /// La pone el compilador de C de Microsoft en todo ejecutable, y el enlazador la rellena.
        static _load_config_used: IMAGE_LOAD_CONFIG_DIRECTORY64;
    }
    // SAFETY: existe siempre y nadie la cambia. Es la de 64 bits: Burbuja no se compila para 32.
    let banderas = unsafe { (&raw const _load_config_used.DependentLoadFlags).read_unaligned() };
    u32::from(banderas) == LOAD_LIBRARY_SEARCH_SYSTEM32
}

/// Mientras exista, nadie puede cambiar, borrar ni mover ese archivo, ni la carpeta donde está. Sí abrirlo.
pub fn fijar(archivo: &Path) -> io::Result<File> {
    // Un antivirus puede tenerlo abierto un momento.
    for _ in 0..20 {
        match OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(archivo)
        {
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) => {
                sleep(Duration::from_millis(50));
            }
            r => return r,
        }
    }
    Err(io::Error::from_raw_os_error(ERROR_SHARING_VIOLATION as i32))
}

/// Deja que un administrador vea que este proceso existe y cuándo termina. Si el permiso lo da otra cuenta, el ayudante es de
/// ella, y Windows no siempre le deja ver los procesos de la persona.
pub fn dejarse_ver(proceso: HANDLE) -> io::Result<()> {
    let (mut permisos, mut todo, mut nuevos) = (null_mut::<ACL>(), null_mut(), null_mut::<ACL>());
    let mut sid = [0u32; (SECURITY_MAX_SID_SIZE as usize).div_ceil(4)];
    let mut largo = SECURITY_MAX_SID_SIZE;
    // SAFETY: `sid` mide lo que dice `largo`; las listas las reserva Windows y se liberan aquí; `permisos` apunta dentro de
    // `todo`, que se libera al final.
    unsafe {
        if CreateWellKnownSid(
            WinBuiltinAdministratorsSid,
            null_mut(),
            sid.as_mut_ptr().cast(),
            &mut largo,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        sin_error(GetSecurityInfo(
            proceso,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut permisos,
            null_mut(),
            &mut todo,
        ))?;
        // Sin lista, todos pueden todo: ponerle una sería quitar permisos.
        let r = if permisos.is_null() {
            Ok(())
        } else {
            let administradores = EXPLICIT_ACCESS_W {
                grfAccessPermissions: PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                grfAccessMode: GRANT_ACCESS,
                grfInheritance: NO_INHERITANCE,
                Trustee: TRUSTEE_W {
                    TrusteeForm: TRUSTEE_IS_SID,
                    TrusteeType: TRUSTEE_IS_GROUP,
                    ptstrName: sid.as_mut_ptr().cast(),
                    ..Default::default()
                },
            };
            sin_error(SetEntriesInAclW(1, &administradores, permisos, &mut nuevos)).and_then(|()| {
                sin_error(SetSecurityInfo(
                    proceso,
                    SE_KERNEL_OBJECT,
                    DACL_SECURITY_INFORMATION,
                    null_mut(),
                    null_mut(),
                    nuevos,
                    null(),
                ))
            })
        };
        LocalFree(nuevos.cast());
        LocalFree(todo);
        r
    }
}

/// Lanza este mismo ejecutable como administrador. Se queda esperando mientras la persona contesta.
pub fn lanzar_con_permisos(argumentos: &[&str]) -> Result<OwnedHandle, Fallo> {
    if !enlazado_seguro() {
        return Err(Fallo::Sistema(
            "este ejecutable cargaría DLL de su carpeta y no se le dan permisos: hay que enlazarlo con /DEPENDENTLOADFLAG:0x800".into(),
        ));
    }
    if let Err(e) = dejarse_ver(yo()) {
        tracing::warn!("un administrador de otra cuenta quizá no pueda ver a Burbuja: {e}");
    }
    let programa = ruta(yo()).map_err(|e| sistema("saber dónde está Burbuja", e))?;
    let programa = PathBuf::from(OsString::from_wide(&programa));
    let argumentos = [&[MODO], argumentos].concat();
    lanzar("runas", &programa, &argumentos)
}

/// `argumentos` no debe traer espacios ni comillas: aquí no se escapan.
pub fn lanzar(verbo: &str, programa: &Path, argumentos: &[&str]) -> Result<OwnedHandle, Fallo> {
    debug_assert!(argumentos.iter().all(|a| !a.contains([' ', '"'])));
    // Entre que se pide el permiso y la persona contesta puede pasar un buen rato: que el programa que ella acepta sea este, y
    // no otro que alguien ponga en su lugar.
    let _fijo = fijar(programa).map_err(|e| sistema("fijar el ejecutable de Burbuja", e))?;
    let carpeta = carpeta_del_sistema().map_err(|e| sistema("encontrar System32", e))?;
    let (verbo, programa, carpeta) = (ancho(verbo), ancho(programa), ancho(carpeta));
    let args = ancho(argumentos.join(" "));
    let ventana = mi_ventana();
    let mut s = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        hwnd: ventana,
        lpVerb: verbo.as_ptr(),
        lpFile: programa.as_ptr(),
        lpParameters: args.as_ptr(),
        lpDirectory: carpeta.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    com_para_siempre();
    // SAFETY: todos los textos terminan en cero y viven hasta el final; COM se cierra solo si se abrió aquí.
    let (bien, e) = unsafe {
        let com = CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let r = (ShellExecuteExW(&mut s) != 0, io::Error::last_os_error());
        if com >= 0 {
            CoUninitialize();
        }
        r
    };
    if !ventana.is_null() {
        regresar_al_frente(ventana);
    }
    if !bien {
        return Err(match e.raw_os_error().map(|n| n as u32) {
            Some(ERROR_CANCELLED | ERROR_ELEVATION_REQUIRED) => Fallo::PermisoNegado,
            _ => sistema("lanzar el ayudante", e),
        });
    }
    if s.hProcess.is_null() {
        return Err(Fallo::Sistema(
            "Windows no entregó el proceso del ayudante".into(),
        ));
    }
    // SAFETY: con SEE_MASK_NOCLOSEPROCESS el proceso es nuestro.
    Ok(unsafe { OwnedHandle::from_raw_handle(s.hProcess) })
}

/// La ventana que está al frente, si es de esta app: con ella el permiso sale encima y no parpadeando en la barra.
fn mi_ventana() -> HANDLE {
    let mut pid = 0;
    // SAFETY: solo consultas; una ventana que ya no existe deja `pid` en 0.
    unsafe {
        let v = GetForegroundWindow();
        GetWindowThreadProcessId(v, &mut pid);
        if pid == std::process::id() {
            v
        } else {
            null_mut()
        }
    }
}

/// Windows pregunta en una pantalla aparte y, al quitarla, a veces no deja al frente a quien preguntó: su ventana queda guardada o detrás
/// de otra. Si pasa en estos segundos se trae de regreso, y una vez que regresó ya no se le quita el frente a nadie.
fn regresar_al_frente(ventana: HANDLE) {
    const ACOMODO: Duration = Duration::from_secs(2);
    let ventana = ventana as usize;
    let hilo = Builder::new().name("al frente".into());
    // Sin hilo se queda como la dejó Windows.
    let _ = hilo.spawn(move || {
        let (ventana, desde) = (ventana as HANDLE, Instant::now());
        let mut quedo = None;
        while desde.elapsed() < ACOMODO {
            // SAFETY: a Windows se le puede preguntar por una ventana que ya se cerró.
            let guardada = unsafe { IsIconic(ventana) } != 0;
            let al_frente = !guardada && !mi_ventana().is_null();
            match quedo {
                Some(como) if al_frente => {
                    let ms = desde.elapsed().as_millis();
                    return tracing::info!(
                        "el permiso dejó a Burbuja {como}; regresó a los {ms} ms"
                    );
                }
                _ if al_frente => {}
                _ => {
                    quedo.get_or_insert(if guardada {
                        "guardada"
                    } else {
                        "detrás de otra"
                    });
                    traer(ventana, guardada);
                }
            }
            sleep(Duration::from_millis(50));
        }
        if let Some(como) = quedo {
            tracing::warn!("el permiso dejó a Burbuja {como}, y no se pudo traer de regreso");
        }
    });
}

fn traer(ventana: HANDLE, guardada: bool) {
    // Windows solo deja ponerse al frente a quien tuvo la última entrada, y esa se la llevó la pregunta: un ratón que no se mueve cuenta.
    let nada = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    let mut estaba = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    // SAFETY: `nada` y `estaba` están completas, y la ventana es nuestra o ya no existe.
    unsafe {
        if guardada {
            GetWindowPlacement(ventana, &mut estaba);
            // Se puede pedir más de una vez antes de que se abra, y a la segunda SW_RESTORE le quitaría lo agrandado.
            let agrandada = estaba.flags & WPF_RESTORETOMAXIMIZED != 0;
            let abrir = if agrandada {
                SW_SHOWMAXIMIZED
            } else {
                SW_RESTORE
            };
            ShowWindowAsync(ventana, abrir);
        }
        SendInput(1, &nada, size_of::<INPUT>() as i32);
        SetForegroundWindow(ventana);
    }
}
