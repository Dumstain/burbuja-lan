//! Cómo jugar con la cápsula de la sala: los pasos, y cómo va su servidor.
use super::{Hoja, Memoria, compartir, emulador};
use crate::{
    iconos::{self, Icono, TRAZO},
    interfaz::{
        identidad,
        mandados::Asunto,
        vista::{
            Pedido, Vista, apartado, colores, con_icono, copiar, fila, plegado, recuadro_hasta,
            texto,
        },
    },
    letra::{Peso, trabajo},
    piezas::{Blanco, Gel, entrada, poner, renglon_de},
    tema::{Estilo, letra},
    vidrio::Vidrio,
};
use comun::api::{CapsulaEnSala, Entrada, Estado, EstadoServidor, Orden, Paso, Sala};
use eframe::egui::{Align, Align2, Id, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};

pub fn que_juego(e: &Estado) -> &str {
    let Some(s) = &e.sala else { return "" };
    let juego = s.juego.as_ref().map(|j| j.nombre.as_str());
    juego
        .or(s.capsula.as_ref().map(|c| c.nombre.as_str()))
        .unwrap_or("")
}

/// Cuántos renglones del servidor se enseñan: los últimos.
const RENGLONES: usize = 40;

pub fn hoja(ui: &mut Ui, v: &mut Vista, m: &mut Memoria) {
    let (t, c) = (v.t, colores(ui));
    let Some(sala) = &v.e.sala else { return };
    let Some(capsula) = &sala.capsula else { return };
    // Los pasos solo hacen falta si Burbuja no puede. Entonces van primero.
    let tropezo = emulador::tropiezo(ui, v, sala);
    if tropezo {
        apartado(ui, t.pasos_a_mano);
        // Lo demás ya lo hizo Burbuja, o lo dice el tropiezo.
        let hay = capsula.pasos.iter().any(|p| p.a_mano);
        los_pasos(ui, v, sala, capsula, hay);
        ui.add_space(10.);
    }
    if sala.oferta.is_some() || capsula.entrada == Entrada::FaltaCapsula {
        entrada(ui, 0, |ui| compartir::conseguir(ui, v));
        ui.add_space(10.);
    }
    if capsula.reparto.is_some() {
        entrada(ui, 0, |ui| compartir::compartir(ui, v));
        ui.add_space(10.);
    }
    if let Some(p) = &sala.piloto {
        emulador::hoja(ui, v, sala, p);
        if !tropezo {
            let abiertos = &mut m.pasos_abiertos;
            plegado(ui, t.pasos_a_mano, Id::unique("pasos-a-mano"), abiertos);
        }
        ui.add_space(6.);
    }
    if let Some(estado) = capsula.servidor {
        entrada(ui, 0, |ui| {
            let (icono, dice, color) = match estado {
                EstadoServidor::Encendiendo => (Icono::Radar, t.servidor_encendiendo, c.suave),
                EstadoServidor::Listo => (Icono::Palomita, t.servidor_listo, c.bien),
                EstadoServidor::Cayo => (Icono::Atencion, t.servidor_cayo, c.mal),
            };
            con_icono(ui, icono, dice, color);
        });
        ui.add_space(6.);
    }
    let van = match sala.piloto {
        Some(_) => m.pasos_abiertos && !tropezo,
        None => true,
    };
    if van {
        los_pasos(ui, v, sala, capsula, false);
    }
    let otro_juego = if sala.soy_anfitrion {
        t.cambiar_juego
    } else if sala.juego.as_ref().is_some_and(|j| j.mio.is_some()) {
        t.no_es_programa
    } else {
        return;
    };
    let registro = &mut m.registro_abierto;
    ui.add_space(6.);
    entrada(ui, 2 + capsula.pasos.len(), |ui| {
        fila(ui, |ui| {
            let cayo = capsula.servidor == Some(EstadoServidor::Cayo);
            if sala.soy_anfitrion && cayo && ui.add(Gel::chico(t.volver_a_encender)).clicked() {
                let orden = Orden::UsarCapsula {
                    id: capsula.id.clone(),
                    programa: None,
                };
                v.mandar_para(orden, Asunto::UsarCapsula);
            }
            if ui.add(Blanco::nuevo(otro_juego)).clicked() {
                m.juegos.en_capsulas(false);
                v.pedir(Pedido::Pasar(Hoja::Juegos));
            }
            if !sala.soy_anfitrion {
                return;
            }
            if ui
                .add(Blanco::nuevo(t.soltar_de_burbuja).peligro())
                .clicked()
            {
                v.mandar(Orden::SoltarCapsula);
                v.pedir(Pedido::Cerrar);
            }
        });
    });
    if sala.soy_anfitrion && !capsula.registro.is_empty() {
        entrada(ui, 3 + capsula.pasos.len(), |ui| {
            lo_que_dice(ui, t.dice_el_servidor, &capsula.registro, registro)
        });
    }
}

fn los_pasos(ui: &mut Ui, v: &Vista, sala: &Sala, capsula: &CapsulaEnSala, solo_a_mano: bool) {
    let t = v.t;
    // Mientras nadie aloje son los de quien abrió la burbuja, y parecería que ya hay partida. Un servidor sí tiene de quién ser.
    let nadie = sala.puedo_alojar || sala.cierra_para_alojar;
    if nadie && capsula.servidor.is_none() {
        let de = identidad::en_medio(v.e, sala.anfitrion, t);
        let suyos = t.si_aloja(&de);
        let dice = if sala.soy_anfitrion {
            t.si_alojas_tu
        } else {
            &suyos
        };
        entrada(ui, 0, |ui| texto(ui, dice));
        ui.add_space(6.);
    }
    let van = capsula.pasos.iter().filter(|p| p.a_mano || !solo_a_mano);
    for (i, p) in van.enumerate() {
        // Dos pasos pueden copiar lo mismo.
        ui.push_id(i, |ui| entrada(ui, 1 + i, |ui| paso(ui, v, i + 1, p)));
        ui.add_space(4.);
    }
}

/// Lo que dice el servidor, al final. Al abrirlo la hoja baja hasta él: si no, abajo no se nota que haya salido algo.
fn lo_que_dice(ui: &mut Ui, titulo: &str, registro: &[String], abierto: &mut bool) {
    let antes = *abierto;
    let arriba = ui.cursor().min;
    plegado(ui, titulo, Id::unique("registro"), abierto);
    if !*abierto {
        return;
    }
    let desde = registro.len().saturating_sub(RENGLONES);
    let ultimos = registro.iter().skip(desde);
    let ultimos: Vec<&str> = ultimos.map(|l| l.get(..400).unwrap_or(l)).collect();
    let r = recuadro_hasta(ui, &ultimos.join("\n"), RENGLONES * 2);
    if !antes {
        let todo = Rect::from_min_max(arriba, r.rect.max);
        ui.scroll_to_rect(todo, Some(Align::Min));
    }
}

/// Un paso con su número en una gota, y a la derecha lo que convenga copiar.
fn paso(ui: &mut Ui, v: &Vista, n: usize, p: &Paso) {
    const GOTA: f32 = 34.;
    let e = Estilo::de(ui.ctx());
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 14.;
        let (caja, _) = ui.allocate_exact_size(Vec2::splat(GOTA), Sense::hover());
        let pintor = ui.painter();
        Vidrio {
            filo: (1., e.c.linea),
            ..Vidrio::liso(GOTA / 2., e.c.clara)
        }
        .pintar(pintor, &e.vidriera, caja);
        let numero = n.to_string();
        let g = renglon_de(pintor, &numero, Peso::Media, letra::TEXTO, e.c.honda, GOTA);
        let centro = Align2::CENTER_CENTER;
        poner(pintor, caja.center(), centro, g, letra::TEXTO, e.c.honda);

        // Lo que se copia va debajo del texto, entero: es lo que hay que escribir en el juego.
        ui.vertical(|ui| {
            let fuente = Peso::Normal.id(letra::TEXTO);
            let ancho = ui.available_width();
            let texto = trabajo(p.texto.as_str(), fuente, e.c.tinta, ancho, 12);
            let g = ui.painter().layout_job(texto);
            let (caja, r) =
                ui.allocate_exact_size(vec2(ancho, g.size().y.max(GOTA - 4.)), Sense::hover());
            r.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{n}. {}", p.texto)));
            let arriba = if g.size().y < GOTA {
                (GOTA - g.size().y) / 2. + 1.
            } else {
                4.
            };
            let donde = pos2(caja.left(), caja.top() + arriba);
            ui.painter().galley(donde, g, e.c.tinta);
            if let Some(que) = &p.copiar {
                ui.add_space(2.);
                fila(ui, |ui| {
                    // El propio botón enseña lo que copia; el lector de pantalla dice qué hace.
                    let r = copiar(ui, que, Icono::Copiar, que, false);
                    r.widget_info(|| {
                        WidgetInfo::labeled(Role::Button, true, format!("{} {que}", v.t.copiar))
                    });
                });
            }
        });
    });
}

/// El punto de color del servidor en la pastilla del juego.
pub fn luz(ui: &Ui, centro: eframe::egui::Pos2, estado: EstadoServidor) {
    let e = Estilo::de(ui.ctx());
    let (icono, color) = match estado {
        EstadoServidor::Encendiendo => (Icono::Radar, e.c.suave),
        EstadoServidor::Listo => (Icono::Palomita, e.c.bien),
        EstadoServidor::Cayo => (Icono::Atencion, e.c.mal),
    };
    let caja = Rect::from_center_size(centro, Vec2::splat(22.));
    iconos::pintar(ui.painter(), icono, caja.center(), 22., TRAZO, color);
}
