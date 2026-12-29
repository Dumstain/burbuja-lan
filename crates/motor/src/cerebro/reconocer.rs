//! Qué juego es cuál: contarle a la sala el mío, y encontrar entre los míos el que propone otra persona.
use crate::{
    Ludoteca,
    guardado::JuegoGuardado,
    mensajes::FichaJuego,
    texto::{NOMBRE_JUEGO, limpiar, se_parecen},
};
use ::capsulas::Manifiesto;
use ::juegos::Juego;
use std::{
    cmp::Reverse,
    collections::HashSet,
    path::{Path, PathBuf},
};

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
        .ejecutable()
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

/// Cuál de mis juegos es ese: por su número de Steam, luego por el nombre del programa y al final por parecido. Uno que falta, solo si
/// no hay otro.
pub(super) fn reconocer<'a>(
    mios: &'a [JuegoGuardado],
    faltan: &HashSet<String>,
    f: &FichaJuego,
) -> Option<&'a Juego> {
    let archivo = |j: &Juego| {
        j.ejecutable()?
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
    };
    let suyo = f.ejecutable.as_ref().map(|e| e.to_lowercase());
    let todos = mios.iter().map(|g| &g.juego);
    let (faltan, estan): (Vec<_>, Vec<_>) = todos.partition(|j| faltan.contains(&j.id));
    [estan, faltan].into_iter().find_map(|mios| {
        let buscar = |es: &dyn Fn(&Juego) -> bool| mios.iter().copied().find(|j| es(j));
        buscar(&|j| f.steam.is_some() && j.steam == f.steam)
            // Muchos juegos se llaman «game.exe»: el programa solo decide si los nombres no se contradicen.
            .or_else(|| {
                buscar(&|j| suyo.is_some() && archivo(j) == suyo && !generico(&f.ejecutable))
            })
            .or_else(|| buscar(&|j| se_parecen(&j.nombre, &f.nombre)))
    })
}

/// Por qué uno de los míos sería el juego de una cápsula, de lo más seguro a lo menos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Indicio {
    Numero,
    Programa,
    /// La persona dijo que era ese.
    Dicho,
    Nombre,
}
impl Indicio {
    /// Lo dice la cápsula, no el nombre ni la persona.
    pub fn seguro(self) -> bool {
        self <= Indicio::Programa
    }
}
pub(super) fn indicio(j: &Juego, m: &Manifiesto, dicho: Option<&String>) -> Option<Indicio> {
    let hay = [
        (Indicio::Numero, m.es_su_numero(j.steam)),
        (
            Indicio::Programa,
            m.es_su_programa(j.ejecutable().as_deref()),
        ),
        (Indicio::Dicho, dicho == Some(&j.id)),
        (Indicio::Nombre, se_parecen(&j.nombre, &m.nombre)),
    ];
    hay.into_iter().find_map(|(i, si)| si.then_some(i))
}
/// Cuál de los míos es el juego de esa cápsula. De varios igual de seguros, el último que jugué. Uno que falta, solo si no hay otro.
pub(super) fn el_de_la_capsula<'a>(
    mios: &'a [JuegoGuardado],
    faltan: &HashSet<String>,
    m: &Manifiesto,
    dicho: Option<&String>,
) -> Option<(Indicio, &'a Juego)> {
    let suyos = mios
        .iter()
        .filter_map(|g| Some((indicio(&g.juego, m, dicho)?, g)));
    let (i, g) = suyos.min_by_key(|(i, g)| (faltan.contains(&g.juego.id), *i, Reverse(g.usado)))?;
    Some((i, &g.juego))
}
/// Las señas que da la cápsula de su juego: con ellas los demás encuentran el suyo.
pub(super) fn ficha_de_la_capsula(m: &Manifiesto) -> FichaJuego {
    FichaJuego {
        nombre: limpiar(&m.nombre, NOMBRE_JUEGO),
        steam: m.steam.first().copied(),
        ejecutable: m.ejecutables.first().cloned(),
        en_marcha: false,
    }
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
        let sin = |faltan: &[&str], f: FichaJuego| {
            let faltan = faltan.iter().map(|id| id.to_string()).collect();
            reconocer(&mios, &faltan, &f).map(|j| j.id.clone())
        };
        let id = |f| sin(&[], f);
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
        // El que falta deja su lugar a uno que sí esté, aunque sea menos seguro.
        let blur = || f("Blur", Some("BLUR.EXE"), None);
        assert_eq!(id(blur()).as_deref(), Some("b"));
        assert_eq!(sin(&["b"], blur()).as_deref(), Some("a"));
        assert_eq!(sin(&["a", "b"], blur()).as_deref(), Some("b"));
    }

    #[test]
    fn cual_es_el_de_una_capsula() {
        let ficha = "format = 1\nid = \"cubos\"\nname = \"Cubos\"\nauthor = \"yo\"\nversion = \"1\"\nlicense = \"MIT\"\n\
                     kind = \"recipe\"\n[summary]\nes = \"Prueba\"\n[game]\nsteam = [7, 8]\nexecutables = [\"cubos.exe\", \"cubos\"]\n";
        let m = Manifiesto::leer(ficha).unwrap();
        let mios = [
            mio("otro", "Otro", Some("/x/otro.exe"), Some(9)),
            mio("nombre", "CUBOS", Some("/x/raro.exe"), None),
            mio("dicho", "Cualquiera", Some("/x/raro.exe"), None),
            mio("programa", "Uno", Some("/x/Cubos.EXE"), None),
            mio("numero", "Ocho", None, Some(8)),
        ];
        let dicho = "dicho".to_string();
        let sin = |faltan: &[&str], mios: &[JuegoGuardado]| {
            let faltan = faltan.iter().map(|id| id.to_string()).collect();
            el_de_la_capsula(mios, &faltan, &m, Some(&dicho)).map(|(i, j)| (i, j.id.clone()))
        };
        let cual = |mios: &[JuegoGuardado]| sin(&[], mios);
        // Cada vez, sin el más seguro.
        for (n, i, id) in [
            (5, Indicio::Numero, "numero"),
            (4, Indicio::Programa, "programa"),
            (3, Indicio::Dicho, "dicho"),
            (2, Indicio::Nombre, "nombre"),
        ] {
            assert_eq!(cual(&mios[..n]), Some((i, id.into())));
        }
        assert_eq!(cual(&mios[..1]), None);
        // El que falta deja su lugar a uno que sí esté, aunque sea menos seguro.
        let de_dos = sin(&["programa"], &mios[..4]);
        assert_eq!(de_dos, Some((Indicio::Dicho, "dicho".into())));
        let ninguno = sin(&["nombre", "dicho", "programa"], &mios[..4]);
        assert_eq!(ninguno, Some((Indicio::Programa, "programa".into())));

        let jugado = |id: &str, usado| JuegoGuardado {
            usado,
            ..mio(id, id, Some("/x/cubos"), None)
        };
        let mios = [("a", None), ("b", Some(5)), ("c", Some(9)), ("d", Some(1))];
        let mios = mios.map(|(id, usado)| jugado(id, usado));
        assert_eq!(cual(&mios), Some((Indicio::Programa, "c".into())));

        let f = ficha_de_la_capsula(&m);
        assert_eq!(
            (f.nombre.as_str(), f.steam, f.ejecutable.as_deref()),
            ("Cubos", Some(7), Some("cubos.exe"))
        );
    }
}
