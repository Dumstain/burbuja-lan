#[path = "acceso.rs"]
mod acceso;

use crate::interfaz::servicios::Copia;
use acceso::crear_acceso;
use anyhow::{Context, ensure};
use comun::NOMBRE;
use std::{
    ffi::OsStr,
    io::ErrorKind,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
    Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
    },
    System::{
        Registry::{
            HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW,
            RegGetValueW, RegSetKeyValueW,
        },
        Threading::CREATE_NO_WINDOW,
    },
    UI::{
        Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify},
        WindowsAndMessaging::AllowSetForegroundWindow,
    },
};

const CLASE: &str = r"Software\Classes\burbuja";
/// La copia anterior mientras se cambia por una nueva: Windows no deja borrar un programa abierto, pero sí renombrarlo.
const VIEJO: &str = "burbuja.viejo";

fn programa() -> String {
    format!("{NOMBRE}.exe")
}
/// Lo que sale en Configuración → Aplicaciones instaladas.
fn aplicacion() -> String {
    format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{NOMBRE}")
}

fn ancho(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

/// Dónde se instala. Aparte, para probar todo en una carpeta y un registro de mentira.
struct Lugares {
    raiz: HKEY,
    /// `%LOCALAPPDATA%\Programs\Burbuja LAN`. Las otras «Burbuja» usan la suya sin apellido.
    carpeta: PathBuf,
    /// El acceso en el menú Inicio.
    menu: PathBuf,
}

impl Lugares {
    fn de_esta_pc() -> anyhow::Result<Lugares> {
        let de = |v: &str| {
            std::env::var_os(v)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .with_context(|| format!("falta %{v}%"))
        };
        Ok(Lugares::en(
            HKEY_CURRENT_USER,
            &de("LOCALAPPDATA")?,
            &de("APPDATA")?,
        ))
    }
    fn en(raiz: HKEY, local: &Path, movil: &Path) -> Lugares {
        let menu = movil.join(r"Microsoft\Windows\Start Menu\Programs");
        Lugares {
            raiz,
            carpeta: local.join("Programs").join(NOMBRE),
            menu: menu.join(format!("{NOMBRE}.lnk")),
        }
    }

    fn programa(&self) -> PathBuf {
        self.carpeta.join(programa())
    }

    fn escribir(&self, clave: &str, nombre: &str, valor: &Valor) -> anyhow::Result<()> {
        let (clave, nombre) = (ancho(clave), ancho(nombre));
        let (clase, bytes) = match valor {
            Valor::Texto(t) => (
                REG_SZ,
                ancho(t).into_iter().flat_map(u16::to_le_bytes).collect(),
            ),
            Valor::Numero(n) => (REG_DWORD, n.to_le_bytes().to_vec()),
        };
        // SAFETY: las cadenas terminan en cero, y el largo va en bytes, contando el cero del texto.
        let r = unsafe {
            RegSetKeyValueW(
                self.raiz,
                clave.as_ptr(),
                nombre.as_ptr(),
                clase,
                bytes.as_ptr().cast(),
                bytes.len() as u32,
            )
        };
        ensure!(
            r == ERROR_SUCCESS,
            "no se pudo escribir en el registro ({r})"
        );
        Ok(())
    }

    fn texto(&self, clave: &str, nombre: &str) -> Option<String> {
        let (clave, nombre) = (ancho(clave), ancho(nombre));
        let mut v = [0u16; 1024];
        let mut bytes = size_of_val(&v) as u32;
        // SAFETY: las cadenas terminan en cero, el búfer es propio y `bytes` dice cuánto mide; con RRF_RT_REG_SZ lo que se
        // lee queda terminado en cero.
        let r = unsafe {
            RegGetValueW(
                self.raiz,
                clave.as_ptr(),
                nombre.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                v.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        let largo = v.iter().position(|&c| c == 0)?;
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&v[..largo]))
    }

    /// Con todo lo que tenga adentro. Si no existe, da igual.
    fn borrar_clave(&self, clave: &str) -> anyhow::Result<()> {
        let clave = ancho(clave);
        // SAFETY: cadena terminada en cero. Solo se llama con las dos claves de este archivo, y ya comprobado que son
        // nuestras.
        let r = unsafe { RegDeleteTreeW(self.raiz, clave.as_ptr()) };
        ensure!(
            r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND,
            "no se pudo limpiar el registro ({r})"
        );
        Ok(())
    }

    /// Lo que corre hoy al tocar un enlace `burbuja://`.
    fn orden_actual(&self) -> Option<String> {
        self.texto(&format!(r"{CLASE}\shell\open\command"), "")
    }

    /// La de Aplicaciones instaladas es nuestra si habla de nuestra carpeta.
    fn en_aplicaciones(&self) -> bool {
        self.texto(&aplicacion(), "InstallLocation")
            .is_some_and(|c| c.eq_ignore_ascii_case(&self.carpeta.to_string_lossy()))
    }

    fn instalada(&self) -> bool {
        self.programa().is_file()
            && self
                .orden_actual()
                .is_some_and(|o| o.eq_ignore_ascii_case(&orden(&self.programa())))
    }

    /// `mia`: la versión de la que está abierta.
    fn copia(&self, mia: Version) -> Copia {
        match version_de(&self.programa()) {
            // Ofrecer esta sería cambiar la instalada por una más vieja.
            Some(suya) if suya > mia => Copia::AlDia,
            _ if !self.instalada() => Copia::Falta,
            Some(suya) if suya < mia => Copia::Vieja,
            _ => Copia::AlDia,
        }
    }

    /// La instalada, si es más nueva que la que está abierta. Ella nunca pasa a nadie: no se pueden llamar sin fin.
    fn mas_nueva(&self, mia: Version, corriendo: &Path) -> Option<PathBuf> {
        let suya = self.programa();
        let sirve = self.instalada() && version_de(&suya)? > mia && !mismo(corriendo, &suya);
        sirve.then_some(suya)
    }

    /// Copia `origen` a su carpeta, le pone acceso en el menú y le da los enlaces. Se puede repetir.
    fn instalar(&self, origen: &Path) -> anyhow::Result<()> {
        let programa = self.programa();
        ensure!(
            !programa.to_string_lossy().contains(['"', '%']),
            "tu carpeta de programas tiene un nombre que el registro no acepta"
        );
        std::fs::create_dir_all(&self.carpeta)?;
        if !mismo(origen, &programa) {
            // Primero completa a un lado: un corte a medias no deja un programa roto.
            let nueva = self.carpeta.join("burbuja.nuevo");
            std::fs::copy(origen, &nueva).context("no se pudo copiar el programa")?;
            self.limpiar();
            if programa.exists() {
                std::fs::rename(&programa, self.carpeta.join(VIEJO))
                    .context("no se pudo apartar la anterior")?;
            }
            std::fs::rename(&nueva, &programa).context("no se pudo dejar el programa")?;
            self.limpiar();
        }
        for (clave, nombre, valor) in valores(&programa) {
            self.escribir(&clave, nombre, &valor)?;
        }
        for (nombre, valor) in en_la_lista(&programa)? {
            self.escribir(&aplicacion(), nombre, &valor)?;
        }
        if let Some(menu) = self.menu.parent() {
            std::fs::create_dir_all(menu)?;
        }
        crear_acceso(&programa, &self.menu)
    }

    /// Borra la copia anterior, si ya nadie la usa.
    fn limpiar(&self) {
        let _ = std::fs::remove_file(self.carpeta.join(VIEJO));
    }

    /// Deshace [`Lugares::instalar`]. Devuelve la carpeta si hay que borrarla cuando el programa termine, porque es el que
    /// está corriendo. Si los enlaces son de otra copia de Burbuja, los deja como están.
    fn quitar(&self, corriendo: &Path) -> anyhow::Result<Option<PathBuf>> {
        let programa = self.programa();
        let nuestra = [&programa, corriendo].map(orden_de);
        if self
            .orden_actual()
            .is_some_and(|o| nuestra.iter().any(|n| o.eq_ignore_ascii_case(n)))
        {
            self.borrar_clave(CLASE)?;
        }
        borrar(&self.menu).context("no se pudo quitar el acceso del menú")?;
        self.limpiar();
        let abierto = mismo(corriendo, &programa);
        if !abierto {
            borrar(&programa).context("no se pudo borrar el programa")?;
            // Windows no borra la carpeta donde alguien está trabajando, y la que se abre al actualizar hereda la de antes.
            if std::env::current_dir().is_ok_and(|c| mismo(&c, &self.carpeta)) {
                let _ = std::env::set_current_dir(std::env::temp_dir());
            }
            // Solo si quedó vacía: lo que la persona haya puesto ahí es suyo.
            let _ = std::fs::remove_dir(&self.carpeta);
        }
        // Al último: si algo falló antes, desde ahí se puede volver a intentar.
        if self.en_aplicaciones() {
            self.borrar_clave(&aplicacion())?;
        }
        Ok(abierto.then(|| self.carpeta.clone()))
    }
}

type Version = [u16; 4];

/// La de este programa, como la escribe `build.rs` en sus recursos.
fn mi_version() -> Version {
    let [a, b, c] = crate::unica::mi_version();
    [a, b, c, 0]
}

/// La que un ejecutable dice en sus recursos. Nada si no existe o no la dice.
fn version_de(programa: &Path) -> Option<Version> {
    /// Los recursos de versión de un programa ocupan unos pocos KB.
    const TOPE: u32 = 1 << 20;
    let (ruta, raiz) = (ancho(programa), ancho(r"\"));
    // SAFETY: las cadenas terminan en cero; el bloque es propio, mide lo que se le dice al sistema y vive mientras se lee
    // la estructura, que apunta adentro de él.
    let v = unsafe {
        let largo = GetFileVersionInfoSizeW(ruta.as_ptr(), null_mut());
        if largo == 0 || largo > TOPE {
            return None;
        }
        let mut bloque = vec![0u8; largo as usize];
        if GetFileVersionInfoW(ruta.as_ptr(), 0, largo, bloque.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let (mut donde, mut mide) = (null_mut(), 0);
        let hay = VerQueryValueW(bloque.as_ptr().cast(), raiz.as_ptr(), &mut donde, &mut mide);
        if hay == 0 || (mide as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        donde.cast::<VS_FIXEDFILEINFO>().read_unaligned()
    };
    let par = |n: u32| [(n >> 16) as u16, n as u16];
    let ([a, b], [c, d]) = (par(v.dwFileVersionMS), par(v.dwFileVersionLS));
    Some([a, b, c, d])
}

fn orden_de(p: impl AsRef<Path>) -> String {
    orden(p.as_ref())
}

fn borrar(p: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Si las dos rutas llevan al mismo archivo.
fn mismo(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[derive(Debug, PartialEq)]
enum Valor {
    Texto(String),
    Numero(u32),
}

/// Lo que se escribe para los enlaces: subclave, nombre del valor (vacío es el principal) y qué dice.
fn valores(programa: &Path) -> Vec<(String, &'static str, Valor)> {
    let p = programa.display();
    [
        (CLASE.into(), "", format!("URL:{NOMBRE}")),
        (CLASE.into(), "URL Protocol", String::new()),
        (format!(r"{CLASE}\DefaultIcon"), "", format!("\"{p}\",0")),
        (format!(r"{CLASE}\shell\open\command"), "", orden(programa)),
    ]
    .map(|(clave, nombre, texto)| (clave, nombre, Valor::Texto(texto)))
    .into()
}

/// Lo que Aplicaciones instaladas enseña de la copia que quedó en `programa`.
fn en_la_lista(programa: &Path) -> anyhow::Result<Vec<(&'static str, Valor)>> {
    let p = programa.display();
    let [a, b, c, _] = version_de(programa).unwrap_or_else(mi_version);
    let carpeta = programa.parent().context("el programa no tiene carpeta")?;
    let kb = std::fs::metadata(programa)?.len().div_ceil(1024);
    let textos = [
        ("DisplayName", NOMBRE.into()),
        ("DisplayVersion", format!("{a}.{b}.{c}")),
        ("DisplayIcon", p.to_string()),
        ("InstallLocation", carpeta.display().to_string()),
        ("Publisher", comun::AUTOR.into()),
        ("URLInfoAbout", comun::CODIGO.into()),
        (
            "UninstallString",
            format!("\"{p}\" {}", crate::arranque::QUITAR),
        ),
    ];
    let numeros = [
        ("NoModify", 1),
        ("NoRepair", 1),
        ("EstimatedSize", kb.try_into().unwrap_or(u32::MAX)),
    ];
    let textos = textos.map(|(n, t)| (n, Valor::Texto(t)));
    Ok(textos
        .into_iter()
        .chain(numeros.map(|(n, x)| (n, Valor::Numero(x))))
        .collect())
}

fn orden(programa: &Path) -> String {
    format!(
        "\"{}\" {} \"%1\"",
        programa.display(),
        crate::arranque::ABRIR
    )
}

/// Un programa abierto no se puede borrar a sí mismo: lo hace la terminal del sistema, que lo intenta cada segundo, hasta
/// treinta veces. Después, igual con la carpeta: aunque ya esté vacía, un antivirus puede tenerla abierta un momento. Van
/// aparte para no borrar el programa si mientras tanto se volvió a instalar. La ruta viaja en una variable, no en la orden, y
/// solo se borra lo nuestro. `arriba`: las que la contienen, que después se van en ese orden si no les quedó nada.
pub fn borrar_al_terminar(carpeta: &Path, arriba: &[&Path]) -> anyhow::Result<()> {
    let sistema = std::env::var_os("SystemRoot").context("falta %SystemRoot%")?;
    let terminal = Path::new(&sistema).join(r"System32\cmd.exe");
    let programa = format!(r"%BURBUJA_CARPETA%\{}", programa());
    let espera = r"%SystemRoot%\System32\ping.exe -n 2 127.0.0.1 >nul";
    let nombre = |i: usize| format!("BURBUJA_ARRIBA_{i}");
    let vacias: String = (0..arriba.len())
        .map(|i| format!(" & rd \"%{}%\" 2>nul", nombre(i)))
        .collect();
    Command::new(terminal)
        .raw_arg(format!(
            "/d /q /s /c \"(for /l %i in (1,1,30) do if exist \"{programa}\" (del /f /q \"{programa}\" >nul 2>nul & \
             if exist \"{programa}\" {espera})) & \
             (for /l %i in (1,1,30) do if exist \"%BURBUJA_CARPETA%\" (rd \"%BURBUJA_CARPETA%\" 2>nul & \
             if exist \"%BURBUJA_CARPETA%\" {espera})){vacias}\""
        ))
        .env("BURBUJA_CARPETA", carpeta)
        .envs(arriba.iter().enumerate().map(|(i, una)| (nombre(i), una)))
        .current_dir(sistema)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    Ok(())
}

/// Abre `programa` como lo haría Windows, y espera a saber si abrió: porque `ya_abrio`, o porque terminó sin error, que es que
/// le dejó el recado a otra. Sin plazo: la que falla enseña su aviso, y no termina hasta que la persona lo cierra.
fn abrir(
    programa: &Path,
    enlace: Option<&str>,
    ya_abrio: impl Fn() -> bool,
) -> std::io::Result<bool> {
    let mut orden = Command::new(programa);
    if let Some(e) = enlace {
        orden.args([crate::arranque::ABRIR, e]);
    }
    let mut suya = orden.spawn()?;
    // Esta es la que abrió la persona: el turno de ponerse al frente se lo pasa a la otra.
    // SAFETY: no recibe punteros.
    unsafe { AllowSetForegroundWindow(suya.id()) };
    loop {
        if let Some(como) = suya.try_wait()? {
            return Ok(como.success());
        }
        if ya_abrio() {
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn avisar() {
    // SAFETY: con SHCNF_IDLIST y sin objetos, los punteros nulos son lo esperado.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
}

// --- Lo que se usa desde fuera ---

pub fn copia() -> Copia {
    Lugares::de_esta_pc().map_or(Copia::AlDia, |l| l.copia(mi_version()))
}
pub fn instalar() -> anyhow::Result<()> {
    Lugares::de_esta_pc()?.instalar(&std::env::current_exe()?)?;
    avisar();
    Ok(())
}
/// Quien abre una copia vieja, como la de Descargas, teniendo instalada una más nueva, quiere esa: la abre con su enlace.
/// Dice si quedó abierta. `ya_abrio`: si ya hay una Burbuja que contesta.
pub fn pasar_a_la_instalada(enlace: Option<&str>, ya_abrio: impl Fn() -> bool) -> bool {
    let suya = || {
        let corriendo = std::env::current_exe().ok()?;
        Lugares::de_esta_pc()
            .ok()?
            .mas_nueva(mi_version(), &corriendo)
    };
    suya().is_some_and(|suya| match abrir(&suya, enlace, ya_abrio) {
        Ok(true) => true,
        no => {
            tracing::warn!("la instalada es más nueva, y no abrió: {no:?}");
            false
        }
    })
}
/// Lo que se quedó al cambiar la copia por una nueva mientras la anterior seguía abierta.
pub fn limpiar() {
    if let Ok(l) = Lugares::de_esta_pc() {
        l.limpiar();
    }
}
pub fn se_puede_quitar() -> bool {
    Lugares::de_esta_pc()
        .is_ok_and(|l| l.instalada() || l.programa().exists() || l.en_aplicaciones())
}
/// Se llama al terminar, con la ventana ya cerrada.
pub fn quitar() -> anyhow::Result<()> {
    let queda = Lugares::de_esta_pc()?.quitar(&std::env::current_exe()?)?;
    avisar();
    queda.map_or(Ok(()), |c| borrar_al_terminar(&c, &[]))
}

#[cfg(test)]
#[path = "pruebas.rs"]
mod pruebas;
