//! Agregar a un amigo: mi número para dictarlo, y un campo para el suyo.
use crate::{
    iconos::Icono,
    interfaz::{
        mandados::Asunto,
        palabras,
        vista::{Pedido, Vista, apartado, colores, copiar, fila},
    },
    letra::Peso,
    piezas::{Campo, Gel, Redondo, Renglon, entrada, lista_con_respiro, numero, parrafo, que_baja},
    tema::letra,
};
use comun::{
    api::{Orden, PasoEnviada},
    enlace::Enlace,
};
use eframe::egui::{Align, Id, Key, Ui};

#[derive(Default)]
pub struct Memo {
    pub texto: String,
    /// Por qué no sirvió lo último que escribió.
    pub queja: Option<String>,
    /// Cuántas solicitudes había en el cuadro anterior de esta hoja, y la clave de la más nueva.
    pub habia: Option<(usize, Option<String>)>,
}

pub fn hoja(ui: &mut Ui, v: &mut Vista, m: &mut Memo) {
    let (t, c) = (v.t, colores(ui));
    // En la ventana más baja se aprieta: si hay más de una enviada, la segunda se tiene que asomar.
    let baja = que_baja(ui.ctx().viewport_rect());
    let junto = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = junto * (1. - 0.6 * baja);
    entrada(ui, 0, |ui| {
        apartado(ui, t.tu_numero);
        numero(ui, &v.e.yo.numero);
    });
    entrada(ui, 1, |ui| {
        fila(ui, |ui| {
            copiar(ui, t.copiar_numero, Icono::Copiar, &v.e.yo.numero, false);
            let mensaje = t.agregame(&v.e.yo.enlace);
            copiar(ui, t.copiar_enlace, Icono::Enlace, &mensaje, false);
        })
    });
    ui.add_space(14. - 10. * baja);
    entrada(ui, 2, |ui| {
        apartado(ui, t.su_numero_o_enlace);
        let ocupado = v.mandados.esperan(&Asunto::Agregar);
        let mut manda = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.;
            let campo = Campo::nuevo(&mut m.texto, t.su_numero_o_enlace, "")
                .talla(letra::NOMBRE)
                .tope(2048)
                .id(Id::unique("agregar-campo"))
                .ancho(ui.available_width() - 146.);
            let r = ui.add(campo);
            if r.changed() {
                m.queja = None;
            }
            let entro = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let puede = !m.texto.trim().is_empty() && !ocupado;
            let gel = Gel::chico(t.agregar)
                .alto(56.)
                .ancho(134., 134.)
                .activo(puede);
            manda = (ui.add(gel).clicked() || entro) && puede;
        });
        if manda {
            let orden = Orden::AbrirEnlace(m.texto.trim().to_owned());
            if let Ok(Enlace::Burbuja { de, .. }) = Enlace::leer(&m.texto) {
                m.texto.clear();
                v.pedir(Pedido::EntrarA {
                    orden,
                    de: Some(de),
                });
            } else {
                v.mandar_para(orden, Asunto::Agregar);
            }
        }
        if let Some(q) = &m.queja {
            parrafo(ui, q, Peso::Normal, letra::DETALLE, c.mal);
        }
    });
    let hay = v.e.enviadas.len();
    let nueva = v.e.enviadas.last().map(|e| &e.clave);
    let llego = (m.habia.as_ref()).is_some_and(|(habia, n)| *habia <= hay && n.as_ref() != nueva);
    m.habia = Some((hay, nueva.cloned()));
    if hay == 0 {
        return;
    }
    ui.add_space(4.);
    ui.spacing_mut().item_spacing.y = junto;
    let claves = v.e.enviadas.iter().map(|e| &e.clave);
    lista_con_respiro(ui, Id::unique("enviadas"), claves, |ui| {
        // La que se acaba de mandar es la que se quiere ver.
        for (i, e) in v.e.enviadas.iter().rev().enumerate() {
            entrada(ui, 3 + i, |ui| {
                let color = match e.paso {
                    PasoEnviada::NoEncontrada | PasoEnviada::Estorbada => c.ojo,
                    PasoEnviada::Entregada => c.bien,
                    _ => c.suave,
                };
                let paso = t.paso_enviada(e.paso);
                let numero = palabras::numero(&e.clave);
                // La que salió de un enlace no trae número, y sus primeras letras no distinguen a nadie: no se enseñan.
                let renglon = match &numero {
                    Some(n) => Renglon::icono(Icono::Persona, n).detalle_de(paso, color),
                    None => Renglon::icono(Icono::Enlace, paso),
                };
                let r = renglon.con(ui, |ui| {
                    if ui.add(Redondo::nuevo(t.quitar, Icono::Cerrar)).clicked() {
                        v.mandar(Orden::CancelarEnviada(e.clave.clone()));
                    }
                });
                if llego && i == 0 {
                    r.scroll_to_me(Some(Align::Center));
                }
            });
        }
    });
}
