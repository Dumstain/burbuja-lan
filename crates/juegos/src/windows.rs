//! Lo único que se le pide a Windows por FFI: leer el registro, abrir algo como lo haría el Explorador, y mirar qué
//! procesos hay y qué unidades no se quitan.
use crate::abrir::ErrorAbrir;
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, INVALID_HANDLE_VALUE},
    Storage::FileSystem::GetDriveTypeW,
    System::{
        Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree,
            CoUninitialize,
        },
        Diagnostics::{
            Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode},
            ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
        },
        Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        WindowsProgramming::DRIVE_FIXED,
    },
    UI::{
        Shell::{
            FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, SHGetKnownFolderPath,
            ShellExecuteW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};
use windows_sys::core::GUID;

fn ancho(texto: impl AsRef<OsStr>) -> Vec<u16> {
    texto.as_ref().encode_wide().chain([0]).collect()
}

#[derive(Clone, Copy)]
pub enum Rama {
    Usuario,
    Maquina,
}

/// Un valor de texto del registro.
pub fn leer_registro(rama: Rama, clave: &str, valor: &str) -> Option<String> {
    let rama = match rama {
        Rama::Usuario => HKEY_CURRENT_USER,
        Rama::Maquina => HKEY_LOCAL_MACHINE,
    };
    let (clave, valor) = (ancho(clave), ancho(valor));
    let mut datos = vec![0u16; 2048];
    let mut bytes = (datos.len() * 2) as u32;
    // SAFETY: las cadenas acaban en cero y `bytes` dice cuánto cabe en `datos`.
    let error = unsafe {
        RegGetValueW(
            rama,
            clave.as_ptr(),
            valor.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            datos.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    let letras = datos.get(..bytes as usize / 2)?.split(|&c| c == 0).next()?;
    (error == 0 && !letras.is_empty()).then(|| String::from_utf16_lossy(letras))
}

/// `ShellExecuteW`: para programas que piden permisos (Windows pregunta) y para enlaces. Espera a que la persona
/// conteste.
pub fn abrir_con_sistema(
    que: &OsStr,
    argumentos: &str,
    carpeta: Option<&Path>,
) -> Result<(), ErrorAbrir> {
    let que = ancho(que);
    let argumentos = ancho(argumentos);
    let carpeta = carpeta.map(ancho);
    // En un hilo propio: hace falta iniciar COM y no se sabe cómo lo tiene el hilo que llama.
    let hilo = std::thread::spawn(move || {
        // SAFETY: cadenas terminadas en cero que viven durante la llamada; COM se cierra solo si se inició aquí.
        unsafe {
            let com = CoInitializeEx(
                null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            );
            let carpeta = carpeta.as_ref().map_or(null(), |c| c.as_ptr());
            let salida = ShellExecuteW(
                null_mut(),
                null(),
                que.as_ptr(),
                argumentos.as_ptr(),
                carpeta,
                SW_SHOWNORMAL,
            );
            let error = GetLastError();
            if com >= 0 {
                CoUninitialize();
            }
            // Por convenio, más de 32 es que salió bien.
            match (salida as usize > 32, error) {
                (true, _) => Ok(()),
                (false, ERROR_CANCELLED) => Err(ErrorAbrir::Cancelado),
                (false, e) => Err(ErrorAbrir::Fallo(io::Error::from_raw_os_error(e as i32))),
            }
        }
    });
    hilo.join().unwrap_or_else(|_| {
        Err(ErrorAbrir::Fallo(io::Error::other(
            "falló el hilo que abría",
        )))
    })
}

/// Escritorio, Documentos y Descargas, donde la persona las tenga.
pub fn carpetas_de_la_persona() -> Vec<PathBuf> {
    let cuales = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads];
    let donde = |cual: &GUID| {
        let mut p = null_mut();
        // SAFETY: `p` recibe un texto terminado en cero que se libera aquí, también si falla.
        unsafe {
            let r = SHGetKnownFolderPath(cual, 0, null_mut(), &mut p);
            let ruta = (r >= 0 && !p.is_null()).then(|| {
                let largo = (0..).take_while(|i| *p.add(*i) != 0).count();
                OsString::from_wide(std::slice::from_raw_parts(p, largo)).into()
            });
            CoTaskMemFree(p.cast());
            ruta
        }
    };
    cuales.iter().filter_map(donde).collect()
}

/// Esa letra es de un disco que no se quita. No lo son una memoria, una tarjeta ni un CD.
pub fn es_fija(letra: u8) -> bool {
    let raiz = ancho(format!(r"{}:\", char::from(letra)));
    // SAFETY: la cadena acaba en cero.
    unsafe { GetDriveTypeW(raiz.as_ptr()) == DRIVE_FIXED }
}

/// Al mirar en un lector de tarjetas vacío, que Windows conteste sin sacar su propia ventana. Solo en este hilo.
pub fn sin_ventana_de_unidad_vacia() {
    // SAFETY: no lee ni escribe memoria nuestra.
    unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, null_mut()) };
}

/// Los procesos que hay: número y nombre del ejecutable.
pub fn procesos() -> Vec<(u32, String)> {
    let mut todos = Vec::new();
    // SAFETY: la foto es un identificador propio que se cierra al final; la ficha lleva su tamaño.
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if foto == INVALID_HANDLE_VALUE {
            return todos;
        }
        let mut ficha: PROCESSENTRY32W = std::mem::zeroed();
        ficha.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut hay = Process32FirstW(foto, &mut ficha);
        while hay != 0 {
            let nombre = ficha
                .szExeFile
                .split(|&c| c == 0)
                .next()
                .unwrap_or_default();
            todos.push((ficha.th32ProcessID, String::from_utf16_lossy(nombre)));
            hay = Process32NextW(foto, &mut ficha);
        }
        CloseHandle(foto);
    }
    todos
}

/// La ruta del ejecutable de un proceso; `None` si el sistema no la deja ver.
pub fn ruta_de_proceso(numero: u32) -> Option<PathBuf> {
    let mut datos = vec![0u16; 1024];
    let mut letras = datos.len() as u32;
    // SAFETY: `letras` dice cuánto cabe en `datos`; el identificador se cierra enseguida.
    let bien = unsafe {
        let proceso = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, numero);
        if proceso.is_null() {
            return None;
        }
        let bien = QueryFullProcessImageNameW(proceso, 0, datos.as_mut_ptr(), &mut letras);
        CloseHandle(proceso);
        bien
    };
    (bien != 0).then(|| OsString::from_wide(&datos[..letras as usize]).into())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn registro_y_procesos() {
        let raiz = leer_registro(
            Rama::Maquina,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "SystemRoot",
        );
        assert!(raiz.is_some_and(|r| Path::new(&r).is_dir()));
        assert_eq!(
            leer_registro(Rama::Usuario, r"Software\Burbuja\NoExiste", "x"),
            None
        );
        let yo = std::process::id();
        assert!(procesos().iter().any(|p| p.0 == yo));
        let ruta = ruta_de_proceso(yo).unwrap();
        assert_eq!(
            ruta.file_name(),
            std::env::current_exe().unwrap().file_name()
        );
        assert_eq!(ruta_de_proceso(u32::MAX), None);
    }
}
