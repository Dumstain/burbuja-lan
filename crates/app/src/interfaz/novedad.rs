//! Se publicó una Burbuja más nueva: avisar, bajarla y dejarle el lugar. Nada de eso pasa sin que la persona lo toque.
use super::{
    Interfaz,
    escenario::adentro,
    servicios::{Avance, Servicios},
};
use crate::{iconos::Icono, piezas::Oferta};
use eframe::egui::{Context, OpenUrl};
use std::sync::mpsc::{Receiver, TryRecvError};
use textos::{Frases, Lengua};

/// Cuánto se espera después de abrir: lo primero es que la persona pueda usarla.
const PRIMERA: f64 = 20.;
/// Cada cuánto se busca otra vez. Que solo se le pregunte a GitHub una vez al día lo cuidan los servicios.
const VUELTA: f64 = 3600.;

#[derive(Default)]
pub(super) struct Novedad {
    paso: Paso,
    /// Cuándo toca buscar.
    proxima: Option<f64>,
    /// El interruptor estaba encendido.
    avisaba: bool,
}

#[derive(Default)]
enum Paso {
    #[default]
    Nada,
    Buscando(Receiver<()>),
    Hay,
    Bajando(Receiver<Avance>, u8),
    /// Falta abrirla, en cuanto la persona no esté en otra cosa.
    Lista,
    /// Ya se abrió, y viene a pedir el lugar.
    Abriendo(Receiver<()>),
    Fallo,
}

impl Novedad {
    /// Si hay algo que decir.
    pub fn hay(&self) -> bool {
        !matches!(self.paso, Paso::Nada | Paso::Buscando(_))
    }
    pub fn la_abri(&self) -> bool {
        matches!(self.paso, Paso::Abriendo(_))
    }

    pub fn oferta(&self, t: &Frases) -> Oferta {
        let (icono, texto, boton) = match &self.paso {
            // De cinco en cinco: así se alcanza a leer, y un lector de pantalla no lo canta entero.
            Paso::Bajando(_, va) => (Icono::Girar, t.bajando(u32::from(va - va % 5)), None),
            Paso::Lista | Paso::Abriendo(_) => (Icono::Girar, t.abriendo_la_nueva.into(), None),
            Paso::Fallo => (
                Icono::Atencion,
                t.no_se_actualizo.into(),
                Some(t.abrir_la_pagina),
            ),
            _ => (Icono::Bajar, t.hay_version.into(), Some(t.actualizar)),
        };
        Oferta {
            icono,
            texto,
            boton: boton.map(str::to_owned),
            cerrar: t.cerrar,
        }
    }

    fn buscar(&mut self, servicios: &dyn Servicios, avisa: bool, ahora: f64) {
        // Recién encendido: no espera a la siguiente vuelta.
        if avisa && !self.avisaba {
            self.proxima = None;
        }
        self.avisaba = avisa;
        let proxima = *self.proxima.get_or_insert(ahora + PRIMERA);
        if ahora >= proxima && matches!(self.paso, Paso::Nada) {
            self.proxima = Some(ahora + VUELTA);
            self.paso = Paso::Buscando(servicios.buscar_version(avisa));
        }
    }

    /// Lo que contestaron los servicios.
    fn atender(&mut self) {
        loop {
            self.paso = match &mut self.paso {
                Paso::Buscando(canal) => match canal.try_recv() {
                    Ok(()) => Paso::Hay,
                    Err(TryRecvError::Disconnected) => Paso::Nada,
                    Err(TryRecvError::Empty) => return,
                },
                Paso::Bajando(canal, va) => match canal.try_recv() {
                    Ok(Avance::Va(n)) => {
                        *va = n;
                        continue;
                    }
                    Ok(Avance::Lista) => Paso::Lista,
                    Err(TryRecvError::Disconnected) => Paso::Fallo,
                    Err(TryRecvError::Empty) => return,
                },
                Paso::Abriendo(canal) => match canal.try_recv() {
                    Err(TryRecvError::Empty) => return,
                    _ => Paso::Fallo,
                },
                _ => return,
            };
        }
    }
}

impl Interfaz {
    pub(super) fn atender_novedad(&mut self, ahora: f64) {
        let avisa = self.visto.ajustes.avisar_versiones;
        // Lo que ya pidió bajar, sigue.
        if !avisa && matches!(self.novedad.paso, Paso::Buscando(_) | Paso::Hay) {
            self.novedad.paso = Paso::Nada;
        }
        if self.nacer.is_none() {
            self.novedad.buscar(&*self.servicios, avisa, ahora);
        }
        self.novedad.atender();
        if matches!(self.novedad.paso, Paso::Lista) && self.puede_irse() {
            self.novedad.paso = Paso::Abriendo(self.servicios.abrir_version());
        }
    }

    /// No está a media cosa: abrir la nueva cierra esta, o pregunta encima de todo.
    fn puede_irse(&self) -> bool {
        let sala = self.visto.sala.as_ref();
        !self.estorba()
            && !self.jugando()
            && !self.quitando.ocupado()
            && self.mandados.vacio()
            && sala.is_none_or(adentro)
    }

    /// La que llegó es la que la persona pidió al tocar «Actualizar». Con una burbuja abierta, o un enlace sin contestar, se
    /// pregunta: se perderían.
    pub(super) fn ya_dijo_que_si(&mut self) -> bool {
        let mia = self.novedad.la_abri();
        if mia {
            self.novedad.paso = Paso::Nada;
            let contesto = self.enlace.is_none() && self.puede_preguntar();
            if contesto && self.motor.estado().sala.is_none() {
                return true;
            }
            // Si dice que no, ya la oyó por hoy.
            self.servicios.dejar_version();
        }
        false
    }

    pub(super) fn contesto_novedad(&mut self, ctx: &Context, si: bool) {
        let paso = std::mem::take(&mut self.novedad.paso);
        if si {
            if matches!(paso, Paso::Hay)
                && let Some(canal) = self.servicios.bajar_version()
            {
                self.novedad.paso = Paso::Bajando(canal, 0);
                return;
            }
            let ingles = self.frases().lengua == Lengua::En;
            let pagina = format!(
                "{}{}/#descargar",
                comun::enlace::PAGINA,
                if ingles { "/en" } else { "" }
            );
            ctx.open_url(OpenUrl::new_tab(pagina));
        }
        self.servicios.dejar_version();
    }
}
