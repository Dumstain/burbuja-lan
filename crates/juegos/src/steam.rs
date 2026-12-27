//! Los juegos instalados de Steam, leyendo lo que Steam deja en el disco.
use crate::{Abrir, Juego, Origen, leer_acotado, nombre, vdf};
use std::{
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

const TOPE_VDF: u64 = 4 << 20;
/// Marca de `StateFlags` de «instalado del todo».
const INSTALADO: u32 = 4;

/// Dónde puede estar instalado Steam.
pub fn raices() -> Vec<PathBuf> {
    let mut posibles = Vec::new();
    #[cfg(windows)]
    {
        use crate::windows::{Rama, leer_registro};
        posibles.extend(
            leer_registro(Rama::Usuario, r"Software\Valve\Steam", "SteamPath").map(PathBuf::from),
        );
        posibles.extend(
            leer_registro(
                Rama::Maquina,
                r"SOFTWARE\WOW6432Node\Valve\Steam",
                "InstallPath",
            )
            .map(PathBuf::from),
        );
    }
    #[cfg(not(windows))]
    if let Some(casa) = std::env::var_os("HOME").map(PathBuf::from) {
        posibles.extend(
            [
                ".steam/steam",
                ".local/share/Steam",
                ".steam/debian-installation",
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
                "snap/steam/common/.local/share/Steam",
            ]
            .map(|r| casa.join(r)),
        );
    }
    sin_repetir(posibles)
}

/// Quita las que no existen y las que son la misma carpeta por otro camino (enlaces, mayúsculas).
fn sin_repetir(rutas: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut vistas = Vec::new();
    let mut salida = Vec::new();
    for ruta in rutas {
        let Ok(real) = std::fs::canonicalize(&ruta) else {
            continue;
        };
        if real.is_dir() && !vistas.contains(&real) {
            vistas.push(real);
            // Los componentes unifican las barras: el registro las da al revés.
            salida.push(ruta.components().collect());
        }
    }
    salida
}

pub fn buscar(raices: &[PathBuf]) -> Vec<Juego> {
    let mut juegos = Vec::new();
    for raiz in raices {
        let cache = raiz.join("appcache").join("librarycache");
        for biblioteca in bibliotecas(raiz) {
            let apps = biblioteca.join("steamapps");
            let Ok(entradas) = std::fs::read_dir(&apps) else {
                continue;
            };
            for entrada in entradas.flatten().take(8000) {
                let archivo = entrada.file_name();
                let Some(archivo) = archivo.to_str() else {
                    continue;
                };
                if archivo.starts_with("appmanifest_") && archivo.ends_with(".acf") {
                    juegos.extend(juego(&entrada.path(), &apps, &cache));
                }
            }
        }
    }
    juegos
}

/// La propia instalación y las carpetas que la persona añadió en otros discos.
fn bibliotecas(raiz: &Path) -> Vec<PathBuf> {
    let mut todas = vec![raiz.to_path_buf()];
    for lugar in ["steamapps", "config"] {
        let Some(datos) = leer_acotado(&raiz.join(lugar).join("libraryfolders.vdf"), TOPE_VDF)
        else {
            continue;
        };
        let lista = vdf::leer(&String::from_utf8_lossy(&datos));
        let Some(lista) = lista.de("libraryfolders") else {
            continue;
        };
        for (clave, valor) in lista.pares() {
            // Formato nuevo: "0" { "path" "…" }. Viejo: "1" "D:\…" entre otras claves que no son números.
            let ruta = match valor {
                vdf::Valor::Bloque(_) => valor.texto("path"),
                vdf::Valor::Texto(t) => clave.parse::<u32>().is_ok().then_some(t.as_str()),
            };
            todas.extend(ruta.map(PathBuf::from).filter(|r| r.is_absolute()));
        }
    }
    sin_repetir(todas)
}

fn juego(manifiesto: &Path, apps: &Path, cache: &Path) -> Option<Juego> {
    let datos = leer_acotado(manifiesto, TOPE_VDF)?;
    let leido = vdf::leer(&String::from_utf8_lossy(&datos));
    let estado = leido.de("AppState")?;
    let numero: u32 = estado.texto("appid")?.parse().ok().filter(|&n| n > 0)?;
    let marcas: u32 = estado.texto("StateFlags")?.parse().ok()?;
    let instalado_en = estado.texto("installdir")?;
    // Tiene que ser una sola carpeta dentro de `common`: con "" o ".." el juego «sería» toda la biblioteca.
    let mut partes = Path::new(instalado_en).components();
    if !matches!(
        (partes.next(), partes.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return None;
    }
    let carpeta = apps.join("common").join(instalado_en);
    let nombre = nombre::limpio(estado.texto("name")?)?;
    if marcas & INSTALADO == 0 || es_herramienta(numero, &nombre, &carpeta) || !carpeta.is_dir() {
        return None;
    }
    Some(Juego {
        id: format!("steam:{numero}"),
        nombre,
        origen: Origen::Steam,
        abrir: Abrir::Enlace(format!("steam://rungameid/{numero}")),
        carpeta: Some(carpeta),
        programa: None,
        steam: Some(numero),
        portada: portada(cache, numero),
        icono: None,
    })
}

/// Programas que están en la tienda. Varios corren de fondo mientras se juega.
const NO_SON_JUEGOS: [u32; 12] = [
    228980,  // Steamworks Common Redistributables
    250820,  // SteamVR
    431960,  // Wallpaper Engine
    1905180, // OBS Studio
    365670,  // Blender
    993090,  // Lossless Scaling
    382110,  // Virtual Desktop
    908520,  // fpsVR
    1009850, // OVR Advanced Settings
    629520,  // Soundpad
    404790,  // Godot Engine
    1840,    // Source Filmmaker
];

/// Cosas que Steam instala como si fueran juegos.
fn es_herramienta(numero: u32, nombre: &str, carpeta: &Path) -> bool {
    if NO_SON_JUEGOS.contains(&numero) {
        return true;
    }
    let n = nombre.to_lowercase();
    let proton = n.strip_prefix("proton ").is_some_and(|r| {
        r.starts_with(|c: char| c.is_ascii_digit())
            || [
                "experimental",
                "hotfix",
                "next",
                "easyanticheat",
                "battleye",
            ]
            .iter()
            .any(|p| r.starts_with(p))
    });
    proton
        || ["steam linux runtime", "steamworks common", "redistributable", "dedicated server", "source sdk", "steamvr"]
            .iter()
            .any(|p| n.contains(p))
        // Toda herramienta de compatibilidad de Linux trae este archivo.
        || carpeta.join("toolmanifest.vdf").is_file()
}

/// Qué tan buena portada es un archivo del caché, por su nombre; menos es mejor. Primero las verticales.
fn gusto(archivo: &str) -> Option<u8> {
    let (base, tipo) = archivo.rsplit_once('.')?;
    if !matches!(tipo, "jpg" | "png") {
        return None;
    }
    Some(match base {
        "library_600x900" | "library_600x900_2x" => 0,
        "library_capsule" => 1,
        b if b.starts_with("library_600x900_") || b.starts_with("library_capsule_") => 2,
        "header" | "library_header" => 3,
        b if b.starts_with("header_") || b.starts_with("library_header_") => 4,
        _ => return None,
    })
}

/// Steam ha guardado las imágenes de tres formas: `<n>_nombre.jpg`, `<n>/nombre.jpg` y `<n>/<huella>/nombre.jpg`.
fn portada(cache: &Path, numero: u32) -> Option<PathBuf> {
    let mut candidatas: Vec<(u8, SystemTime, PathBuf)> = Vec::new();
    let mut mirar = |ruta: PathBuf, archivo: &str| {
        let Some(gusto) = gusto(archivo) else { return };
        let Ok(datos) = std::fs::metadata(&ruta) else {
            return;
        };
        if datos.is_file() && datos.len() > 0 {
            candidatas.push((
                gusto,
                datos.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                ruta,
            ));
        }
    };
    // Formato viejo: se pregunta por cada nombre, para no recorrer el caché entero por cada juego.
    for nombre in ["library_600x900.jpg", "header.jpg"] {
        mirar(cache.join(format!("{numero}_{nombre}")), nombre);
    }
    let propia = cache.join(numero.to_string());
    for entrada in std::fs::read_dir(&propia)
        .into_iter()
        .flatten()
        .flatten()
        .take(128)
    {
        if entrada.file_type().is_ok_and(|t| t.is_dir()) {
            for dentro in std::fs::read_dir(entrada.path())
                .into_iter()
                .flatten()
                .flatten()
                .take(64)
            {
                mirar(dentro.path(), &dentro.file_name().to_string_lossy());
            }
        } else {
            mirar(entrada.path(), &entrada.file_name().to_string_lossy());
        }
    }
    // Entre dos igual de buenas, la más reciente: al cambiar la imagen queda la vieja al lado.
    candidatas
        .into_iter()
        .min_by_key(|(g, cuando, _)| (*g, std::cmp::Reverse(*cuando)))
        .map(|c| c.2)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::Carpeta;

    fn manifiesto(
        c: &Carpeta,
        biblioteca: &str,
        numero: u32,
        nombre: &str,
        carpeta: &str,
        marcas: u32,
    ) {
        let texto = format!(
            "\"AppState\"\n{{\n\"appid\" \"{numero}\"\n\"name\" \"{nombre}\"\n\"installdir\" \"{carpeta}\"\n\"StateFlags\" \"{marcas}\"\n}}\n"
        );
        c.escribir(
            &format!("{biblioteca}/steamapps/appmanifest_{numero}.acf"),
            texto.as_bytes(),
        );
        if !carpeta.contains("..") && !carpeta.is_empty() {
            std::fs::create_dir_all(
                c.ruta
                    .join(biblioteca)
                    .join("steamapps")
                    .join("common")
                    .join(carpeta),
            )
            .unwrap();
        }
    }

    fn raiz_con_dos_bibliotecas(c: &Carpeta, viejo: bool) -> PathBuf {
        let raiz = c.ruta.join("steam");
        let otra = c
            .ruta
            .join("otra")
            .display()
            .to_string()
            .replace('\\', "\\\\");
        let lista = if viejo {
            format!("\"LibraryFolders\" {{ \"TimeNextStatsReport\" \"1\" \"1\" \"{otra}\" }}")
        } else {
            format!(
                "\"libraryfolders\" {{ \"0\" {{ \"path\" \"{otra}\" \"apps\" {{ \"20\" \"1\" }} }} \"1\" {{ \"path\" \"relativa\" }} }}"
            )
        };
        c.escribir("steam/steamapps/libraryfolders.vdf", lista.as_bytes());
        raiz
    }

    #[test]
    fn encuentra_en_las_dos_bibliotecas_y_deja_fuera_lo_que_no_es_juego() {
        for viejo in [false, true] {
            let c = Carpeta::nueva("steam");
            let raiz = raiz_con_dos_bibliotecas(&c, viejo);
            manifiesto(&c, "steam", 10, "Juego Uno™", "Uno", 4);
            manifiesto(&c, "otra", 20, "Juego Dos", "Dos", 6);
            manifiesto(&c, "otra", 30, "A medio bajar", "Tres", 1026);
            manifiesto(
                &c,
                "otra",
                228980,
                "Steamworks Common Redistributables",
                "Comun",
                4,
            );
            manifiesto(&c, "otra", 431960, "Wallpaper Engine", "Fondos", 4);
            manifiesto(&c, "otra", 40, "Proton 9.0 (Beta)", "Proton9", 4);
            manifiesto(&c, "otra", 41, "Proton Experimental", "ProtonE", 4);
            manifiesto(&c, "otra", 42, "Steam Linux Runtime 3.0 (sniper)", "SLR", 4);
            manifiesto(&c, "otra", 43, "Valheim Dedicated Server", "Serv", 4);
            manifiesto(&c, "otra", 44, "Compatibilidad casera", "Compat", 4);
            c.escribir("otra/steamapps/common/Compat/toolmanifest.vdf", b"x");
            // Un juego de verdad que empieza igual que Proton.
            manifiesto(&c, "otra", 50, "Proton Pulse", "Pulse", 4);
            manifiesto(&c, "otra", 60, "Sale de la carpeta", "..", 4);
            manifiesto(&c, "otra", 61, "Sin carpeta", "", 4);
            c.escribir(
                "otra/steamapps/appmanifest_62.acf",
                b"\"AppState\" { \"appid\" \"62\" \"name\" \"x\"",
            );
            c.escribir(
                "otra/steamapps/appmanifest_63.acf",
                &crate::apoyo::basura(1, 2000),
            );

            let mut juegos = buscar(&[raiz]);
            juegos.sort_by_key(|j| j.steam);
            let nombres: Vec<_> = juegos.iter().map(|j| j.nombre.as_str()).collect();
            assert_eq!(
                nombres,
                ["Juego Uno", "Juego Dos", "Proton Pulse"],
                "viejo={viejo}"
            );
            assert_eq!(
                juegos[0].abrir,
                Abrir::Enlace("steam://rungameid/10".into())
            );
            assert_eq!(juegos[0].id, "steam:10");
            assert!(juegos[1].carpeta.as_deref().unwrap().ends_with("Dos"));
        }
    }

    #[test]
    fn portadas_en_los_tres_formatos() {
        let c = Carpeta::nueva("portadas");
        let cache = c.ruta.clone();
        assert_eq!(portada(&cache, 1), None);

        let vieja = c.escribir("1_header.jpg", b"x");
        assert_eq!(portada(&cache, 1), Some(vieja));
        let vertical = c.escribir("1_library_600x900.jpg", b"x");
        assert_eq!(portada(&cache, 1), Some(vertical));

        c.escribir("2/library_hero.jpg", b"x");
        c.escribir("2/logo.png", b"x");
        c.escribir("2/0123456789abcdef.jpg", b"x");
        assert_eq!(
            portada(&cache, 2),
            None,
            "ni fondos, ni logotipos, ni el icono"
        );
        let ancha = c.escribir("2/abc/library_header.jpg", b"x");
        assert_eq!(portada(&cache, 2), Some(ancha));
        let traducida = c.escribir("2/def/library_capsule_spanish.jpg", b"x");
        assert_eq!(portada(&cache, 2), Some(traducida));
        c.escribir("2/ghi/library_600x900.jpg", b"");
        let buena = c.escribir("2/jkl/library_capsule.jpg", b"x");
        assert_eq!(portada(&cache, 2), Some(buena), "una vacía no cuenta");
        let mejor = c.escribir("2/library_600x900.jpg", b"x");
        assert_eq!(portada(&cache, 2), Some(mejor));
    }
}
