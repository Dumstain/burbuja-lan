//! Cápsulas: las instaladas, qué pide una antes de instalarla, y la orden exacta antes de encender un programa.
use super::{Hoja, PorEncender, PorInstalar, PorQuitar, preguntas::peligro_o_no};
use crate::{
    iconos::Icono,
    interfaz::{
        mandados::Asunto,
        vista::{ParaQue, Pedido, Vista, apartado, colores, con_icono, fila, recuadro, texto},
    },
    piezas::{Blanco, Gel, Redondo, Renglon, entrada, lista_con_respiro, tapar_lista},
};
use comun::api::{Capsula, ClaseCapsula, Juego, Orden, Permiso};
use eframe::egui::{Color32, Id, Ui};

fn id_lista() -> Id {
    Id::unique("mis-capsulas")
}
fn basurero(capsula: &str) -> Id {
    Id::unique(("quitar-capsula", capsula))
}

/// La pestaña de la hoja de juegos.
pub fn lista_de(ui: &mut Ui, v: &mut Vista, por_quitar: &mut Option<PorQuitar>) {
    let t = v.t;
    entrada(ui, 1, |ui| texto(ui, t.capsulas_explicado));
    ui.add_space(2.);
    let sala = v.e.sala.as_ref().filter(|s| s.soy_anfitrion);
    let puesta = sala.and_then(|s| s.capsula.as_ref()).map(|c| &c.id);
    let claves = v.e.capsulas.iter().map(|c| &c.id);
    lista_con_respiro(ui, id_lista(), claves, |ui| {
        for (i, c) in v.e.capsulas.iter().enumerate() {
            entrada(ui, 2 + i, |ui| {
                let suyo = |j: &&Juego| {
                    j.capsula.as_ref() == Some(&c.id) || j.nombre.eq_ignore_ascii_case(&c.nombre)
                };
                let imagen = (v.e.juegos.iter().find(suyo))
                    .and_then(|j| v.caras.portada(j.imagen.as_deref()?));
                Renglon::icono(Icono::Capsula, &c.nombre)
                    .en_capsula(imagen)
                    .detalle(&c.resumen)
                    .largo()
                    .con(ui, |ui| {
                        let quitar = Redondo::nuevo(t.quitar, Icono::Basura).peligro();
                        if !c.incluida && ui.add(quitar.id(basurero(&c.id))).clicked() {
                            *por_quitar = Some(PorQuitar {
                                id: c.id.clone(),
                                nombre: c.nombre.clone(),
                                vecina: vecina(&v.e.capsulas, i),
                            });
                            v.pedir(Pedido::Preguntar(Hoja::QuitarCapsula));
                        }
                        if puesta == Some(&c.id) {
                            let ver = Blanco::nuevo(t.listo).icono(Icono::Palomita);
                            if ui.add(ver).clicked() {
                                v.pedir(Pedido::Pasar(Hoja::ComoJugar));
                            }
                        } else if sala.is_some() && ui.add(Blanco::nuevo(t.usar_capsula)).clicked()
                        {
                            usar(v, c);
                        }
                    });
            });
        }
    });
    ui.add_space(4.);
    texto(ui, t.soltar_capsula);
}

/// La que sube a su lugar si se quita, o la de arriba si era la última; de las que tienen basurero.
fn vecina(todas: &[Capsula], i: usize) -> Option<String> {
    let mia = |c: &&Capsula| !c.incluida;
    let abajo = todas[i + 1..].iter().find(mia);
    let otra = abajo.or_else(|| todas[..i].iter().rev().find(mia));
    otra.map(|c| c.id.clone())
}

/// Quitar una cápsula: sin su archivo no hay regreso.
pub fn quitar(ui: &mut Ui, v: &mut Vista, que: Option<&PorQuitar>) {
    let t = v.t;
    let Some(p) = que else { return };
    tapar_lista(ui.ctx(), id_lista());
    entrada(ui, 0, |ui| texto(ui, t.quitar_capsula_texto));
    ui.add_space(8.);
    entrada(ui, 1, |ui| {
        if peligro_o_no(ui, v, t.quitar) {
            v.mandar(Orden::QuitarCapsula(p.id.clone()));
            v.pedir(Pedido::Regresar(p.vecina.as_deref().map(basurero)));
        }
    });
}

/// Usarla en mi sala. Si enciende un programa que nunca se eligió, primero hay que elegirlo.
fn usar(v: &mut Vista, c: &Capsula) {
    if c.clase == ClaseCapsula::Programa && c.programa.is_none() {
        return v.pedir(Pedido::Elegir(ParaQue::Programa(c.id.clone())));
    }
    let orden = Orden::UsarCapsula {
        id: c.id.clone(),
        programa: None,
    };
    v.mandar_para(orden, Asunto::UsarCapsula);
    v.pedir(Pedido::Cerrar);
}

pub fn instalar(ui: &mut Ui, v: &mut Vista, que: Option<&PorInstalar>) {
    let (t, c) = (v.t, colores(ui));
    let Some(p) = que else { return };
    let capsula = &p.capsula;
    entrada(ui, 0, |ui| {
        texto(ui, &t.hecha_por(&capsula.autor, &capsula.version));
        if let Some(r) = &p.reemplaza {
            let dice = t.reemplaza_a(&r.nombre, &r.version, &r.autor);
            con_icono(ui, Icono::Atencion, &dice, c.ojo);
        }
        if !capsula.resumen.trim().is_empty() {
            texto(ui, &capsula.resumen);
        }
    });
    ui.add_space(8.);
    if p.ya_la_tengo {
        entrada(ui, 1, |ui| {
            con_icono(ui, Icono::Palomita, t.ya_la_tienes, c.bien);
            ui.add_space(12.);
            if ui.add(Gel::chico(t.entendido).activo(v.leida)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
        return;
    }
    let corre = |p: &Permiso| matches!(p, Permiso::CodigoEncerrado | Permiso::AbrirPrograma { .. });
    if !capsula.permisos.iter().any(corre) {
        entrada(ui, 1, |ui| {
            con_icono(ui, Icono::Palomita, t.solo_instrucciones, c.bien)
        });
    }
    for (i, p) in capsula.permisos.iter().enumerate() {
        entrada(ui, 2 + i, |ui| permiso(ui, v, p, c.tinta, c.ojo));
    }
    ui.add_space(12.);
    entrada(ui, 6, |ui| {
        fila(ui, |ui| {
            if ui.add(Gel::chico(t.instalar).activo(v.leida)).clicked() {
                let orden = Orden::InstalarCapsula(p.ruta.clone());
                v.mandar_para(orden, Asunto::InstalarCapsula(p.ruta.clone()));
            }
            if ui.add(Blanco::nuevo(t.ahora_no)).clicked() {
                v.pedir(Pedido::Cerrar);
            }
        });
    });
}

fn permiso(ui: &mut Ui, v: &Vista, p: &Permiso, tinta: Color32, ojo: Color32) {
    let t = v.t;
    match p {
        Permiso::Escuchar { puertos } => {
            let lista: Vec<String> = puertos.iter().map(|p| puerto(p)).collect();
            let dice = t.puertos_a_la_vista(&lista.join(", "));
            con_icono(ui, Icono::Radar, &dice, tinta);
        }
        Permiso::CodigoEncerrado => {
            con_icono(ui, Icono::Escudo, t.servidor_encerrado, tinta);
        }
        Permiso::Argumentos { lineas } => {
            con_icono(ui, Icono::Jugar, t.abre_asi, tinta);
            for l in lineas {
                recuadro(ui, l);
            }
        }
        // Es el único que corre algo sin encierro: va en otro color y con otro icono.
        Permiso::AbrirPrograma { nombre, linea, .. } => {
            con_icono(ui, Icono::Atencion, &t.abrira(nombre), ojo);
            if let Some(l) = linea {
                texto(ui, t.lo_abre_asi);
                recuadro(ui, l);
            }
        }
    }
}

/// «tcp/28900» como lo escribiría una persona.
fn puerto(p: &str) -> String {
    match p.split_once('/') {
        Some((clase, n)) => format!("{n} ({})", clase.to_uppercase()),
        None => p.to_owned(),
    }
}

pub fn programa(ui: &mut Ui, v: &mut Vista, que: Option<&PorEncender>) {
    let (t, c) = (v.t, colores(ui));
    let Some(p) = que else { return };
    entrada(ui, 0, |ui| {
        apartado(ui, t.se_va_a_correr);
        recuadro(ui, &p.orden);
    });
    entrada(ui, 1, |ui| {
        con_icono(ui, Icono::Atencion, t.programa_permisos, c.ojo)
    });
    ui.add_space(10.);
    entrada(ui, 2, |ui| {
        fila(ui, |ui| {
            if ui.add(Gel::chico(t.encender).activo(v.leida)).clicked() {
                let orden = Orden::UsarCapsula {
                    id: p.id.clone(),
                    programa: Some(p.ruta.clone()),
                };
                v.mandar_para(orden, Asunto::UsarCapsula);
                v.pedir(Pedido::Cerrar);
            }
            if ui.add(Blanco::nuevo(t.otro_archivo)).clicked() {
                v.pedir(Pedido::Elegir(ParaQue::Programa(p.id.clone())));
            }
        });
    });
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn los_puertos_se_leen() {
        assert_eq!(super::puerto("tcp/28900"), "28900 (TCP)");
        assert_eq!(super::puerto("udp/27000-27010"), "27000-27010 (UDP)");
        assert_eq!(super::puerto("raro"), "raro");
    }
}
