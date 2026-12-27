//! Qué juego es cuál: contarle a la sala el mío, y encontrar entre los míos el que propone otra persona.
use crate::{
    Ludoteca,
    guardado::JuegoGuardado,
    mensajes::FichaJuego,
    texto::{NOMBRE_JUEGO, limpiar, se_parecen},
};
use ::juegos::Juego;
use std::path::{Path, PathBuf};

/// Programas que corren cualquier cosa: marcar «java» como de la sala abriría también los demás servidores en Java.
pub(super) const PARA_TODO: [&str; 9] = [
    "java",
    "javaw",
    "python",
    "pythonw",
    "python3",
    "dotnet",
    "node",
    "wine-preloader",
    "wine64-preloader",
];

pub(super) fn ficha_de(j: &Juego) -> FichaJuego {
    let archivo = j
        .programa
        .as_deref()
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned());
    FichaJuego {
        nombre: limpiar(&j.nombre, NOMBRE_JUEGO),
        steam: j.steam,
        ejecutable: archivo,
        en_marcha: false,
    }
}

/// Cuál de mis juegos es ese: por su número de Steam, luego por el nombre del programa y al final por parecido.
pub(super) fn reconocer<'a>(mios: &'a [JuegoGuardado], f: &FichaJuego) -> Option<&'a Juego> {
    let archivo = |j: &Juego| {
        j.programa
            .as_deref()?
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
    };
    let suyo = f.ejecutable.as_ref().map(|e| e.to_lowercase());
    let buscar = |es: &dyn Fn(&Juego) -> bool| mios.iter().map(|g| &g.juego).find(|j| es(j));
    buscar(&|j| f.steam.is_some() && j.steam == f.steam)
        // Muchos juegos se llaman «game.exe»: el programa solo decide si los nombres no se contradicen.
        .or_else(|| buscar(&|j| suyo.is_some() && archivo(j) == suyo && !generico(&f.ejecutable)))
        .or_else(|| buscar(&|j| se_parecen(&j.nombre, &f.nombre)))
}
fn generico(archivo: &Option<String>) -> bool {
    let base = archivo
        .as_deref()
        .and_then(|a| Path::new(a).file_stem())
        .map(|b| b.to_string_lossy().to_lowercase());
    base.is_some_and(|b| {
        PARA_TODO.contains(&b.as_str())
            || [
                "game", "launcher", "start", "play", "main", "app", "client", "run",
            ]
            .contains(&b.as_str())
    })
}

/// La portada de la tienda o, si no hay, el icono, que se guarda en la carpeta de datos.
pub(super) fn con_imagen(l: &dyn Ludoteca, j: Juego, iconos: &Path) -> (Juego, Option<PathBuf>) {
    let imagen = j.portada.clone().filter(|p| p.is_file()).or_else(|| {
        let destino = iconos.join(format!("{}.png", blake3::hash(j.id.as_bytes()).to_hex()));
        let de = j.icono.as_deref().or(j.programa.as_deref())?;
        (destino.is_file() || l.icono(de, &destino)).then_some(destino)
    });
    (j, imagen)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use ::juegos::{Abrir, Origen};

    fn mio(id: &str, nombre: &str, programa: Option<&str>, steam: Option<u32>) -> JuegoGuardado {
        let juego = Juego {
            id: id.into(),
            nombre: nombre.into(),
            origen: Origen::Mano,
            abrir: Abrir::Enlace("steam://rungameid/1".into()),
            carpeta: None,
            programa: programa.map(Into::into),
            steam,
            portada: None,
            icono: None,
        };
        JuegoGuardado {
            juego,
            usado: None,
            imagen: None,
        }
    }

    #[test]
    fn reconocer_en_orden() {
        let mios = [
            mio("a", "Blur", Some("/x/otro.exe"), None),
            mio("b", "Mi carrera", Some("/x/Blur.exe"), None),
            mio("c", "Cualquiera", None, Some(42640)),
            mio("d", "Juego raro", Some("/y/game.exe"), None),
            mio("e", "Portal 2", None, None),
        ];
        let f = |nombre: &str, ejecutable: Option<&str>, steam| FichaJuego {
            nombre: nombre.into(),
            steam,
            ejecutable: ejecutable.map(Into::into),
            en_marcha: false,
        };
        let id = |f: FichaJuego| reconocer(&mios, &f).map(|j| j.id.clone());
        assert_eq!(
            id(f("Blur", Some("BLUR.EXE"), Some(42640))).as_deref(),
            Some("c")
        );
        assert_eq!(
            id(f("Blur", Some("BLUR.EXE"), Some(1))).as_deref(),
            Some("b")
        );
        assert_eq!(id(f("BLUR™", Some("nada.exe"), None)).as_deref(), Some("a"));
        assert_eq!(
            id(f("Otra cosa", Some("game.exe"), None)),
            None,
            "«game.exe» no dice nada"
        );
        assert_eq!(id(f("Portal", None, None)), None);
    }
}
