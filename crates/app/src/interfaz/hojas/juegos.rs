//! Mis juegos, como una repisa de portadas, y la pestaña de cápsulas.
use super::{Hoja, Memoria, capsulas};
use crate::{
    iconos::Icono,
    interfaz::{
        horizonte::{Tono, tonos},
        mandados::Asunto,
        portada::{self, ficha},
        vista::{ParaQue, Pedido, Vista, colores, fila, texto},
    },
    letra::Peso,
    piezas::{Blanco, Campo, Gel, Opciones, entrada, parrafo},
    tema::letra,
};
use comun::api::{Estado, Juego, Orden, Origen};
use eframe::egui::{Align, Id, Key, Layout, Modifiers, Rect, Ui, pos2, vec2};
use std::collections::HashMap;

#[derive(Default)]
pub struct Memo {
    pestana: usize,
    pub buscar: String,
    /// El juego que se está viendo solo.
    pub elegido: Option<String>,
    /// Ya se buscaron los instalados desde que abrió Burbuja.
    buscados: bool,
}
impl Memo {
    pub fn en_capsulas(&mut self, si: bool) {
        self.pestana = si as usize;
    }
}

const COLUMNAS: usize = 4;
const AIRE: f32 = 16.;
/// Con menos juegos que estos se encuentran con la vista.
const CON_BUSCADOR: usize = 9;

pub fn hoja(ui: &mut Ui, v: &mut Vista, memoria: &mut Memoria) {
    let t = v.t;
    let m = &mut memoria.juegos;
    if !m.buscados {
        m.buscados = true;
        v.mandar_para(Orden::BuscarJuegos, Asunto::BuscarJuegos);
    }
    entrada(ui, 0, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(48.);
            ui.add(
                Opciones::nuevas(&mut m.pestana, &[t.tus_juegos, t.capsulas])
                    .id(Id::unique("pestana-juegos")),
            );
            let derecha = Layout::right_to_left(Align::Center);
            ui.with_layout(derecha, |ui| {
                let (dice, que) = if m.pestana == 0 {
                    (t.agregar_juego, ParaQue::Juego)
                } else {
                    (t.instalar_capsula, ParaQue::Capsula)
                };
                if ui.add(Blanco::nuevo(dice).icono(Icono::Mas)).clicked() {
                    v.pedir(Pedido::Elegir(que));
                }
            });
        });
    });
    ui.add_space(8.);
    if m.pestana == 1 {
        return capsulas::lista_de(ui, v, &mut memoria.por_quitar);
    }
    if v.e.juegos.is_empty() {
        entrada(ui, 1, |ui| {
            if v.mandados.esperan(&Asunto::BuscarJuegos) {
                // Todavía no se sabe si hay: decir que no encontró sería mentira.
                texto(ui, "…");
            } else {
                texto(ui, t.sin_juegos);
            }
        });
        return;
    }
    if v.e.juegos.len() > CON_BUSCADOR {
        entrada(ui, 1, |ui| {
            let campo = Campo::nuevo(&mut m.buscar, t.buscar, t.buscar);
            ui.add(campo.talla(letra::NOMBRE).tope(60));
        });
        ui.add_space(4.);
    } else {
        m.buscar.clear();
    }
    let mut juegos = en_orden(v.e);
    let busca = llano(m.buscar.trim());
    juegos.retain(|j| llano(&j.nombre).contains(&busca));
    if let Some(j) = repisa(ui, v, &juegos) {
        match &v.e.sala {
            Some(s) if s.soy_anfitrion || s.juego.is_some() => {
                v.mandar(Orden::ElegirJuego(j.id.clone()));
                v.pedir(Pedido::Cerrar);
            }
            _ => {
                m.elegido = Some(j.id.clone());
                v.pedir(Pedido::Pasar(Hoja::UnJuego));
            }
        }
    }
}

/// Lo último que se jugó, primero; lo demás, por nombre.
fn en_orden(e: &Estado) -> Vec<&Juego> {
    let mut juegos: Vec<&Juego> = e.juegos.iter().collect();
    juegos.sort_by(|a, b| {
        (b.usado.cmp(&a.usado)).then_with(|| llano(&a.nombre).cmp(&llano(&b.nombre)))
    });
    juegos
}

/// El tono de cada juego, por su identificador. Se reparten entre todos y por nombre: ni buscar ni jugar los cambia.
fn tonos_de(e: &Estado) -> HashMap<&str, Tono> {
    let mut juegos: Vec<&Juego> = e.juegos.iter().collect();
    juegos.sort_by_cached_key(|j| (llano(&j.nombre), &j.id));
    let tonos = tonos(juegos.iter().map(|j| j.nombre.as_str()));
    juegos.iter().map(|j| j.id.as_str()).zip(tonos).collect()
}

/// La repisa. Las flechas pasan de una portada a la vecina. Devuelve la que se tocó.
fn repisa<'a>(ui: &mut Ui, v: &mut Vista, juegos: &[&'a Juego]) -> Option<&'a Juego> {
    let ancho = (ui.available_width() - AIRE * (COLUMNAS - 1) as f32) / COLUMNAS as f32;
    let medida = vec2(ancho, portada::alto(ancho));
    let id = |i: usize| Id::unique(("portada", juegos.get(i).map(|j| &j.id)));
    let tonos = tonos_de(v.e);
    let mut tocado = None;
    let mut pasa = None;
    for (n, renglon) in juegos.chunks(COLUMNAS).enumerate() {
        entrada(ui, 2 + n, |ui| {
            let (caja, _) = ui.allocate_exact_size(
                vec2(ui.available_width(), medida.y),
                eframe::egui::Sense::hover(),
            );
            for (k, j) in renglon.iter().enumerate() {
                let i = n * COLUMNAS + k;
                let x = caja.left() + (ancho + AIRE) * k as f32;
                let donde = Rect::from_min_size(pos2(x, caja.top()), medida);
                let imagen = j.imagen.as_deref().and_then(|r| v.caras.portada(r));
                let tono = tonos.get(j.id.as_str()).copied();
                let tono = tono.unwrap_or(Tono::de(&j.nombre));
                let con_capsula = j.capsula.is_some();
                let r = ficha(ui, donde, id(i), &j.nombre, (imagen, tono), con_capsula);
                if r.clicked() {
                    tocado = Some(*j);
                }
                if r.has_focus() {
                    pasa = flecha(ui, r.id, i, juegos.len());
                }
            }
        });
    }
    if let Some(i) = pasa {
        ui.memory_mut(|m| m.request_focus(id(i)));
    }
    tocado
}

/// A qué ficha lleva la flecha que se apretó con la ficha `i` enfocada.
fn flecha(ui: &Ui, id: Id, i: usize, cuantas: usize) -> Option<usize> {
    ui.memory_mut(|m| {
        let flechas = eframe::egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        m.set_focus_lock_filter(id, flechas);
    });
    let va = |k| ui.input_mut(|x| x.consume_key(Modifiers::NONE, k));
    let a = [
        (Key::ArrowRight, 1),
        (Key::ArrowLeft, -1),
        (Key::ArrowDown, COLUMNAS as i64),
        (Key::ArrowUp, -(COLUMNAS as i64)),
    ]
    .into_iter()
    .find(|(k, _)| va(*k))
    .map(|(_, d)| i as i64 + d)?;
    usize::try_from(a).ok().filter(|a| *a < cuantas)
}

/// Un juego solo, fuera de una sala: abrir mi burbuja con él, o quitarlo de la lista.
pub fn uno(ui: &mut Ui, v: &mut Vista, elegido: Option<&str>) {
    let (t, c) = (v.t, colores(ui));
    let Some(j) = (v.e.juegos.iter()).find(|j| Some(j.id.as_str()) == elegido) else {
        return v.pedir(Pedido::Pasar(Hoja::Juegos));
    };
    // Con el mismo color que en la repisa.
    let tono = tonos_de(v.e).get(j.id.as_str()).copied();
    let tono = tono.unwrap_or(Tono::de(&j.nombre));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 24.;
        const ANCHO: f32 = 132.;
        let medida = vec2(ANCHO, portada::alto_imagen(ANCHO));
        let (caja, _) = ui.allocate_exact_size(medida, eframe::egui::Sense::hover());
        let imagen = j.imagen.as_deref().and_then(|r| v.caras.portada(r));
        portada::pintar(ui, caja, &j.nombre, imagen, tono, 0.);
        ui.vertical(|ui| {
            ui.add_space(medida.y / 2. - 56.);
            let origen = match j.origen {
                Origen::Steam => Some("Steam"),
                Origen::Epic => Some("Epic Games"),
                Origen::Mano => None,
            };
            if let Some(o) = origen {
                parrafo(ui, o, Peso::Normal, letra::TEXTO, c.suave);
            }
            ui.add_space(8.);
            fila(ui, |ui| {
                if ui.add(Gel::chico(t.abrir_burbuja)).clicked() {
                    let elegir = Orden::ElegirJuego(j.id.clone());
                    v.pedir(Pedido::ConConfianza(vec![Orden::AbrirSala, elegir]));
                    v.pedir(Pedido::Cerrar);
                }
                // Los de las tiendas volverían a aparecer en la siguiente búsqueda.
                let quitar = Blanco::nuevo(t.quitar).peligro();
                if j.origen == Origen::Mano && ui.add(quitar).clicked() {
                    v.mandar(Orden::OlvidarJuego(j.id.clone()));
                    v.pedir(Pedido::Pasar(Hoja::Juegos));
                }
            });
        });
    });
}

/// Minúsculas y sin acentos, para buscar y ordenar.
fn llano(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'ō' => 'o',
            'ú' | 'ù' | 'ü' | 'û' | 'ū' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn se_busca_sin_acentos_ni_mayusculas() {
        assert!(super::llano("Ōkami: Édition Ñandú").contains("okami: edition nandu"));
    }
}
