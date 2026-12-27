//! Invitar a mi burbuja: a quien está despierto, con un toque; a quien sea, con el enlace.
use crate::{
    iconos::Icono,
    interfaz::{
        escenario::detalle,
        identidad,
        vista::{Vista, copiar, fila, hecho, se_hizo, texto},
    },
    piezas::{Blanco, Renglon, entrada, lista},
};
use comun::api::{Orden, Presencia};
use eframe::egui::{Id, Ui};

/// `viejo`: el enlace que se pidió cambiar, mientras no llega el nuevo.
pub fn hoja(ui: &mut Ui, v: &mut Vista, viejo: &mut Option<String>) {
    let t = v.t;
    let Some(s) = &v.e.sala else { return };
    let mut n = 0;
    lista(ui, |ui| {
        for a in &v.e.amigos {
            if a.presencia == Presencia::Dormido || s.gente.iter().any(|m| m.id == a.id) {
                continue;
            }
            let (cara, suyo) = (
                v.cara(&a.foto),
                identidad::si_se_confunde(v.e, a.id).or_else(|| detalle(a, t)),
            );
            entrada(ui, n, |ui| {
                let nombre = identidad::llamar(v.e, a.id, t);
                let mut r = Renglon::persona(cara, &nombre);
                if let Some(d) = &suyo {
                    r = r.detalle(d);
                }
                r.con(ui, |ui| {
                    let ya = s.invitados.contains(&a.id);
                    let dice = if ya { t.invitado } else { t.invitar };
                    if ui.add(Blanco::nuevo(dice).activo(!ya)).clicked() {
                        v.mandar(Orden::Invitar(a.id));
                    }
                });
            });
            n += 1;
        }
    });
    if n == 0 {
        texto(ui, t.nadie_abierto);
    }
    ui.add_space(8.);
    entrada(ui, n, |ui| {
        // Mientras no haya enlace no hay nada que copiar.
        let mensaje = s.enlace.as_ref().map(|e| t.ven_a_mi_burbuja(e));
        let mensaje = mensaje.unwrap_or_default();
        fila(ui, |ui| {
            copiar(ui, t.copiar_invitacion, Icono::Enlace, &mensaje, true);
            cambiar(ui, v, viejo, s.enlace.as_deref());
        });
        texto(ui, t.enlace_explicado);
    });
}

/// La palomita sale cuando el enlace de verdad ya es otro: el que se copie después es el nuevo.
fn cambiar(ui: &mut Ui, v: &mut Vista, viejo: &mut Option<String>, enlace: Option<&str>) {
    let id = Id::unique("cambiar-enlace");
    if enlace.is_some() && viejo.as_deref().is_some_and(|x| Some(x) != enlace) {
        *viejo = None;
        hecho(ui.ctx(), id);
    }
    let icono = if se_hizo(ui.ctx(), id) {
        Icono::Palomita
    } else {
        Icono::Girar
    };
    let boton = Blanco::nuevo(v.t.cambiar_enlace).icono(icono).id(id);
    if ui.add(boton.activo(enlace.is_some())).clicked() {
        *viejo = enlace.map(str::to_owned);
        v.mandar(Orden::RenovarEnlace);
    }
}
