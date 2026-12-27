//! Saca wintun.dll del ejecutable a un sitio donde nadie sin permisos pueda cambiarla.
use super::{
    nucleo::{Permisos, ancho, sistema},
    tubo::azar,
};
use crate::Fallo;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::null_mut,
    slice,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Storage::FileSystem::{CreateDirectoryW, FILE_SHARE_READ},
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath},
};

/// La oficial de wintun.net, versión 0.14.1 para x64, sin tocar.
const WINTUN: &[u8] = include_bytes!("../../recursos/wintun.dll");
const HUELLA: [u8; 32] = [
    0xe5, 0xda, 0x84, 0x47, 0xdc, 0x2c, 0x32, 0x0e, 0xdc, 0x0f, 0xc5, 0x2f, 0xa0, 0x18, 0x85, 0xc1,
    0x03, 0xde, 0x8c, 0x11, 0x84, 0x81, 0xf6, 0x83, 0x64, 0x3c, 0xac, 0xc3, 0x22, 0x0d, 0xaf, 0xce,
];
const ARCHIVO: &str = "wintun.dll";
/// Al cerrar la tarjeta, Wintun termina de recoger en un hilo suyo, y hasta entonces Windows no deja borrar la DLL.
const PACIENCIA: Duration = Duration::from_secs(5);
/// Control total para Administradores y el sistema; nadie más, y sin heredar nada. Las dos precauciones con el dueño (que
/// sea el grupo, y que ser dueño solo deje leer los permisos) son porque Windows le permite al dueño de algo cambiar
/// quién lo toca, y la cuenta que dio el permiso es la misma que la de los programas sin permisos.
pub const SOLO_ADMINISTRADORES: &str = "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;RC;;;OW)";

/// Cómo empieza el nombre de la carpeta. Lo demás es azar.
fn principio() -> String {
    format!("{}-adaptador-", comun::NOMBRE)
}

/// La carpeta con la DLL dentro. Se borra al soltarla, así que debe soltarse después de descargar la DLL.
pub struct Carpeta {
    ruta: PathBuf,
    /// Abierto sin permitir que otros lo escriban ni lo borren.
    seguro: Option<File>,
}
impl Carpeta {
    /// `base` debe ser un sitio donde solo un administrador pueda crear cosas: por eso no sirven TEMP ni ProgramData.
    pub fn nueva(base: &Path, permisos: &str) -> Result<Self, Fallo> {
        let ruta = base.join(principio() + &azar()?);
        let permisos =
            Permisos::de(permisos).map_err(|e| sistema("armar los permisos de la carpeta", e))?;
        // SAFETY: la ruta termina en cero y los permisos viven durante la llamada. Falla si ya existe: nunca se usa una
        // carpeta que hizo otro.
        if unsafe { CreateDirectoryW(ancho(&ruta).as_ptr(), &permisos.atributos()) } == 0 {
            return Err(sistema(
                "crear la carpeta del controlador",
                io::Error::last_os_error(),
            ));
        }
        let mut c = Carpeta { ruta, seguro: None };
        c.seguro = Some(c.llenar().map_err(|e| sistema("guardar wintun.dll", e))?);
        Ok(c)
    }
    fn llenar(&self) -> io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.dll())?
            .write_all(WINTUN)?;
        // Primero se bloquea y luego se mira: así lo que se comprueba es lo mismo que se carga.
        let mut f = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(self.dll())?;
        let mut todo = Vec::with_capacity(WINTUN.len());
        Read::by_ref(&mut f)
            .take(WINTUN.len() as u64 + 1)
            .read_to_end(&mut todo)?;
        if Sha256::digest(&todo).as_slice() != HUELLA {
            Err(io::Error::other("la huella no coincide"))
        } else {
            Ok(f)
        }
    }
    pub fn dll(&self) -> PathBuf {
        self.ruta.join(ARCHIVO)
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        self.seguro = None;
        let limite = Instant::now() + PACIENCIA;
        // Si ni así se puede, la borra la próxima sala o «Quitar de esta PC».
        while borrar(&self.ruta).is_err() && Instant::now() < limite {
            sleep(Duration::from_millis(40));
        }
    }
}
/// Solo lo que Burbuja puso: si hay algo más, la carpeta se queda.
fn borrar(ruta: &Path) -> io::Result<()> {
    let si_no_esta = |r: io::Result<()>, bien: &[ErrorKind]| match r {
        Err(e) if !bien.contains(&e.kind()) => Err(e),
        _ => Ok(()),
    };
    si_no_esta(fs::remove_file(ruta.join(ARCHIVO)), &[ErrorKind::NotFound])?;
    si_no_esta(
        fs::remove_dir(ruta),
        &[ErrorKind::NotFound, ErrorKind::DirectoryNotEmpty],
    )
}

/// Las que dejó un ayudante que no pudo terminar.
fn olvidadas(base: &Path) -> impl Iterator<Item = PathBuf> {
    let principio = principio();
    fs::read_dir(base)
        .into_iter()
        .flatten()
        .flatten()
        .filter(move |e| {
            let nombre = e.file_name();
            let nuestra = nombre
                .to_str()
                .and_then(|n| n.strip_prefix(&principio))
                .is_some_and(|r| r.len() == 32 && r.bytes().all(|b| b.is_ascii_hexdigit()));
            // `file_type` no sigue enlaces: uno plantado con este nombre no cuenta como carpeta.
            nuestra && e.file_type().is_ok_and(|t| t.is_dir())
        })
        .map(|e| e.path())
}
pub fn limpiar(base: &Path) {
    olvidadas(base).for_each(|c| _ = borrar(&c));
}
pub fn quedan(base: &Path) -> bool {
    olvidadas(base).next().is_some()
}

/// Archivos de programa, preguntado a Windows y no a una variable de entorno, que la persona puede cambiar.
pub fn archivos_de_programa() -> Result<PathBuf, Fallo> {
    let mut p = null_mut();
    // SAFETY: `p` recibe un texto terminado en cero que se libera aquí, también si falla.
    unsafe {
        let r = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut p);
        let ruta = (r >= 0 && !p.is_null()).then(|| {
            let largo = (0..).take_while(|i| *p.add(*i) != 0).count();
            OsString::from_wide(slice::from_raw_parts(p, largo)).into()
        });
        CoTaskMemFree(p.cast());
        ruta.ok_or_else(|| Fallo::Sistema("Windows no dijo dónde está Archivos de programa".into()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sistema::{quien::mi_sid, wintun::Dll};

    fn base(nombre: &str) -> PathBuf {
        let b =
            std::env::temp_dir().join(format!("burbuja-adaptador-{nombre}-{}", std::process::id()));
        fs::create_dir_all(&b).unwrap();
        b
    }
    fn mios() -> String {
        format!("D:P(A;OICI;FA;;;{})", mi_sid().unwrap())
    }

    #[test]
    fn la_dll_carga_y_tiene_todo_lo_que_se_usa() {
        let b = base("carga");
        let c = Carpeta::nueva(&b, &mios()).unwrap();
        let dll = Dll::cargar(&c.dll()).unwrap();
        // Mientras se usa, nadie la cambia ni la borra.
        assert!(
            OpenOptions::new().write(true).open(c.dll()).is_err()
                && fs::remove_file(c.dll()).is_err()
        );
        drop(dll);
        drop(c);
        assert_eq!(fs::read_dir(&b).unwrap().count(), 0, "no deja rastro");
        fs::remove_dir(b).unwrap();
    }

    #[test]
    fn una_dll_cambiada_no_pasa() {
        let b = base("cambiada");
        let c = Carpeta {
            ruta: b.clone(),
            seguro: None,
        };
        fs::write(c.dll(), b"MZ otra cosa").unwrap();
        assert!(
            c.llenar().is_err(),
            "no se escribe encima de un archivo plantado"
        );
        assert_eq!(fs::read(c.dll()).unwrap(), b"MZ otra cosa");
        assert!(matches!(
            Dll::cargar(&c.dll()),
            Err(Fallo::NoCompatible | Fallo::Sistema(_))
        ));
        assert_eq!(Sha256::digest(WINTUN).as_slice(), HUELLA);
        drop(c);
        assert!(!b.exists());
    }

    #[test]
    fn limpia_solo_lo_suyo() {
        let b = base("limpia");
        let vieja = b.join(principio() + &"a".repeat(32));
        let (con_algo, ajena) = (
            b.join(principio() + &"b".repeat(32)),
            b.join(principio() + "importante"),
        );
        for d in [&vieja, &con_algo, &ajena] {
            fs::create_dir(d).unwrap();
            fs::write(d.join(ARCHIVO), b"x").unwrap();
        }
        fs::write(con_algo.join("notas.txt"), b"x").unwrap();
        assert!(quedan(&b));
        limpiar(&b);
        assert!(
            !vieja.exists() && con_algo.join("notas.txt").exists() && ajena.join(ARCHIVO).exists()
        );
        fs::remove_dir_all(b).unwrap();
    }

    #[test]
    fn sin_permisos_no_se_puede_plantar_nada_ahi() {
        let b = archivos_de_programa().unwrap();
        assert!(b.is_absolute() && b.is_dir());
        assert!(Permisos::de(SOLO_ADMINISTRADORES).is_ok());
        match Carpeta::nueva(&b, SOLO_ADMINISTRADORES) {
            Err(f) => assert!(f.to_string().contains("crear la carpeta"), "{f}"),
            // Con permisos de administrador (en GitHub) no se demuestra lo mismo, pero sí que la carpeta sirve.
            Ok(c) => assert!(Dll::cargar(&c.dll()).is_ok()),
        }
    }

    /// Lo hace como un programa cualquiera de la misma persona. A un administrador, el privilegio de restaurar copias le abre
    /// todo sin mirar los permisos, y Git Bash (con el que corre GitHub) se lo enciende a lo que lanza.
    fn sin_permisos_de_administrador(f: impl FnOnce()) {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::{Security::*, System::Threading::*};
        let mut admin = [0u64; SECURITY_MAX_SID_SIZE.div_ceil(8) as usize];
        let (mut n, mut mio, mut menos) = (SECURITY_MAX_SID_SIZE, null_mut(), null_mut());
        let sid = admin.as_mut_ptr().cast();
        // SAFETY: salidas válidas; `admin` le alcanza a cualquier SID y cada manejador recién creado se queda con un dueño.
        unsafe {
            assert_ne!(
                CreateWellKnownSid(WinBuiltinAdministratorsSid, null_mut(), sid, &mut n),
                0
            );
            let permisos = TOKEN_DUPLICATE | TOKEN_QUERY;
            assert_ne!(OpenProcessToken(GetCurrentProcess(), permisos, &mut mio), 0);
            let mio = OwnedHandle::from_raw_handle(mio);
            let niega = SID_AND_ATTRIBUTES {
                Sid: sid,
                Attributes: 0,
            };
            assert_ne!(
                CreateRestrictedToken(
                    mio.as_raw_handle(),
                    DISABLE_MAX_PRIVILEGE,
                    1,
                    &niega,
                    0,
                    std::ptr::null(),
                    0,
                    std::ptr::null(),
                    &mut menos,
                ),
                0
            );
            let menos = OwnedHandle::from_raw_handle(menos);
            assert_ne!(ImpersonateLoggedOnUser(menos.as_raw_handle()), 0);
        }
        /// También si la prueba falla a la mitad.
        struct Volver;
        impl Drop for Volver {
            fn drop(&mut self) {
                // SAFETY: solo deshace lo de este hilo.
                unsafe { RevertToSelf() };
            }
        }
        let _volver = Volver;
        f();
    }

    /// Ser dueño de la carpeta no deja recuperar los permisos: es lo que intentaría un programa de la misma persona.
    #[test]
    fn el_dueno_no_puede_abrirla_de_nuevo() {
        const CAMBIAR_PERMISOS: u32 = 0x0004_0000; // WRITE_DAC
        const CARPETAS: u32 = 0x0200_0000; // FILE_FLAG_BACKUP_SEMANTICS
        let b = base("dueno");
        // Windows pide además poder leer los atributos al abrir cualquier cosa; por eso los dos dejan leer. Y borrar, para limpiar.
        // El dueño se dice: lo que crea un administrador nace del grupo.
        let yo = mi_sid().unwrap();
        let leer = format!("O:{yo}D:P(A;OICI;FRSD;;;{yo})");
        for (sddl, se_deja) in [(leer.clone(), true), (leer + "(A;OICI;RC;;;OW)", false)] {
            let (d, p) = (b.join("d"), Permisos::de(&sddl).unwrap());
            // SAFETY: igual que en `Carpeta::nueva`.
            assert_ne!(
                unsafe { CreateDirectoryW(ancho(&d).as_ptr(), &p.atributos()) },
                0
            );
            sin_permisos_de_administrador(|| {
                assert!(fs::write(d.join("x"), b"x").is_err());
                let r = OpenOptions::new()
                    .access_mode(CAMBIAR_PERMISOS)
                    .custom_flags(CARPETAS)
                    .open(&d);
                assert_eq!(r.is_ok(), se_deja, "{sddl}: {r:?}");
            });
            fs::remove_dir(d).unwrap();
        }
        fs::remove_dir(b).unwrap();
    }
}
