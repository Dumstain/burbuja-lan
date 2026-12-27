//! Con esta Burbuja abierta se abrió una más nueva, que espera: se pregunta si esta le deja el lugar.
use super::{Interfaz, hojas::Hoja, servicios::Copia};
use eframe::egui::Context;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Relevo {
    #[default]
    Nada,
    /// Espera a que se pueda preguntar.
    Llego,
    Preguntando,
    Contesto(bool),
}

impl Interfaz {
    /// Una copia más nueva espera a que esta le deje el lugar.
    pub fn llego_version_nueva(&mut self) {
        self.memoria.la_baje = self.novedad.la_abri();
        self.relevo = if self.ya_dijo_que_si() {
            Relevo::Contesto(true)
        } else {
            Relevo::Llego
        };
    }

    /// Si la persona quiere pasar a la nueva. Se dice una vez.
    pub fn contesto_version(&mut self) -> Option<bool> {
        let Relevo::Contesto(si) = self.relevo else {
            return None;
        };
        self.relevo = Relevo::Nada;
        Some(si)
    }

    /// Esta es la nueva y ya tomó el lugar: la copia del menú Inicio también se cambia, sin volver a preguntar.
    pub fn actualizar_copia(&mut self, ctx: &Context) {
        if self.copia == Copia::Vieja {
            self.instalarse(ctx);
        }
    }

    pub(super) fn preguntar_version(&mut self, ctx: &Context) {
        if self.relevo == Relevo::Llego && self.nacer.is_none() && self.puede_preguntar() {
            self.relevo = Relevo::Preguntando;
            self.abrir(ctx, Hoja::VersionNueva);
        }
    }

    /// Cerrar la pregunta de cualquier forma es decir que no.
    pub(super) fn cerrar_pregunta_de_version(&mut self) {
        if self.relevo == Relevo::Preguntando {
            self.relevo = Relevo::Contesto(false);
        }
    }
}
