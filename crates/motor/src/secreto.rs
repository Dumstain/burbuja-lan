//! La llave de identidad en el disco. En Windows va cifrada con la cuenta de la persona (DPAPI); en Linux, con permisos `0600`.
use crate::guardado::{con_paciencia, escribir, leer_acotado};
use anyhow::{Context, bail};
use red::Llave;
use std::{io, path::Path};

/// La lee, o crea una la primera vez. Si está pero no se entiende, falla: con otra llave, los amigos dejarían de reconocerla.
pub(crate) fn llave(ruta: &Path) -> anyhow::Result<Llave> {
    match con_paciencia(|| leer_acotado(ruta, 64 << 10)) {
        Ok(v) => {
            let Some(secreto) = abrir(&v).and_then(|s| <[u8; 32]>::try_from(s).ok()) else {
                bail!(
                    "No se puede leer tu identidad ({0}). Si la copiaste de otra PC o de otra cuenta, no sirve aquí. Mueve ese archivo a otro lugar para empezar con una nueva.\nYour identity file ({0}) can't be read. Move it elsewhere to start with a new one.",
                    ruta.display()
                );
            };
            Ok(Llave::de_bytes(&secreto))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let nueva = Llave::nueva();
            let cerrada = cerrar(&nueva.secreto()).context("el sistema no pudo cifrar la llave")?;
            escribir(ruta, &cerrada).context("no se pudo guardar la llave")?;
            Ok(nueva)
        }
        Err(e) => Err(e).context("no se pudo leer la llave"),
    }
}

#[cfg(unix)]
fn cerrar(secreto: &[u8]) -> io::Result<Vec<u8>> {
    Ok(secreto.to_vec())
}
#[cfg(unix)]
fn abrir(guardado: &[u8]) -> Option<Vec<u8>> {
    Some(guardado.to_vec())
}

#[cfg(windows)]
use de_windows::{abrir, cerrar};
#[cfg(windows)]
mod de_windows {
    use std::{io, ptr::null};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };

    /// Para que un descuido de otro programa de la misma cuenta no la abra sin querer. No es un secreto.
    const SAL: &[u8] = b"burbuja/llave/1";

    fn trozo(b: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: b.len() as u32,
            pbData: b.as_ptr().cast_mut(),
        }
    }

    pub fn cerrar(secreto: &[u8]) -> io::Result<Vec<u8>> {
        let mut sale = CRYPT_INTEGER_BLOB::default();
        // SAFETY: los trozos de entrada viven durante la llamada, que solo los lee; `sale` es nuestro.
        let bien = unsafe {
            CryptProtectData(
                &trozo(secreto),
                null(),
                &trozo(SAL),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut sale,
            )
        };
        if bien == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(recoger(sale))
        }
    }

    pub fn abrir(guardado: &[u8]) -> Option<Vec<u8>> {
        let mut sale = CRYPT_INTEGER_BLOB::default();
        // SAFETY: igual que arriba; la descripción no se pide.
        let bien = unsafe {
            CryptUnprotectData(
                &trozo(guardado),
                std::ptr::null_mut(),
                &trozo(SAL),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut sale,
            )
        };
        (bien != 0).then(|| recoger(sale))
    }

    fn recoger(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if b.pbData.is_null() {
            return vec![];
        }
        // SAFETY: Windows acaba de dar ese bloque con ese largo, y pide que lo soltemos nosotros.
        unsafe {
            let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
            LocalFree(b.pbData.cast());
            v
        }
    }
}
