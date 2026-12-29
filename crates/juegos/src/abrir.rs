//! Abrir un juego. Solo se ejecutan programas que la persona eligió o enlaces de tienda con la forma exacta.
use crate::{Abrir, Juego};
use std::{
    fmt, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Debug)]
pub enum ErrorAbrir {
    /// El programa ya no está donde estaba.
    NoEsta,
    /// El sistema preguntó si dar permisos y la persona dijo que no.
    Cancelado,
    /// Se pidieron argumentos extra y por este camino no se pueden pasar.
    SinArgumentos,
    /// Lo guardado no es un programa ni un enlace que se deba abrir.
    NoSirve,
    Fallo(io::Error),
}
impl fmt::Display for ErrorAbrir {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoEsta => f.write_str("el juego ya no está"),
            Self::Cancelado => f.write_str("no se dio el permiso"),
            Self::SinArgumentos => f.write_str("a este juego no se le pueden pasar argumentos"),
            Self::NoSirve => f.write_str("eso no se puede abrir"),
            // Sin la ruta: los errores del sistema no la traen.
            Self::Fallo(e) => write!(f, "el sistema no lo abrió: {e}"),
        }
    }
}
impl std::error::Error for ErrorAbrir {}

/// Lo que se le agrega solo por esa vez.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ademas<'a> {
    /// Después de los suyos. Los enlaces de Epic no admiten ninguno.
    pub argumentos: &'a [String],
    /// Para su ambiente, solo en Linux.
    pub ambiente: &'a [(&'a str, &'a str)],
    /// Carpetas que tiene que poder leer: un Flatpak no ve las de la persona si no se le dan.
    pub carpetas: &'a [&'a Path],
}

/// Abre el juego. Devuelve el número del proceso si lo arrancó aquí; los de tienda y los que piden permisos, no.
/// `extra` se añade a los argumentos propios (los enlaces de Epic no admiten ninguno).
pub fn abrir(juego: &Juego, extra: &[String]) -> Result<Option<u32>, ErrorAbrir> {
    let ademas = Ademas {
        argumentos: extra,
        ..Ademas::default()
    };
    abrir_con(juego, &ademas)
}

pub fn abrir_con(juego: &Juego, ademas: &Ademas) -> Result<Option<u32>, ErrorAbrir> {
    let extra = ademas.argumentos;
    if extra.len() > 64 || extra.iter().any(|a| a.len() > 2048 || a.contains('\0')) {
        return Err(ErrorAbrir::SinArgumentos);
    }
    match &juego.abrir {
        Abrir::Enlace(enlace) => {
            let enlace = con_argumentos(enlace, extra)?;
            abrir_enlace(&enlace)?;
            Ok(None)
        }
        Abrir::Programa {
            argumentos,
            trabajo,
        } => {
            let programa = juego.programa.as_deref().ok_or(ErrorAbrir::NoEsta)?;
            if !programa.is_absolute() || !programa.is_file() {
                return Err(ErrorAbrir::NoEsta);
            }
            if !es_programa(programa) || argumentos.len() > 8192 || argumentos.contains('\0') {
                return Err(ErrorAbrir::NoSirve);
            }
            // Puede venir de lo guardado por una versión que no lo miraba al agregar, o de una cápsula.
            let con_argumentos = !argumentos.trim().is_empty() || !extra.is_empty();
            if con_argumentos && es_interprete(programa) {
                return Err(ErrorAbrir::NoSirve);
            }
            let carpeta = trabajo
                .clone()
                .filter(|t| t.is_dir())
                .or_else(|| programa.parent().map(PathBuf::from));
            ejecutar(
                programa,
                argumentos,
                ademas,
                carpeta.as_deref().ok_or(ErrorAbrir::NoEsta)?,
            )
        }
    }
}

/// `steam://rungameid/N`, `steam://run/N` o el enlace de arranque de Epic. Nada más llega al sistema.
pub fn enlace_valido(enlace: &str) -> bool {
    let numero = |n: &str| (1..=20).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    if let Some(n) = enlace
        .strip_prefix("steam://rungameid/")
        .or_else(|| enlace.strip_prefix("steam://run/"))
    {
        return numero(n);
    }
    let Some(resto) = enlace.strip_prefix("com.epicgames.launcher://apps/") else {
        return false;
    };
    let Some((quien, consulta)) = resto.split_once('?') else {
        return false;
    };
    let de_nombre =
        |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'%' | b':');
    enlace.len() <= 512
        && !quien.is_empty()
        && quien.bytes().all(de_nombre)
        && matches!(consulta, "action=launch" | "action=launch&silent=true")
}

/// Steam acepta argumentos en `steam://run/N//…/` y antes de usarlos se los enseña a la persona. Van en una sola línea que
/// el juego vuelve a separar: sin comillas, un nombre con espacios se volvería varios argumentos.
pub(crate) fn con_argumentos(enlace: &str, extra: &[String]) -> Result<String, ErrorAbrir> {
    if !enlace_valido(enlace) {
        return Err(ErrorAbrir::NoSirve);
    }
    if extra.is_empty() {
        return Ok(enlace.to_string());
    }
    let numero = enlace
        .strip_prefix("steam://rungameid/")
        .or_else(|| enlace.strip_prefix("steam://run/"));
    let numero = numero
        .and_then(|n| n.parse::<u32>().ok())
        .ok_or(ErrorAbrir::SinArgumentos)?;
    let codificar = |a: &String| -> String {
        citar(a)
            .bytes()
            .map(|b| match b {
                b'a'..=b'z'
                | b'A'..=b'Z'
                | b'0'..=b'9'
                | b'-'
                | b'_'
                | b'.'
                | b'~'
                | b'+'
                | b'='
                | b':' => char::from(b).to_string(),
                b => format!("%{b:02X}"),
            })
            .collect()
    };
    Ok(format!(
        "steam://run/{numero}//{}/",
        extra.iter().map(codificar).collect::<Vec<_>>().join("%20")
    ))
}

/// Un argumento tal como lo vuelve a separar `CommandLineToArgvW`.
fn citar(argumento: &str) -> String {
    if !argumento.is_empty() && !argumento.contains([' ', '\t', '\n', '"']) {
        return argumento.to_string();
    }
    let mut salida = String::from('"');
    let mut barras = 0;
    for c in argumento.chars() {
        // Las barras solo son especiales delante de una comilla: ahí van dobles.
        if c == '"' {
            salida.extend(std::iter::repeat_n('\\', barras + 1));
        }
        barras = if c == '\\' { barras + 1 } else { 0 };
        salida.push(c);
    }
    salida.extend(std::iter::repeat_n('\\', barras));
    salida.push('"');
    salida
}

/// En Windows solo `.exe`: un guion pasaría por el intérprete de órdenes, que lee los argumentos a su manera.
#[cfg(windows)]
pub fn es_programa(ruta: &Path) -> bool {
    ruta.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}
#[cfg(unix)]
pub fn es_programa(ruta: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(ruta).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Programas que hacen lo que digan sus argumentos: con ellos, abrir «un juego» sería cumplir cualquier orden.
const INTERPRETES: [&str; 26] = [
    "ash",
    "bash",
    "busybox",
    "cmd",
    "conhost",
    "csh",
    "cscript",
    "dash",
    "fish",
    "ksh",
    "msbuild",
    "mshta",
    "msiexec",
    "powershell",
    "powershell_ise",
    "pwsh",
    "py",
    "python",
    "pythonw",
    "pyw",
    "regsvr32",
    "rundll32",
    "sh",
    "wscript",
    "wsl",
    "zsh",
];

/// Uno de esos, esté donde esté, o cualquier programa que venga con Windows: ahí no hay juegos y sí muchas herramientas
/// que sirven para lo mismo.
pub fn es_interprete(programa: &Path) -> bool {
    let nombre = programa
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let nombre = nombre.trim_end_matches(".exe");
    // `python3.12` también es `python`.
    let sin_numero = nombre.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    [nombre, sin_numero].iter().any(|n| INTERPRETES.contains(n)) || es_de_windows(programa)
}

#[cfg(windows)]
fn es_de_windows(programa: &Path) -> bool {
    let real = |r: &Path| r.canonicalize().unwrap_or_else(|_| r.to_path_buf());
    let raiz = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    real(programa).starts_with(real(raiz.as_ref()))
}
#[cfg(unix)]
fn es_de_windows(_: &Path) -> bool {
    false
}

fn sin_terminal(orden: &mut Command) {
    orden
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        orden,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW,
    );
    // Grupo propio: un Ctrl+C a Burbuja no se lleva el juego.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(orden, 0);
}

fn arrancar(mut orden: Command) -> io::Result<u32> {
    sin_terminal(&mut orden);
    let hijo = orden.spawn()?;
    let numero = hijo.id();
    // En Unix un hijo terminado queda como «zombi» hasta que alguien lo recoge.
    #[cfg(unix)]
    std::thread::spawn(move || {
        let mut hijo = hijo;
        hijo.wait()
    });
    Ok(numero)
}

#[cfg(windows)]
fn ejecutar(
    programa: &Path,
    argumentos: &str,
    ademas: &Ademas,
    carpeta: &Path,
) -> Result<Option<u32>, ErrorAbrir> {
    use std::os::windows::process::CommandExt;
    /// «La operación solicitada requiere elevación».
    const PIDE_PERMISOS: i32 = 740;
    let extra = ademas.argumentos;
    let mut orden = Command::new(programa);
    orden.current_dir(carpeta);
    if !argumentos.is_empty() {
        orden.raw_arg(argumentos);
    }
    orden.args(extra);
    match arrancar(orden) {
        Ok(numero) => Ok(Some(numero)),
        Err(e) if e.raw_os_error() == Some(PIDE_PERMISOS) => {
            let linea = std::iter::once(argumentos.to_string())
                .filter(|a| !a.is_empty())
                .chain(extra.iter().map(|a| citar(a)));
            crate::windows::abrir_con_sistema(
                programa.as_os_str(),
                &linea.collect::<Vec<_>>().join(" "),
                Some(carpeta),
            )?;
            Ok(None)
        }
        Err(e) => Err(ErrorAbrir::Fallo(e)),
    }
}

#[cfg(unix)]
fn ejecutar(
    programa: &Path,
    argumentos: &str,
    ademas: &Ademas,
    carpeta: &Path,
) -> Result<Option<u32>, ErrorAbrir> {
    let mut suyos = crate::acceso::partir(argumentos);
    if programa.file_name() == Some("flatpak".as_ref()) {
        crate::envueltos::que_vea(&mut suyos, ademas.carpetas);
    }
    let mut orden = Command::new(programa);
    orden
        .current_dir(carpeta)
        .args(suyos)
        .args(ademas.argumentos)
        .envs(ademas.ambiente.iter().copied());
    arrancar(orden).map(Some).map_err(ErrorAbrir::Fallo)
}

#[cfg(windows)]
fn abrir_enlace(enlace: &str) -> Result<(), ErrorAbrir> {
    crate::windows::abrir_con_sistema(enlace.as_ref(), "", None)
}

#[cfg(unix)]
fn abrir_enlace(enlace: &str) -> Result<(), ErrorAbrir> {
    let mut orden = Command::new("xdg-open");
    orden.arg(enlace);
    arrancar(orden).map(drop).map_err(ErrorAbrir::Fallo)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Origen, apoyo::Carpeta};

    #[test]
    fn solo_enlaces_de_tienda_bien_hechos() {
        for bueno in [
            "steam://rungameid/570",
            "steam://run/10",
            "com.epicgames.launcher://apps/Fortnite?action=launch&silent=true",
            "com.epicgames.launcher://apps/ns%3Aid%3Aapp?action=launch",
        ] {
            assert!(enlace_valido(bueno), "{bueno}");
        }
        for malo in [
            "",
            "steam://rungameid/",
            "steam://rungameid/5a",
            "steam://rungameid/570/",
            "steam://run/10//-novid/",
            "steam://uninstall/570",
            "STEAM://rungameid/570",
            "http://steam/rungameid/1",
            "com.epicgames.launcher://apps/x",
            "com.epicgames.launcher://apps/x/../y?action=launch",
            "com.epicgames.launcher://apps/x?action=uninstall",
            "com.epicgames.launcher://apps/a b?action=launch",
            r"C:\Windows\System32\cmd.exe",
        ] {
            assert!(!enlace_valido(malo), "{malo}");
        }
    }

    #[test]
    fn argumentos_para_la_tienda() {
        let extra = [
            "+connect".to_string(),
            "192.168.7.1:27015".to_string(),
            "a b/&\"".to_string(),
            "".to_string(),
        ];
        let enlace = con_argumentos("steam://rungameid/10", &extra).unwrap();
        assert_eq!(
            enlace,
            "steam://run/10//+connect%20192.168.7.1:27015%20%22a%20b%2F%26%5C%22%22%20%22%22/"
        );
        // Un nombre con guiones sigue siendo un solo argumento.
        assert_eq!(
            con_argumentos("steam://run/10", &["a -insecure -dev".into()]).unwrap(),
            "steam://run/10//%22a%20-insecure%20-dev%22/"
        );
        assert_eq!(
            con_argumentos("steam://rungameid/10", &[]).unwrap(),
            "steam://rungameid/10"
        );
        let epic = "com.epicgames.launcher://apps/x?action=launch";
        assert!(matches!(
            con_argumentos(epic, &extra),
            Err(ErrorAbrir::SinArgumentos)
        ));
        assert!(matches!(
            con_argumentos("file:///etc", &[]),
            Err(ErrorAbrir::NoSirve)
        ));
    }

    #[test]
    fn citar_como_lo_lee_windows() {
        for (entra, sale) in [
            ("simple", "simple"),
            (r"C:\sin\espacios\", r"C:\sin\espacios\"),
            ("dos palabras", r#""dos palabras""#),
            ("", r#""""#),
            (r#"di "hola""#, r#""di \"hola\"""#),
            (r"C:\con espacio\", r#""C:\con espacio\\""#),
            (r#"a\"b"#, r#""a\\\"b""#),
        ] {
            assert_eq!(citar(entra), sale, "{entra}");
        }
    }

    fn juego(programa: &Path, argumentos: &str) -> Juego {
        Juego {
            id: "mano:x".into(),
            nombre: "x".into(),
            origen: Origen::Mano,
            abrir: Abrir::Programa {
                argumentos: argumentos.into(),
                trabajo: None,
            },
            carpeta: programa.parent().map(PathBuf::from),
            programa: Some(programa.into()),
            steam: None,
            portada: None,
            icono: None,
        }
    }

    #[test]
    fn no_abre_lo_que_no_debe() {
        let c = Carpeta::nueva("abrir-no");
        let texto = c.escribir("a.txt", b"x");
        assert!(matches!(
            abrir(&juego(&c.ruta.join("no.exe"), ""), &[]),
            Err(ErrorAbrir::NoEsta)
        ));
        assert!(matches!(
            abrir(&juego(Path::new("relativo.exe"), ""), &[]),
            Err(ErrorAbrir::NoEsta)
        ));
        assert!(matches!(
            abrir(&juego(&texto, ""), &[]),
            Err(ErrorAbrir::NoSirve)
        ));
        assert!(matches!(
            abrir(&juego(&texto, ""), &vec![String::new(); 65]),
            Err(ErrorAbrir::SinArgumentos)
        ));
        let mut enlace = juego(&texto, "");
        enlace.abrir = Abrir::Enlace("https://ejemplo.com".into());
        assert!(matches!(abrir(&enlace, &[]), Err(ErrorAbrir::NoSirve)));
    }

    /// Lo guardado por una versión anterior, o argumentos de una cápsula para un programa que obedece los suyos.
    #[test]
    fn a_un_interprete_no_se_le_pasan_argumentos() {
        let c = Carpeta::nueva("abrir-interprete");
        let nombre = if cfg!(windows) { "cmd.exe" } else { "bash" };
        let programa = c.escribir(nombre, b"x");
        #[cfg(unix)]
        std::fs::set_permissions(
            &programa,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
        for (propios, extra) in [("/c calc", None), ("", Some("/c calc".to_string()))] {
            assert!(matches!(
                abrir(&juego(&programa, propios), extra.as_slice()),
                Err(ErrorAbrir::NoSirve)
            ));
        }
        for si in [
            "CMD.exe",
            "pwsh.exe",
            "python3.12",
            "mshta.EXE",
            "rundll32.exe",
            "sh",
        ] {
            assert!(es_interprete(Path::new(si)), "{si}");
        }
        for no in ["juego.exe", "cmdr.exe", "sh2 el juego.exe", "7.exe"] {
            assert!(!es_interprete(Path::new(no)), "{no}");
        }
    }

    /// Un guion de `sh` o `cmd` copiado como juego: comprueba la carpeta de trabajo y cómo llegan los argumentos.
    #[test]
    fn abre_en_su_carpeta_con_sus_argumentos() {
        let c = Carpeta::nueva("abrir-si");
        #[cfg(windows)]
        let (programa, argumentos, extra) = {
            let cmd =
                PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
            let copia = c.ruta.join("mi juego.exe");
            std::fs::copy(cmd, &copia).unwrap();
            (copia, "/d /c echo hola>", ["salida.txt".to_string()])
        };
        #[cfg(unix)]
        let (programa, argumentos, extra) = {
            let guion = c.escribir("mi juego", b"#!/bin/sh\necho \"$1\" > \"$2\"\n");
            std::fs::set_permissions(&guion, std::os::unix::fs::PermissionsExt::from_mode(0o755))
                .unwrap();
            (guion, "\"hola\"", ["salida.txt".to_string()])
        };
        assert!(
            abrir(&juego(&programa, argumentos), &extra)
                .unwrap()
                .is_some()
        );
        let salida = c.ruta.join("salida.txt");
        let limite = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            if std::fs::read_to_string(&salida).is_ok_and(|t| t.trim() == "hola") {
                break;
            }
            assert!(
                std::time::Instant::now() < limite,
                "no escribió en su carpeta"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // Que termine antes de borrar la carpeta.
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}
