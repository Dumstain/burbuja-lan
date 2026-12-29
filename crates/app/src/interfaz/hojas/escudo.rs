//! El Escudo: a qué de esta PC puede llegar la sala, y si los juegos se ven entre sí.
use crate::{
    iconos::Icono,
    interfaz::{
        identidad,
        mandados::Asunto,
        vista::{Vista, colores, con_icono, plegado, texto},
    },
    piezas::{Blanco, Interruptor, Renglon, entrada, lista_con_respiro},
};
use comun::{
    Id as Persona,
    api::{Estado, Juego, Motivo, Orden, Puerta},
};
use eframe::egui::{Id, Ui};

#[derive(Default)]
pub struct Memo {
    /// El grupo de lo cerrado, a la vista.
    pub cerradas: bool,
    /// Quiénes oyeron el último saludo.
    pub oyeron: Option<Vec<Persona>>,
}

pub fn hoja(ui: &mut Ui, v: &mut Vista, m: &mut Memo) {
    let (t, c) = (v.t, colores(ui));
    let Some(sala) = &v.e.sala else { return };
    let escudo = &sala.escudo;
    let mut n = 0;
    for p in &escudo.bloqueados_por_windows {
        let programa = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
        entrada(ui, n, |ui| {
            con_icono(ui, Icono::Atencion, &t.firewall_bloquea(&programa), c.ojo);
            texto(ui, &t.firewall_se_arregla(&programa));
        });
        n += 1;
    }
    let abiertas: Vec<&Puerta> = escudo.puertas.iter().filter(|p| p.abierta).collect();
    entrada(ui, n, |ui| {
        if abiertas.is_empty() {
            con_icono(ui, Icono::Palomita, t.nada_a_la_vista, c.bien);
        } else {
            texto(ui, t.solo_se_llega);
        }
    });
    // Lo del sistema no se puede abrir: ya lo dice la frase de abajo.
    let cerradas: Vec<&Puerta> = escudo
        .puertas
        .iter()
        .filter(|p| !p.abierta && p.motivo != Motivo::Sistema)
        .collect();
    let (antes, otras): (Vec<&Puerta>, Vec<&Puerta>) =
        cerradas.iter().partition(|p| p.motivo == Motivo::Antes);
    let mut a_la_vista = abiertas.clone();
    if m.cerradas {
        a_la_vista.extend(antes.iter().chain(&otras));
    }
    puertas(ui, v, &abiertas, &a_la_vista, n + 1);
    n += 1 + abiertas.len();
    ui.add_space(2.);
    entrada(ui, n, |ui| {
        con_icono(ui, Icono::Candado, t.siempre_cerrado, c.suave);
        let detenidos = match escudo.detenidos {
            0 => return,
            1 => t.un_intento.to_owned(),
            n => t.intentos_detenidos(n),
        };
        ui.add_space(2.);
        con_icono(ui, Icono::Escudo, &detenidos, c.suave);
    });
    ui.add_space(8.);
    entrada(ui, n + 1, |ui| {
        let ocupado = v.mandados.esperan(&Asunto::ProbarRed);
        let boton = Blanco::nuevo(t.probar_red)
            .icono(Icono::Radar)
            .activo(!ocupado);
        if ui.add(boton).clicked() {
            m.oyeron = None;
            v.mandar_para(Orden::ProbarRed, Asunto::ProbarRed);
        }
        if let Some(quienes) = &m.oyeron {
            let nombre = |id: &Persona| identidad::llamar(v.e, *id, t);
            let nombres: Vec<String> = quienes.iter().map(nombre).collect();
            if nombres.is_empty() {
                con_icono(ui, Icono::Atencion, t.nadie_oyo, c.ojo);
            } else {
                con_icono(
                    ui,
                    Icono::Palomita,
                    &t.te_oyeron(&nombres.join(", ")),
                    c.bien,
                );
            }
        }
    });

    if cerradas.is_empty() {
        return;
    }
    ui.add_space(8.);
    entrada(ui, n + 2, |ui| {
        let mut nombres: Vec<&str> = cerradas.iter().map(|p| p.programa.as_str()).collect();
        nombres.sort_unstable();
        nombres.dedup();
        let id = Id::unique("puertas-cerradas");
        let dice = t.siguen_cerrados(&nombres.join(", "));
        plegado(ui, &dice, id, &mut m.cerradas);
        if m.cerradas {
            if !antes.is_empty() {
                puertas(ui, v, &antes, &a_la_vista, 0);
                texto(ui, t.cerrado_al_entrar);
                ui.add_space(6.);
            }
            puertas(ui, v, &otras, &a_la_vista, antes.len());
        }
    });
}

/// Cuál de mis juegos es ese programa: el de la sala, o el que se llama igual.
fn juego<'a>(e: &'a Estado, p: &Puerta) -> Option<&'a Juego> {
    let de_sala = e.sala.as_ref().and_then(|s| s.juego.as_ref()?.mio.as_ref());
    let es = |j: &&Juego| {
        (p.motivo == Motivo::Sala && Some(&j.id) == de_sala)
            || j.nombre.eq_ignore_ascii_case(&p.programa)
    };
    e.juegos.iter().find(es)
}

/// Para lo que no tiene portada. El motor no distingue un juego de otro programa abierto por la persona: es juego si es lo de
/// la sala o si está entre los suyos.
fn icono(e: &Estado, p: &Puerta) -> Icono {
    if !p.abierta {
        Icono::Candado
    } else if p.motivo == Motivo::Sala || juego(e, p).is_some() {
        Icono::Mando
    } else {
        Icono::Ventana
    }
}

/// Una parte de la lista. `a_la_vista`: todos los renglones que se dibujan, en su orden, porque se pasan de un grupo al otro. Lo que
/// no se enseña no cuenta: cualquier programa abre y cierra puertos a cada rato, y nada se mueve por eso.
fn puertas(ui: &mut Ui, v: &mut Vista, cuales: &[&Puerta], a_la_vista: &[&Puerta], desde: usize) {
    let claves = a_la_vista.iter().map(|p| (p.puerto, p.udp, p.abierta));
    lista_con_respiro(ui, Id::unique("puertas"), claves, |ui| {
        for (i, p) in cuales.iter().enumerate() {
            entrada(ui, desde + i, |ui| {
                let clase = if p.udp { "UDP" } else { "TCP" };
                let puerto = format!("{} ({clase})", p.puerto);
                let imagen = juego(v.e, p).and_then(|j| v.caras.portada(j.imagen.as_deref()?));
                Renglon::icono(icono(v.e, p), &p.programa)
                    .portada(imagen)
                    .detalle(&puerto)
                    .con(ui, |ui| {
                        let mut abierta = p.abierta;
                        let nombre = format!("{}, {puerto}", p.programa);
                        if ui.add(Interruptor::nuevo(&mut abierta, &nombre)).changed() {
                            v.mandar(Orden::Puerta {
                                puerto: p.puerto,
                                udp: p.udp,
                                abierta,
                            });
                        }
                    });
            });
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::api::Motor;

    #[test]
    fn el_mando_es_para_los_juegos_y_el_candado_para_lo_cerrado() {
        let e = mentira::Mentira::escena("escudo").unwrap().estado();
        let que = |programa: &str, abierta, motivo| {
            let p = Puerta {
                puerto: 1,
                udp: false,
                programa: programa.into(),
                abierta,
                motivo,
                tocada: false,
            };
            icono(&e, &p)
        };
        assert_eq!(que("cualquiera", true, Motivo::Sala), Icono::Mando);
        assert_eq!(que("carrera lunar", true, Motivo::Programa), Icono::Mando);
        assert_eq!(
            que("Música en la red", true, Motivo::Programa),
            Icono::Ventana
        );
        assert_eq!(
            que("Impresora de la casa", true, Motivo::Mano),
            Icono::Ventana
        );
        for m in [Motivo::Sala, Motivo::Trabajo, Motivo::Sistema] {
            assert_eq!(que("Carrera Lunar", false, m), Icono::Candado);
        }
    }
}
