//! Lo que se le pregunta al sistema: la carpeta de datos, la hora, si quiere menos movimiento.
use crate::ventana::Pantalla;
use std::path::{Path, PathBuf};

/// Dónde guarda Burbuja lo suyo: `%APPDATA%\Burbuja LAN` o `$XDG_DATA_HOME/burbuja-lan`.
pub fn carpeta_de_datos() -> Option<PathBuf> {
    let de = |v: &str| {
        std::env::var_os(v)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    #[cfg(windows)]
    return de("APPDATA").map(|p| p.join(comun::NOMBRE));
    #[cfg(not(windows))]
    return de("XDG_DATA_HOME")
        .or_else(|| de("HOME").map(|p| p.join(".local/share")))
        .map(|p| p.join(comun::nombre_de_archivo()));
}

/// La crea si no existe. En Linux solo la persona puede entrar; en Windows ya es así dentro de su perfil.
pub fn crear_carpeta(p: &Path) -> std::io::Result<()> {
    let mut c = std::fs::DirBuilder::new();
    c.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut c, 0o700);
    c.create(p)
}

/// La hora del reloj de esta PC, de 0 a 24.
pub fn hora() -> f32 {
    #[cfg(windows)]
    {
        let mut t = Default::default();
        // SAFETY: escribe en una estructura propia y no falla.
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
        t.wHour as f32 + t.wMinute as f32 / 60.
    }
    #[cfg(not(windows))]
    // SAFETY: `time` acepta nulo y `localtime_r` escribe en una estructura propia.
    unsafe {
        let ahora = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&ahora, &mut t).is_null() {
            12.
        } else {
            t.tm_hour as f32 + t.tm_min as f32 / 60.
        }
    }
}

/// De noche entre las siete de la tarde y las siete de la mañana.
pub fn es_de_noche(hora: f32) -> bool {
    !(7. ..19.).contains(&hora)
}

/// La persona pidió menos animaciones en los ajustes del sistema.
#[cfg(windows)]
pub fn menos_movimiento() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animado: i32 = 1;
    // SAFETY: esa consulta escribe un BOOL, y `animado` lo es.
    let bien = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animado).cast(), 0)
    };
    bien != 0 && animado == 0
}
#[cfg(not(windows))]
pub fn menos_movimiento() -> bool {
    let r = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "enable-animations"])
        .output();
    r.is_ok_and(|r| r.stdout.trim_ascii() == b"false")
}

/// Las pantallas de esta PC, la principal primero. No necesita que la ventana ya esté abierta.
#[cfg(windows)]
pub fn pantallas() -> Vec<Pantalla> {
    use windows_sys::{
        Win32::{
            Foundation::{LPARAM, RECT},
            Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO},
            UI::{
                HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
                WindowsAndMessaging::MONITORINFOF_PRIMARY,
            },
        },
        core::BOOL,
    };
    type Lista = Vec<(bool, Pantalla)>;
    unsafe extern "system" fn una(m: HMONITOR, _: HDC, _: *mut RECT, lista: LPARAM) -> BOOL {
        let mut i = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut densidad, mut igual) = (0, 0);
        // SAFETY: `m` es de una pantalla viva, y lo demás escribe en variables propias.
        let bien = unsafe {
            GetMonitorInfoW(m, &mut i) != 0
                && GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut densidad, &mut igual) == 0
        };
        if bien {
            let r = i.rcWork;
            let p = Pantalla {
                libre: (r.left, r.top, r.right - r.left, r.bottom - r.top),
                escala: f64::from(densidad) / 96.,
            };
            // SAFETY: es la lista de abajo, que nadie más toca mientras tanto.
            let lista = unsafe { &mut *(lista as *mut Lista) };
            lista.push((i.dwFlags & MONITORINFOF_PRIMARY != 0, p));
        }
        1
    }
    let mut lista = Lista::new();
    // SAFETY: llama a `una` por cada pantalla antes de volver, y `lista` vive hasta entonces.
    unsafe {
        let para = (&raw mut lista) as LPARAM;
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(una), para)
    };
    lista.sort_by_key(|(principal, _)| !principal);
    lista.into_iter().map(|(_, p)| p).collect()
}
/// Aquí el lugar lo decide el administrador de ventanas.
#[cfg(not(windows))]
pub fn pantallas() -> Vec<Pantalla> {
    vec![]
}

/// Esquinas redondas de Windows 11 y sin la línea gris que el sistema pone alrededor. En Windows 10 no hace nada.
#[cfg(windows)]
pub fn redondear(cc: &eframe::CreationContext) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmSetWindowAttribute,
    };
    let Ok(RawWindowHandle::Win32(w)) = cc.window_handle().map(|h| h.as_raw()) else {
        return;
    };
    for (cual, valor) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        // SAFETY: la ventana es nuestra y está viva; el valor es un entero de 32 bits, como piden los dos atributos.
        unsafe {
            DwmSetWindowAttribute(w.hwnd.get() as _, cual as u32, (&raw const valor).cast(), 4)
        };
    }
}

/// Abre un archivo con el programa que la persona use para esa clase.
#[cfg(windows)]
pub fn abrir_archivo(ruta: &Path) -> anyhow::Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let ruta: Vec<u16> = ruta.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: la ruta termina en cero y vive durante la llamada; lo demás puede ser nulo.
    let r = unsafe {
        let nada = std::ptr::null_mut();
        ShellExecuteW(nada, null(), ruta.as_ptr(), null(), null(), SW_SHOWNORMAL) as isize
    };
    // Por compatibilidad con Windows de 16 bits, hasta 32 es un error.
    anyhow::ensure!(r > 32, "el sistema no lo abrió ({r})");
    Ok(())
}
#[cfg(not(windows))]
pub fn abrir_archivo(ruta: &Path) -> anyhow::Result<()> {
    let mut abre = std::process::Command::new("xdg-open").arg(ruta).spawn()?;
    // Alguien tiene que recogerlo cuando termine, y puede tardar.
    std::thread::spawn(move || abre.wait());
    Ok(())
}

/// El ejecutable no tiene consola propia: para contestar en la terminal desde donde lo llamaron, se cuelga de ella.
pub fn usar_consola() {
    #[cfg(windows)]
    // SAFETY: sin punteros; si no hay terminal, simplemente falla. Con la salida redirigida a un archivo no se toca nada.
    unsafe {
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Una carpeta vacía para una prueba, en el disco donde se compila.
#[cfg(test)]
pub fn carpeta_de_prueba(nombre: &str) -> PathBuf {
    let base = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let p = base
        .join("tmp")
        .join(format!("burbuja-{nombre}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_noche_da_la_vuelta() {
        for (h, noche) in [
            (0., true),
            (6.9, true),
            (7., false),
            (12., false),
            (18.99, false),
            (19., true),
            (23.9, true),
        ] {
            assert_eq!(es_de_noche(h), noche, "{h}");
        }
        assert!((0. ..24.).contains(&hora()));
    }

    #[cfg(windows)]
    #[test]
    fn hay_una_pantalla_donde_abrir() {
        let p = pantallas()[0];
        let (_, _, ancho, alto) = p.libre;
        assert!(ancho > 0 && alto > 0 && p.escala >= 1., "{p:?}");
    }

    #[test]
    fn mis_datos_no_caen_en_la_carpeta_de_otro_programa() {
        let mia = if cfg!(windows) {
            comun::NOMBRE.to_owned()
        } else {
            comun::nombre_de_archivo()
        };
        let datos = carpeta_de_datos().unwrap();
        assert_eq!(datos.file_name(), Some(mia.as_ref()), "{datos:?}");
    }

    #[test]
    fn la_carpeta_se_crea_una_sola_vez_sin_quejarse() {
        let p = carpeta_de_prueba("datos").join("a").join("b");
        crear_carpeta(&p).unwrap();
        crear_carpeta(&p).unwrap();
        assert!(p.is_dir());
        std::fs::remove_dir_all(p.parent().unwrap().parent().unwrap()).unwrap();
    }
}
