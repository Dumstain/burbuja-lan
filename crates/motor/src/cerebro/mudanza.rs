//! Los juegos que pone la persona: agregarlos, y no perderlos cuando cambian de carpeta.
use super::{Cerebro, falla, reconocer::con_imagen};
use crate::{
    Ludoteca,
    avisos::{Aviso, Responde},
    guardado::JuegoGuardado,
    texto::esencia,
};
use ::juegos::{ErrorAgregar, Juego, Origen, Sitio};
use comun::api::{Codigo, Problema, Respuesta, Resultado};
use std::path::PathBuf;

/// Su programa y él se llaman igual: si uno ya no está donde estaba, es que se mudó al otro.
fn es_el_mismo(a: &Juego, b: &Juego) -> bool {
    let archivo = |j: &Juego| {
        let nombre = j.programa.as_deref()?.file_name()?.to_string_lossy();
        Some(if cfg!(windows) {
            nombre.to_lowercase()
        } else {
            nombre.into_owned()
        })
    };
    let a_mano = [a, b].iter().all(|j| j.origen == Origen::Mano);
    a_mano
        && archivo(a).is_some()
        && archivo(a) == archivo(b)
        && esencia(&a.nombre) == esencia(&b.nombre)
}

impl Cerebro {
    fn puestos_a_mano(&self) -> Vec<Juego> {
        let todos = self.juegos.juegos.iter().map(|g| &g.juego);
        let a_mano = todos.filter(|j| j.origen == Origen::Mano);
        a_mano.cloned().collect()
    }

    /// Si es uno que ya tenía y cuyo archivo ya no está, toma su lugar.
    pub(super) fn agregar_juego(
        &mut self,
        programa: PathBuf,
        nombre: Option<String>,
        linea: Option<String>,
        responde: Responde,
    ) {
        let mios = self.puestos_a_mano();
        self.traer_juego(programa, nombre, linea, responde, move |l, nuevo| {
            let se_mudo = |v: &&Juego| {
                v.id != nuevo.id && es_el_mismo(v, &nuevo) && l.sitio(v) == Sitio::YaNo
            };
            let viejos = mios.iter().filter(se_mudo).map(|v| v.id.clone());
            let viejos = viejos.collect();
            (nuevo, viejos)
        });
    }

    /// La persona dice dónde quedó ese, aunque el archivo se llame distinto.
    pub(super) fn mover_juego(
        &mut self,
        id: &str,
        programa: PathBuf,
        linea: Option<String>,
        responde: Responde,
    ) {
        let suyo = self.mi_juego(id).filter(|j| j.origen == Origen::Mano);
        let Some(viejo) = suyo.cloned() else {
            let r = falla(Codigo::JuegoNoEsta);
            return self.contestar(responde, r);
        };
        self.traer_juego(programa, None, linea, responde, move |_, nuevo| {
            (nuevo.con_argumentos_de(&viejo), vec![viejo.id])
        });
    }

    /// `de_quien` dice a cuáles de los míos les quita el lugar.
    fn traer_juego(
        &self,
        programa: PathBuf,
        nombre: Option<String>,
        linea: Option<String>,
        responde: Responde,
        de_quien: impl FnOnce(&dyn Ludoteca, Juego) -> (Juego, Vec<String>) + Send + 'static,
    ) {
        let (l, iconos) = (self.o.ludoteca.clone(), self.o.datos.join("iconos"));
        self.lanzar_pesado(move || {
            let r = l.agregar(&programa, nombre.as_deref());
            // Los argumentos los escribió quien hizo el acceso directo: valen solo si la persona ya vio exactamente esos.
            if let Ok(Some(ajenos)) = r.as_ref().map(Juego::argumentos_ajenos)
                && linea.as_deref() != Some(ajenos)
            {
                let linea = ajenos.to_string();
                let _ = responde.send(Ok(Respuesta::Argumentos { linea }));
                return None;
            }
            let r = r.map(|j| {
                let (j, viejos) = de_quien(&*l, j);
                let (juego, imagen) = con_imagen(&*l, j, &iconos);
                let usado = None;
                let nuevo = JuegoGuardado {
                    juego,
                    usado,
                    imagen,
                };
                (nuevo, viejos)
            });
            Some(Aviso::Agregado(r, responde))
        });
    }

    pub(super) fn juego_agregado(
        &mut self,
        r: Result<(JuegoGuardado, Vec<String>), ErrorAgregar>,
    ) -> Resultado {
        let (nuevo, viejos) = r.map_err(|_| Problema::nuevo(Codigo::JuegoNoEsta))?;
        let id = nuevo.juego.id.clone();
        self.poner_en_lugar_de(nuevo, &viejos);
        Ok(Respuesta::Agregado(id))
    }

    /// Sigue siendo el que era: con su nombre, cuándo se usó, lo que la persona dijo de él y su sitio en la sala, donde nadie nota el cambio.
    fn poner_en_lugar_de(&mut self, mut nuevo: JuegoGuardado, viejos: &[String]) {
        let id = nuevo.juego.id.clone();
        let es_viejo = |otro: &String| viejos.contains(otro);
        let g = &mut self.juegos;
        let (antes, quedan): (Vec<_>, Vec<_>) = std::mem::take(&mut g.juegos)
            .into_iter()
            .partition(|g| g.juego.id == id || es_viejo(&g.juego.id));
        g.juegos = quedan;
        nuevo.usado = antes.iter().filter_map(|a| a.usado).max();
        let era = antes.iter().find(|a| es_viejo(&a.juego.id));
        // Si en ese archivo ya había otro juego, es ese.
        let otro = antes.iter().find(|a| {
            !es_viejo(&a.juego.id) && era.is_some_and(|e| !es_el_mismo(&e.juego, &a.juego))
        });
        if let Some(era) = otro.or(era)
            && nuevo.juego.origen == Origen::Mano
        {
            nuevo.juego.nombre.clone_from(&era.juego.nombre);
        }
        g.juegos.push(nuevo);
        g.olvidados.remove(&id);
        for elegido in g.elegidos.values_mut().filter(|e| es_viejo(e)) {
            elegido.clone_from(&id);
        }
        for viejo in viejos {
            if let Some(j) = self.puesto_mio(viejo) {
                j.se_mudo(&id);
            }
        }
        self.guardar_juegos();
        self.cambiaron_mis_juegos();
        self.reconocer_el_de_la_sala();
        self.vigilar_juego();
        // Lo que se estuviera mirando era de la lista de antes.
        self.faltan.remove(&id);
        self.revisando = None;
        self.revisar_juegos();
    }

    // --- Los que faltan ---

    /// De una en una: con un disco dormido o una carpeta de red tarda medio minuto.
    pub(super) fn revisar_juegos(&mut self) {
        if self.revisando.is_some() {
            return;
        }
        let cita = self.otro();
        self.revisando = Some(cita);
        let (l, mios) = (self.o.ludoteca.clone(), self.puestos_a_mano());
        self.lanzar_pesado(move || {
            let donde = |j: Juego| {
                let sitio = l.sitio(&j);
                (j.id, sitio)
            };
            Some(Aviso::Revisados(
                cita,
                mios.into_iter().map(donde).collect(),
            ))
        });
    }

    /// Si uno se mudó y ya se agregó otra vez, los dos quedan en uno. De uno cuyo disco no está no se sabe, y se queda.
    pub(super) fn juegos_revisados(&mut self, cita: u64, v: &[(String, Sitio)]) {
        if self.revisando.take_if(|c| *c == cita).is_none() {
            return;
        }
        let no_estan = v.iter().filter(|(_, sitio)| *sitio != Sitio::Esta);
        let faltan = no_estan.map(|(id, _)| id.clone()).collect();
        if std::mem::replace(&mut self.faltan, faltan) != self.faltan {
            self.cambiaron_mis_juegos();
        }
        for (viejo, _) in v.iter().filter(|(_, sitio)| *sitio == Sitio::YaNo) {
            if let Some(nuevo) = self.a_donde_se_mudo(viejo, v) {
                self.poner_en_lugar_de(nuevo, std::slice::from_ref(viejo));
            }
        }
    }

    fn a_donde_se_mudo(&self, viejo: &str, v: &[(String, Sitio)]) -> Option<JuegoGuardado> {
        let puesto = self.sala.as_ref().and_then(|s| s.juego.as_ref());
        // Mientras corre, sigue siendo el de antes.
        if puesto.is_some_and(|j| j.mio.as_deref() == Some(viejo) && j.en_curso()) {
            return None;
        }
        let viejo = self.mi_juego(viejo)?;
        let esta = |g: &&JuegoGuardado| {
            let mismo = |(id, sitio): &(String, Sitio)| *id == g.juego.id && *sitio == Sitio::Esta;
            es_el_mismo(&g.juego, viejo) && v.iter().any(mismo)
        };
        let iguales = self.juegos.juegos.iter().filter(esta);
        iguales.max_by_key(|g| g.usado).cloned()
    }

    /// Se quiso abrir y no estaba.
    pub(super) fn se_perdio(&mut self, id: &str) {
        self.faltan.insert(id.into());
        self.revisando = None;
        self.revisar_juegos();
    }

    /// El de la sala, si es uno de los míos que no aparece. Con él abierto no hace falta saber dónde está.
    pub(super) fn el_que_falta(&self) -> Option<&Juego> {
        let puesto = self.sala.as_ref()?.juego.as_ref()?;
        let mio = self.mio_en_sala().filter(|_| !puesto.en_curso())?;
        self.faltan.contains(&mio.id).then_some(mio)
    }
}
