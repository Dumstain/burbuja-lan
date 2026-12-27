//! Nombres que se puedan enseñar, a partir de lo que digan las tiendas, el ejecutable o el archivo.
use std::path::Path;

const LARGO: usize = 80;

/// Quita controles, marcas de dirección y de marca registrada y espacios de más. `None` si no queda nada.
pub fn limpio(texto: &str) -> Option<String> {
    let visible = texto.chars().filter(|&c| {
        !matches!(c, '®' | '™' | '©' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    });
    let visible: String = visible
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let junto = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    let corto: String = junto.chars().take(LARGO).collect();
    Some(corto.trim_end().to_string()).filter(|s| !s.is_empty())
}

/// El nombre que declara el ejecutable, salvo que sea el de fábrica del motor con que se hizo.
pub fn de_version(textos: &[(String, String)]) -> Option<String> {
    ["ProductName", "FileDescription"].iter().find_map(|clave| {
        textos
            .iter()
            .filter(|(c, _)| c == clave)
            .filter_map(|(_, v)| limpio(v))
            .find(|v| {
                let v = v.to_lowercase();
                let de_fabrica = [
                    "bootstrappackagedgame",
                    "unrealgame",
                    "operating system",
                    "todo:",
                    "<",
                ];
                let no_dicen_nada = [
                    "unity",
                    "unreal engine",
                    "application",
                    "app",
                    "game",
                    "launcher",
                    "setup",
                ];
                !de_fabrica.iter().any(|g| v.contains(g))
                    && !no_dicen_nada.contains(&v.as_str())
                    && !v.ends_with(".exe")
            })
    })
}

/// «MiJuego-Win64-Shipping.exe» → «Mi Juego». Si el archivo se llama «game.exe», manda la carpeta.
pub fn de_archivo(ruta: &Path) -> String {
    let base = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned());
    let propio = base(ruta).unwrap_or_default();
    let carpetas = ruta
        .ancestors()
        .skip(1)
        .filter_map(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned());
    let de_paso = [
        "bin", "binaries", "win64", "win32", "x64", "x86", "retail", "release", "shipping", "game",
    ];
    let dice_algo = |n: &String| {
        ![
            "game", "launcher", "start", "play", "main", "app", "client", "run", "juego",
        ]
        .contains(&n.to_lowercase().as_str())
    };
    arreglar(&propio)
        .filter(dice_algo)
        .or_else(|| {
            carpetas
                .filter(|c| !de_paso.contains(&c.to_lowercase().as_str()))
                .find_map(|c| arreglar(&c))
        })
        .or_else(|| limpio(&propio))
        .unwrap_or_else(|| "?".into())
}

fn arreglar(nombre: &str) -> Option<String> {
    let letras: Vec<char> = nombre.chars().collect();
    let mut separado = String::new();
    for (i, &c) in letras.iter().enumerate() {
        let antes = i.checked_sub(1).map(|j| letras[j]);
        let despues = letras.get(i + 1);
        // Corta en «miJuego» y en «NFSMost», no dentro de una sigla.
        if c.is_uppercase()
            && antes.is_some_and(|a| {
                a.is_lowercase() || (a.is_uppercase() && despues.is_some_and(|d| d.is_lowercase()))
            })
        {
            separado.push(' ');
        }
        separado.push(if matches!(c, '_' | '-' | '.' | '+') {
            ' '
        } else {
            c
        });
    }
    let sobra = [
        "win64", "win32", "windows", "x64", "x86", "amd64", "shipping", "dx11", "dx12", "vulkan",
    ];
    let mut palabras: Vec<&str> = Vec::new();
    let mut tras_x86 = false;
    for p in separado.split_whitespace() {
        let baja = p.to_lowercase();
        if !sobra.contains(&baja.as_str()) && !(tras_x86 && baja == "64") {
            palabras.push(p);
        }
        tras_x86 = baja == "x86";
    }
    let todo_en_minusculas = !palabras.iter().any(|p| p.chars().any(char::is_uppercase));
    let palabras = palabras.iter().map(|p| {
        let mut resto = p.chars();
        match resto.next() {
            Some(primera) if todo_en_minusculas => primera.to_uppercase().chain(resto).collect(),
            _ => p.to_string(),
        }
    });
    limpio(&palabras.collect::<Vec<String>>().join(" "))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_archivo() {
        for (ruta, nombre) in [
            ("juegos/MiJuego-Win64-Shipping.exe", "Mi Juego"),
            ("juegos/stardew_valley.exe", "Stardew Valley"),
            ("juegos/NFSMostWanted.exe", "NFS Most Wanted"),
            ("juegos/Doom3.exe", "Doom3"),
            ("juegos/tetris_x86_64", "Tetris"),
            ("Torchlight 2/game.exe", "Torchlight 2"),
            (
                "Mi Aventura/Binaries/Win64/Game-Win64-Shipping.exe",
                "Mi Aventura",
            ),
            ("game.exe", "game"),
        ] {
            assert_eq!(de_archivo(Path::new(ruta)), nombre, "{ruta}");
        }
    }

    #[test]
    fn limpia_lo_que_no_se_ve() {
        assert_eq!(
            limpio("  Juego\u{202e}®\t\n uno\0 ").as_deref(),
            Some("Juego uno")
        );
        assert_eq!(limpio("\u{200b}\u{2066} "), None);
        assert_eq!(limpio(&"ñ".repeat(500)).unwrap().chars().count(), LARGO);
    }

    #[test]
    fn la_version_solo_si_dice_algo() {
        let v = |a: &str, b: &str| {
            de_version(&[
                ("FileDescription".into(), b.into()),
                ("ProductName".into(), a.into()),
            ])
        };
        assert_eq!(v("Juegazo™", "lo que sea").as_deref(), Some("Juegazo"));
        assert_eq!(
            v("BootstrapPackagedGame", "Juegazo").as_deref(),
            Some("Juegazo")
        );
        assert_eq!(
            v("Microsoft® Windows® Operating System", "Bloc de notas").as_deref(),
            Some("Bloc de notas")
        );
        assert_eq!(v("TODO: <Product name>", "setup.exe"), None);
        assert_eq!(v("Unity", ""), None);
    }
}
