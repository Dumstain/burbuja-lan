//! Las hojas que preguntan antes de hacer algo: la primera burbuja, un enlace de fuera, un acceso directo con
//! instrucciones, quitar a un amigo, quitar Burbuja, borrar lo mío.
use super::{Hoja, Memoria, PorAgregar, PorPreguntar};
use crate::{
    iconos::{self, Icono, TRAZO},
    interfaz::{
        identidad,
        mandados::Asunto,
        palabras,
        vista::{Pedido, Vista, colores, con_icono, fila, recuadro, texto},
    },
    letra::Peso,
    piezas::{Blanco, Gel, Interruptor, ajuste, entrada, parrafo},
    tema::letra,
};
use comun::{Id, api::Orden, enlace::Enlace};
use eframe::egui::{Align, Layout, Sense, Ui, vec2};

pub fn antes_de_empezar(ui: &mut Ui, v: &mut Vista) {
    let t = v.t;
    let permiso = t.aviso_permiso();
    let puntos = [
        (Icono::Persona, t.confianza_titulo, t.confianza_texto),
        (Icono::Escudo, permiso.0, permiso.1),
    ];
    for (i, (icono, titulo, dice)) in puntos.into_iter().enumerate() {
        entrada(ui, i, |ui| {
            let c = colores(ui);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.;
                let (caja, _) = ui.allocate_exact_size(vec2(30., 30.), Sense::hover());
                iconos::pintar(ui.painter(), icono, caja.center(), 30., TRAZO, c.agua);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.;
                    parrafo(ui, titulo, Peso::Media, letra::NOMBRE, c.tinta);
                    parrafo(ui, dice, Peso::Normal, letra::TEXTO, c.suave);
                });
            });
        });
        ui.add_space(14.);
    }
    entrada(ui, 2, |ui| {
        if ui.add(Gel::chico(t.entendido).activo(v.leida)).clicked() {
            v.pedir(Pedido::Entendido);
        }
    });
}

fn avisar_que_dejo(ui: &mut Ui, v: &Vista, a: Option<Id>) {
    if let Some(dice) = palabras::lo_que_dejo(v.e, a, v.t) {
        con_icono(ui, Icono::Puerta, dice, colores(ui).ojo);
    }
}

/// Ya estoy en una burbuja y pedí entrar a otra.
pub fn dejar_burbuja(ui: &mut Ui, v: &mut Vista, a: Option<&(Orden, Option<Id>)>) {
    let t = v.t;
    let Some((orden, de)) = a else { return };
    entrada(ui, 0, |ui| {
        let c = colores(ui);
        let amigo = v.e.amigos.iter().find(|a| Some(a.id) == *de);
        match amigo.map(|a| t.de_tu_amigo(&identidad::en_medio(v.e, a.id, t))) {
            Some(dice) => con_icono(ui, Icono::Persona, &dice, c.tinta),
            None => con_icono(ui, Icono::Atencion, t.no_es_de_tus_amigos, c.ojo),
        };
        avisar_que_dejo(ui, v, *de);
    });
    ui.add_space(10.);
    entrada(ui, 1, |ui| {
        fila(ui, |ui| {
            if ui.add(Gel::chico(t.entrar).activo(v.leida)).clicked() {
                v.pedir(Pedido::Cerrar);
                v.pedir(Pedido::ConConfianza(vec![orden.clone()]));
            }
            if ui.add(Blanco::nuevo(t.ahora_no)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
    });
}

/// Pedí salir de mi burbuja, que se cierra para todos.
pub fn cerrar_burbuja(ui: &mut Ui, v: &mut Vista) {
    let t = v.t;
    entrada(ui, 0, |ui| {
        let dice = palabras::se_quedan_sin_burbuja(v.e, t);
        con_icono(ui, Icono::Puerta, &dice, colores(ui).ojo);
    });
    ui.add_space(10.);
    entrada(ui, 1, |ui| {
        fila(ui, |ui| {
            let cierra = Gel::chico(t.cerrar_mi_burbuja).activo(v.leida);
            if ui.add(cierra).clicked() {
                v.mandar(Orden::Salir);
                v.pedir(Pedido::Cerrar);
            }
            if ui.add(Blanco::nuevo(t.quedarme)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
    });
}

/// Se abrió una Burbuja más nueva con esta abierta.
pub fn version_nueva(ui: &mut Ui, v: &mut Vista) {
    let t = v.t;
    entrada(ui, 0, |ui| {
        texto(ui, t.pasar_a_ella);
        avisar_que_dejo(ui, v, None);
    });
    ui.add_space(10.);
    entrada(ui, 1, |ui| {
        fila(ui, |ui| {
            if ui
                .add(Gel::chico(t.cerrar_y_pasar).activo(v.leida))
                .clicked()
            {
                v.pedir(Pedido::Relevar);
                v.pedir(Pedido::Cerrar);
            }
            if ui.add(Blanco::nuevo(t.ahora_no)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
    });
}

pub fn enlace_de_fuera(ui: &mut Ui, v: &mut Vista, enlace: Option<&PorPreguntar>) {
    let t = v.t;
    let Some(p) = enlace else { return };
    let burbuja = matches!(p.enlace, Enlace::Burbuja { .. });
    let (dice, si) = if burbuja {
        (t.enlace_burbuja_texto, t.entrar)
    } else {
        (t.enlace_amistad_texto, t.agregar)
    };
    entrada(ui, 0, |ui| {
        let c = colores(ui);
        let amigo = v.e.amigos.iter().find(|a| Some(a.id) == p.de);
        let suyo = p.de.and_then(|de| identidad::numero(v.e, de));
        let suyo = suyo.or_else(|| palabras::numero(p.numero.as_deref()?));
        match amigo {
            Some(a) => {
                let quien = identidad::en_medio(v.e, a.id, t);
                con_icono(ui, Icono::Persona, &t.de_tu_amigo(&quien), c.tinta);
                if let Some(n) = identidad::si_se_confunde(v.e, a.id) {
                    texto(ui, &n);
                }
            }
            None => {
                let quien = match &suyo {
                    Some(n) => t.de_un_desconocido(n),
                    None if p.calculando => t.de_un_desconocido("…"),
                    None => t.no_es_de_tus_amigos.into(),
                };
                con_icono(ui, Icono::Atencion, &quien, c.ojo);
            }
        }
        if burbuja {
            avisar_que_dejo(ui, v, p.de);
        }
        ui.add_space(2.);
        texto(ui, dice);
    });
    ui.add_space(10.);
    entrada(ui, 1, |ui| {
        fila(ui, |ui| {
            if ui.add(Gel::chico(si).activo(v.leida)).clicked() {
                let orden = Orden::AbrirEnlace(p.texto.clone());
                v.pedir(Pedido::Cerrar);
                if burbuja {
                    v.pedir(Pedido::ConConfianza(vec![orden]));
                } else {
                    v.mandar(orden);
                }
            }
            if ui.add(Blanco::nuevo(t.ahora_no)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
    });
}

/// Un acceso directo abre el juego con instrucciones que escribió alguien más: se enseñan tal cual antes de guardarlo.
pub fn atajo(ui: &mut Ui, v: &mut Vista, que: Option<&PorAgregar>) {
    let t = v.t;
    let Some(p) = que else { return };
    entrada(ui, 0, |ui| {
        texto(ui, t.atajo_texto);
        ui.add_space(4.);
        recuadro(ui, &p.linea);
    });
    ui.add_space(10.);
    entrada(ui, 1, |ui| {
        fila(ui, |ui| {
            if ui.add(Gel::chico(t.agregar).activo(v.leida)).clicked() {
                let orden = Orden::AgregarJuego {
                    programa: p.ruta.clone(),
                    nombre: None,
                    linea: Some(p.linea.clone()),
                };
                v.mandar_para(orden, Asunto::AgregarJuego(p.ruta.clone()));
                // Si era para contestar dónde está el juego de la sala, no hay más que ver.
                let sala = v.e.sala.as_ref().and_then(|s| s.juego.as_ref());
                v.pedir(if sala.is_some_and(|j| j.mio.is_none()) {
                    Pedido::Cerrar
                } else {
                    Pedido::Pasar(Hoja::Juegos)
                });
            }
            if ui.add(Blanco::nuevo(t.ahora_no)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
    });
}

pub fn quitar(ui: &mut Ui, v: &mut Vista, m: &mut Memoria) {
    let (t, perfil) = (v.t, &mut m.borrar_perfil);
    entrada(ui, 0, |ui| {
        let explica = match (v.servicios.se_puede_quitar(), *perfil) {
            (true, false) => t.quitar_explicado,
            (true, true) => t.quitar_con_perfil,
            (false, false) => t.quitar_lo_que_quedo,
            (false, true) => t.quitar_todo,
        };
        texto(ui, explica)
    });
    ui.add_space(6.);
    entrada(ui, 1, |ui| {
        ajuste(ui, t.borrar_tambien, None, |ui| {
            ui.add(Interruptor::nuevo(perfil, t.borrar_tambien))
        });
        if *perfil {
            con_icono(ui, Icono::Atencion, t.borrar_perfil_aviso, colores(ui).mal);
        }
        if m.pedira_permiso {
            con_icono(ui, Icono::Escudo, t.quitar_pide_permiso, colores(ui).suave);
        }
    });
    ui.add_space(8.);
    entrada(ui, 2, |ui| {
        if peligro_o_no(ui, v, t.quitar) {
            v.pedir(Pedido::Quitar { perfil: *perfil });
        }
    });
}

pub fn borrar_perfil(ui: &mut Ui, v: &mut Vista) {
    let t = v.t;
    entrada(ui, 0, |ui| {
        texto(ui, t.borrar_perfil_texto);
        ui.add_space(4.);
        con_icono(ui, Icono::Atencion, t.borrar_perfil_aviso, colores(ui).mal);
    });
    ui.add_space(8.);
    entrada(ui, 1, |ui| {
        if peligro_o_no(ui, v, t.borrar) {
            v.pedir(Pedido::BorrarPerfil);
        }
    });
}

/// Quitar a un amigo: su número se va con él, y sin su número no hay regreso.
pub fn quitar_amigo(ui: &mut Ui, v: &mut Vista, id: Id) {
    let t = v.t;
    entrada(ui, 0, |ui| {
        texto(ui, t.quitar_amigo_texto);
    });
    ui.add_space(8.);
    entrada(ui, 1, |ui| {
        if peligro_o_no(ui, v, t.quitar) {
            v.mandar(Orden::QuitarAmigo(id));
            v.pedir(Pedido::Cerrar);
        }
    });
}

/// Lo que no tiene vuelta atrás, en la otra orilla: «Quitar Burbuja» y «Borrar mi perfil», en «Tú», y «Quitar amigo» quedan
/// a la izquierda, y el que sigue tocando donde ya tocó no debe caer aquí. Mientras se cumple ya no contestan. Devuelve si
/// dijo que sí.
pub(super) fn peligro_o_no(ui: &mut Ui, v: &mut Vista, dice: &str) -> bool {
    let listo = !v.quitando;
    ui.horizontal(|ui| {
        if ui.add(Blanco::nuevo(v.t.ahora_no).activo(listo)).clicked() {
            v.pedir(Pedido::Cerrar);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let peligro = Blanco::nuevo(dice).peligro().icono(Icono::Basura);
            ui.add(peligro.activo(listo && v.leida)).clicked()
        })
        .inner
    })
    .inner
}
