//! Los juegos que la persona ya tiene en su PC: encontrarlos, su imagen, abrirlos y saber si siguen abiertos.
//! Del disco y del registro solo se lee; lo único que se escribe es la imagen que pide [`icono`].
//!
//! [`buscar`], [`agregar`], [`sitio()`] y [`abrir`] pueden tardar (disco, aviso de permisos de Windows): el motor las llama desde un
//! hilo que pueda esperar.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::Read,
    path::{Path, PathBuf},
};

mod abrir;
mod acceso;
mod envueltos;
mod epic;
mod icono;
mod mano;
mod nombre;
mod recursos;
mod sitio;
mod steam;
mod vdf;
mod vigia;
#[cfg(windows)]
mod windows;

#[cfg(test)]
mod apoyo;

pub use abrir::{Ademas, ErrorAbrir, abrir, abrir_con};
pub use comun::api::Origen;
pub use icono::icono;
pub use mano::{ErrorAgregar, agregar};
pub use sitio::{Sitio, sitio};
pub use vigia::Vigia;

/// Un juego de esta PC, tal como el motor lo guarda.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Juego {
    /// Estable entre arranques: `steam:<número>`, `epic:<nombre interno>` o `mano:<huella>`.
    pub id: String,
    pub nombre: String,
    pub origen: Origen,
    pub abrir: Abrir,
    /// Donde está instalado.
    #[serde(default)]
    pub carpeta: Option<PathBuf>,
    /// El ejecutable, cuando se sabe cuál es (juegos a mano y de Epic).
    #[serde(default)]
    pub programa: Option<PathBuf>,
    /// Número del juego en Steam.
    #[serde(default)]
    pub steam: Option<u32>,
    /// Imagen de la tienda que ya está en el disco.
    #[serde(default)]
    pub portada: Option<PathBuf>,
    /// Icono suelto que nombra un acceso directo: pasarlo a [`icono`] en vez del programa.
    #[serde(default)]
    pub icono: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Abrir {
    /// Ejecutar [`Juego::programa`]. `argumentos` es la línea tal como la escribe un acceso directo.
    Programa {
        argumentos: String,
        trabajo: Option<PathBuf>,
    },
    /// Pedírselo a la tienda con uno de sus enlaces.
    Enlace(String),
}

impl Juego {
    /// Los argumentos que traía el acceso directo de donde salió el juego. Los escribió quien hizo ese archivo, que puede
    /// no ser la persona: hay que enseñárselos antes de guardarlo.
    pub fn argumentos_ajenos(&self) -> Option<&str> {
        match &self.abrir {
            Abrir::Programa { argumentos, .. } => Some(argumentos.trim()).filter(|a| !a.is_empty()),
            Abrir::Enlace(_) => None,
        }
    }

    /// Se le pueden dar argumentos al abrirlo. Los enlaces de Epic no admiten ninguno, y a un intérprete no se le dan.
    pub fn admite_argumentos(&self) -> bool {
        match &self.abrir {
            Abrir::Enlace(enlace) => abrir::con_argumentos(enlace, &["x".into()]).is_ok(),
            Abrir::Programa { .. } => {
                let programa = self.programa.as_deref();
                programa.is_some_and(|p| !abrir::es_interprete(p))
            }
        }
    }

    /// Lo que en el disco es solo de este juego: su ejecutable y, si lo instaló una tienda, su carpeta, salvo que en ella
    /// convivan otras cosas (el escritorio, Descargas, Windows, la raíz de una unidad…). Mira el disco para seguir los
    /// enlaces.
    pub fn rutas_propias(&self) -> Vec<PathBuf> {
        let (programa, carpeta) = vigia::propias(self);
        let carpeta = carpeta.filter(|_| self.origen != Origen::Mano);
        programa.into_iter().chain(carpeta).collect()
    }

    /// La carpeta donde está el ejecutable de un juego agregado a mano. Nadie ha dicho que sea solo suya: puede tener al
    /// lado otros programas. `None` si es de las que [`Juego::rutas_propias`] descarta.
    pub fn carpeta_supuesta(&self) -> Option<PathBuf> {
        // Alrededor de un intérprete está él mismo, no un juego.
        if self.origen != Origen::Mano || self.es_interprete() {
            return None;
        }
        vigia::carpeta_del_programa(self)
    }

    /// Su programa corre cualquier cosa: verlo abierto no dice que sea este juego.
    fn es_interprete(&self) -> bool {
        self.programa.as_deref().is_some_and(|p| {
            let nombre = p.file_stem().unwrap_or_default().to_string_lossy();
            abrir::es_interprete(p)
                || ["java", "javaw", "dotnet", "mono", "node"]
                    .contains(&nombre.to_lowercase().as_str())
        })
    }
}

/// Juegos instalados de Steam y de Epic, ordenados por nombre.
pub fn buscar() -> Vec<Juego> {
    let mut juegos = steam::buscar(&steam::raices());
    juegos.extend(
        epic::carpeta_de_manifiestos()
            .map(|c| epic::buscar(&c))
            .unwrap_or_default(),
    );
    ordenar(juegos)
}

fn ordenar(mut juegos: Vec<Juego>) -> Vec<Juego> {
    let mut vistos = HashSet::new();
    juegos.retain(|j| vistos.insert(j.id.clone()));
    juegos.sort_by_cached_key(|j| (j.nombre.to_lowercase(), j.id.clone()));
    juegos
}

/// Lee un archivo entero solo si es pequeño: nada de lo que se lee aquí debería pasar de unos megas.
fn leer_acotado(ruta: &Path, tope: u64) -> Option<Vec<u8>> {
    let mut datos = Vec::new();
    std::fs::File::open(ruta)
        .ok()?
        .take(tope + 1)
        .read_to_end(&mut datos)
        .ok()?;
    (datos.len() as u64 <= tope).then_some(datos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn juego(id: &str, nombre: &str) -> Juego {
        Juego {
            id: id.into(),
            nombre: nombre.into(),
            origen: Origen::Steam,
            abrir: Abrir::Enlace("steam://rungameid/1".into()),
            carpeta: None,
            programa: None,
            steam: Some(1),
            portada: None,
            icono: None,
        }
    }

    #[test]
    fn ordena_y_quita_repetidos() {
        let v = ordenar(vec![
            juego("steam:2", "zeta"),
            juego("steam:1", "Alfa"),
            juego("steam:2", "zeta"),
        ]);
        assert_eq!(
            v.iter().map(|j| j.nombre.as_str()).collect::<Vec<_>>(),
            ["Alfa", "zeta"]
        );
    }

    #[test]
    fn se_guarda_y_se_lee() {
        let j = juego("steam:1", "Alfa");
        let texto = serde_json::to_string(&j).unwrap();
        assert_eq!(serde_json::from_str::<Juego>(&texto).unwrap(), j);
        // Lo guardado por una versión sin los campos opcionales se sigue leyendo.
        let viejo = r#"{"id":"mano:1","nombre":"X","origen":"Mano","abrir":{"Enlace":"steam://rungameid/1"}}"#;
        assert_eq!(serde_json::from_str::<Juego>(viejo).unwrap().programa, None);
    }

    #[test]
    fn leer_acotado_no_pasa_del_tope() {
        let carpeta = apoyo::Carpeta::nueva("acotado");
        let ruta = carpeta.escribir("a", &[7; 10]);
        assert_eq!(leer_acotado(&ruta, 10).map(|d| d.len()), Some(10));
        assert_eq!(leer_acotado(&ruta, 9), None);
        assert_eq!(leer_acotado(&carpeta.ruta.join("no"), 9), None);
    }

    /// Solo cuenta: no imprime nombres ni rutas de la persona.
    #[test]
    fn busca_en_esta_pc() {
        let inicio = std::time::Instant::now();
        let juegos = buscar();
        let de = |o: Origen| juegos.iter().filter(|j| j.origen == o).count();
        let con_portada = juegos.iter().filter(|j| j.portada.is_some()).count();
        println!(
            "encontrados: {} (Steam {}, Epic {}), con portada: {con_portada}, en {:?}",
            juegos.len(),
            de(Origen::Steam),
            de(Origen::Epic),
            inicio.elapsed()
        );
        for j in &juegos {
            assert!(!j.nombre.is_empty() && j.carpeta.as_deref().is_some_and(Path::is_dir));
            assert!(abrir::enlace_valido(match &j.abrir {
                Abrir::Enlace(e) => e,
                Abrir::Programa { .. } => panic!("una tienda no abre programas"),
            }));
        }
    }

    #[test]
    fn a_cuales_se_les_dan_argumentos() {
        let enlace = |e: &str| Juego {
            abrir: Abrir::Enlace(e.into()),
            ..juego("steam:1", "Uno")
        };
        assert!(enlace("steam://rungameid/7940").admite_argumentos());
        let epic = "com.epicgames.launcher://apps/Algo?action=launch&silent=true";
        assert!(!enlace(epic).admite_argumentos());
        let suelto = |p: &str| Juego {
            abrir: Abrir::Programa {
                argumentos: String::new(),
                trabajo: None,
            },
            programa: Some(p.into()),
            ..juego("mano:1", "Uno")
        };
        assert!(suelto("C:/Juegos/iw3mp.exe").admite_argumentos());
        assert!(!suelto("C:/Windows/System32/cmd.exe").admite_argumentos());
    }
}
