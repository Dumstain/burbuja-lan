//! El acceso directo del menú Inicio, hecho por COM.
use super::ancho;
use anyhow::{Context, bail};
use std::{
    ffi::{OsStr, c_void},
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
    core::{GUID, HRESULT},
};

const SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
const I_SHELL_LINK: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
const I_PERSIST_FILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);

// Lugares en las tablas de funciones de IShellLinkW e IPersistFile. Las tres primeras son las de todo objeto COM.
const PREGUNTAR: usize = 0;
const SOLTAR: usize = 2;
const DESCRIPCION: usize = 7;
const CARPETA: usize = 9;
const ICONO: usize = 17;
const RUTA: usize = 20;
const GUARDAR: usize = 6;

/// Un objeto COM que se suelta solo.
struct Objeto(*mut c_void);
impl Objeto {
    /// # Safety
    /// `F` debe ser el tipo de la función que hay en ese lugar de la tabla.
    unsafe fn funcion<F: Copy>(&self, lugar: usize) -> F {
        unsafe {
            let tabla = *self.0.cast::<*const *const c_void>();
            std::mem::transmute_copy(&*tabla.add(lugar))
        }
    }
}
impl Drop for Objeto {
    fn drop(&mut self) {
        // SAFETY: `Release` está en el mismo lugar en todos los objetos.
        unsafe { self.funcion::<unsafe extern "system" fn(*mut c_void) -> u32>(SOLTAR)(self.0) };
    }
}

fn bien(r: HRESULT, que: &str) -> anyhow::Result<()> {
    if r < 0 {
        bail!("{que} ({r:#010x})")
    } else {
        Ok(())
    }
}

/// Crea un `.lnk` en `destino` que abre `programa`.
pub fn crear_acceso(programa: &Path, destino: &Path) -> anyhow::Result<()> {
    type Texto = unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT;
    let carpeta = programa.parent().context("el programa no tiene carpeta")?;
    // SAFETY: se sigue el orden de COM (iniciar, crear, usar, soltar, cerrar) en un solo hilo; las cadenas terminan en
    // cero y viven durante cada llamada, y los tipos de las funciones son los de la documentación de cada interfaz.
    unsafe {
        let iniciado = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) >= 0;
        let hecho = (|| {
            let mut p = null_mut();
            bien(
                CoCreateInstance(
                    &SHELL_LINK,
                    null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &I_SHELL_LINK,
                    &mut p,
                ),
                "no se pudo crear el acceso",
            )?;
            let enlace = Objeto(p);
            let poner = |lugar, texto: &OsStr| {
                enlace.funcion::<Texto>(lugar)(enlace.0, ancho(texto).as_ptr())
            };
            bien(poner(RUTA, programa.as_os_str()), "ruta")?;
            bien(poner(CARPETA, carpeta.as_os_str()), "carpeta")?;
            bien(poner(DESCRIPCION, OsStr::new(comun::NOMBRE)), "descripción")?;
            type Icono = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT;
            bien(
                enlace.funcion::<Icono>(ICONO)(enlace.0, ancho(programa).as_ptr(), 0),
                "icono",
            )?;
            type Preguntar =
                unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
            let mut p = null_mut();
            bien(
                enlace.funcion::<Preguntar>(PREGUNTAR)(enlace.0, &I_PERSIST_FILE, &mut p),
                "archivo",
            )?;
            let archivo = Objeto(p);
            type Guardar = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> HRESULT;
            bien(
                archivo.funcion::<Guardar>(GUARDAR)(archivo.0, ancho(destino).as_ptr(), 1),
                "no se pudo guardar el acceso",
            )
        })();
        if iniciado {
            CoUninitialize();
        }
        hecho
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::os::windows::ffi::OsStrExt;

    #[test]
    fn el_acceso_apunta_al_programa() {
        // En una carpeta de prueba, no en el menú.
        let carpeta = crate::sistema::carpeta_de_prueba("acceso");
        let (programa, destino) = (
            std::env::current_exe().unwrap(),
            carpeta.join(format!("{}.lnk", comun::NOMBRE)),
        );
        crear_acceso(&programa, &destino).unwrap();
        let v = std::fs::read(&destino).unwrap();
        assert_eq!(&v[..4], &[0x4c, 0, 0, 0], "no es un acceso directo");
        let nombre: Vec<u8> = programa
            .file_name()
            .unwrap()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(
            v.windows(nombre.len()).any(|w| w == nombre),
            "no nombra al programa"
        );
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
