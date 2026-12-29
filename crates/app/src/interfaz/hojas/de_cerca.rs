//! Una cápsula de cerca: cómo está, qué te da, quién la tiene ya y lo que se puede hacer con ella. Si es la única, es la pestaña.
use super::{
    Hoja, Memoria, PorQuitar,
    ajeno::{como_se_llama, quien_la_hizo, seguido},
    capsulas::{
        self, Marca, centrado, con_vaho, en_su_burbuja, en_uso, falta_el_juego, mias, que_lleva,
    },
    compartir::{self, Reparto},
};
use crate::{
    iconos::Icono,
    interfaz::{
        escenario, identidad,
        mandados::Asunto,
        momento::vidrio_de_hoja,
        palabras::Central,
        vista::{ParaQue, Pedido, Vista, colores, con_icono, texto},
    },
    letra::Peso,
    piezas::{
        BOTONES, Blanco, Gel, Suelto, a_la_medida, cambiantes,
        capsula::{self, Pose},
        entrada, medido, parrafo, que_baja,
    },
    tema::letra,
};
use comun::api::{Capsula, ClaseCapsula, Orden, Sala};
use eframe::egui::{Align, Id, Layout, Rect, Role, Sense, Ui, WidgetInfo, emath::lerp, pos2, vec2};

/// Lo que mide la columna del vidrio, y lo que la separa de la otra.
pub const IZQUIERDA: f32 = 184.;
pub const AIRE: f32 = 16.;

/// La que se está viendo.
pub fn cual<'a>(v: &Vista<'a>, m: &Memoria) -> Option<&'a Capsula> {
    let id = m.de_cerca.as_ref()?;
    v.e.capsulas.iter().find(|c| c.id == *id)
}

/// Verla de cerca. Al volver se regresa a donde estaba.
pub fn abrir(v: &mut Vista, m: &mut Memoria, c: &Capsula) {
    (m.de_cerca, m.ya_la_tenia) = (Some(c.id.clone()), false);
    v.pedir(Pedido::Preguntar(Hoja::UnaCapsula));
}

/// La burbuja donde estoy.
fn sala<'a>(v: &Vista<'a>) -> Option<&'a Sala> {
    v.e.sala.as_ref().filter(|s| escenario::adentro(s))
}

/// `sola`: es la pestaña, y su título no dice cómo se llama.
pub fn cuerpo(ui: &mut Ui, v: &mut Vista, m: &mut Memoria, c: &Capsula, sola: bool) {
    let usa = en_uso(v.e, &c.id);
    let reparto = compartir::reparto(v.e).filter(|_| usa);
    let baja = que_baja(ui.ctx().viewport_rect());
    let id = Id::unique(("de-cerca", &c.id));
    let (de_la_derecha, de_abajo) = (id.with("derecha"), id.with("abajo"));
    entrada(ui, 0, |ui| {
        let (derecha, abajo) = (medido(ui.ctx(), de_la_derecha), medido(ui.ctx(), de_abajo));
        // El vidrio va arriba, en lo que deja lo que se lee debajo.
        let (en_ella, cerrada) = (98. - 10. * baja, 112. - 16. * baja);
        let burbuja = capsula::ancho_burbuja(en_ella);
        let vidrio = if usa {
            burbuja + 12.
        } else {
            capsula::alto(cerrada) + 14.
        };
        let alto = derecha.max(vidrio + abajo);
        let (caja, _) = ui.allocate_exact_size(vec2(ui.available_width(), alto), Sense::hover());
        // Con mucho que leer a la derecha, lo de este lado se queda en lo que se ve sin bajar, arriba del desvanecido.
        let no_cabe = (alto + 12. - ui.clip_rect().height()).max(0.);
        let izquierda = (alto - no_cabe - no_cabe.min(26.)).max(vidrio + abajo);
        let libre = izquierda - abajo;
        let medio = caja.left() + IZQUIERDA / 2.;

        let x = en_su_burbuja(ui, id, usa);
        let pose = Pose {
            burbuja: x,
            vaho: con_vaho(ui, id, !usa && falta_el_juego(v, c)),
            ..Pose::default()
        };
        let d = lerp(cerrada..=en_ella, x);
        let piso = pos2(medio, caja.top() + burbuja.max(libre - 8.));
        let puesta = capsula::de_pie(piso, en_ella, &Pose::en_uso());
        let suelta = (libre / 2.).min(libre - capsula::alto(cerrada) / 2. - 10.);
        let centro = pos2(medio, lerp(caja.top() + suelta..=puesta.y, x));
        let lleva = que_lleva(v, c);
        vidrio_de_hoja(ui, &mut m.vidrio, &c.id, (centro, d), &lleva, &pose);

        // En inglés es más largo, y se pasa un poco de su columna por los dos lados.
        let columna = Rect::from_min_size(
            pos2(caja.left() - AIRE / 2., caja.top() + libre),
            vec2(IZQUIERDA + AIRE, abajo),
        );
        // Al soltarla, «Quitar de esta PC» sube a donde estaba «Quitar de la burbuja»: el segundo toque de un doble clic no es suyo.
        let oficio = if usa { "en uso" } else { "" };
        a_la_medida(ui, de_abajo, columna, |ui| {
            cambiantes(ui, id.with("oficio"), oficio, |ui| debajo(ui, v, m, c, usa))
        });

        // Con las caras empieza arriba: al compartir, lo que se lee no cambia de lugar.
        let con_caras = reparto.as_ref().is_some_and(|r| !r.solo());
        let baja_a = if con_caras { 0. } else { (alto - derecha) / 2. };
        let columna = Rect::from_min_max(
            pos2(caja.left() + IZQUIERDA + AIRE, caja.top() + baja_a),
            caja.max,
        );
        a_la_medida(ui, de_la_derecha, columna, |ui| {
            que_te_da(ui, v, c, usa, reparto.as_ref(), sola)
        });
    });
}

/// Lo que va bajo el vidrio: dónde está puesta, y quitarla.
fn debajo(ui: &mut Ui, v: &mut Vista, m: &mut Memoria, c: &Capsula, usa: bool) {
    let (t, col) = (v.t, colores(ui));
    let marcar = |ui: &mut Ui, marca: Marca| {
        let medida = vec2(ui.available_width(), 23.);
        let (caja, r) = ui.allocate_exact_size(medida, Sense::hover());
        let g = marca.armar(ui.painter(), letra::TEXTO, medida.x);
        marca.pintar(ui.painter(), caja.center_top(), letra::TEXTO, g);
        r.widget_info(|| WidgetInfo::labeled(Role::Label, true, marca.dice));
    };
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        let mia = sala(v).is_some_and(|s| s.soy_anfitrion);
        if usa {
            marcar(ui, capsulas::puesta(v.e, t, &col));
        } else if m.ya_la_tenia {
            marcar(
                ui,
                Marca {
                    dice: t.ya_la_tienes,
                    peso: Peso::Media,
                    icono: Some((Icono::Palomita, 2.4)),
                    color: col.bien,
                },
            );
        }
        if usa && mia {
            ui.add_space(6.);
            let mut quita = Blanco::chico(t.soltar_de_burbuja);
            if !c.incluida {
                quita = quita.zona(13., 3.);
            }
            if ui.add(quita).clicked() {
                v.mandar(Orden::SoltarCapsula);
            }
        } else if let Some(s) = sala(v).filter(|_| usa) {
            ui.add_space(2.);
            let dice = t.la_puso(&identidad::en_medio(v.e, s.anfitrion, t));
            let fuente = Peso::Normal.id(letra::DETALLE);
            let g = centrado(ui.painter(), &dice, fuente, col.suave, IZQUIERDA, 3);
            let medida = vec2(ui.available_width(), g.size().y);
            let (caja, r) = ui.allocate_exact_size(medida, Sense::hover());
            ui.painter().galley(caja.center_top(), g, col.suave);
            r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &dice));
        }
        if !c.incluida {
            ui.add_space(6.);
            let quita = Suelto::nuevo(t.quitar_de_esta_pc, Icono::Basura)
                .id(Id::unique("quitar-de-esta-pc"));
            if ui.add(quita.zona(3., 13.)).clicked() {
                m.por_quitar = Some(PorQuitar {
                    id: c.id.clone(),
                    nombre: como_se_llama(c),
                    vecina: vecina(v, c),
                });
                v.pedir(Pedido::Preguntar(Hoja::QuitarCapsula));
            }
        }
    });
}

/// La que toma su lugar en la repisa si se quita, o la de antes si era la última.
fn vecina(v: &Vista, c: &Capsula) -> Option<String> {
    let mias = mias(v);
    let i = mias.iter().position(|otra| otra.id == c.id)?;
    let otra = mias.get(i + 1).or_else(|| mias.get(i.checked_sub(1)?))?;
    Some(otra.id.clone())
}

/// La columna de la derecha.
fn que_te_da(
    ui: &mut Ui,
    v: &mut Vista,
    c: &Capsula,
    usa: bool,
    reparto: Option<&Reparto>,
    con_nombre: bool,
) {
    let (t, col) = (v.t, colores(ui));
    let baja = que_baja(ui.ctx().viewport_rect());
    let aire = |alta: f32, chica: f32| lerp(alta..=chica, baja);
    let de_otro = sala(v).is_some_and(|s| !s.soy_anfitrion);
    let gana = match (c.directa, de_otro && usa) {
        (false, _) => t.paso_a_paso,
        (true, true) => t.entras_sin_escribir,
        (true, false) => t.entran_sin_escribir,
    };
    if con_nombre {
        let nombre = como_se_llama(c);
        parrafo(ui, &nombre, Peso::Normal, letra::TITULO, col.tinta);
        ui.add_space(aire(6., 4.));
    }
    parrafo(ui, gana, Peso::Media, letra::NOMBRE, col.tinta);
    ui.add_space(aire(6., 4.));
    let resumen = seguido(&c.resumen);
    if !resumen.is_empty() {
        parrafo(ui, &resumen, Peso::Normal, letra::TEXTO, col.tinta);
        ui.add_space(aire(6., 4.));
    }
    let (de_quien, atencion) = quien_la_hizo(t, c);
    let color = if atencion { col.ojo } else { col.suave };
    parrafo(ui, &de_quien, Peso::Normal, letra::TEXTO, color);
    if falta_el_juego(v, c) {
        ui.add_space(aire(14., 10.));
        con_icono(ui, Icono::Atencion, t.no_encontre_el_juego, col.ojo);
    }
    match reparto {
        Some(r) if !r.solo() => {
            ui.add_space(aire(16., 12.));
            compartir::caras(ui, v, r);
            ui.add_space(6.);
            compartir::frase(ui, v, r);
        }
        Some(r) if r.ofrecida => {
            ui.add_space(aire(14., 10.));
            con_icono(ui, Icono::Palomita, t.compartida, col.bien);
        }
        _ => {}
    }
}

// --- Los botones ---

#[derive(Clone, Debug, PartialEq)]
enum Hace {
    /// Abrir mi burbuja con ella puesta.
    Abrir,
    Usar,
    AgregarJuego,
    /// Aunque no se haya encontrado su juego.
    UsarIgual,
    Compartir,
    /// Lo mismo que el botón grande.
    Central(Central),
    Pasos,
}

/// El gel, que es siempre lo que sigue, y los blancos que lo acompañan.
fn botones(v: &Vista, c: &Capsula) -> (Option<Hace>, Vec<Hace>) {
    let sala = sala(v);
    if !en_uso(v.e, &c.id) {
        return match sala {
            // En la de otra persona, la cápsula la pone quien la abrió.
            Some(s) if !s.soy_anfitrion => (None, vec![]),
            _ if falta_el_juego(v, c) => (Some(Hace::AgregarJuego), vec![Hace::UsarIgual]),
            Some(_) => (Some(Hace::Usar), vec![]),
            None => (Some(Hace::Abrir), vec![]),
        };
    }
    let puesta = sala.and_then(|s| s.capsula.as_ref());
    let hay_pasos = puesta.is_some_and(|p| !p.pasos.is_empty() || p.servidor.is_some());
    let mut blancos = vec![];
    if hay_pasos {
        blancos.push(Hace::Pasos);
    }
    let reparto = compartir::reparto(v.e).filter(Reparto::por_mandar);
    if reparto.as_ref().is_some_and(|r| !r.solo()) {
        return (Some(Hace::Compartir), blancos);
    }
    if reparto.is_some() {
        // Sin nadie adentro, lo que sigue es jugar; compartida, le llega a quien entre.
        blancos.insert(0, Hace::Compartir);
    }
    let (central, _) = v.central();
    let gel = (!central.espera()).then_some(Hace::Central(central));
    (gel, blancos)
}

/// En la burbuja de otra persona, por qué aquí no hay nada que tocar.
fn la_pone(v: &Vista, c: &Capsula) -> Option<String> {
    let s = sala(v).filter(|s| !s.soy_anfitrion && !en_uso(v.e, &c.id))?;
    Some(v.t.la_pone(&identidad::en_medio(v.e, s.anfitrion, v.t)))
}

/// Lo que mide la franja de los botones. Nada, si no hay qué poner en ella.
pub fn alto_del_pie(v: &Vista, c: &Capsula) -> Option<f32> {
    let (gel, blancos) = botones(v, c);
    let algo = gel.is_some() || !blancos.is_empty() || la_pone(v, c).is_some();
    algo.then_some(BOTONES)
}

pub fn pie(ui: &mut Ui, v: &mut Vista, c: &Capsula) {
    let t = v.t;
    if let Some(dice) = la_pone(v, c) {
        texto(ui, &dice);
        return;
    }
    let (gel, blancos) = botones(v, c);
    let blanco = |h: &Hace| match h {
        Hace::UsarIgual => t.usarla_igual,
        Hace::Compartir => t.compartir_con_todos,
        _ => t.ver_los_pasos,
    };
    let lugar = Id::unique(("de-cerca-pie", &c.id));
    let oficio = format!("{gel:?} {blancos:?}");
    // El segundo toque de un doble clic no hace lo que sigue.
    cambiantes(ui, lugar, &oficio, |ui| {
        if let Some(h) = &gel {
            let (dice, corto, contesta) = match h {
                Hace::Abrir => (t.abrir_con_ella.to_owned(), None, true),
                Hace::Usar => (t.usar_capsula.to_owned(), None, true),
                Hace::AgregarJuego => (t.agregar_el_juego.to_owned(), None, true),
                Hace::Central(central) => (central.texto(v.e, t), central.corto(t), v.central().1),
                otro => (blanco(otro).to_owned(), None, true),
            };
            let aire = ui.spacing().item_spacing.x;
            let ocupan = |h: &Hace| Blanco::nuevo(blanco(h)).ancho(ui) + aire;
            let cabe = ui.available_width() - blancos.iter().map(ocupan).sum::<f32>();
            let gel = Gel::chico(&dice).corto(corto).activo(contesta);
            let r = ui.add(gel.ancho(0., cabe).id(Id::unique(("de-cerca-gel", &c.id))));
            if r.clicked() {
                hacer(v, c, h, r.rect);
            }
        }
        for h in &blancos {
            let r = ui.add(Blanco::nuevo(blanco(h)));
            if r.clicked() {
                hacer(v, c, h, r.rect);
            }
        }
    });
}

fn hacer(v: &mut Vista, c: &Capsula, que: &Hace, desde: Rect) {
    match que {
        Hace::Usar => usar(v, c),
        Hace::UsarIgual if sala(v).is_some() => usar(v, c),
        Hace::Abrir | Hace::UsarIgual => abrir_mi_burbuja(v, c),
        Hace::AgregarJuego => v.pedir(Pedido::Elegir(ParaQue::Juego)),
        Hace::Compartir => v.mandar(Orden::CompartirCapsula),
        Hace::Central(central) => {
            v.tocar_central(central, desde);
            v.pedir(Pedido::Cerrar);
        }
        Hace::Pasos => v.pedir(Pedido::Preguntar(Hoja::ComoJugar)),
    }
}

/// Enciende un programa que nunca se eligió: primero hay que elegirlo.
fn sin_programa(c: &Capsula) -> bool {
    c.clase == ClaseCapsula::Programa && c.programa.is_none()
}
fn usarla(c: &Capsula) -> Orden {
    Orden::UsarCapsula {
        id: c.id.clone(),
        programa: None,
    }
}

/// Usarla en mi sala.
fn usar(v: &mut Vista, c: &Capsula) {
    if sin_programa(c) {
        return v.pedir(Pedido::Elegir(ParaQue::Programa(c.id.clone())));
    }
    v.mandar_para(usarla(c), Asunto::UsarCapsula);
    v.pedir(Pedido::Cerrar);
}

/// Abrir mi burbuja con ella puesta.
fn abrir_mi_burbuja(v: &mut Vista, c: &Capsula) {
    if sin_programa(c) {
        v.pedir(Pedido::ConConfianza(vec![Orden::AbrirSala]));
        v.pedir(Pedido::Elegir(ParaQue::Programa(c.id.clone())));
    } else {
        v.pedir(Pedido::ConConfianza(vec![Orden::AbrirSala, usarla(c)]));
    }
    v.pedir(Pedido::Cerrar);
}
