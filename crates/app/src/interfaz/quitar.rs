//! Quitar Burbuja de esta PC: primero el permiso del sistema, sin congelar la ventana, y al terminar se cierra.
use super::{Hoja, Interfaz, mandados::Asunto, servicios::AlCerrar};
use comun::api::Orden;
use eframe::egui::{Context, ViewportCommand};
use std::sync::mpsc::{Receiver, TryRecvError};

/// Lo que tarda en soltarse la tarjeta de una burbuja que se acaba de cerrar: en uso no se puede quitar.
const SUELTA: f64 = 2.;

#[derive(Default)]
pub(super) struct Quitando {
    /// Se está mirando si habrá que dar permiso.
    permiso: Option<Receiver<bool>>,
    paso: Paso,
}

#[derive(Default)]
enum Paso {
    #[default]
    Nada,
    /// Sin burbuja abierta desde ese momento; mientras haya una, nada.
    Suelta(Option<f64>),
    /// El sistema está preguntando.
    Pregunta(Receiver<()>),
}

impl Quitando {
    pub fn ocupado(&self) -> bool {
        !matches!(self.paso, Paso::Nada)
    }
}

impl Interfaz {
    /// Lo pidieron desde Aplicaciones instaladas. Se quita solo si aquí dice que sí.
    pub fn preguntar_si_se_quita(&mut self) {
        self.por_quitarse = true;
    }

    /// También en el nacimiento: se puede quitar sin haber puesto nunca un nombre.
    pub(super) fn preguntar_quitar(&mut self, ctx: &Context) {
        if self.por_quitarse && self.puede_preguntar() {
            self.por_quitarse = false;
            self.abrir(ctx, Hoja::Quitar);
        }
    }

    /// Lo que no necesita permiso queda dicho desde ahora: se quita aunque la persona cierre la ventana antes de contestar.
    pub(super) fn quitarse(&mut self, perfil: bool) {
        self.servicios.al_cerrar(AlCerrar::Quitar { perfil });
        self.quitando.paso = if self.motor.estado().sala.is_some() {
            self.mandar(Orden::Salir, Asunto::Nada);
            Paso::Suelta(None)
        } else {
            Paso::Pregunta(self.servicios.quitar_con_permiso())
        };
    }

    pub(super) fn atender_quitar(&mut self, ctx: &Context, ahora: f64) {
        // Desde «Tú»: sin copia instalada, de esto depende que haya algo que quitar.
        if matches!(self.hojas.cual(), Some(Hoja::Tu | Hoja::Quitar)) {
            let servicios = &self.servicios;
            let canal = &mut self.quitando.permiso;
            let canal = canal.get_or_insert_with(|| servicios.pedira_permiso());
            if let Ok(si) = canal.try_recv() {
                self.memoria.pedira_permiso = si;
            }
        } else {
            self.quitando.permiso = None;
            self.memoria.pedira_permiso = false;
        }
        match &mut self.quitando.paso {
            Paso::Suelta(desde) if self.visto.sala.is_none() => {
                let falta = *desde.get_or_insert(ahora) + SUELTA - ahora;
                if falta > 0. {
                    ctx.request_repaint_after_secs(falta as f32);
                } else {
                    self.quitando.paso = Paso::Pregunta(self.servicios.quitar_con_permiso());
                }
            }
            Paso::Pregunta(canal) if canal.try_recv() != Err(TryRecvError::Empty) => {
                self.quitando.paso = Paso::Nada;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => {}
        }
    }
}
