//! Un servidor encendido, sea de la cápsula o de la persona, visto desde el motor.
use crate::{Persona, texto::invisible};
use comun::api::EstadoServidor;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
};

/// Renglones que se guardan de lo que dice el servidor.
const TOPE_RENGLONES: usize = 200;
const TOPE_RENGLON: usize = 500;

/// Por qué se apagó un servidor sin que nadie lo pidiera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    /// Una función usó dos segundos de procesador o no contestó a tiempo, no terminó de arrancar, o entre todas no soltaban el procesador.
    Lento,
    /// Pasó el tope de memoria que pide la cápsula.
    Memoria,
    /// El guion tiene un error y no se pudo cargar. El detalle está en el registro.
    Guion,
    /// Se cerró solo.
    Cayo,
}

/// Al soltarlo se apaga, con todo lo que haya abierto.
pub struct Marcha {
    pub(crate) estado: watch::Receiver<EstadoServidor>,
    pub(crate) diario: Arc<Diario>,
    /// Al cerrarse este canal, la tarea que lo cuida lo apaga y termina.
    pub(crate) gente: Option<mpsc::UnboundedSender<Vec<Persona>>>,
    pub(crate) tarea: Option<JoinHandle<()>>,
}

impl Marcha {
    pub fn estado(&self) -> EstadoServidor {
        *self.estado.borrow()
    }

    /// Espera a que cambie. `Cayo` es el último: ya no se vuelve a encender solo.
    pub async fn cambio(&mut self) -> EstadoServidor {
        if self.estado.changed().await.is_err() {
            return EstadoServidor::Cayo;
        }
        *self.estado.borrow_and_update()
    }

    /// Lo último que dijo, en orden. Para la ventana de la cápsula, no para los registros de Burbuja: es texto ajeno.
    pub fn registro(&self) -> Vec<String> {
        self.diario.leer().renglones.iter().cloned().collect()
    }

    /// Lo nuevo desde la última vez. `visto` empieza en 0 y se actualiza solo.
    pub fn registro_desde(&self, visto: &mut u64) -> Vec<String> {
        let hojas = self.diario.leer();
        let nuevos = usize::try_from(hojas.escritos.saturating_sub(*visto))
            .unwrap_or(usize::MAX)
            .min(hojas.renglones.len());
        *visto = hojas.escritos;
        hojas
            .renglones
            .iter()
            .skip(hojas.renglones.len() - nuevos)
            .cloned()
            .collect()
    }

    /// Lo último que salió mal, aunque ya se haya vuelto a encender.
    pub fn motivo(&self) -> Option<Motivo> {
        self.diario.leer().motivo
    }

    /// Avisa al servidor quién está en la sala, incluida la persona de esta PC. Un programa propio no se entera.
    pub fn poner_gente(&self, gente: Vec<Persona>) {
        if let Some(g) = &self.gente {
            let _ = g.send(gente);
        }
    }

    /// Lo apaga y espera a que haya soltado sus puertos. Devuelve cómo estaba cuando llegó la orden.
    pub async fn apagar(mut self) -> EstadoServidor {
        self.gente = None;
        if let Some(t) = self.tarea.take() {
            let _ = t.await;
        }
        self.estado()
    }
}

#[derive(Default)]
pub(crate) struct Diario(Mutex<Hojas>);
#[derive(Default)]
pub(crate) struct Hojas {
    renglones: VecDeque<String>,
    /// Cuántos van en total, aunque los viejos ya se hayan tirado.
    escritos: u64,
    motivo: Option<Motivo>,
}
impl Diario {
    fn leer(&self) -> MutexGuard<'_, Hojas> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Anota un texto ajeno: con el largo acotado y sin nada que no se vea, que lo haría parecer otra cosa.
    pub fn anotar(&self, texto: &str) {
        let mut hojas = self.leer();
        let limpiar = |r: &str| -> String {
            r.chars()
                .take(TOPE_RENGLON)
                .map(|c| if invisible(c) { ' ' } else { c })
                .collect()
        };
        let renglones = texto.lines().map(limpiar);
        for renglon in renglones.filter(|r| !r.trim().is_empty()).take(20) {
            if hojas.renglones.len() == TOPE_RENGLONES {
                hojas.renglones.pop_front();
            }
            hojas.renglones.push_back(renglon.trim_end().into());
            hojas.escritos += 1;
        }
    }
    pub fn poner_motivo(&self, m: Motivo) {
        self.leer().motivo = Some(m);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_registro_no_puede_fingir() {
        let d = Diario::default();
        d.anotar("\u{202e}abierta tseá\u{200b} al\u{1b}[31m sala\u{2066}\r\n¡Ñandú 👨\u{200d}👩! \n\u{200b}\n");
        assert_eq!(
            Vec::from(d.leer().renglones.clone()),
            [" abierta tseá  al [31m sala", "¡Ñandú 👨\u{200d}👩!"]
        );
        // Todos los renglones de más se cuentan, pero solo se guardan los últimos.
        (0..30).for_each(|i| d.anotar(&format!("{i}\n").repeat(9)));
        let hojas = d.leer();
        assert_eq!((hojas.renglones.len(), hojas.escritos), (200, 272));
    }
}
