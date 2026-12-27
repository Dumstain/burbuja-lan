//! Saber si un juego sigue abierto. Muchos arrancan un lanzador que abre otro programa y se cierra, así que vale
//! cualquier proceso que venga de la carpeta del juego.
use crate::{Juego, Origen};
use std::{
    path::{MAIN_SEPARATOR, Path, PathBuf},
    sync::LazyLock,
};

/// Ayudantes que a veces se quedan vivos con el juego ya cerrado.
const NO_CUENTAN: [&str; 6] = [
    "unitycrashhandler32.exe",
    "unitycrashhandler64.exe",
    "crashreportclient.exe",
    "crashpad_handler.exe",
    "easyanticheat_eos_setup.exe",
    "unins000.exe",
];

/// Se guarda entre consultas: así solo se pregunta la ruta de los procesos nuevos.
#[derive(Default)]
pub struct Vigia {
    #[cfg(windows)]
    conocidos: std::collections::HashMap<u32, (String, Option<String>)>,
    /// La última lista por la que se preguntó. Sus señas miran el disco, y casi nunca cambia.
    todos: (Vec<Juego>, Vec<Senas>),
}

/// Cómo reconocer un juego entre los procesos, ya en la forma de comparar.
#[derive(Default)]
struct Senas {
    programa: Option<String>,
    carpeta: Option<String>,
    #[cfg_attr(windows, allow(dead_code))]
    steam: Option<u32>,
}

/// Windows no distingue mayúsculas ni el sentido de las barras, y a una ruta «real» le antepone `\\?\`.
fn comparable(ruta: &Path) -> String {
    let texto = ruta.to_string_lossy();
    if cfg!(windows) {
        let texto = texto.replace('/', r"\").to_lowercase();
        match texto.strip_prefix(r"\\?\unc\") {
            Some(de_red) => format!(r"\\{de_red}"),
            None => texto.strip_prefix(r"\\?\").unwrap_or(&texto).to_string(),
        }
    } else {
        texto.into_owned()
    }
}

/// Una carpeta donde conviven cosas que no son el juego (el escritorio, Descargas, Windows…) no sirve para reconocerlo.
fn amplia(carpeta: &str, comunes: &[String], sistema: Option<&str>) -> bool {
    let dentro = |hijo: &str, padre: &str| {
        hijo.strip_prefix(padre)
            .is_some_and(|r| r.is_empty() || r.starts_with(MAIN_SEPARATOR))
    };
    carpeta
        .split(MAIN_SEPARATOR)
        .filter(|p| !p.is_empty())
        .count()
        < 2
        || comunes.iter().any(|c| dentro(c, carpeta))
        || sistema.is_some_and(|s| dentro(carpeta, s))
}

/// Se preguntan una sola vez: nadie muda su Escritorio a media partida, y puede estar en otra máquina.
static COMUNES: LazyLock<Vec<String>> = LazyLock::new(|| carpetas_comunes(casa().as_deref()));

fn de_entorno(cual: &str) -> Option<PathBuf> {
    std::env::var_os(cual)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}
fn casa() -> Option<PathBuf> {
    de_entorno(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// Escritorio, Documentos y Descargas están donde diga el sistema: la persona las puede mudar, y en su idioma se llaman de otro
/// modo. Las de siempre dentro de su casa se cuentan también, por si no contesta.
fn carpetas_comunes(casa: Option<&Path>) -> Vec<String> {
    let mut todas: Vec<_> = [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
    ]
    .iter()
    .filter_map(|v| de_entorno(v))
    .collect();
    if let Some(casa) = casa {
        let dentro = [
            "Desktop",
            "Downloads",
            "Documents",
            "Escritorio",
            "Descargas",
            "Documentos",
            "OneDrive/Desktop",
            "Games",
        ];
        todas.extend(dentro.iter().map(|d| casa.join(d)));
        todas.extend(las_que_dice_el_sistema(casa));
        todas.push(casa.into());
    }
    if cfg!(unix) {
        todas.extend(["/usr/bin", "/usr/games", "/usr/local/bin", "/opt", "/tmp"].map(Into::into));
    }
    // Una carpeta puede ser un enlace a otra, y las rutas con que se compara ya son las de verdad.
    let reales: Vec<_> = todas.iter().map(real).collect();
    let todas = todas.iter().chain(&reales);
    todas.map(|c| carpeta_comparable(c)).collect()
}

#[cfg(windows)]
fn las_que_dice_el_sistema(_casa: &Path) -> Vec<PathBuf> {
    crate::windows::carpetas_de_la_persona()
}
#[cfg(not(windows))]
fn las_que_dice_el_sistema(casa: &Path) -> Vec<PathBuf> {
    let ajustes = de_entorno("XDG_CONFIG_HOME").filter(|a| a.is_absolute());
    let ajustes = ajustes.unwrap_or_else(|| casa.join(".config"));
    let archivo = ajustes.join("user-dirs.dirs");
    let texto = crate::leer_acotado(&archivo, 64 << 10).unwrap_or_default();
    de_xdg(&String::from_utf8_lossy(&texto), casa)
}

/// Lo que escribe `xdg-user-dirs`: `XDG_DESKTOP_DIR="$HOME/Escritorio"`, o una ruta completa.
#[cfg_attr(windows, allow(dead_code))]
fn de_xdg(texto: &str, casa: &Path) -> Vec<PathBuf> {
    let una = |renglon: &str| {
        let (cual, ruta) = renglon.trim().split_once('=')?;
        if !["XDG_DESKTOP_DIR", "XDG_DOCUMENTS_DIR", "XDG_DOWNLOAD_DIR"].contains(&cual) {
            return None;
        }
        let ruta = ruta.strip_prefix('"')?.strip_suffix('"')?;
        Some(match ruta.strip_prefix("$HOME") {
            Some(dentro) => casa.join(dentro.trim_start_matches('/')),
            None => PathBuf::from(ruta),
        })
    };
    texto.lines().filter_map(una).collect()
}

/// Sin separador al final.
fn carpeta_comparable(ruta: &Path) -> String {
    let c = comparable(ruta);
    c.trim_end_matches(MAIN_SEPARATOR).to_string()
}

/// La ruta guardada puede pasar por un enlace: el sistema da la de verdad.
fn real(ruta: &PathBuf) -> PathBuf {
    std::fs::canonicalize(ruta).unwrap_or_else(|_| ruta.clone())
}

fn es_amplia(carpeta: &Path) -> bool {
    let sistema = std::env::var_os("SystemRoot").map(|s| comparable(Path::new(&s)));
    let carpeta = carpeta_comparable(carpeta);
    amplia(&carpeta, &COMUNES, sistema.as_deref())
}

/// El ejecutable del juego y su carpeta, si no es de las amplias.
pub(crate) fn propias(juego: &Juego) -> (Option<PathBuf>, Option<PathBuf>) {
    let carpeta = juego.carpeta.as_ref().map(real);
    (
        juego.programa.as_ref().map(real),
        carpeta.filter(|c| !es_amplia(c)),
    )
}

/// Donde está el ejecutable, si no es de las amplias.
pub(crate) fn carpeta_del_programa(juego: &Juego) -> Option<PathBuf> {
    let carpeta = real(juego.programa.as_ref()?).parent()?.to_path_buf();
    Some(carpeta).filter(|c| !es_amplia(c))
}

impl Senas {
    fn de(juego: &Juego) -> Senas {
        let (programa, carpeta) = propias(juego);
        Senas {
            programa: programa.as_deref().map(comparable),
            carpeta: carpeta.as_deref().map(carpeta_comparable),
            steam: juego.steam,
        }
    }

    /// Solo lo que no puede ser de otro programa: al lado de uno agregado a mano puede haber más, y un intérprete corre de todo.
    fn solo_suyas(juego: &Juego) -> Senas {
        if juego.origen != Origen::Mano {
            return Senas::de(juego);
        }
        if juego.es_interprete() {
            return Senas::default();
        }
        Senas {
            carpeta: None,
            ..Senas::de(juego)
        }
    }

    fn es(&self, proceso: &str) -> bool {
        if self.programa.as_deref() == Some(proceso) {
            return true;
        }
        let Some(dentro) = self
            .carpeta
            .as_deref()
            .and_then(|c| proceso.strip_prefix(c))
        else {
            return false;
        };
        let archivo = proceso.rsplit(MAIN_SEPARATOR).next().unwrap_or_default();
        dentro.starts_with(MAIN_SEPARATOR) && !NO_CUENTAN.contains(&archivo.to_lowercase().as_str())
    }
}

impl Vigia {
    pub fn nuevo() -> Vigia {
        Vigia::default()
    }

    /// ¿Hay algún proceso de este juego?
    pub fn abierto(&mut self, juego: &Juego) -> bool {
        self.con_proceso(&[Senas::de(juego)]) == [true]
    }

    /// Cuáles de estos están abiertos sin duda. Es para cuando nadie ha dicho a qué se va a jugar: ante la duda, no.
    pub fn abiertos(&mut self, juegos: &[Juego]) -> Vec<String> {
        let (de_antes, senas) = std::mem::take(&mut self.todos);
        let senas = if de_antes == juegos {
            senas
        } else {
            juegos.iter().map(Senas::solo_suyas).collect()
        };
        let hay = self.con_proceso(&senas);
        self.todos = (juegos.to_vec(), senas);
        let abiertos = juegos.iter().zip(hay).filter(|(_, hay)| *hay);
        abiertos.map(|(j, _)| j.id.clone()).collect()
    }

    /// Si cada uno tiene algún proceso.
    #[cfg(windows)]
    fn con_proceso(&mut self, senas: &[Senas]) -> Vec<bool> {
        use crate::windows::{procesos, ruta_de_proceso};
        let mut antes = std::mem::take(&mut self.conocidos);
        for (numero, nombre) in procesos() {
            let guardado = antes.remove(&numero).filter(|g| g.0 == nombre);
            let visto = guardado
                .unwrap_or_else(|| (nombre, ruta_de_proceso(numero).map(|r| comparable(&r))));
            self.conocidos.insert(numero, visto);
        }
        let rutas = || self.conocidos.values().filter_map(|c| c.1.as_deref());
        senas.iter().map(|s| rutas().any(|r| s.es(r))).collect()
    }

    #[cfg(not(windows))]
    fn con_proceso(&mut self, senas: &[Senas]) -> Vec<bool> {
        let mut hay = vec![false; senas.len()];
        for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let numero = e.file_name();
            if !numero.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let exe = std::fs::read_link(e.path().join("exe")).ok();
            let exe = exe.as_deref().map(comparable);
            let linea =
                crate::leer_acotado(&e.path().join("cmdline"), 64 << 10).unwrap_or_default();
            for (hay, s) in hay.iter_mut().zip(senas) {
                *hay |= exe.as_deref().is_some_and(|r| s.es(r)) || por_su_orden(s, &linea);
            }
        }
        hay
    }
}

/// Con Wine y Proton el ejecutable del proceso es Wine: el del juego va primero en la línea de órdenes, como `Z:\…`.
/// Steam, además, deja un proceso vigilante con el número del juego mientras está abierto.
#[cfg_attr(windows, allow(dead_code))]
fn por_su_orden(senas: &Senas, linea: &[u8]) -> bool {
    let mut palabras = linea.split(|&b| b == 0).map(String::from_utf8_lossy);
    let Some(primera) = palabras.next() else {
        return false;
    };
    let primera = primera
        .strip_prefix("Z:")
        .map_or_else(|| primera.to_string(), |r| r.replace('\\', "/"));
    if senas.es(&primera) {
        return true;
    }
    let Some(numero) = senas.steam.map(|n| format!("AppId={n}")) else {
        return false;
    };
    let resto: Vec<_> = palabras.collect();
    resto.iter().any(|p| p == "SteamLaunch") && resto.iter().any(|p| *p == numero)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Abrir, abrir, apoyo::Carpeta};
    use std::time::{Duration, Instant};

    fn juego(carpeta: Option<PathBuf>, programa: Option<PathBuf>) -> Juego {
        Juego {
            id: "mano:x".into(),
            nombre: "x".into(),
            origen: Origen::Mano,
            abrir: Abrir::Programa {
                argumentos: String::new(),
                trabajo: None,
            },
            carpeta,
            programa,
            steam: None,
            portada: None,
            icono: None,
        }
    }

    fn ruta(partes: &str) -> String {
        partes.replace('/', std::path::MAIN_SEPARATOR_STR)
    }

    #[test]
    fn reconoce_por_programa_o_por_carpeta() {
        let s = Senas {
            programa: Some(ruta("/otro/sitio/j.exe")),
            carpeta: Some(ruta("/juegos/uno")),
            steam: None,
        };
        for si in [
            "/otro/sitio/j.exe",
            "/juegos/uno/a.exe",
            "/juegos/uno/bin/b.exe",
        ] {
            assert!(s.es(&ruta(si)), "{si}");
        }
        for no in [
            "/juegos/unodos/a.exe",
            "/juegos/uno",
            "/juegos/uno/UnityCrashHandler64.exe",
            "/otro/sitio/k.exe",
        ] {
            assert!(!s.es(&ruta(no)), "{no}");
        }
    }

    #[test]
    fn las_carpetas_de_todos_no_cuentan() {
        let comunes = [ruta("/casa/yo/descargas"), ruta("/programas")];
        let sistema = ruta("/so/windows");
        for si in [
            "/",
            "/juegos",
            "/casa/yo",
            "/casa/yo/descargas",
            "/programas",
            "/so/windows",
            "/so/windows/system32",
        ] {
            assert!(amplia(&ruta(si), &comunes, Some(&sistema)), "{si}");
        }
        for no in [
            "/casa/yo/descargas/juego",
            "/programas/juego",
            "/juegos/uno",
            "/so/windows.old",
        ] {
            assert!(!amplia(&ruta(no), &comunes, Some(&sistema)), "{no}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn el_escritorio_esta_donde_diga_windows() {
        let v = crate::windows::carpetas_de_la_persona();
        assert_eq!(v.len(), 3);
        // Sin casa no quedan nombres escritos a mano que lo tapen.
        let casa = Path::new(r"X:\no\hay");
        let comunes = carpetas_comunes(Some(casa));
        for c in v {
            assert!(amplia(&carpeta_comparable(&real(&c)), &comunes, None));
        }
    }

    #[test]
    fn lo_que_escribe_xdg_user_dirs() {
        let texto = "# comentario\nXDG_DESKTOP_DIR=\"$HOME/Escritorio\"\n\
            XDG_DOWNLOAD_DIR=\"/datos/Bajadas\"\nXDG_MUSIC_DIR=\"$HOME/Música\"\n\
            XDG_DOCUMENTS_DIR=\"$HOME/\"\nXDG_DESKTOP_DIR=sin comillas\n";
        let casa = Path::new("/home/ana");
        let v = de_xdg(texto, casa);
        assert_eq!(
            v,
            [&casa.join("Escritorio"), Path::new("/datos/Bajadas"), casa]
        );
    }

    /// En Linux lo dice un archivo; se deja en una casa de prueba.
    #[cfg(not(windows))]
    #[test]
    fn el_escritorio_esta_donde_diga_xdg() {
        if std::env::var_os("XDG_CONFIG_HOME").is_some() {
            return eprintln!("con XDG_CONFIG_HOME puesto se leería el de verdad");
        }
        let c = Carpeta::nueva("xdg");
        c.escribir(
            ".config/user-dirs.dirs",
            b"XDG_DESKTOP_DIR=\"/datos/Mesa\"\n",
        );
        let comunes = carpetas_comunes(Some(&c.ruta));
        assert!(amplia("/datos/Mesa", &comunes, None));
        assert!(!amplia("/datos/Mesa/juego", &comunes, None));
    }

    #[test]
    fn rutas_propias_sin_las_carpetas_de_todos() {
        let c = Carpeta::nueva("propias");
        let real = |r: &Path| std::fs::canonicalize(r).unwrap();
        let programa = c.escribir("uno/bin/j.exe", b"x");
        let suya = c.ruta.join("uno");
        let juego = |carpeta, programa| Juego {
            origen: Origen::Epic,
            ..juego(carpeta, programa)
        };
        let de_tienda = juego(Some(suya.clone()), Some(programa.clone()));
        assert_eq!(de_tienda.rutas_propias(), [real(&programa), real(&suya)]);
        assert_eq!(de_tienda.carpeta_supuesta(), None, "ya la declara");
        let casa = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
        let raiz = c.ruta.ancestors().last().unwrap();
        for amplia in [Path::new(&casa), &Path::new(&casa).join("Downloads"), raiz] {
            assert_eq!(
                juego(Some(amplia.into()), Some(programa.clone())).rutas_propias(),
                [real(&programa)],
                "{}",
                amplia.display()
            );
        }
        // Lo que ya no está en el disco se da tal cual, y sin nada no hay nada.
        let ido = c.ruta.join("ido");
        assert_eq!(juego(Some(ido.clone()), None).rutas_propias(), [ido]);
        assert!(juego(None, None).rutas_propias().is_empty());
    }

    /// La carpeta de un juego agregado a mano puede ser `D:\Portables`: se da aparte, y nunca si es de las amplias.
    #[test]
    fn la_carpeta_de_uno_agregado_a_mano_es_supuesta() {
        let c = Carpeta::nueva("supuesta");
        let real = |r: &Path| std::fs::canonicalize(r).unwrap();
        let programa = c.escribir("X/X.exe", b"x");
        let suya = c.ruta.join("X");
        // Como lo guarda `agregar`, y como lo guardaría quien no supiera la carpeta.
        for carpeta in [Some(suya.clone()), None] {
            let j = juego(carpeta, Some(programa.clone()));
            assert_eq!(j.rutas_propias(), [real(&programa)]);
            assert_eq!(j.carpeta_supuesta(), Some(real(&suya)));
        }
        let casa = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap();
        let casa = Path::new(&casa);
        let raiz = c.ruta.ancestors().last().unwrap();
        for amplia in [casa, &casa.join("Downloads"), &casa.join("Desktop"), raiz] {
            let j = juego(None, Some(amplia.join("no-existe-x.exe")));
            assert_eq!(j.carpeta_supuesta(), None, "{}", amplia.display());
        }
        for interprete in ["python.exe", "python3.12", "javaw.exe", "node"] {
            let j = juego(None, Some(c.escribir(interprete, b"x")));
            assert_eq!(j.carpeta_supuesta(), None, "{interprete}");
        }
        assert_eq!(juego(Some(suya), None).carpeta_supuesta(), None);
    }

    /// Con «java» agregado como juego, cualquier otro programa en Java parecería serlo.
    #[test]
    fn entre_todos_un_interprete_no_cuenta() {
        let c = Carpeta::nueva("interprete");
        for (nombre, si) in [("javaw.exe", false), ("python3.12", false), ("j.exe", true)] {
            let j = juego(None, Some(c.escribir(nombre, b"x")));
            assert_eq!(Senas::solo_suyas(&j).programa.is_some(), si, "{nombre}");
        }
    }

    #[test]
    fn proton_y_wine_por_la_linea_de_ordenes() {
        let s = Senas {
            programa: None,
            carpeta: Some("/juegos/Uno".replace('/', std::path::MAIN_SEPARATOR_STR)),
            steam: Some(7),
        };
        assert!(por_su_orden(&s, b"reaper\0SteamLaunch\0AppId=7\0--\0x\0"));
        assert!(!por_su_orden(&s, b"reaper\0SteamLaunch\0AppId=70\0"));
        assert!(!por_su_orden(&s, b"grep\0AppId=7\0"));
        let s = Senas { steam: None, ..s };
        assert!(!por_su_orden(&s, b""));
        if cfg!(unix) {
            assert!(por_su_orden(&s, b"Z:\\juegos\\Uno\\bin\\j.exe\0-x\0"));
            assert!(!por_su_orden(&s, b"editor\0/juegos/Uno/config.ini\0"));
        }
    }

    #[test]
    fn ve_cuando_se_abre_y_cuando_se_cierra() {
        let c = Carpeta::nueva("vigia");
        // Un programa del sistema que tarda un par de segundos, copiado como si fuera un juego.
        #[cfg(windows)]
        let (origen, archivo, argumentos) = (
            PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\PING.EXE"),
            r"juego\bin\j.exe",
            "-n 4 127.0.0.1",
        );
        #[cfg(unix)]
        let (origen, archivo, argumentos) = (PathBuf::from("/bin/sleep"), "juego/bin/j", "3");
        let programa = c.ruta.join(archivo);
        std::fs::create_dir_all(programa.parent().unwrap()).unwrap();
        std::fs::copy(origen, &programa).unwrap();

        let mut por_programa = juego(None, Some(programa.clone()));
        por_programa.abrir = Abrir::Programa {
            argumentos: argumentos.into(),
            trabajo: None,
        };
        let por_carpeta = juego(Some(c.ruta.join("juego")), None);
        let otro = juego(Some(c.ruta.join("jueg")), Some(c.ruta.join("no.exe")));

        let mut vigia = Vigia::nuevo();
        assert!(!vigia.abierto(&por_programa));
        abrir(&por_programa, &[]).unwrap();
        let limite = Instant::now() + Duration::from_secs(20);
        while !vigia.abierto(&por_programa) {
            assert!(Instant::now() < limite, "no lo vio abrirse");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(vigia.abierto(&por_carpeta));
        assert!(!vigia.abierto(&otro));

        // Entre todos: de uno agregado a mano solo vale su programa.
        let con_id = |id: &str, origen, j: &Juego| Juego {
            id: id.into(),
            origen,
            ..j.clone()
        };
        let todos = [
            con_id("suyo", Origen::Mano, &por_programa),
            con_id("al lado", Origen::Mano, &por_carpeta),
            con_id("tienda", Origen::Steam, &por_carpeta),
            con_id("otro", Origen::Steam, &otro),
        ];
        assert_eq!(vigia.abiertos(&todos), ["suyo", "tienda"]);
        assert_eq!(vigia.abiertos(&todos[1..2]), [""; 0], "la lista cambió");

        let inicio = Instant::now();
        for _ in 0..10 {
            vigia.abierto(&por_carpeta);
        }
        println!("una consulta: {:?}", inicio.elapsed() / 10);

        while vigia.abierto(&por_carpeta) {
            assert!(Instant::now() < limite, "no lo vio cerrarse");
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}
