//! Una persona: cómo le llego, qué puedo hacer con ella.
use super::Hoja;
use crate::{
    iconos::{self, Icono, TRAZO},
    interfaz::{
        escenario::detalle,
        identidad, palabras, partida,
        vista::{Pedido, Vista, colores, copiar, fila},
    },
    letra::Peso,
    piezas::{Blanco, Gel, Renglon, ajuste, cara, entrada, lista, poner, renglon_de},
    tema::letra,
};
use comun::{
    Id,
    api::{Camino, Miembro, Orden, Presencia, Sala},
    enlace,
};
use eframe::egui::{Align2, Color32, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use textos::Frases;

pub fn hoja(ui: &mut Ui, v: &mut Vista, id: Id) {
    let (t, c) = (v.t, colores(ui));
    let amigo = v.e.amigos.iter().find(|a| a.id == id);
    let sala = v.e.sala.as_ref();
    let miembro = sala.and_then(|s| Some((s, s.gente.iter().find(|m| m.id == id)?)));
    let Some(foto) = amigo.map(|a| &a.foto).or(miembro.map(|(_, m)| &m.foto)) else {
        return;
    };
    let duerme = amigo.is_some_and(|a| a.presencia == Presencia::Dormido) && miembro.is_none();
    let retrato = v.cara(foto).apagada(duerme);

    // Cómo está, en una o dos líneas con su icono.
    let mut lineas: Vec<(Icono, String, Color32)> = vec![];
    if let Some((s, m)) = miembro {
        let anfitrion = identidad::en_medio(v.e, s.anfitrion, t);
        lineas.push(camino(&anfitrion, m, t, c.bien, c.ojo, c.suave));
        if palabras::le_falta_red(m) {
            lineas.push((Icono::Atencion, t.pidele_red.into(), c.ojo));
        } else if palabras::aloja(s, id) {
            lineas.push((Icono::Casa, t.aloja_la_partida.into(), c.honda));
        } else if let Some(p) = partida::suyo(s, id) {
            let (dice, mal) = partida::junto_a(s, p, v.e.yo.id, t);
            lineas.push(match (partida::esta_bien(p), mal) {
                (true, _) => (Icono::Palomita, dice, c.bien),
                (_, true) => (Icono::Atencion, dice, c.ojo),
                _ => (Icono::Mando, dice, c.suave),
            });
        } else if palabras::esta_listo(m) && s.juego.is_some() {
            lineas.push((Icono::Palomita, t.listo.into(), c.bien));
        }
    } else if duerme {
        lineas.push((Icono::Luna, t.durmiendo.into(), c.suave));
    } else if let Some(a) = amigo {
        let suyo = detalle(a, t).unwrap_or_else(|| t.aqui_uno(&identidad::llamar(v.e, id, t)));
        lineas.push((Icono::Persona, suyo, c.suave));
        if let Presencia::Anfitrion { juego: Some(j), .. } = &a.presencia {
            lineas.push((Icono::Mando, t.jugando_a(j), c.suave));
        }
    }
    let por_que = miembro.and_then(|(s, m)| por_que_faro(s, m, t));
    entrada(ui, 0, |ui| {
        const LADO: f32 = 84.;
        let ancho = ui.available_width();
        let (caja, r) = ui.allocate_exact_size(vec2(ancho, LADO + 4.), Sense::hover());
        let mut dice: Vec<&str> = lineas.iter().map(|l| l.1.as_str()).collect();
        if let Some(d) = por_que {
            dice.insert(1, d.trim_end_matches('.'));
        }
        r.widget_info(|| WidgetInfo::labeled(Role::Label, true, dice.join(". ")));
        let p = ui.painter();
        let centro = pos2(caja.left() + LADO / 2., caja.center().y);
        cara(p, centro, LADO, retrato);
        let x = caja.left() + LADO + 22.;
        let alto = 32.;
        // Lo que ocupa el porqué, debajo del primer renglón.
        let extra = if por_que.is_some() { 20. } else { 0. };
        let arriba = caja.center().y - (alto * (lineas.len() as f32 - 1.) + extra) / 2.;
        for (i, (icono, texto, color)) in lineas.iter().enumerate() {
            let y = arriba + alto * i as f32 + if i > 0 { extra } else { 0. };
            iconos::pintar(p, *icono, pos2(x + 11., y), 24., TRAZO, *color);
            let hueco = caja.right() - x - 34.;
            let g = renglon_de(p, texto, Peso::Normal, letra::NOMBRE, *color, hueco);
            let donde = pos2(x + 34., y);
            poner(p, donde, Align2::LEFT_CENTER, g, letra::NOMBRE, *color);
        }
        if let Some(d) = por_que {
            let hueco = caja.right() - x - 34.;
            let g = renglon_de(p, d, Peso::Normal, letra::DETALLE, c.suave, hueco);
            let donde = pos2(x + 34., arriba + 23.);
            poner(p, donde, Align2::LEFT_CENTER, g, letra::DETALLE, c.suave);
        }
    });
    entrada(ui, 1, |ui| {
        let numero = identidad::numero(v.e, id);
        if let Some(n) = &numero {
            ajuste(ui, t.su_numero, Some(n), |ui| {
                copiar(ui, t.copiar, Icono::Copiar, n, false)
            });
        }
    });
    if let Some((_, m)) = miembro {
        entrada(ui, 2, |ui| {
            let ip = m.ip.to_string();
            ajuste(ui, t.su_direccion, Some(&ip), |ui| {
                copiar(ui, t.copiar, Icono::Copiar, &ip, false)
            })
        });
    }
    ui.add_space(4.);
    entrada(ui, 3, |ui| {
        fila(ui, |ui| {
            let mia = sala.is_some_and(|s| s.soy_anfitrion);
            if let (Some(a), None) = (amigo, miembro) {
                let abierta = matches!(a.presencia, Presencia::Anfitrion { .. });
                if abierta && !mia {
                    if ui.add(Gel::chico(t.pedir_entrar)).clicked() {
                        v.pedir(Pedido::EntrarA {
                            orden: Orden::Entrar(id),
                            de: Some(id),
                        });
                        v.pedir(Pedido::Cerrar);
                    }
                } else if !duerme && (mia || sala.is_none()) {
                    let ya = sala.is_some_and(|s| s.invitados.contains(&id));
                    let dice = if ya {
                        t.invitado
                    } else {
                        t.invitar_a_mi_burbuja
                    };
                    if ui.add(Gel::chico(dice).activo(!ya)).clicked() {
                        v.pedir(Pedido::ConConfianza(vec![Orden::Invitar(id)]));
                        v.pedir(Pedido::Cerrar);
                    }
                }
            }
            if amigo.is_none() && ui.add(Gel::chico(t.agregar_como_amigo)).clicked() {
                let suyo = miembro.map(|(_, m)| (m.nombre.as_str(), m.foto.clone()));
                let (nombre, foto) = suyo.unwrap_or_default();
                let suyo = enlace::de_amistad(&id, nombre, &foto, v.e.ajustes.idioma);
                v.mandar(Orden::AbrirEnlace(suyo));
                v.pedir(Pedido::Cerrar);
            }
            if mia && miembro.is_some() && ui.add(Blanco::nuevo(t.sacar).peligro()).clicked() {
                v.mandar(Orden::Sacar(id));
                v.pedir(Pedido::Cerrar);
            }
            let quitar = Blanco::nuevo(t.quitar_amigo).peligro();
            if amigo.is_some() && miembro.is_none() && ui.add(quitar).clicked() {
                v.pedir(Pedido::Pasar(Hoja::QuitarAmigo(id)));
            }
        });
    });
}

fn camino(
    anfitrion: &str,
    m: &Miembro,
    t: &Frases,
    bien: Color32,
    ojo: Color32,
    suave: Color32,
) -> (Icono, String, Color32) {
    // Sin medida todavía no se inventa un número.
    match (m.camino, m.ms) {
        (Camino::Directo, Some(ms)) => (Icono::Rayo, t.directo(ms), bien),
        (Camino::Puente, Some(ms)) => (Icono::Faro, t.por_faro(ms), ojo),
        (Camino::Anfitrion, Some(ms)) => (Icono::Persona, t.a_traves(anfitrion, ms), ojo),
        (Camino::Perdido, _) => (Icono::Atencion, t.sin_conexion.into(), suave),
        _ => (Icono::Radar, t.conectando.into(), suave),
    }
}

/// Por qué se va por un faro: así se sabe qué se puede cambiar, y quién. Va bajo el primer renglón.
fn por_que_faro(s: &Sala, m: &Miembro, t: &Frases) -> Option<&'static str> {
    if m.camino != Camino::Puente || m.ms.is_none() {
        return None;
    }
    Some(match (s.ocultando_ip, m.oculta) {
        (true, true) => t.faro_por_los_dos,
        (true, false) => t.faro_por_mi,
        (false, true) => t.faro_por_su,
        (false, false) if m.puente_mas_rapido => t.faro_por_rapido,
        (false, false) => t.faro_por_modem,
    })
}

/// Los amigos que no cupieron en el mar.
pub fn lista_larga(ui: &mut Ui, v: &mut Vista, sobran: &[Id]) {
    let t = v.t;
    lista(ui, |ui| {
        for (i, id) in sobran.iter().enumerate() {
            let Some(a) = v.e.amigos.iter().find(|a| a.id == *id) else {
                continue;
            };
            let duerme = a.presencia == Presencia::Dormido;
            let cara = v.cara(&a.foto).apagada(duerme);
            let suyo = identidad::si_se_confunde(v.e, a.id).or_else(|| {
                if duerme {
                    Some(t.durmiendo.into())
                } else {
                    detalle(a, t)
                }
            });
            entrada(ui, i, |ui| {
                let nombre = identidad::llamar(v.e, a.id, t);
                let mut r = Renglon::persona(cara, &nombre).tocable();
                if let Some(d) = &suyo {
                    r = r.detalle(d);
                }
                if r.ver(ui).clicked() {
                    v.pedir(Pedido::Pasar(Hoja::Persona(*id)));
                }
            });
        }
    });
    ui.add_space(8.);
    entrada(ui, sobran.len(), |ui| {
        let b = Blanco::nuevo(t.agregar_titulo).icono(Icono::Mas);
        if ui.add(b).clicked() {
            v.pedir(Pedido::Pasar(Hoja::Agregar));
        }
    });
}
