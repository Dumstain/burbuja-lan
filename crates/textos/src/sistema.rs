//! Qué idioma tiene el sistema: español si lo está, inglés en cualquier otro caso.
use crate::Lengua;
use std::sync::OnceLock;

/// Se lee una vez: cambiar el idioma del sistema pide cerrar sesión de todos modos.
pub fn lengua_del_sistema() -> Lengua {
    static LENGUA: OnceLock<Lengua> = OnceLock::new();
    *LENGUA.get_or_init(leer)
}

#[cfg(windows)]
fn leer() -> Lengua {
    // El idioma de los menús de Windows, no el formato regional de fechas y números.
    // SAFETY: no recibe punteros ni pone condiciones a quien la llama.
    de_windows(unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() })
}

#[cfg(not(windows))]
fn leer() -> Lengua {
    // El orden en que manda cada variable lo fija POSIX.
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty());
    de_locale(&locale.unwrap_or_default())
}

/// Los 10 bits bajos de un LANGID dicen el idioma; 0x0a es español, de cualquier país.
#[cfg(any(windows, test))]
pub(crate) fn de_windows(langid: u16) -> Lengua {
    if langid & 0x3ff == 0x0a {
        Lengua::Es
    } else {
        Lengua::En
    }
}

/// `es_MX.UTF-8`, `es`, `es_ES@euro`…
#[cfg(any(not(windows), test))]
pub(crate) fn de_locale(locale: &str) -> Lengua {
    let idioma = locale
        .split(['_', '-', '.', '@'])
        .next()
        .unwrap_or_default();
    if idioma.eq_ignore_ascii_case("es") {
        Lengua::Es
    } else {
        Lengua::En
    }
}
