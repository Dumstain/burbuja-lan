//! Mis juegos, como una repisa de portadas, y a su lado la pestaña de las cápsulas.
use super::{
    Hoja, Memoria,
    capsulas::{self, Marca, con_vaho},
    de_cerca,
};
use crate::{
    iconos::Icono,
    interfaz::{
        horizonte::{Tono, tonos},
        mandados::Asunto,
        portada::{self, Ficha, ficha},
        vista::{ParaQue, Pedido, Vista, colores, con_icono, fila, texto},
    },
    letra::Peso,
    piezas::{
        Blanco, Campo, Gel, Opciones, Pagina, Parte, a_la_medida, cambiantes, capsula, enfocar,
        entrada, medido, parrafo, renglon_de, ya_paso,
    },
    tema::{Colores, letra},
};
use comun::api::{Estado, Juego, Orden, Origen};
use eframe::egui::{
    Align, Id, Key, Layout, Modifiers, Rect, Sense, Ui, UiBuilder, accesskit, pos2, vec2,
};
use std::{collections::HashMap, path::MAIN_SEPARATOR_STR};
use textos::Frases;

#[derive(Default)]
pub struct Memo {
    pestana: usize,
    pub buscar: String,
    /// El juego que se está viendo solo.
    pub elegido: Option<String>,
    /// Ya se buscaron los instalados desde que abrió Burbuja.
    buscados: bool,
    /// Cuándo se pidió mirar si siguen en su sitio.
    mirados: f64,
}
impl Memo {
    pub fn en_capsulas(&mut self, si: bool) {
        self.pestana = si as usize;
        self.buscar.clear();
    }
    pub fn viendo_capsulas(&self) -> bool {
        self.pestana == 1
    }
}

const COLUMNAS: usize = 4;
const AIRE: f32 = 16.;
/// Hasta tantos se encuentran con la vista.
pub(super) const CON_BUSCADOR: usize = 9;
/// Con uno que no se encuentra, cada cuánto se vuelve a mirar: puede estar en un disco que alguien va a conectar.
const OTRA_MIRADA: f64 = 3.;

fn con_buscador(v: &Vista, m: &Memo) -> bool {
    let cuantos = if m.viendo_capsulas() {
        capsulas::mias(v).len()
    } else {
        v.e.juegos.len()
    };
    cuantos > CON_BUSCADOR
}

/// Lo que esta hoja pide de más: su propio renglón de arriba y, con una sola cápsula, los botones de ella.
pub fn pagina(v: &Vista, m: &Memo) -> Pagina {
    let sola = capsulas::sola(v).filter(|_| m.viendo_capsulas());
    let buscador = con_buscador(v, m);
    Pagina {
        // Lo que se desplaza pasa por debajo del botón, que llega a 66.
        cabeza: Some(if buscador { 138. } else { 70. }),
        pie: sola.and_then(|c| de_cerca::alto_del_pie(v, c)),
        entera: buscador,
        ..Pagina::default()
    }
}

pub fn hoja(ui: &mut Ui, parte: Parte, v: &mut Vista, m: &mut Memoria) {
    match parte {
        Parte::Cabeza => cabeza(ui, v, m),
        Parte::Cuerpo if m.juegos.viendo_capsulas() => capsulas::cuerpo(ui, v, m),
        Parte::Cuerpo => mis_juegos(ui, v, &mut m.juegos),
        Parte::Pie { .. } => {
            if let Some(c) = capsulas::sola(v) {
                de_cerca::pie(ui, v, c);
            }
        }
    }
}

/// Las dos pestañas, lo que se agrega en cada una y, si hay muchos, dónde buscar.
fn cabeza(ui: &mut Ui, v: &mut Vista, memoria: &mut Memoria) {
    let (t, m) = (v.t, &mut memoria.juegos);
    if !m.buscados {
        m.buscados = true;
        capsula::preparar(ui.ctx());
        v.mandar_para(Orden::BuscarJuegos, Asunto::BuscarJuegos);
    }
    let caja = ui.max_rect();
    let en = |ui: &mut Ui, arriba: f32, derecha: f32, layout: Layout| {
        let esquina = pos2(caja.right() - derecha, caja.bottom());
        let lugar = Rect::from_min_max(caja.min + vec2(0., arriba), esquina);
        ui.new_child(UiBuilder::new().max_rect(lugar).layout(layout))
    };
    let (de_ida, de_vuelta) = (
        Layout::left_to_right(Align::Min),
        Layout::right_to_left(Align::Min),
    );
    let nombres = [t.tus_juegos, t.capsulas];
    let pestanas = Opciones::nuevas(&mut m.pestana, &nombres).id(Id::unique("pestana-juegos"));
    if en(ui, 20., 0., de_ida).add(pestanas).changed() {
        // Lo que sigue mide otra cosa: el cuadro se repite antes de verse.
        m.buscar.clear();
        ui.ctx().request_discard("cambió de pestaña");
    }
    let en_capsulas = m.viendo_capsulas();
    // Sin ninguna cápsula, el botón de instalar está abajo, en grande.
    if !en_capsulas || !capsulas::mias(v).is_empty() {
        let (corto, dice, que) = if en_capsulas {
            (t.instalar, t.instalar_capsula, ParaQue::Capsula)
        } else {
            (t.agregar, t.agregar_juego, ParaQue::Juego)
        };
        let boton = Blanco::nuevo(corto).dice(dice).icono(Icono::Mas);
        let boton = boton.id(Id::unique("juegos-mas"));
        let mut r = en(ui, 18., 40., de_vuelta).add(boton);
        if en_capsulas {
            let tinta = colores(ui).tinta;
            r = r.on_hover_ui(|ui| {
                parrafo(ui, t.o_suelta_aqui, Peso::Normal, letra::DETALLE, tinta);
            });
        }
        if r.clicked() {
            v.pedir(Pedido::Elegir(que));
        }
    }
    if !con_buscador(v, m) {
        return m.buscar.clear();
    }
    let ocupado = if en_capsulas {
        capsulas::lugar_de_la_puesta(ui, v)
    } else {
        0.
    };
    let campo = Campo::nuevo(&mut m.buscar, t.buscar, t.buscar)
        .talla(letra::NOMBRE)
        .tope(60)
        .ancho(caja.width() - ocupado);
    en(ui, 74., 0., de_ida).add(campo.id(Id::unique("juegos-buscar")));
    if ocupado > 0. {
        capsulas::la_puesta(ui, v, memoria, caja.right_top() + vec2(0., 74.));
    }
}

/// Mira si los juegos siguen en su sitio, cada vez que se abre su hoja. No se espera a saberlo.
pub fn revisar(ui: &Ui, v: &mut Vista, m: &mut Memo, se_abre: bool) {
    let falta = v.e.juegos.iter().any(|j| j.falta);
    if se_abre || falta && ya_paso(ui.ctx(), m.mirados, OTRA_MIRADA) {
        m.mirados = ui.ctx().time();
        v.mandar(Orden::RevisarJuegos);
    }
}

fn mis_juegos(ui: &mut Ui, v: &mut Vista, m: &mut Memo) {
    let t = v.t;
    ui.add_space(if con_buscador(v, m) { 4. } else { 8. });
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
    let mut juegos = en_orden(v.e);
    let busca = llano(m.buscar.trim());
    juegos.retain(|j| llano(&j.nombre).contains(&busca));
    if juegos.is_empty() {
        return nada_con_ese_nombre(ui, v);
    }
    if let Some((j, su_hoja)) = repisa(ui, v, &juegos) {
        let sala = v.e.sala.as_ref();
        let sirve = sala.is_some_and(|s| s.soy_anfitrion || s.juego.is_some());
        if sirve && !su_hoja && !j.falta {
            v.mandar(Orden::ElegirJuego(j.id.clone()));
            v.pedir(Pedido::Cerrar);
        } else {
            // Al regresar, el foco vuelve a ella.
            enfocar(ui, id(j));
            m.elegido = Some(j.id.clone());
            v.pedir(Pedido::Preguntar(Hoja::UnJuego));
        }
    }
}

/// La portada de cada uno, en la repisa.
fn id(j: &Juego) -> Id {
    Id::unique(("portada", Some(&j.id)))
}

/// Lo que se escribió para buscar no está. Un lector de pantalla lo dice solo.
pub(super) fn nada_con_ese_nombre(ui: &mut Ui, v: &Vista) {
    let r = texto(ui, v.t.nada_con_ese_nombre);
    ui.ctx()
        .accesskit_node_builder(r.id, |n| n.set_live(accesskit::Live::Polite));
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

/// De qué tienda salió.
fn tienda(j: &Juego) -> Option<&'static str> {
    match j.origen {
        Origen::Steam => Some("Steam"),
        Origen::Epic => Some("Epic Games"),
        Origen::Mano => None,
    }
}

/// Lo que distingue a los que se llaman igual, por su identificador: la tienda o la última carpeta de cada uno y, si también es la
/// misma, la de más afuera.
fn cuales(e: &Estado) -> HashMap<&str, &str> {
    fn donde(j: &Juego, afuera: usize) -> Option<&str> {
        let carpeta = j.carpetas.iter().rev().nth(afuera);
        tienda(j).or(carpeta.map(String::as_str))
    }
    let mut iguales: HashMap<String, Vec<&Juego>> = HashMap::new();
    for j in &e.juegos {
        iguales.entry(llano(&j.nombre)).or_default().push(j);
    }
    let mut dice = HashMap::new();
    for juntos in iguales.into_values().filter(|j| j.len() > 1) {
        for j in &juntos {
            let misma = juntos.iter().filter(|o| donde(o, 0) == donde(j, 0));
            let afuera = (misma.count() > 1) as usize;
            let suya = donde(j, afuera).or(donde(j, 0));
            dice.extend(suya.map(|s| (j.id.as_str(), s)));
        }
    }
    dice
}

/// El aviso del que no se encuentra: el mismo que lleva la cápsula sin su juego.
fn no_esta(t: &Frases, c: &Colores) -> Marca {
    Marca {
        dice: t.no_lo_encuentro,
        peso: Peso::Media,
        icono: Some((Icono::Atencion, 2.1)),
        color: c.ojo,
    }
}

/// La repisa. Las flechas pasan de una portada a la vecina. Devuelve la que se tocó, y si se pidió su hoja.
fn repisa<'a>(ui: &mut Ui, v: &mut Vista, juegos: &[&'a Juego]) -> Option<(&'a Juego, bool)> {
    let (t, c) = (v.t, colores(ui));
    let ancho = (ui.available_width() - AIRE * (COLUMNAS - 1) as f32) / COLUMNAS as f32;
    let (tonos, cuales) = (tonos_de(v.e), cuales(v.e));
    let mut tocado = None;
    let mut pasa = None;
    for (n, renglon) in juegos.chunks(COLUMNAS).enumerate() {
        let cual = |j: &Juego| cuales.get(j.id.as_str()).copied();
        let alto = |j: &Juego| {
            let de_mas = cual(j).is_some() as u8 + j.falta as u8;
            portada::alto(ancho) + portada::RENGLON * de_mas as f32
        };
        let medida = vec2(
            ui.available_width(),
            renglon.iter().map(|j| alto(j)).fold(0., f32::max),
        );
        entrada(ui, 2 + n, |ui| {
            let (caja, _) = ui.allocate_exact_size(medida, Sense::hover());
            for (k, j) in renglon.iter().enumerate() {
                let i = n * COLUMNAS + k;
                let x = caja.left() + (ancho + AIRE) * k as f32;
                let donde = Rect::from_min_size(pos2(x, caja.top()), vec2(ancho, alto(j)));
                let falta = j.falta.then(|| no_esta(t, &c));
                // «Dolphin, Emuladores, no lo encuentro».
                let suyo = [Some(j.nombre.as_str()), cual(j)];
                let mut dice = suyo.into_iter().flatten().collect::<Vec<_>>().join(", ");
                let mas = t.mas_de(&dice);
                if let Some(m) = &falta {
                    dice = format!("{dice}, {}", m.dice.to_lowercase());
                }
                let tono = tonos.get(j.id.as_str()).copied();
                let suya = Ficha {
                    nombre: &j.nombre,
                    dice: &dice,
                    mas: &mas,
                    imagen: j.imagen.as_deref().and_then(|r| v.caras.portada(r)),
                    tono: tono.unwrap_or(Tono::de(&j.nombre)),
                    con_capsula: j.capsula.is_some(),
                    vaho: con_vaho(ui, id(j), j.falta),
                };
                let (r, su_hoja) = ficha(ui, donde, id(j), &suya);
                let mut abajo = pos2(donde.center().x, caja.top() + portada::alto(ancho) - 3.);
                if let Some(cual) = cual(j) {
                    let talla = letra::DETALLE;
                    let g = renglon_de(ui.painter(), cual, Peso::Normal, talla, c.suave, ancho);
                    let izquierda = abajo - vec2(g.size().x / 2., 0.);
                    ui.painter().galley(izquierda, g, c.suave);
                    abajo.y += portada::RENGLON;
                }
                if let Some(falta) = falta {
                    let g = falta.armar(ui.painter(), letra::DETALLE, ancho);
                    falta.pintar(ui.painter(), abajo, letra::DETALLE, g);
                }
                if su_hoja || r.clicked() {
                    tocado = Some((*j, su_hoja));
                }
                if r.has_focus() {
                    pasa = flecha(ui, r.id, i, juegos.len(), COLUMNAS);
                }
            }
        });
    }
    if let Some(j) = pasa.and_then(|i| juegos.get(i)) {
        enfocar(ui, id(j));
    }
    tocado
}

/// A qué ficha lleva la flecha que se apretó con la ficha `i` enfocada, en una repisa de tantas `columnas`.
pub(super) fn flecha(ui: &Ui, id: Id, i: usize, cuantas: usize, columnas: usize) -> Option<usize> {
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
        (Key::ArrowDown, columnas as i64),
        (Key::ArrowUp, -(columnas as i64)),
    ]
    .into_iter()
    .find(|(k, _)| va(*k))
    .map(|(_, d)| i as i64 + d)?;
    usize::try_from(a).ok().filter(|a| *a < cuantas)
}

// --- Uno solo ---

/// Un juego solo: dónde está, lo que sigue con él, y cambiarlo de lugar o quitarlo si lo puso la persona.
pub fn uno(ui: &mut Ui, v: &mut Vista, elegido: Option<&str>) {
    const ANCHO: f32 = 132.;
    let Some(j) = (v.e.juegos.iter()).find(|j| Some(j.id.as_str()) == elegido) else {
        return;
    };
    let suyo = Id::unique(("un-juego", &j.id));
    let (medida, derecha) = (
        vec2(ANCHO, portada::alto_imagen(ANCHO)),
        medido(ui.ctx(), suyo),
    );
    let toda = vec2(ui.available_width(), derecha.max(medida.y));
    let (caja, _) = ui.allocate_exact_size(toda, Sense::hover());
    let arriba = |alto: f32| caja.center().y - alto / 2.;
    let vista = Rect::from_min_size(pos2(caja.left(), arriba(medida.y)), medida);
    // Con el mismo color que en la repisa.
    let tono = tonos_de(v.e).get(j.id.as_str()).copied();
    let tono = tono.unwrap_or(Tono::de(&j.nombre));
    let imagen = j.imagen.as_deref().and_then(|r| v.caras.portada(r));
    let como = (0., con_vaho(ui, suyo, j.falta));
    portada::pintar(ui, vista, &j.nombre, imagen, tono, como);
    let columna = Rect::from_min_max(pos2(vista.right() + 24., arriba(derecha)), caja.max);
    a_la_medida(ui, suyo, columna, |ui| lo_suyo(ui, v, j));
}

fn lo_suyo(ui: &mut Ui, v: &mut Vista, j: &Juego) {
    let (t, c) = (v.t, colores(ui));
    let mover = || Pedido::Elegir(ParaQue::Mover(j.id.clone()));
    // Los de las tiendas volverían a aparecer en la siguiente búsqueda. Y sin el que se está jugando, si lo alojo, a todos se les acaba
    // la partida.
    let puesto = v.e.sala.as_ref().and_then(|s| s.juego.as_ref());
    let puesto = puesto.filter(|p| p.mio.as_ref() == Some(&j.id));
    let en_curso = puesto.is_some_and(|p| p.abierto || p.abriendo);
    let se_cambia = j.origen == Origen::Mano && !en_curso;
    // La ruta entera no se enseña: puede llevar el nombre de la persona.
    let carpetas = || {
        let dos = j.carpetas.join(MAIN_SEPARATOR_STR);
        (!dos.is_empty()).then(|| format!("…{MAIN_SEPARATOR_STR}{dos}"))
    };
    fila(ui, |ui| {
        ui.set_row_height(28.);
        if let Some(donde) = tienda(j).map(String::from).or_else(carpetas) {
            parrafo(ui, &donde, Peso::Normal, letra::TEXTO, c.suave);
        }
        if se_cambia && !j.falta && ui.add(Blanco::chico(t.cambiar_de_lugar)).clicked() {
            v.pedir(mover());
        }
    });
    if j.falta {
        ui.add_space(6.);
        con_icono(ui, Icono::Atencion, t.no_esta_donde_estaba, c.ojo);
    }
    ui.add_space(14.);
    let sigue = if j.falta {
        Some((t.buscarlo.into(), vec![mover()]))
    } else {
        lo_que_sigue(v, j)
    };
    // Al volver su disco, el gel es otro: quien iba a tocar «Buscarlo» no abre su burbuja.
    let oficio = sigue.as_ref().map_or("", |(dice, _)| dice);
    let lugar = ui.scope_id().with("gel");
    let toco = cambiantes(ui, lugar, oficio, |ui| match &sigue {
        Some((dice, pide)) => ui.add(Gel::chico(dice).activo(!pide.is_empty())).clicked(),
        None => {
            let puesta = capsulas::puesta(v.e, t, &c);
            con_icono(ui, Icono::Palomita, puesta.dice, puesta.color);
            false
        }
    });
    if let Some((_, pide)) = sigue.filter(|_| toco) {
        pide.into_iter().for_each(|p| v.pedir(p));
    }
    if !se_cambia {
        return;
    }
    ui.add_space(14.);
    fila(ui, |ui| {
        ui.set_row_height(28.);
        let quitar = Blanco::chico(t.quitar_de_la_lista).icono(Icono::Basura);
        if ui.add(quitar.peligro()).clicked() {
            v.mandar(Orden::OlvidarJuego(j.id.clone()));
            v.pedir(Pedido::Regresar(None));
        }
        parrafo(
            ui,
            t.no_se_borra_nada,
            Peso::Normal,
            letra::DETALLE,
            c.suave,
        );
    });
}

/// Lo que dice el botón grande y lo que pide. Sin nada que pedir se ve apagado; si ya es el de la sala, no hay botón.
fn lo_que_sigue(v: &Vista, j: &Juego) -> Option<(String, Vec<Pedido>)> {
    let t = v.t;
    let elegir = Orden::ElegirJuego(j.id.clone());
    let Some(s) = &v.e.sala else {
        let abrir = Pedido::ConConfianza(vec![Orden::AbrirSala, elegir]);
        return Some((t.abrir_burbuja.into(), vec![abrir, Pedido::Cerrar]));
    };
    let dice = match &s.juego {
        Some(puesto) if puesto.mio.as_ref() == Some(&j.id) => return None,
        _ if s.soy_anfitrion => t.usar_capsula,
        Some(_) => t.es_este,
        // Todavía no eligen cuál, o no acabo de entrar.
        None => return Some((v.central().0.texto(v.e, t), vec![])),
    };
    let pide = Pedido::Orden(elegir, Asunto::Nada);
    Some((dice.into(), vec![pide, Pedido::Cerrar]))
}

/// Minúsculas y sin acentos, para buscar y ordenar.
pub(super) fn llano(s: &str) -> String {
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
