//! Los juegos que pone la persona. Aquí el nombre sale del archivo, y el archivo nunca se abre.
use crate::{
    datos,
    mundo::Mundo,
    ordenes::{HECHO, falla, limpiar},
};
use comun::api::{Codigo, Juego, JuegoEnSala, Origen, Respuesta, Resultado};
use std::path::Path;

impl Mundo {
    pub(crate) fn agregar_juego(
        &mut self,
        programa: &Path,
        nombre: Option<String>,
        aprobada: Option<&str>,
    ) -> Resultado {
        self.revisar_juegos();
        let archivo = || programa.file_stem().map(|s| s.to_string_lossy().into());
        let nombre = nombre
            .filter(|n| !n.trim().is_empty())
            .or_else(archivo)
            .map_or(String::new(), |n: String| limpiar(&n, 60));
        let se_mudo = |j: &&Juego| j.falta && j.origen == Origen::Mano && j.nombre == nombre;
        let viejos = self.estado.juegos.iter().filter(se_mudo);
        let viejos: Vec<String> = viejos.map(|j| j.id.clone()).collect();
        self.traer_juego(programa, &nombre, aprobada, &viejos)
    }

    pub(crate) fn mover_juego(
        &mut self,
        id: &str,
        programa: &Path,
        aprobada: Option<&str>,
    ) -> Resultado {
        let mut mios = self.estado.juegos.iter();
        let Some(suyo) = mios.find(|j| j.id == id && j.origen == Origen::Mano) else {
            return falla(Codigo::JuegoNoEsta);
        };
        let nombre = suyo.nombre.clone();
        self.traer_juego(programa, &nombre, aprobada, &[id.into()])
    }

    fn traer_juego(
        &mut self,
        programa: &Path,
        nombre: &str,
        aprobada: Option<&str>,
        viejos: &[String],
    ) -> Resultado {
        if !programa.is_file() || nombre.is_empty() {
            return falla(Codigo::JuegoNoEsta);
        }
        // Todos los accesos directos traen instrucciones, para poder verlo.
        if es_atajo(programa) && aprobada != Some(LINEA_DE_ATAJO) {
            return Ok(Respuesta::Argumentos {
                linea: LINEA_DE_ATAJO.into(),
            });
        }
        let carpetas = programa.ancestors().skip(1).filter_map(Path::file_name);
        let mut carpetas: Vec<String> = carpetas
            .take(2)
            .map(|c| c.to_string_lossy().into())
            .collect();
        carpetas.reverse();
        let id = self.id_para(nombre, programa);
        self.archivos.insert(id.clone(), programa.into());
        let nuevo = Juego {
            id: id.clone(),
            carpetas,
            ..datos::juego(nombre, Origen::Mano)
        };
        self.poner_en_lugar_de(nuevo, viejos);
        Ok(Respuesta::Agregado(id))
    }

    /// El mismo archivo es el mismo juego. Otro que se llama igual lleva un número.
    fn id_para(&self, nombre: &str, programa: &Path) -> String {
        let libre = |id: &String| {
            let suyo = self.archivos.get(id).map(|r| r.as_path());
            suyo == Some(programa) || !self.estado.juegos.iter().any(|j| j.id == *id)
        };
        let clave = datos::clave(nombre);
        let con_numero = (2..).map(|n| format!("{clave}-{n}"));
        let mut todos = std::iter::once(clave.clone()).chain(con_numero);
        todos.find(libre).unwrap_or(clave)
    }

    /// Sigue siendo el que era: con su nombre, cuándo se usó y su sitio en la sala.
    fn poner_en_lugar_de(&mut self, mut nuevo: Juego, viejos: &[String]) {
        let es_viejo = |id: &String| viejos.contains(id);
        let todos = std::mem::take(&mut self.estado.juegos).into_iter();
        let (antes, quedan): (Vec<_>, Vec<_>) =
            todos.partition(|j| j.id == nuevo.id || es_viejo(&j.id));
        nuevo.usado = antes.iter().filter_map(|j| j.usado).max();
        nuevo.imagen = antes.iter().find_map(|j| j.imagen.clone());
        // El de una cápsula se reconoce por el nombre.
        let mut capsulas = self.estado.capsulas.iter();
        let clave = datos::clave(&nuevo.nombre);
        let suya = capsulas.find(|c| datos::clave(&c.nombre) == clave);
        nuevo.capsula = suya.map(|c| c.id.clone());
        self.archivos
            .retain(|id, _| *id == nuevo.id || !es_viejo(id));
        if let Some(j) = self.puesto() {
            let suyo = match &j.mio {
                Some(mio) => es_viejo(mio),
                None => j.nombre == nuevo.nombre,
            };
            if suyo {
                j.mio = Some(nuevo.id.clone());
            }
        }
        self.estado.juegos = quedan;
        self.estado.juegos.push(nuevo);
    }

    fn puesto(&mut self) -> Option<&mut JuegoEnSala> {
        self.estado.sala.as_mut()?.juego.as_mut()
    }

    pub(crate) fn olvidar_juego(&mut self, id: &str) -> Resultado {
        self.estado.juegos.retain(|j| j.id != id);
        self.archivos.remove(id);
        if let Some(j) = self.puesto()
            && j.mio.as_deref() == Some(id)
        {
            j.mio = None;
        }
        HECHO
    }

    /// Los que ya venían en la escena se quedan como están: no tienen archivo que mirar. Si uno falta y hay otro igual que sí está,
    /// quedan en uno.
    pub(crate) fn revisar_juegos(&mut self) {
        for j in &mut self.estado.juegos {
            if let Some(archivo) = self.archivos.get(&j.id) {
                j.falta = !archivo.is_file();
            }
        }
        let faltan = self.estado.juegos.iter().filter(|j| j.falta).cloned();
        for viejo in faltan.collect::<Vec<Juego>>() {
            let igual =
                |j: &&Juego| !j.falta && j.origen == Origen::Mano && j.nombre == viejo.nombre;
            if let Some(nuevo) = self.estado.juegos.iter().find(igual).cloned() {
                self.poner_en_lugar_de(nuevo, &[viejo.id]);
            }
        }
    }

    /// Cómo se llama el de la sala, si es uno de los míos y no aparece.
    pub(crate) fn el_que_falta(&mut self) -> Option<String> {
        self.revisar_juegos();
        let puesto = self.puesto().filter(|j| !j.abierto && !j.abriendo)?;
        let mio = puesto.mio.clone()?;
        let mut faltan = self.estado.juegos.iter().filter(|j| j.falta);
        Some(faltan.find(|j| j.id == mio)?.nombre.clone())
    }
}

const LINEA_DE_ATAJO: &str = "-lan -perfil \"Noche de carreras\" -sinintro";

fn es_atajo(ruta: &Path) -> bool {
    let extension = ruta.extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| ["lnk", "desktop"].iter().any(|a| e.eq_ignore_ascii_case(a)))
}
