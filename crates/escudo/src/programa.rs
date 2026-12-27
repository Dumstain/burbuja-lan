//! Qué es el programa que escucha en un puerto.
use crate::conocidos;
use std::path::{Path, PathBuf};

/// De quién es el proceso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dueno {
    /// De la persona que está usando la computadora.
    Persona,
    /// Un servicio, otro usuario, o algo que el sistema no deja mirar.
    Ajeno,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clase {
    Sistema,
    /// Burbuja misma. Su cable escucha en todas las tarjetas: dejar que la sala le hable por la burbuja sería meter el
    /// túnel dentro del túnel.
    Nosotros,
    Trabajo,
    Persona,
}

#[derive(Clone, Debug)]
pub struct Programa {
    pub pid: u32,
    pub ruta: Option<PathBuf>,
    /// Nombre corto, para enseñarlo.
    pub nombre: String,
    /// La ruta en la forma en que se comparan.
    pub(crate) llave: String,
    /// Solo en Wine, donde `ruta` es la de Wine y la comparten todos: el `.exe` que corre dentro, en esa misma forma. Vacío
    /// si no se sabe cuál es.
    en_wine: Option<String>,
    pub(crate) clase: Clase,
    /// Es de trabajo solo por ser un intérprete, como `java` o `python`.
    pub(crate) solo_interprete: bool,
}

pub(crate) const MINECRAFT: &str = "Minecraft";

impl Programa {
    pub fn nuevo(pid: u32, ruta: Option<PathBuf>, dueno: Dueno) -> Self {
        let nombre = ruta
            .as_deref()
            .and_then(Path::file_name)
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        Self::con_nombre(pid, ruta, &nombre, dueno)
    }

    /// Para cuando el archivo que corre no es el programa que la persona conoce, como un juego dentro de Wine.
    pub fn con_nombre(pid: u32, ruta: Option<PathBuf>, nombre: &str, dueno: Dueno) -> Self {
        let sin_exe = nombre
            .len()
            .checked_sub(4)
            .filter(|i| nombre.is_char_boundary(*i));
        let nombre = match sin_exe.map(|i| nombre.split_at(i)) {
            Some((n, fin)) if !n.is_empty() && fin.eq_ignore_ascii_case(".exe") => n,
            _ => nombre,
        };
        let llave = ruta.as_deref().map(llave).unwrap_or_default();
        let minusculas = nombre.to_lowercase();
        let clase = clasificar(pid, &minusculas, &llave, dueno);
        // «javaw» no le dice nada a quien tiene que contestar si es el juego.
        let es_minecraft = nombre.eq_ignore_ascii_case("javaw") && java_de_minecraft(&llave);
        Programa {
            pid,
            ruta,
            nombre: if es_minecraft { MINECRAFT } else { nombre }.to_string(),
            en_wine: None,
            clase,
            solo_interprete: clase == Clase::Trabajo && es_solo_interprete(&minusculas, &llave),
            llave,
        }
    }

    #[cfg(any(target_os = "linux", test))]
    pub(crate) fn en_wine(mut self, exe: &str) -> Self {
        let exe = llave(Path::new(exe));
        self.solo_interprete &= es_solo_interprete(&self.nombre.to_lowercase(), &exe);
        self.en_wine = Some(exe);
        self
    }

    /// Es el mismo programa, aunque sea otro proceso. Falso si no se sabe.
    pub(crate) fn mismo(&self, otro: &Programa) -> bool {
        match (&self.en_wine, &otro.en_wine) {
            // El nombre distingue a Minecraft de lo demás que corre con el mismo Java.
            (None, None) => {
                !self.llave.is_empty()
                    && self.llave == otro.llave
                    && self.nombre.to_lowercase() == otro.nombre.to_lowercase()
            }
            (Some(a), Some(b)) => mismo_exe(a, b),
            _ => false,
        }
    }

    /// Cómo se enseña entre los `demas`: si otro programa se llama igual, con la primera carpeta suya que ese otro no tiene.
    pub(crate) fn nombre_entre(&self, demas: &[&Programa]) -> String {
        let tocayos: Vec<Vec<&str>> = demas
            .iter()
            .filter(|o| o.nombre.eq_ignore_ascii_case(&self.nombre))
            .filter(|o| o.pid != self.pid && !o.mismo(self))
            .map(|o| carpetas(o.en_wine.as_deref().unwrap_or(&o.llave)))
            .collect();
        if tocayos.is_empty() {
            return self.nombre.clone();
        }
        let ruta = match (&self.en_wine, &self.ruta) {
            (Some(exe), _) => exe.clone(),
            (None, Some(r)) => r.to_string_lossy().into_owned(),
            (None, None) => String::new(),
        };
        let mias = carpetas(&ruta);
        let solo_mia = |c: &&&str| {
            let c = c.to_lowercase();
            !tocayos.iter().any(|t| t.contains(&c.as_str()))
        };
        let cual = match mias.iter().rev().find(solo_mia) {
            Some(c) => c.to_string(),
            None if !mias.is_empty() => mias.join("/"),
            // De los del sistema no hay nada que elegir: nunca se dejan pasar.
            None if self.clase == Clase::Sistema => return self.nombre.clone(),
            None => self.pid.to_string(),
        };
        format!("{} ({cual})", self.nombre)
    }

    /// Es ese programa, o está dentro de esa carpeta. `llave` no acaba en `/`.
    pub(crate) fn esta_en(&self, llave: &str) -> bool {
        self.desde(llave)
            .any(|r| r.is_empty() || r.starts_with('/'))
    }

    /// Es un intérprete que vive dentro de esa carpeta.
    pub(crate) fn es_interprete_de(&self, carpeta: &str) -> bool {
        self.solo_interprete && self.desde(carpeta).any(|r| r.starts_with('/'))
    }

    /// Lo que sigue a `llave` en las rutas del programa que empiezan así.
    fn desde(&self, llave: &str) -> impl Iterator<Item = &str> {
        let rutas = [Some(&self.llave), self.en_wine.as_ref()];
        rutas
            .into_iter()
            .flatten()
            .filter_map(move |r| r.strip_prefix(llave))
    }
}

/// Las de una ruta, de fuera hacia dentro.
fn carpetas(ruta: &str) -> Vec<&str> {
    let mut v: Vec<&str> = ruta
        .split(['/', '\\'])
        .filter(|c| !matches!(*c, "" | "?"))
        .collect();
    v.pop();
    v
}

/// El mismo archivo puede verse como `Z:`, como `C:` o solo por su nombre, según cómo se abrió: las rutas solo se pueden
/// comparar si empiezan en el mismo sitio, y si no, decide el nombre.
fn mismo_exe(a: &str, b: &str) -> bool {
    let nombre = |r: &str| r.rsplit('/').next().unwrap_or_default().to_string();
    let inicio = |r: &str| r.split('/').next().unwrap_or_default().to_string();
    !nombre(a).is_empty() && nombre(a) == nombre(b) && (a == b || inicio(a) != inicio(b))
}

/// El Java que trae el lanzador de Mojang (suelto o de la tienda de Microsoft), Prism o MultiMC.
fn java_de_minecraft(ruta: &str) -> bool {
    ruta.split('/').any(|c| {
        c.starts_with("java-runtime-")
            || matches!(
                c,
                ".minecraft"
                    | "prismlauncher"
                    | "multimc"
                    | "microsoft.4297127d64ec6_8wekyb3d8bbwe"
            )
    })
}

/// Cuenta como herramienta solo por ser un intérprete: dentro de la carpeta de un juego es parte de él. Lo de un fabricante
/// y lo recién compilado siguen siendo herramientas. `javaw` no está: nunca se tomó por una.
fn es_solo_interprete(nombre: &str, ruta: &str) -> bool {
    // `python3.12` y `pythonw3` también.
    let sin_numero = nombre.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    matches!(
        sin_numero,
        "java" | "dotnet" | "mono" | "node" | "python" | "pythonw"
    ) && !conocidos::de_fabricante(ruta)
        && !conocidos::recien_compilado(ruta)
}

fn clasificar(pid: u32, nombre: &str, ruta: &str, dueno: Dueno) -> Clase {
    if pid == std::process::id() || (!ruta.is_empty() && ruta == yo()) {
        Clase::Nosotros
    } else if dueno == Dueno::Ajeno || ruta.is_empty() || en_carpeta_de_windows(ruta) {
        Clase::Sistema
    } else if conocidos::es_de_trabajo(nombre, ruta) {
        Clase::Trabajo
    } else {
        Clase::Persona
    }
}

fn yo() -> &'static str {
    static YO: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    YO.get_or_init(|| {
        std::env::current_exe()
            .map(|r| llave(&r))
            .unwrap_or_default()
    })
}

/// `C:/Windows/…`, en la unidad que sea.
fn en_carpeta_de_windows(ruta: &str) -> bool {
    ruta.get(1..).is_some_and(|r| r.starts_with(":/windows/"))
}

/// La misma ruta escrita siempre igual: Windows no distingue mayúsculas ni el sentido de las barras.
pub(crate) fn llave(ruta: &Path) -> String {
    let r = ruta.to_string_lossy().to_lowercase().replace('\\', "/");
    match r.strip_prefix("//?/unc/") {
        Some(de_red) => format!("//{de_red}"),
        None => r.strip_prefix("//?/").map(str::to_string).unwrap_or(r),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn clase(ruta: &str) -> Clase {
        // En Linux una ruta de Windows es un solo nombre: se separa a mano para probar lo mismo en los dos.
        let nombre = ruta.rsplit(['\\', '/']).next().unwrap();
        Programa::con_nombre(9, Some(ruta.into()), nombre, Dueno::Persona).clase
    }

    #[test]
    fn de_la_persona() {
        for r in [
            r"C:\Juegos\Cometa\Cometa.exe",
            r"D:\SteamLibrary\steamapps\common\Terraria\TerrariaServer.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\tModLoader\dotnet\dotnet.exe",
            r"C:\Users\ana\AppData\Local\Packages\runtime\java-runtime\bin\javaw.exe",
            r"C:\Juegos\Rogue Legacy\RogueLegacy.exe",
            r"C:\Juegos\Killer Instinct\Killer.exe",
            r"D:\Windows Games\hl.exe",
            "/home/ana/.local/share/Steam/steamapps/common/Factorio/bin/x64/factorio",
            "/usr/bin/supertuxkart",
            r"C:\Juegos\Target\target.exe",
            r"D:\SteamLibrary\steamapps\common\Half-Life Alyx\game\bin\win64\hlvr.exe",
            r"C:\Juegos\Moonlighter\Moonlighter.exe",
            r"D:\SteamLibrary\steamapps\common\Indie\bin\Debug\indie.exe",
        ] {
            assert_eq!(clase(r), Clase::Persona, "{r}");
        }
    }

    #[test]
    fn trabajo_cerrado() {
        for r in [
            r"C:\Program Files\nodejs\node.exe",
            r"C:\Python312\python3.12.exe",
            r"C:\Program Files\Java\jdk-21\bin\java.exe",
            r"C:\Program Files\Docker\Docker\resources\com.docker.backend.exe",
            r"C:\Program Files\Docker\cualquiera.exe",
            r"C:\Program Files\PostgreSQL\17\bin\postgres.exe",
            r"C:\xampp\mysql\bin\mysqld.exe",
            r"C:\Program Files (x86)\Steam\steam.exe",
            r"C:\Program Files\NVIDIA Corporation\NvContainer\nvcontainer.exe",
            r"C:\Program Files\Google\Chrome\Application\CHROME.EXE",
            r"C:\Program Files\WSL\wslrelay.exe",
            r"C:\codigo\api\target\debug\api.exe",
            r"C:\codigo\api\target\x86_64-pc-windows-msvc\release\api.exe",
            r"C:\Users\ana\AppData\Local\Temp\go-build123\b001\exe\main.exe",
            r"C:\codigo\web\node_modules\@cosa\win32-x64\bin\servir.exe",
            r"C:\codigo\Api\bin\Debug\net9.0\Api.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\SteamVR\bin\win64\vrmonitor.exe",
            r"C:\Program Files (x86)\Steam\steamapps\common\SteamVR\bin\win64\vrstartup.exe",
            r"C:\Program Files (x86)\MSI\MSI Center\cualquiera.exe",
            r"C:\Program Files\WindowsApps\Ejemplo.Programa_1.0.0.0_x64__abcdefghjkmnp\DCv2\DCv2.exe",
            r"C:\Program Files\WindowsApps\Ejemplo.Programa_1.0.0.0_x64__abcdefghjkmnp\PhoneExperienceHost.exe",
            r"C:\Program Files\WindowsApps\Ejemplo.Programa_1.0.0.0_x64__abcdefghjkmnp\app\Claude.exe",
            r"C:\Program Files (x86)\VB\Voicemeeter\voicemeeterpro.exe",
            r"C:\Program Files\Moonlight Game Streaming\Moonlight.exe",
            r"C:\Program Files\Elgato\StreamDeck\cualquiera.exe",
            "/home/ana/api/target/release/api",
            "/usr/bin/python3",
            "/usr/bin/kdeconnectd",
        ] {
            assert_eq!(clase(r), Clase::Trabajo, "{r}");
        }
    }

    #[test]
    fn sistema_cerrado() {
        assert_eq!(clase(r"C:\Windows\System32\svchost.exe"), Clase::Sistema);
        assert_eq!(clase(r"\\?\d:\WINDOWS\juego.exe"), Clase::Sistema);
        let p = |ruta: Option<&str>, d| Programa::nuevo(9, ruta.map(PathBuf::from), d).clase;
        assert_eq!(p(Some("/usr/bin/juego"), Dueno::Ajeno), Clase::Sistema);
        assert_eq!(
            p(None, Dueno::Persona),
            Clase::Sistema,
            "si no se sabe qué es, cerrado"
        );
        assert_eq!(
            p(std::env::current_exe().unwrap().to_str(), Dueno::Persona),
            Clase::Nosotros
        );
    }

    #[test]
    fn dentro_de_una_carpeta() {
        let p = |r: &str| Programa::con_nombre(9, Some(r.into()), "x", Dueno::Persona);
        let cometa = p(r"C:\Juegos\Cometa\bin\Cometa.exe");
        for si in [
            "c:/juegos/cometa/bin/cometa.exe",
            "c:/juegos/cometa",
            "c:/juegos/cometa/bin",
        ] {
            assert!(cometa.esta_en(si), "{si}");
        }
        for no in [
            "c:/juegos/comet",
            "c:/juegos/cometa/bin/cometa",
            "d:/juegos/cometa",
        ] {
            assert!(!cometa.esta_en(no), "{no}");
        }
        let de_red = p(r"\\casa\juegos\Cometa\Cometa.exe");
        assert!(de_red.esta_en(&llave(Path::new(r"\\?\UNC\Casa\Juegos\Cometa"))));
        // En Linux el programa es Wine y el juego va dentro.
        let proton = p("/opt/proton/files/bin/wine64-preloader")
            .en_wine(r"\home\ana\juegos\Cometa\Cometa.exe");
        assert!(proton.esta_en("/home/ana/juegos/cometa") && proton.esta_en("/opt/proton"));
        assert!(!proton.esta_en("/home/ana/juegos/comet"));
    }

    #[test]
    fn dos_que_se_llaman_igual_no_se_ensenan_igual() {
        let wine = "/opt/proton/files/bin/wine64-preloader";
        let casos: [(&[&str], &[&str]); 6] = [
            (
                &[
                    r"C:\Juegos\Uno\server.exe",
                    r"C:\Juegos\Dos\Server.exe",
                    r"C:\Juegos\Dos\otro.exe",
                ],
                &["server (Uno)", "Server (Dos)", "otro"],
            ),
            // La carpeta de al lado es la misma; o la de uno es la de más arriba del otro.
            (
                &[
                    r"C:\Uno\bin\server.exe",
                    r"C:\Dos\bin\server.exe",
                    r"C:\Tres\Uno\server.exe",
                ],
                &["server (C:/Uno/bin)", "server (Dos)", "server (Tres)"],
            ),
            (
                &[r"C:\Uno\server.exe", r"D:\Uno\server.exe"],
                &["server (C:)", "server (D:)"],
            ),
            (
                &["/srv/a/server", "/srv/a/b/server"],
                &["server (srv/a)", "server (b)"],
            ),
            (
                &["=/home/ana/Uno/server.exe", "=/home/ana/Dos/server.exe"],
                &["server (uno)", "server (dos)"],
            ),
            (&["=", "="], &[" (0)", " (1)"]),
        ];
        for (rutas, nombres) in casos {
            let todos: Vec<Programa> = (0..)
                .zip(rutas)
                .map(|(pid, r)| {
                    let exe = r.strip_prefix('=');
                    let nombre = r
                        .rsplit(['\\', '/'])
                        .next()
                        .unwrap()
                        .trim_start_matches('=');
                    let ruta = exe.map_or(*r, |_| wine);
                    let p = Programa::con_nombre(pid, Some(ruta.into()), nombre, Dueno::Persona);
                    match exe {
                        Some(exe) => p.en_wine(exe),
                        None => p,
                    }
                })
                .collect();
            let demas: Vec<&Programa> = todos.iter().collect();
            let v: Vec<String> = todos.iter().map(|p| p.nombre_entre(&demas)).collect();
            assert_eq!(v, nombres);
        }
        // Otro proceso del mismo programa no es otro programa.
        let p = |pid| Programa::nuevo(pid, Some("/srv/a/server".into()), Dueno::Persona);
        assert_eq!(p(1).nombre_entre(&[&p(1), &p(2)]), "server");
    }

    #[test]
    fn el_mismo_programa_en_otro_proceso() {
        let p = |pid, r: &str, nombre: &str| {
            Programa::con_nombre(pid, Some(r.into()), nombre, Dueno::Persona)
        };
        let cometa = p(1, r"C:\Juegos\Cometa\Cometa.exe", "Cometa.exe");
        assert!(cometa.mismo(&p(2, r"c:\juegos\cometa\COMETA.EXE", "COMETA.EXE")));
        assert!(!cometa.mismo(&p(2, r"D:\Juegos\Cometa\Cometa.exe", "Cometa.exe")));
        let java = "/usr/lib/jvm/21/bin/java";
        assert!(!p(1, java, "java").mismo(&p(2, java, MINECRAFT)));
        let sin_ruta = |pid| Programa::con_nombre(pid, None, "x", Dueno::Persona);
        assert!(!sin_ruta(1).mismo(&sin_ruta(2)), "no se sabe qué son");

        let wine = |exe| p(1, "/opt/proton/files/bin/wine64-preloader", "x").en_wine(exe);
        for (a, b, si) in [
            (
                r"\juegos\Cometa\Cometa.exe",
                r"\Juegos\cometa\COMETA.exe",
                true,
            ),
            (r"\juegos\Uno\game.exe", r"\juegos\Dos\game.exe", false),
            (r"\juegos\Uno\uno.exe", r"\juegos\Uno\dos.exe", false),
            (r"\juegos\Uno\game.exe", r"C:\Uno\game.exe", true),
            (r"\juegos\Uno\game.exe", "game.exe", true),
            ("game.exe", "game.exe", true),
            ("game.exe", "otro.exe", false),
            ("", "", false),
            ("", "game.exe", false),
        ] {
            assert_eq!(wine(a).mismo(&wine(b)), si, "{a} {b}");
            assert_eq!(wine(b).mismo(&wine(a)), si, "{b} {a}");
        }
        let solo = p(1, "/opt/proton/files/bin/wine64-preloader", "x");
        assert!(!solo.mismo(&wine("game.exe")));
    }

    #[test]
    fn interpretes_dentro_de_un_juego() {
        let es = |ruta: &str| {
            let nombre = ruta.rsplit(['\\', '/']).next().unwrap();
            let p = Programa::con_nombre(9, Some(ruta.into()), nombre, Dueno::Persona);
            p.es_interprete_de("d:/portables/x") || p.es_interprete_de("/home/ana/x")
        };
        for si in [
            r"D:\Portables\X\kit\python\python.exe",
            r"D:\Portables\X\pythonw.exe",
            r"D:\Portables\X\jre\bin\java.exe",
            r"D:\Portables\X\dotnet\dotnet.exe",
            r"D:\Portables\X\mono.exe",
            r"D:\Portables\X\node.exe",
            "/home/ana/X/kit/python/bin/python3",
            "/home/ana/X/kit/python/bin/python3.12",
        ] {
            assert!(es(si), "{si}");
        }
        for no in [
            r"C:\Python312\python.exe",
            r"D:\Portables\X2\python.exe",
            r"D:\Portables\X\mysql\bin\mysqld.exe",
            r"D:\Portables\X\AnyDesk.exe",
            r"D:\Portables\X\python-raro.exe",
            r"D:\Portables\X\anydesk\python.exe",
            r"D:\Portables\X\target\debug\python.exe",
            r"D:\Portables\X\juego.exe",
            "/home/ana/X/redis-server",
            "/usr/bin/python3.12",
        ] {
            assert!(!es(no), "{no}");
        }
        // En Proton cuenta dónde está el de dentro.
        let wine = |exe| {
            let proton = "/opt/proton/files/bin/wine64-preloader";
            Programa::con_nombre(9, Some(proton.into()), "python.exe", Dueno::Persona).en_wine(exe)
        };
        assert!(wine(r"\home\ana\X\kit\python.exe").es_interprete_de("/home/ana/x"));
        assert!(!wine(r"\home\ana\X\anydesk\python.exe").es_interprete_de("/home/ana/x"));
        assert!(!wine(r"C:\Python312\python.exe").es_interprete_de("/home/ana/x"));
    }

    #[test]
    fn minecraft_se_llama_minecraft() {
        let n = |ruta: &str| {
            let nombre = ruta.rsplit('\\').next().unwrap();
            let p = Programa::con_nombre(9, Some(ruta.into()), nombre, Dueno::Persona);
            assert_eq!(p.clase, Clase::Persona, "{ruta}");
            p.nombre
        };
        for si in [
            r"C:\Users\ana\AppData\Local\Packages\Microsoft.4297127D64EC6_8wekyb3d8bbwe\LocalCache\Local\runtime\jre-legacy\bin\javaw.exe",
            r"C:\Program Files (x86)\Minecraft Launcher\runtime\java-runtime-delta\bin\JAVAW.EXE",
            r"C:\Users\ana\AppData\Roaming\.minecraft\runtime\bin\javaw.exe",
            r"C:\Users\ana\AppData\Roaming\PrismLauncher\java\17\bin\javaw.exe",
            r"D:\MultiMC\jre\bin\javaw.exe",
        ] {
            assert_eq!(n(si), "Minecraft", "{si}");
        }
        assert_eq!(n(r"C:\Program Files\Java\jre8\bin\javaw.exe"), "javaw");
        assert_eq!(n(r"D:\MultiMC\MultiMC.exe"), "MultiMC");
    }

    #[test]
    fn nombres_cortos() {
        let n = |s| Programa::con_nombre(9, None, s, Dueno::Persona).nombre;
        assert_eq!(n("Cometa.EXE"), "Cometa");
        assert_eq!(n(".exe"), ".exe");
        assert_eq!(n("ñandú"), "ñandú");
        assert_eq!(n("a€b"), "a€b");
        assert_eq!(n(""), "");
    }
}
