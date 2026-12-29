//! La partida en el emulador que maneja Burbuja, arriba de los pasos: con qué juego, quién está y qué le falta a cada quien.
use crate::{
    iconos::Icono,
    interfaz::{
        identidad, palabras,
        partida::{self, Sigue},
        vista::{Vista, apartado, colores, con_icono, recuadro_hasta, texto},
    },
    piezas::{Blanco, Renglon, ajuste, entrada, lista},
};
use comun::api::{Partida, PasoPiloto, Piloto, Sala, Tropiezo};
use eframe::egui::{Id, Ui};

/// Lo más que se enseña de lo que pregunta el emulador.
const RENGLONES: usize = 12;

/// Lo que se atravesó, si algo se atravesó.
pub fn tropiezo(ui: &mut Ui, v: &Vista, s: &Sala) -> bool {
    let Some(p) = &s.piloto else { return false };
    let PasoPiloto::Tropezo(que) = &p.paso else {
        return false;
    };
    entrada(ui, 0, |ui| {
        let dice = partida::tropiezo(que, p.emulador.nombre(), v.t);
        con_icono(ui, Icono::Atencion, &dice, colores(ui).ojo);
        if let Tropiezo::Pregunta(pregunta) = que {
            ui.add_space(4.);
            recuadro_hasta(ui, pregunta, RENGLONES);
        }
        if *que == Tropiezo::SinPermiso {
            texto(ui, v.t.si_es_de_administrador);
        }
    });
    ui.add_space(10.);
    true
}

pub fn hoja(ui: &mut Ui, v: &mut Vista, s: &Sala, p: &Piloto) {
    let t = v.t;
    entrada(ui, 0, |ui| mi_juego(ui, v, s, p));
    if let Some(x) = &p.partida {
        entrada(ui, 1, |ui| la_sala(ui, v, s, x));
    }
    if p.solo_ese {
        entrada(ui, 2, |ui| {
            texto(ui, &t.solo_ese_juego(p.emulador.nombre()));
        });
        ui.add_space(10.);
    }
}

fn mi_juego(ui: &mut Ui, v: &mut Vista, s: &Sala, p: &Piloto) {
    let (t, yo) = (v.t, v.e.yo.id);
    let alojo = palabras::aloja(s, yo);
    // Con la sala abierta el emulador ya tiene el suyo: cambiarlo aquí no haría nada, salvo que con ese no pueda jugar.
    let me_falta = partida::me_falta(s, yo);
    let en_uso = match p.paso {
        PasoPiloto::Abriendo | PasoPiloto::Empezando => true,
        PasoPiloto::EnSala => !me_falta,
        PasoPiloto::Quieto | PasoPiloto::Tropezo(_) => false,
    };
    let archivo = p.archivo.as_deref();
    // Quien ya entró, o está entrando, no tiene nada que cambiar. Si no eligió ninguno, Dolphin lo busca en su lista.
    let encontro = partida::suyo(s, yo).is_some_and(partida::esta_bien) && !p.solo_ese;
    if !alojo && (encontro || en_uso) {
        let dice = match archivo {
            _ if encontro => t.lo_encontro(p.emulador.nombre()),
            Some(archivo) => t.tu_juego_es(archivo),
            None => return,
        };
        con_icono(ui, Icono::Mando, &dice, colores(ui).suave);
        ui.add_space(8.);
        return;
    }
    let dice = archivo.map_or(t.elegir_mi_juego, |_| t.elegir_otro);
    ajuste(
        ui,
        t.tu_juego,
        Some(archivo.unwrap_or(t.sin_elegir)),
        |ui| {
            let boton = Blanco::nuevo(dice).activo(!en_uso);
            let r = ui.add(boton.id(Id::unique("mi-juego")));
            if r.clicked() {
                // Si por eso no podía jugar, con el nuevo entra. Con otra versión de Dolphin, ni así.
                v.elegir_mi_juego(match me_falta && !partida::otra_version(s, yo) {
                    true => Sigue::Entrar,
                    false => Sigue::Nada,
                });
            }
            r
        },
    );
    if en_uso {
        texto(ui, &t.para_cambiarlo(p.emulador.nombre()));
    }
    ui.add_space(8.);
}

fn la_sala(ui: &mut Ui, v: &mut Vista, s: &Sala, x: &Partida) {
    let (t, c, yo) = (v.t, colores(ui), v.e.yo.id);
    if let Some(titulo) = &x.juego {
        apartado(ui, &t.van_a_jugar(titulo));
    }
    let mio = partida::suyo(s, yo).filter(|_| !palabras::aloja(s, yo));
    if let Some(dice) = mio.and_then(|p| partida::lo_mio(&p.como, v.e, s, t)) {
        let (icono, color) = match partida::me_falta(s, yo) {
            true => (Icono::Atencion, c.ojo),
            false => (Icono::Mando, c.suave),
        };
        con_icono(ui, icono, &dice, color);
        ui.add_space(4.);
    }
    lista(ui, |ui| {
        for p in &x.gente {
            let nombre = p
                .quien
                .map_or(p.nombre.clone(), |id| identidad::sin_confundir(v.e, id, t));
            let (dice, mal) = match p.quien {
                Some(id) if palabras::aloja(s, id) => (t.aloja_la_partida.into(), false),
                _ => partida::junto_a(s, p, yo, t),
            };
            let foto = if p.quien == Some(yo) {
                Some(&v.e.yo.foto)
            } else {
                let suyo = s.gente.iter().find(|m| Some(m.id) == p.quien);
                suyo.map(|m| &m.foto)
            };
            let r = match foto {
                Some(f) => Renglon::persona(v.cara(f), &nombre),
                None => Renglon::icono(Icono::Persona, &nombre),
            };
            let color = if mal {
                c.ojo
            } else if partida::esta_bien(p) {
                c.bien
            } else {
                c.suave
            };
            r.detalle_de(&dice, color).ver(ui);
        }
    });
    if let Some(dice) = partida::retraso(x, t) {
        ui.add_space(4.);
        con_icono(ui, Icono::Mando, &dice, c.suave);
    }
    ui.add_space(10.);
}
