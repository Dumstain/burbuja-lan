//! Reglas del Firewall de Windows que no dejan que un programa reciba nada. Solo se leen.
use std::path::{Path, PathBuf};

/// Si el Firewall de Windows tiene un bloqueo de entrada activo para este programa. Es lo que queda cuando alguien
/// contesta «Cancelar» la primera vez que abre un juego, y gana a cualquier permiso.
pub fn bloqueado_por_windows(programa: &Path) -> bool {
    let buscado = crate::programa::llave(programa);
    bloqueados()
        .iter()
        .any(|p| crate::programa::llave(p) == buscado)
}

/// Todos los programas con un bloqueo de entrada activo.
#[cfg(windows)]
pub(crate) fn bloqueados() -> Vec<PathBuf> {
    let mut v = Vec::new();
    registro::cada_regla(|r| {
        if let Some(app) = programa_bloqueado(r) {
            v.push(PathBuf::from(expandir(app, |n| std::env::var(n).ok())));
        }
    });
    v.sort();
    v.dedup();
    v
}
#[cfg(not(windows))]
pub(crate) fn bloqueados() -> Vec<PathBuf> {
    Vec::new()
}

/// El programa de una regla como `v2.33|Action=Block|Active=TRUE|Dir=In|Protocol=17|Profile=Public|App=C:\…|`, si lo
/// deja sin recibir nada en la burbuja. No cuentan las que solo cierran unos puertos o unas direcciones, ni las que no
/// valen en redes públicas, que es como Windows ve a una red que no conoce.
#[cfg(any(windows, test))]
fn programa_bloqueado(regla: &str) -> Option<&str> {
    let (mut bloquea, mut activa, mut entra) = (false, false, false);
    let (mut perfiles, mut publico, mut app) = (false, false, None);
    for (clave, valor) in regla.split('|').filter_map(|c| c.split_once('=')) {
        match clave {
            "Action" => bloquea = valor.eq_ignore_ascii_case("Block"),
            "Active" => activa = valor.eq_ignore_ascii_case("TRUE"),
            "Dir" => entra = valor.eq_ignore_ascii_case("In"),
            "Profile" => {
                perfiles = true;
                publico |= valor.eq_ignore_ascii_case("Public");
            }
            "App" if !valor.eq_ignore_ascii_case("System") => app = Some(valor),
            "Protocol" if !["6", "17"].contains(&valor) => return None,
            "IF" | "IFType" | "Svc" => return None,
            c if ["LPort", "RPort", "LA4", "RA4", "LA6", "RA6"]
                .iter()
                .any(|p| c.starts_with(p)) =>
            {
                return None;
            }
            _ => {}
        }
    }
    app.filter(|a| bloquea && activa && entra && (publico || !perfiles) && !a.is_empty())
}

/// Cambia `%ProgramFiles%` y parecidos por su valor. Lo que no se conoce se deja igual.
#[cfg(any(windows, test))]
fn expandir(texto: &str, valor: impl Fn(&str) -> Option<String>) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some((antes, despues)) = resto.split_once('%') {
        salida.push_str(antes);
        let conocido = despues
            .split_once('%')
            .and_then(|(n, sigue)| Some((valor(n)?, sigue)));
        if let Some((v, sigue)) = conocido {
            salida.push_str(&v);
            resto = sigue;
        } else {
            salida.push('%');
            resto = despues;
        }
    }
    salida + resto
}

#[cfg(windows)]
mod registro {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS},
        System::Registry::{
            HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
        },
    };
    use windows_sys::w;

    struct Llave(HKEY);
    impl Drop for Llave {
        fn drop(&mut self) {
            // SAFETY: la abrimos nosotros y se cierra una sola vez.
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn abrir() -> Option<Llave> {
        let ruta = w!(
            r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules"
        );
        let mut h: HKEY = null_mut();
        // SAFETY: `ruta` es un texto fijo terminado en cero y `h` vive durante la llamada. Solo se pide leer.
        let r = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, ruta, 0, KEY_READ, &mut h) };
        (r == ERROR_SUCCESS).then_some(Llave(h))
    }

    pub fn cada_regla(mut mirar: impl FnMut(&str)) {
        let Some(llave) = abrir() else { return };
        let mut nombre = vec![0u16; 16 * 1024]; // el máximo que admite el registro para un nombre
        let mut dato = vec![0u16; 32 * 1024];
        for i in 0.. {
            let mut letras = nombre.len() as u32;
            let mut bytes = (dato.len() * 2) as u32;
            let mut tipo = 0;
            // SAFETY: cada largo dice lo que cabe en su destino, y todos los destinos son propios.
            let r = unsafe {
                RegEnumValueW(
                    llave.0,
                    i,
                    nombre.as_mut_ptr(),
                    &mut letras,
                    null(),
                    &mut tipo,
                    dato.as_mut_ptr().cast(),
                    &mut bytes,
                )
            };
            match r {
                ERROR_SUCCESS if tipo == REG_SZ => {
                    let escrito = dato.get(..bytes as usize / 2).unwrap_or_default();
                    mirar(String::from_utf16_lossy(escrito).trim_end_matches('\0'));
                }
                // Una regla de más de 64 KB no la puso el aviso de Windows.
                ERROR_SUCCESS | ERROR_MORE_DATA => {}
                _ => return,
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_reglas_bloquean() {
        let base = r"v2.33|Action=Block|Active=TRUE|Dir=In|Protocol=17|Profile=Public|App=C:\Juegos\Cometa.exe|Name=Cometa|Desc=x=y|Defer=User|";
        assert_eq!(programa_bloqueado(base), Some(r"C:\Juegos\Cometa.exe"));
        assert!(
            programa_bloqueado(&base.replace("|Profile=Public", "")).is_some(),
            "sin perfil vale en todos"
        );
        assert!(
            programa_bloqueado(&base.replace("Profile=Public", "Profile=Private|Profile=Public"))
                .is_some()
        );
        for (de, a) in [
            ("Action=Block", "Action=Allow"),
            ("Active=TRUE", "Active=FALSE"),
            ("Dir=In", "Dir=Out"),
            ("Profile=Public", "Profile=Private"),
            ("Protocol=17", "Protocol=1"),
            ("Protocol=17", "Protocol=17|LPort2_10=55520-55529"),
            ("Protocol=17", "Protocol=17|RA4=10.0.0.0/255.0.0.0"),
            (r"App=C:\Juegos\Cometa.exe", "App=System"),
            (r"|App=C:\Juegos\Cometa.exe", ""),
        ] {
            assert_eq!(programa_bloqueado(&base.replace(de, a)), None, "{a}");
        }
        for basura in ["", "|||", "=|=|=", "App=", "v2.33"] {
            assert_eq!(programa_bloqueado(basura), None);
        }
    }

    #[test]
    fn variables_en_la_ruta() {
        let v = |n: &str| {
            n.eq_ignore_ascii_case("ProgramFiles")
                .then(|| r"C:\Program Files".to_string())
        };
        assert_eq!(
            expandir(r"%ProgramFiles%\a.exe", v),
            r"C:\Program Files\a.exe"
        );
        assert_eq!(
            expandir(r"C:\100%\%raro%\%programfiles%", v),
            r"C:\100%\%raro%\C:\Program Files"
        );
        assert_eq!(expandir("%", v), "%");
    }

    #[cfg(windows)]
    #[test]
    fn lee_las_reglas_de_esta_pc() {
        let mut n = 0;
        registro::cada_regla(|r| n += r.contains("|Action=") as usize);
        assert!(n > 20, "solo {n} reglas");
        assert!(!bloqueado_por_windows(Path::new(r"C:\no\existe\nada.exe")));
        for p in bloqueados() {
            assert!(bloqueado_por_windows(&p));
        }
    }
}
