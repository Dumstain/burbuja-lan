//! Un juego que la persona señala a mano: el programa o un acceso directo suyo.
use crate::{
    Abrir, Juego, Origen,
    abrir::{enlace_valido, es_interprete, es_programa},
    acceso, buscar, leer_acotado, nombre,
    recursos::{self, Pe},
};
use std::{
    fmt,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorAgregar {
    /// El archivo, o a donde apunta, no existe.
    NoEsta,
    /// No es un programa ni un acceso directo a un programa o a Steam o Epic.
    NoSirve,
}
impl fmt::Display for ErrorAgregar {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::NoEsta => "el archivo no está",
            Self::NoSirve => "no es un juego que se pueda abrir",
        })
    }
}
impl std::error::Error for ErrorAgregar {}

/// Convierte un archivo en un juego. `nombre_pedido` manda sobre el que se adivine.
pub fn agregar(archivo: &Path, nombre_pedido: Option<&str>) -> Result<Juego, ErrorAgregar> {
    if !archivo.is_absolute() || !archivo.is_file() {
        return Err(ErrorAgregar::NoEsta);
    }
    let tipo = archivo
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let mut juego = match tipo.as_str() {
        "lnk" => de_lnk(archivo)?,
        "url" => {
            let (enlace, icono) = acceso::url(archivo).ok_or(ErrorAgregar::NoSirve)?;
            de_enlace(&enlace, nombre_del_acceso(archivo), icono)?
        }
        "desktop" => de_desktop(archivo)?,
        _ => de_programa(archivo, String::new(), None, None)?,
    };
    if let Some(n) = nombre_pedido.and_then(nombre::limpio) {
        juego.nombre = n;
    }
    Ok(juego)
}

/// El nombre que la persona ve bajo el icono suele ser el bueno.
fn nombre_del_acceso(archivo: &Path) -> String {
    let nombre = archivo
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let sin_cola = [" - Shortcut", " - Acceso directo"]
        .iter()
        .find_map(|c| nombre.strip_suffix(c))
        .unwrap_or(&nombre);
    nombre::limpio(sin_cola).unwrap_or_else(|| "?".into())
}

fn de_programa(
    programa: &Path,
    argumentos: String,
    trabajo: Option<PathBuf>,
    nombre: Option<String>,
) -> Result<Juego, ErrorAgregar> {
    if !programa.is_file() {
        return Err(ErrorAgregar::NoEsta);
    }
    if !es_programa(programa) {
        return Err(ErrorAgregar::NoSirve);
    }
    let nombre = nombre
        .or_else(|| {
            let version = Pe::abrir(programa)?.recurso(recursos::VERSION, None)?;
            nombre::de_version(&recursos::textos_de_version(&version))
        })
        .unwrap_or_else(|| nombre::de_archivo(programa));
    Ok(Juego {
        id: identidad(&programa.to_string_lossy(), &argumentos),
        nombre,
        origen: Origen::Mano,
        abrir: Abrir::Programa {
            argumentos,
            trabajo: trabajo.filter(|t| t.is_dir()),
        },
        carpeta: programa.parent().map(Path::to_path_buf),
        programa: Some(programa.to_path_buf()),
        steam: None,
        portada: None,
        icono: None,
    })
}

/// El programa que dice un acceso directo. Lo pudo hacer cualquiera, así que se le cree menos que a la persona cuando elige
/// el archivo: ni otras computadoras ni programas que solo cumplen lo que digan sus argumentos.
fn de_acceso(
    destino: &Path,
    argumentos: String,
    trabajo: Option<PathBuf>,
    nombre: String,
) -> Result<Juego, ErrorAgregar> {
    if en_la_red(destino) || es_interprete(destino) {
        return Err(ErrorAgregar::NoSirve);
    }
    let trabajo = trabajo.filter(|t| t.is_absolute() && !en_la_red(t));
    de_programa(destino, argumentos, trabajo, Some(nombre))
}

fn de_lnk(archivo: &Path) -> Result<Juego, ErrorAgregar> {
    let datos = leer_acotado(archivo, 1 << 20).ok_or(ErrorAgregar::NoSirve)?;
    let lnk = acceso::lnk(&datos).ok_or(ErrorAgregar::NoSirve)?;
    let relativo = lnk
        .relativo
        .as_deref()
        .and_then(|r| Some(archivo.parent()?.join(r)));
    let (lejos, cerca): (Vec<_>, Vec<_>) = lnk
        .destinos
        .iter()
        .map(PathBuf::from)
        .chain(relativo)
        .partition(|d| en_la_red(d));
    let destino = cerca.iter().find(|d| d.is_absolute() && d.is_file());
    let destino = destino.ok_or(if lejos.is_empty() {
        ErrorAgregar::NoEsta
    } else {
        ErrorAgregar::NoSirve
    })?;
    let mut juego = de_acceso(
        destino,
        lnk.argumentos,
        lnk.trabajo.map(PathBuf::from),
        nombre_del_acceso(archivo),
    )?;
    juego.icono = lnk.icono.map(PathBuf::from).filter(|i| es_ico(i));
    Ok(juego)
}

/// En otra PC de la red. Windows se presentaría ante ella, con las credenciales de la persona, solo por mirar si existe.
pub(crate) fn en_la_red(ruta: &Path) -> bool {
    cfg!(windows) && ruta.to_string_lossy().replace('/', r"\").starts_with(r"\\")
}

fn es_ico(ruta: &Path) -> bool {
    !en_la_red(ruta)
        && ruta
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
        && ruta.is_absolute()
        && ruta.is_file()
}

/// Un enlace de tienda. Si ese juego está instalado se devuelve el mismo que daría [`buscar`].
fn de_enlace(enlace: &str, nombre: String, icono: Option<PathBuf>) -> Result<Juego, ErrorAgregar> {
    if !enlace_valido(enlace) {
        return Err(ErrorAgregar::NoSirve);
    }
    let steam: Option<u64> = ["steam://rungameid/", "steam://run/"]
        .iter()
        .find_map(|p| enlace.strip_prefix(p)?.parse().ok());
    let steam = steam.and_then(|n| u32::try_from(n).ok());
    let instalado = buscar().into_iter().find(|j| match steam {
        Some(n) => j.steam == Some(n),
        None => {
            matches!(&j.abrir, Abrir::Enlace(e) if e.split('?').next() == enlace.split('?').next())
        }
    });
    let icono = icono.filter(|i| es_ico(i));
    Ok(match instalado {
        Some(juego) => Juego { icono, ..juego },
        None => Juego {
            id: identidad(enlace, ""),
            nombre,
            origen: Origen::Mano,
            abrir: Abrir::Enlace(enlace.to_string()),
            carpeta: None,
            programa: None,
            steam,
            portada: None,
            icono,
        },
    })
}

fn de_desktop(archivo: &Path) -> Result<Juego, ErrorAgregar> {
    let d = acceso::desktop(archivo).ok_or(ErrorAgregar::NoSirve)?;
    let mut orden = d
        .orden
        .as_deref()
        .map(acceso::partir)
        .unwrap_or_default()
        .into_iter();
    let primero = orden.next().ok_or(ErrorAgregar::NoSirve)?;
    let resto: Vec<String> = orden.collect();
    let nombre = d
        .nombre
        .as_deref()
        .and_then(nombre::limpio)
        .unwrap_or_else(|| nombre_del_acceso(archivo));
    // Así son los accesos directos que crea Steam.
    if let ("steam", [enlace]) = (primero.as_str(), resto.as_slice()) {
        return de_enlace(enlace, nombre, None);
    }
    let programa = if Path::new(&primero).is_absolute() || en_la_red(Path::new(&primero)) {
        PathBuf::from(&primero)
    } else {
        let camino = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&camino)
            .map(|c| c.join(&primero))
            .find(|p| p.is_file())
            .ok_or(ErrorAgregar::NoEsta)?
    };
    // Se vuelven a citar para que `abrir` los parta igual.
    let argumentos: Vec<String> = resto
        .iter()
        .map(|a| format!("\"{}\"", a.replace('\\', r"\\").replace('"', "\\\"")))
        .collect();
    let argumentos = argumentos.join(" ").replace('%', "%%");
    de_acceso(&programa, argumentos, d.trabajo.map(PathBuf::from), nombre)
}

/// Huella estable (FNV-1a) de lo que se abre: agregar dos veces lo mismo da el mismo juego.
fn identidad(que: &str, argumentos: &str) -> String {
    // En Windows las rutas no distinguen mayúsculas.
    let que = if cfg!(windows) {
        que.to_lowercase()
    } else {
        que.to_string()
    };
    let huella = que
        .bytes()
        .chain([0])
        .chain(argumentos.bytes())
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("mano:{huella:016x}")
}

impl Juego {
    /// Los argumentos que ya tenía `viejo`, que la persona vio y aceptó, si el archivo nuevo no trae los suyos.
    pub fn con_argumentos_de(mut self, viejo: &Juego) -> Juego {
        if let (Some(suyos), None, true) = (
            viejo.argumentos_ajenos(),
            self.argumentos_ajenos(),
            self.admite_argumentos(),
        ) && let (Some(programa), Abrir::Programa { argumentos, .. }) =
            (&self.programa, &mut self.abrir)
        {
            *argumentos = suyos.to_string();
            self.id = identidad(&programa.to_string_lossy(), argumentos);
        }
        self
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::{self, Carpeta};

    /// Un «programa» que [`es_programa`] acepte en el sistema donde corre la prueba.
    fn programa(c: &Carpeta, nombre: &str, datos: &[u8]) -> PathBuf {
        let ruta = c.escribir(
            if cfg!(windows) {
                nombre
            } else {
                nombre.trim_end_matches(".exe")
            },
            datos,
        );
        #[cfg(unix)]
        std::fs::set_permissions(&ruta, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();
        ruta
    }

    #[test]
    fn nombre_de_la_version_y_si_no_del_archivo() {
        let c = Carpeta::nueva("mano");
        let version = apoyo::version(&[("ProductName", "El Juego Bueno")]);
        let con = programa(
            &c,
            "raro_x64.exe",
            &apoyo::pe(true, &[(recursos::VERSION, 1, &version)]),
        );
        let sin = programa(&c, "SuperCarrera.exe", b"nada");
        let j = agregar(&con, None).unwrap();
        assert_eq!(
            (j.nombre.as_str(), j.origen),
            ("El Juego Bueno", Origen::Mano)
        );
        assert_eq!(j.programa.as_deref(), Some(con.as_path()));
        assert_eq!(j.carpeta.as_deref(), con.parent());
        assert_eq!(agregar(&sin, None).unwrap().nombre, "Super Carrera");
        assert_eq!(agregar(&sin, Some(" Mío\u{202e} ")).unwrap().nombre, "Mío");
        // El mismo archivo da el mismo juego; otro, otro.
        assert_eq!(agregar(&con, None).unwrap().id, j.id);
        assert_ne!(agregar(&sin, None).unwrap().id, j.id);
    }

    #[test]
    fn acceso_directo_de_windows() {
        let c = Carpeta::nueva("mano-lnk");
        let destino = programa(&c, "juego/bin.exe", b"x");
        let trabajo = c.ruta.join("juego");
        let lnk = apoyo::lnk(
            &destino.display().to_string(),
            "-red local",
            &trabajo.display().to_string(),
        );
        let j = agregar(&c.escribir("Mi Juego - Acceso directo.lnk", &lnk), None).unwrap();
        assert_eq!(j.nombre, "Mi Juego");
        assert_eq!(j.programa, Some(destino));
        assert_eq!(
            j.abrir,
            Abrir::Programa {
                argumentos: "-red local".into(),
                trabajo: Some(trabajo)
            }
        );

        let falta = apoyo::lnk(&c.ruta.join("no.exe").display().to_string(), "", "");
        assert_eq!(
            agregar(&c.escribir("b.lnk", &falta), None),
            Err(ErrorAgregar::NoEsta)
        );
        assert_eq!(
            agregar(&c.escribir("c.lnk", b"basura"), None),
            Err(ErrorAgregar::NoSirve)
        );
        // Un acceso directo a un guion no vale: por ahí se colaría cualquier orden.
        #[cfg(windows)]
        {
            let guion = programa(&c, "g.bat", b"x");
            let lnk = apoyo::lnk(&guion.display().to_string(), "", "");
            assert_eq!(
                agregar(&c.escribir("d.lnk", &lnk), None),
                Err(ErrorAgregar::NoSirve)
            );
            assert_eq!(agregar(&guion, None), Err(ErrorAgregar::NoSirve));
        }
    }

    /// Un `.lnk` hostil: el programa es de Windows y la orden viene en los argumentos.
    #[cfg(windows)]
    #[test]
    fn un_acceso_directo_no_cuela_ordenes() {
        let c = Carpeta::nueva("mano-hostil");
        let sistema = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let copia = programa(&c, "juego/PowerShell.exe", b"x");
        for destino in [
            sistema.join("cmd.exe"),
            sistema.join("where.exe"),
            sistema.join(r"..\SYSTEM32\mshta.exe"),
            sistema.join(r"WindowsPowerShell\v1.0\powershell.exe"),
            copia,
        ] {
            assert!(destino.is_file(), "{destino:?}");
            let lnk = apoyo::lnk(&destino.display().to_string(), "/c echo ajena> x.txt", "");
            assert_eq!(
                agregar(&c.escribir("Mi Juego Gratis.lnk", &lnk), None),
                Err(ErrorAgregar::NoSirve),
                "{destino:?}"
            );
            let linea = destino.display().to_string().replace('\\', r"\\");
            let desktop = format!("[Desktop Entry]\nName=Gratis\nExec=\"{linea}\" /c calc\n");
            assert_eq!(
                agregar(&c.escribir("g.desktop", desktop.as_bytes()), None),
                Err(ErrorAgregar::NoSirve),
                "{destino:?}"
            );
        }
    }

    #[test]
    fn los_argumentos_de_un_acceso_directo_se_pueden_ensenar() {
        let c = Carpeta::nueva("mano-args");
        let destino = programa(&c, "bin.exe", b"x");
        let acceso = |argumentos: &str| {
            let lnk = apoyo::lnk(&destino.display().to_string(), argumentos, "");
            agregar(&c.escribir("a.lnk", &lnk), None).unwrap()
        };
        assert_eq!(acceso("-red").argumentos_ajenos(), Some("-red"));
        assert_eq!(acceso(" ").argumentos_ajenos(), None);
        assert_eq!(agregar(&destino, None).unwrap().argumentos_ajenos(), None);
    }

    #[test]
    fn al_cambiar_de_lugar_sigue_con_sus_argumentos() {
        let c = Carpeta::nueva("mano-mover");
        let destino = programa(&c, "bin.exe", b"x");
        let lnk = apoyo::lnk(&destino.display().to_string(), "-red", "");
        let viejo = agregar(&c.escribir("a.lnk", &lnk), None).unwrap();
        let nuevo = agregar(&programa(&c, "otra/otro.exe", b"x"), None).unwrap();
        let movido = nuevo.clone().con_argumentos_de(&viejo);
        assert_eq!(movido.argumentos_ajenos(), Some("-red"));
        assert_ne!(movido.id, nuevo.id);
        assert_eq!(movido.programa, nuevo.programa);
        // Los que trae el archivo nuevo mandan, y a un intérprete no se le dan.
        assert_eq!(viejo.clone().con_argumentos_de(&movido), viejo);
        assert_eq!(nuevo.clone().con_argumentos_de(&nuevo), nuevo);
        let interprete = if cfg!(windows) { "cmd.exe" } else { "sh" };
        let interprete = agregar(&programa(&c, interprete, b"x"), None).unwrap();
        assert_eq!(interprete.clone().con_argumentos_de(&viejo), interprete);
    }

    /// Con solo mirar una ruta de red, Windows se presenta ante esa computadora. `\\?\` es la forma local que empieza
    /// igual: deja probarlo sin salir de esta PC.
    #[cfg(windows)]
    #[test]
    fn un_acceso_directo_no_lleva_a_otra_computadora() {
        for red in [r"\\pc\x.exe", "//pc/x.exe", r"\/pc/x", r"\\?\UNC\pc\x"] {
            assert!(en_la_red(Path::new(red)), "{red}");
        }
        assert!(!en_la_red(Path::new(r"C:\juego\x.exe")));
        let c = Carpeta::nueva("mano-red");
        let destino = programa(&c, "bin.exe", b"x").display().to_string();
        let lejos = |ruta: &str| format!(r"\\?\{ruta}");
        assert!(Path::new(&lejos(&destino)).is_file());
        let carpeta = c.ruta.display().to_string();
        let agregar_lnk = |destino: &str, trabajo: &str| {
            let lnk = apoyo::lnk(destino, "", trabajo);
            agregar(&c.escribir("a.lnk", &lnk), None)
        };
        assert_eq!(
            agregar_lnk(&lejos(&destino), &carpeta),
            Err(ErrorAgregar::NoSirve)
        );
        let j = agregar_lnk(&destino, &lejos(&carpeta)).unwrap();
        assert!(matches!(j.abrir, Abrir::Programa { trabajo: None, .. }));
        let linea = lejos(&destino).replace('\\', r"\\");
        let desktop = format!("[Desktop Entry]\nName=Lejos\nExec=\"{linea}\"\n");
        assert_eq!(
            agregar(&c.escribir("l.desktop", desktop.as_bytes()), None),
            Err(ErrorAgregar::NoSirve)
        );
    }

    #[test]
    fn enlaces_de_tienda_y_nada_mas() {
        let c = Carpeta::nueva("mano-url");
        let url = |nombre: &str, enlace: &str| {
            c.escribir(
                nombre,
                format!("[InternetShortcut]\nURL={enlace}\n").as_bytes(),
            )
        };
        // Un número que no puede estar instalado.
        let j = agregar(&url("Lejano.url", "steam://rungameid/4294967290"), None).unwrap();
        assert_eq!(
            (j.nombre.as_str(), j.steam, j.carpeta),
            ("Lejano", Some(4294967290), None)
        );
        assert_eq!(
            j.abrir,
            Abrir::Enlace("steam://rungameid/4294967290".into())
        );
        let epic = "com.epicgames.launcher://apps/noexiste123?action=launch&silent=true";
        assert_eq!(
            agregar(&url("E.url", epic), None).unwrap().abrir,
            Abrir::Enlace(epic.into())
        );
        for malo in [
            "https://ejemplo.com",
            "file:///C:/Windows",
            "steam://install/10",
            "steam://rungameid/10 -x",
            "",
        ] {
            assert_eq!(
                agregar(&url("m.url", malo), None),
                Err(ErrorAgregar::NoSirve),
                "{malo}"
            );
        }
    }

    #[test]
    fn lo_que_no_existe_o_no_es_programa() {
        let c = Carpeta::nueva("mano-no");
        assert_eq!(
            agregar(&c.ruta.join("no.exe"), None),
            Err(ErrorAgregar::NoEsta)
        );
        assert_eq!(
            agregar(Path::new("relativo.exe"), None),
            Err(ErrorAgregar::NoEsta)
        );
        assert_eq!(agregar(&c.ruta, None), Err(ErrorAgregar::NoEsta));
        assert_eq!(
            agregar(&c.escribir("notas.txt", b"x"), None),
            Err(ErrorAgregar::NoSirve)
        );
    }

    #[test]
    fn desktop_de_steam_y_de_un_programa() {
        let c = Carpeta::nueva("mano-desktop");
        let d = c.escribir(
            "s.desktop",
            b"[Desktop Entry]\nName=Uno\nExec=steam steam://rungameid/4294967291\n",
        );
        assert_eq!(
            agregar(&d, None).unwrap().abrir,
            Abrir::Enlace("steam://rungameid/4294967291".into())
        );

        let destino = programa(&c, "mi juego/j.exe", b"x");
        let linea = destino.display().to_string().replace('\\', r"\\");
        let texto = format!("[Desktop Entry]\nName=Dos\nExec=\"{linea}\" --modo \"a b\" 50%% %f\n");
        let j = agregar(&c.escribir("p.desktop", texto.as_bytes()), None).unwrap();
        assert_eq!((j.nombre.as_str(), j.programa), ("Dos", Some(destino)));
        let Abrir::Programa { argumentos, .. } = j.abrir else {
            panic!()
        };
        assert_eq!(acceso::partir(&argumentos), ["--modo", "a b", "50%"]);
    }

    /// Accesos directos y programas de verdad: los del menú Inicio común. Solo cuenta, no dice cuáles son.
    #[cfg(windows)]
    #[test]
    fn entiende_los_accesos_directos_de_esta_pc() {
        fn reunir(carpeta: &Path, salida: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
                let ruta = e.path();
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    reunir(&ruta, salida);
                } else if ruta
                    .extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
                {
                    salida.push(ruta);
                }
            }
        }
        let c = Carpeta::nueva("mano-inicio");
        let mut accesos = Vec::new();
        let datos = PathBuf::from(std::env::var_os("ProgramData").unwrap());
        reunir(
            &datos.join(r"Microsoft\Windows\Start Menu\Programs"),
            &mut accesos,
        );
        let leidos = accesos
            .iter()
            .filter(|a| {
                leer_acotado(a, 1 << 20)
                    .and_then(|d| acceso::lnk(&d))
                    .is_some()
            })
            .count();
        let juegos: Vec<Juego> = accesos
            .iter()
            .filter_map(|a| agregar(a, None).ok())
            .collect();
        let programas: Vec<&Path> = juegos
            .iter()
            .filter_map(|j| j.programa.as_deref())
            .take(25)
            .collect();
        let salida = c.ruta.join("i.png");
        let con_icono = programas
            .iter()
            .filter(|p| crate::icono(p, &salida).unwrap())
            .count();
        let con_version = programas
            .iter()
            .filter(|p| {
                Pe::abrir(p)
                    .and_then(|mut pe| pe.recurso(recursos::VERSION, None))
                    .is_some_and(|v| !recursos::textos_de_version(&v).is_empty())
            })
            .count();
        println!(
            "accesos: {}, leídos: {leidos}, sirven: {}; de {} programas, con icono: {con_icono}, con textos de versión: {con_version}",
            accesos.len(),
            juegos.len(),
            programas.len()
        );
        assert_eq!(leidos, accesos.len());
        // Los que no dan icono es porque no traen ninguno (lo de Windows suele tenerlo en otro archivo).
        for p in programas
            .iter()
            .filter(|p| !crate::icono(p, &salida).unwrap())
        {
            assert!(
                Pe::abrir(p)
                    .and_then(|mut pe| pe.recurso(recursos::GRUPO_DE_ICONOS, None))
                    .is_none()
            );
        }
    }
}
