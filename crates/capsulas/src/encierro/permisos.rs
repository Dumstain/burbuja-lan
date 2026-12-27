//! Qué les deja leer Windows a todas las cajas de aplicación.
use super::windows::ancho;
use std::{path::Path, ptr::null_mut};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetFileSecurityW,
    GetSecurityDescriptorDacl, INHERIT_ONLY_ACE,
};

/// `ACCESS_ALLOWED_ACE_TYPE` y `FILE_READ_DATA`, que en una carpeta es ver lo que tiene.
const PERMITE: u8 = 0;
const FILE_READ_DATA: u32 = 1;

/// Si sus permisos nombran a `ALL RESTRICTED APPLICATION PACKAGES` (S-1-15-2-2): lo puede leer cualquier caja, por estrecha
/// que sea.
pub fn abierto_a_toda_caja(ruta: &Path) -> bool {
    const CUALQUIERA: [u32; 4] = [0x0201, 0x0f00_0000, 2, 2];
    let Ok(ruta) = ancho(ruta.as_os_str()) else {
        return false;
    };
    let mut largo = 0;
    // SAFETY: cada salida es del tamaño que se le dice a Windows, y la lista y sus entradas viven dentro de `permisos`.
    unsafe {
        GetFileSecurityW(
            ruta.as_ptr(),
            DACL_SECURITY_INFORMATION,
            null_mut(),
            0,
            &mut largo,
        );
        let mut permisos = vec![0u64; (largo as usize).div_ceil(8)];
        let p = permisos.as_mut_ptr().cast();
        let (mut hay, mut lista, mut puesta) = (0, null_mut(), 0);
        if largo == 0
            || GetFileSecurityW(
                ruta.as_ptr(),
                DACL_SECURITY_INFORMATION,
                p,
                largo,
                &mut largo,
            ) == 0
            || GetSecurityDescriptorDacl(p, &mut hay, &mut lista, &mut puesta) == 0
            || hay == 0
            || lista.is_null()
        {
            return false;
        }
        (0..u32::from((*lista).AceCount)).any(|i| {
            let mut entrada = null_mut();
            if GetAce(lista, i, &mut entrada) == 0 {
                return false;
            }
            let e = entrada.cast::<ACCESS_ALLOWED_ACE>();
            (*e).Header.AceType == PERMITE
                && u32::from((*e).Header.AceFlags) & INHERIT_ONLY_ACE == 0
                && (*e).Mask & FILE_READ_DATA != 0
                && EqualSid(
                    (&raw mut (*e).SidStart).cast(),
                    CUALQUIERA.as_ptr().cast_mut().cast(),
                ) != 0
        })
    }
}
