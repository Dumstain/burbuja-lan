//! Las cápsulas de esta PC: las que vienen con Burbuja y las que la persona instaló.
//!
//! Cada instalada es un solo archivo, `<id>.burbuja`. Así instalar o actualizar es cambiar un archivo por otro:
//! un corte de luz deja la versión de antes o la nueva, nunca media cápsula.
use crate::{Falla, Paquete, Resultado, leer, paquete::leer_comprimida};
use comun::api::{Capsula, Idioma};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const INCLUIDAS: [&str; 5] = [
    include_str!("../incluidas/blur/capsule.toml"),
    include_str!("../incluidas/cod4/capsule.toml"),
    include_str!("../incluidas/left-4-dead-2/capsule.toml"),
    include_str!("../incluidas/minecraft-java/capsule.toml"),
    include_str!("../incluidas/warcraft-iii/capsule.toml"),
];
const EXTENSION: &str = "burbuja";
/// Más que suficiente para una persona, y evita que una carpeta enorme trabe el arranque.
const TOPE_INSTALADAS: usize = 200;

#[derive(Clone)]
pub struct Tienda {
    carpeta: PathBuf,
    incluidas: BTreeMap<String, Arc<Paquete>>,
    instaladas: BTreeMap<String, Arc<Paquete>>,
}

impl Tienda {
    /// Lee la carpeta de instaladas; si no existe, se crea al instalar la primera. Una cápsula que ya no sirve, como las del
    /// formato viejo, se salta y queda en los registros: no impide que Burbuja abra ni aparta su id.
    pub fn abrir(carpeta: impl Into<PathBuf>) -> Self {
        let carpeta = carpeta.into();
        let incluidas: BTreeMap<_, _> = INCLUIDAS
            .iter()
            .filter_map(|toml| {
                match Paquete::nuevo(BTreeMap::from([(
                    "capsule.toml".to_string(),
                    toml.as_bytes().to_vec(),
                )])) {
                    Ok(p) => Some((p.manifiesto.id.clone(), Arc::new(p))),
                    Err(e) => {
                        tracing::error!("cápsula incluida mal escrita: {e}");
                        None
                    }
                }
            })
            .collect();
        let mut instaladas = BTreeMap::new();
        for entrada in fs::read_dir(&carpeta).into_iter().flatten().flatten() {
            let ruta = entrada.path();
            let extension = ruta.extension().and_then(|e| e.to_str());
            if extension == Some("nueva") {
                let _ = fs::remove_file(&ruta); // quedó a medias en un corte
                continue;
            }
            if extension != Some(EXTENSION) || instaladas.len() >= TOPE_INSTALADAS {
                continue;
            }
            match leer(&ruta) {
                Ok(p)
                    if incluidas.contains_key(&p.manifiesto.id)
                        || ruta.file_stem().and_then(|s| s.to_str()) != Some(&p.manifiesto.id) =>
                {
                    tracing::warn!("cápsula con un nombre que no le toca: {}", p.manifiesto.id);
                }
                Ok(p) => {
                    instaladas.insert(p.manifiesto.id.clone(), Arc::new(p));
                }
                Err(e) => tracing::warn!(
                    "cápsula instalada que ya no sirve: {:?}: {e}",
                    entrada.file_name()
                ),
            }
        }
        Tienda {
            carpeta,
            incluidas,
            instaladas,
        }
    }

    /// Primero las que instaló la persona.
    fn todas(&self) -> impl Iterator<Item = (&Arc<Paquete>, bool)> {
        self.instaladas
            .values()
            .map(|p| (p, false))
            .chain(self.incluidas.values().map(|p| (p, true)))
    }

    pub fn listar(&self, idioma: Idioma) -> Vec<Capsula> {
        self.todas()
            .map(|(p, incluida)| p.manifiesto.para_mostrar(idioma, incluida))
            .collect()
    }

    pub fn dar(&self, id: &str) -> Option<Arc<Paquete>> {
        self.instaladas
            .get(id)
            .or_else(|| self.incluidas.get(id))
            .cloned()
    }

    /// Comprueba el archivo y dice qué es y qué pide, sin instalar nada. Para instalar justo lo que se enseñó: [`Tienda::revisar`].
    pub fn mirar(&self, ruta: &Path, idioma: Idioma) -> Resultado<Capsula> {
        Ok(self.revisar(ruta)?.manifiesto.para_mostrar(idioma, false))
    }

    /// Lo mismo que [`Tienda::mirar`], pero da la cápsula entera ya leída. Con `manifiesto.para_mostrar` se enseña, y si la
    /// persona dice que sí se le pasa a [`Tienda::instalar_revisada`]: aunque el archivo cambie entre tanto, se instala lo
    /// que vio.
    pub fn revisar(&self, ruta: &Path) -> Resultado<Paquete> {
        let p = leer(ruta)?;
        self.no_es_incluida(&p)?;
        Ok(p)
    }

    /// Lo mismo con una que mandó otra persona y solo está en la memoria. No toca el disco.
    pub fn revisar_recibida(&self, zip: &[u8]) -> Resultado<Paquete> {
        let p = leer_comprimida("…", zip)?;
        self.no_es_incluida(&p)?;
        Ok(p)
    }

    /// Viene con Burbuja: la tienen todos.
    pub fn es_incluida(&self, id: &str) -> bool {
        self.incluidas.contains_key(id)
    }

    fn no_es_incluida(&self, p: &Paquete) -> Resultado<()> {
        if self.es_incluida(&p.manifiesto.id) {
            return Err(Falla::nueva(
                "id",
                format!("«{}» ya viene con Burbuja; usa otro id", p.manifiesto.id),
                format!(
                    "\"{}\" already comes with Burbuja; use another id",
                    p.manifiesto.id
                ),
            ));
        }
        Ok(())
    }

    /// Instala lo que haya en el archivo en este momento, que puede no ser lo que se miró antes: solo para cuando nadie lo
    /// miró.
    pub fn instalar(&mut self, ruta: &Path, idioma: Idioma) -> Resultado<Capsula> {
        self.instalar_revisada(self.revisar(ruta)?, idioma)
    }

    /// Si ya había una con el mismo id, la reemplaza.
    pub fn instalar_revisada(&mut self, p: Paquete, idioma: Idioma) -> Resultado<Capsula> {
        self.no_es_incluida(&p)?;
        let id = &p.manifiesto.id;
        if !self.instaladas.contains_key(id) && self.instaladas.len() >= TOPE_INSTALADAS {
            return Err(Falla::nueva(
                "…",
                format!("ya hay {TOPE_INSTALADAS} cápsulas instaladas"),
                format!("{TOPE_INSTALADAS} capsules are already installed"),
            ));
        }
        let guardar = || -> io::Result<()> {
            fs::create_dir_all(&self.carpeta)?;
            let temporal = self.carpeta.join(format!("{id}.nueva"));
            let mut f = File::create(&temporal)?;
            f.write_all(&p.comprimir()?)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&temporal, self.archivo(id))
        };
        guardar().map_err(|e| {
            Falla::nueva(
                id,
                format!("no se pudo guardar ({:?})", e.kind()),
                format!("could not be saved ({:?})", e.kind()),
            )
        })?;
        let ficha = p.manifiesto.para_mostrar(idioma, false);
        self.instaladas.insert(id.clone(), Arc::new(p));
        Ok(ficha)
    }

    /// Como quedaría con ella instalada. No toca el disco.
    pub fn con(&self, p: &Paquete) -> Tienda {
        let mut t = self.clone();
        let id = p.manifiesto.id.clone();
        t.instaladas.insert(id, Arc::new(p.clone()));
        t
    }

    pub fn quitar(&mut self, id: &str) -> Resultado<()> {
        if self.es_incluida(id) {
            return Err(Falla::nueva(
                "id",
                "viene con Burbuja y no se puede quitar",
                "comes with Burbuja and cannot be removed",
            ));
        }
        // El archivo se busca por lo que hay en la lista, no por lo que pidan: `id` nunca se vuelve una ruta ajena.
        if !self.instaladas.contains_key(id) {
            return Err(Falla::nueva(
                "id",
                "esa cápsula no está instalada",
                "that capsule is not installed",
            ));
        }
        match fs::remove_file(self.archivo(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(Falla::nueva(
                id,
                format!("no se pudo quitar ({:?})", e.kind()),
                format!("could not be removed ({:?})", e.kind()),
            )),
            _ => {
                self.instaladas.remove(id);
                Ok(())
            }
        }
    }

    fn archivo(&self, id: &str) -> PathBuf {
        self.carpeta.join(format!("{id}.{EXTENSION}"))
    }

    /// Las cápsulas de un juego, por su número de Steam o por el nombre de su ejecutable. El número manda: dos juegos
    /// pueden llamar igual a su programa. Primero las que instaló la persona.
    pub fn de_juego(&self, ejecutable: Option<&Path>, steam: Option<u32>) -> Vec<&Arc<Paquete>> {
        let todas = || self.todas().map(|(p, _)| p);
        let v: Vec<_> = todas()
            .filter(|p| p.manifiesto.es_su_numero(steam))
            .collect();
        if v.is_empty() {
            return todas()
                .filter(|p| p.manifiesto.es_su_programa(ejecutable))
                .collect();
        }
        v
    }
    /// La que se usa sola con ese juego.
    pub fn para_juego(&self, ejecutable: Option<&Path>, steam: Option<u32>) -> Option<&str> {
        let v = self.de_juego(ejecutable, steam);
        v.first().map(|p| p.manifiesto.id.as_str())
    }
}

#[cfg(test)]
#[path = "tienda_pruebas.rs"]
mod pruebas;

/// Lo que comparten las pruebas de este crate.
#[cfg(test)]
pub(crate) mod ayuda {
    use std::{
        fs,
        io::{Cursor, Write},
        path::PathBuf,
    };
    use zip::{ZipWriter, write::SimpleFileOptions};

    /// Una carpeta que se borra sola, junto a lo compilado: nada de la de temporales del sistema.
    pub struct Temporal(pub PathBuf);
    impl Temporal {
        pub fn nueva(nombre: &str) -> Self {
            let base = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .join("capsulas-pruebas");
            let ruta = base.join(format!("{nombre}-{}", std::process::id()));
            fs::create_dir_all(&ruta).unwrap();
            Temporal(ruta)
        }
    }
    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    pub fn zip_con(entradas: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (ruta, datos) in entradas {
            if ruta.ends_with('/') {
                zip.add_directory(*ruta, SimpleFileOptions::default())
                    .unwrap();
            } else {
                zip.start_file(*ruta, SimpleFileOptions::default()).unwrap();
                zip.write_all(datos).unwrap();
            }
        }
        zip.finish().unwrap().into_inner()
    }
}
