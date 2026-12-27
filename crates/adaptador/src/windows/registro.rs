//! Lo que queda anotado en Windows después de una burbuja, para saber si hay algo que quitar y no quitar lo ajeno. Leerlo no
//! necesita permisos.
use super::nucleo::{ancho, carpeta_del_sistema, sin_error};
use std::{fs, io, path::Path, ptr::null_mut};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, RegCloseKey, RegCreateKeyW, RegDeleteTreeW,
    RegOpenKeyExW,
};

/// Existe si Burbuja puso el controlador de Wintun. El controlador es el mismo para todos los programas que lo usan y no dice
/// quién lo trajo: sin esta marca, a quien lo tiene por una VPN se le ofrecería quitarlo.
fn marca() -> String {
    format!(r"SOFTWARE\{}-controlador", comun::NOMBRE)
}

/// Hay que llamarla antes de crear la tarjeta, que es cuando se pone el controlador si falta.
pub fn marcar_controlador() -> io::Result<()> {
    if existe(&marca()) || hay_controlador() {
        return Ok(()); // ya estaba apuntado, o lo trajo otro
    }
    let mut h = null_mut();
    // SAFETY: texto terminado en cero y salida válida; lo que se abre se cierra.
    unsafe {
        sin_error(RegCreateKeyW(
            HKEY_LOCAL_MACHINE,
            ancho(marca()).as_ptr(),
            &mut h,
        ))?;
        RegCloseKey(h);
    }
    Ok(())
}
pub fn controlador_nuestro() -> bool {
    existe(&marca()) && hay_controlador()
}
pub fn olvidar_controlador() {
    borrar(&marca());
}

/// ¿Windows recuerda la tarjeta de Burbuja? Lo normal es que la olvide al cerrarla; después de un corte puede que no.
pub fn recuerda_la_tarjeta() -> bool {
    de_la_tarjeta().iter().any(|c| existe(c))
}
pub fn olvidar_la_tarjeta() {
    de_la_tarjeta().iter().for_each(|c| borrar(c));
}

/// Donde Windows anota una tarjeta. Todas acaban en su GUID, que es solo de Burbuja.
fn de_la_tarjeta() -> [String; 4] {
    let g = super::wintun::GUID_TARJETA;
    let fin: String = g.data4[2..].iter().map(|b| format!("{b:02X}")).collect();
    let g = format!(
        "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{fin}}}",
        g.data1, g.data2, g.data3, g.data4[0], g.data4[1]
    );
    [
        format!(r"Services\Tcpip\Parameters\Interfaces\{g}"),
        format!(r"Services\Tcpip6\Parameters\Interfaces\{g}"),
        format!(r"Services\NetBT\Parameters\Interfaces\Tcpip_{g}"),
        format!(r"Control\Network\{{4D36E972-E325-11CE-BFC1-08002BE10318}}\{g}"),
    ]
    .map(|c| format!(r"SYSTEM\CurrentControlSet\{c}"))
}

/// Mira el almacén de controladores. El servicio `wintun` del registro no sirve: Windows lo deja aunque el controlador se quite.
fn hay_controlador() -> bool {
    carpeta_del_sistema().is_ok_and(|s| esta_en(&s.join(r"DriverStore\FileRepository")))
}
fn esta_en(almacen: &Path) -> bool {
    fs::read_dir(almacen).is_ok_and(|mut v| {
        v.any(|e| {
            e.is_ok_and(|e| {
                let nombre = e.file_name().to_string_lossy().to_lowercase();
                nombre.starts_with("wintun.inf_") && e.file_type().is_ok_and(|t| t.is_dir())
            })
        })
    })
}

fn existe(clave: &str) -> bool {
    let mut h: HKEY = null_mut();
    // SAFETY: texto terminado en cero y salida válida; lo que se abre se cierra.
    unsafe {
        let clave = ancho(clave);
        let r = RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            clave.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut h,
        );
        if r == 0 {
            RegCloseKey(h);
        }
        r == 0
    }
}
/// Si no existe, da igual.
fn borrar(clave: &str) {
    // SAFETY: texto terminado en cero. Solo se llama con las rutas de este archivo, que son de Burbuja.
    unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, ancho(clave).as_ptr()) };
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_toca_lo_de_burbuja() {
        for c in de_la_tarjeta() {
            assert!(c.ends_with("{3F0F6F0E-7C1B-4B7A-9D1E-B0BB0B0A5A1A}"), "{c}");
        }
    }

    #[test]
    fn lee_el_registro() {
        assert!(existe(r"SOFTWARE\Microsoft\Windows"));
        assert!(!existe(r"SOFTWARE\Burbuja-esto-no-existe"));
    }

    #[test]
    fn reconoce_el_controlador() {
        let b = std::env::temp_dir().join(format!("burbuja-almacen-{}", std::process::id()));
        assert!(!esta_en(&b));
        fs::create_dir_all(b.join("otro.inf_amd64_0011")).unwrap();
        fs::write(b.join("wintun.inf_amd64_0011.ini"), b"").unwrap();
        assert!(!esta_en(&b));
        fs::create_dir(b.join("Wintun.inf_amd64_0011")).unwrap();
        assert!(esta_en(&b));
        fs::remove_dir_all(b).unwrap();
    }
}
