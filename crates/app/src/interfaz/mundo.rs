//! Lleva el escenario a la escena: pone, mueve y quita burbujas, y atiende los toques sobre ellas. Solo manda lo que
//! cambió desde el cuadro anterior.
use super::{
    caras::Caras,
    escenario::{Escenario, Hebra, Puesto, Quien, Reparto},
};
use crate::{
    fondo::Fondo,
    piezas::{Toque, dura_dicho},
    tema::Estilo,
};
use comun::{
    Id as Persona,
    api::{Estado, Foto, Motor},
};
use eframe::egui::{
    Context, Id, PointerButton, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2,
};
use escena::{AGUA, Hilo, Lugar, MEMBRANA_CHICA, Poner, TAN};
use std::collections::HashMap;
use textos::Frases;

struct Puesta {
    puesto: Puesto,
    /// La foto que ya se le mandó a la gráfica.
    con_foto: Option<Foto>,
}

/// Lo que alguien dijo hace poco.
pub struct Dicho {
    pub de: Quien,
    pub texto: String,
    pub desde: f64,
}

#[derive(Default)]
pub struct Mundo {
    reparto: Reparto,
    pub ahora: Escenario,
    puestas: HashMap<Quien, Puesta>,
    hebras: HashMap<Quien, Hebra>,
    pub dichos: Vec<Dicho>,
    /// A quién se está arrastrando.
    mano: Option<Quien>,
    /// Dónde quedó cada tarjeta: ver [`super::rotulos`].
    pub tarjetas: HashMap<Quien, super::rotulos::Colgada>,
    pub cuenta_tarjetas: u64,
}

/// Lo que la persona hizo sobre el mar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesto {
    Toco(Quien, Rect),
    /// La soltó dentro de mi burbuja.
    Metio(Persona),
}

/// Un hilo por persona; el bit alto ya lo usa la clave.
pub fn clave_hilo(q: Quien) -> u64 {
    q.clave()
}

impl Mundo {
    #[cfg(test)]
    pub fn cuantos(&self) -> usize {
        self.puestas.len() + self.hebras.len() + self.dichos.len() + self.tarjetas.len()
    }

    /// De qué lado se ve a alguien: -1 izquierda, 1 derecha. Quien no se ve, en medio.
    pub fn lado(&self, de: Persona) -> f32 {
        let suyo = |p: &&Puesto| p.quien == Quien::Persona(de);
        let puesto = self.ahora.puestos.iter().find(suyo);
        puesto.map_or(0., |p| (p.sitio.lugar.0 * 2.5).clamp(-1., 1.))
    }

    /// Calcula el escenario de este estado y manda los cambios a la escena. `aviso`: lo que tapa el que espera respuesta.
    pub fn poner(
        &mut self,
        e: &Estado,
        t: &Frases,
        (medida, aviso): (Vec2, Option<Rect>),
        fondo: &Fondo,
        caras: &mut Caras,
        motor: &dyn Motor,
    ) {
        let aspecto = medida.x / medida.y.max(1.);
        let mut nuevo = self.reparto.acomodar(e, t, aspecto);
        if let Some(aviso) = aviso.filter(|_| !nuevo.abierta) {
            nuevo.hacer_lugar(aviso, medida);
        }
        self.montar(nuevo, fondo, caras, motor);
    }

    pub fn montar(
        &mut self,
        nuevo: Escenario,
        fondo: &Fondo,
        caras: &mut Caras,
        motor: &dyn Motor,
    ) {
        let abre = nuevo.abierta && !self.ahora.abierta;
        let cierra = !nuevo.abierta && self.ahora.abierta;
        fondo.con(|s| {
            // Antes que las burbujas: así la membrana sale de donde estoy y ellas la siguen.
            if abre {
                s.abrir();
            } else if cierra {
                s.reventar();
            }
            for p in &nuevo.puestos {
                let antes = self.puestas.get(&p.quien).map(|x| &x.puesto);
                if antes.is_some_and(|a| igual_en_la_escena(a, p)) {
                    continue;
                }
                s.poner(
                    p.quien.clave(),
                    Poner {
                        desde: desde_donde(p, &nuevo),
                        lugar: Some(p.sitio.lugar),
                        radio: Some(p.sitio.radio),
                        prof: Some(p.sitio.prof),
                        brillo: Some(p.brillo),
                        alfa: Some(1.),
                        aro: Some((AGUA, p.aro)),
                        membrana: Some(p.membrana),
                        fija: None,
                    },
                );
            }
            let sigue = |q: &Quien| nuevo.puestos.iter().any(|p| p.quien == *q);
            for q in self.puestas.keys().filter(|q| !sigue(q)) {
                s.quitar(q.clave());
            }
            for h in &nuevo.hebras {
                if self.hebras.get(&h.hasta) != Some(h) {
                    let hilo = Hilo {
                        fuerza: h.fuerza,
                        trafico: h.trafico,
                        color: h.color,
                    };
                    s.hilo(clave_hilo(h.hasta), h.desde.clave(), h.hasta.clave(), hilo);
                }
            }
            for q in self.hebras.keys() {
                if !nuevo.hebras.iter().any(|h| h.hasta == *q) {
                    s.soltar_hilo(clave_hilo(*q));
                }
            }
            s.anillo(nuevo.anillo);
            let (color, fuerza) = nuevo.aviso.unwrap_or((AGUA, 0.));
            s.aviso_membrana(color, fuerza);
        });
        let mut antes = std::mem::take(&mut self.puestas);
        for p in &nuevo.puestos {
            let mut con_foto = antes.remove(&p.quien).and_then(|a| a.con_foto);
            if con_foto != p.foto {
                match &p.foto {
                    // Mientras llega la nueva se queda la que tenía.
                    Some(f) => {
                        if let Some(px) = caras.pixeles(f, motor) {
                            fondo.retratar(p.quien.clave(), Some(px));
                            con_foto = p.foto.clone();
                        }
                    }
                    None => {
                        fondo.retratar(p.quien.clave(), None);
                        con_foto = None;
                    }
                }
            }
            let puesto = p.clone();
            self.puestas.insert(p.quien, Puesta { puesto, con_foto });
        }
        self.hebras = nuevo.hebras.iter().map(|h| (h.hasta, *h)).collect();
        self.tarjetas.retain(|q, _| {
            nuevo
                .puestos
                .iter()
                .any(|p| p.quien == *q && p.llama.is_some())
        });
        self.ahora = nuevo;
    }

    pub fn dijo(&mut self, de: Quien, texto: String, ahora: f64) {
        // Un dicho nuevo de la misma persona toma el lugar del anterior.
        self.dichos.retain(|d| d.de != de);
        self.dichos.push(Dicho {
            de,
            texto,
            desde: ahora,
        });
        let tope = self.dichos.len().saturating_sub(8);
        self.dichos.drain(..tope);
    }

    pub fn limpiar_dichos(&mut self, ahora: f64) {
        self.dichos
            .retain(|d| ahora - d.desde < dura_dicho(&d.texto) as f64 + 0.5);
    }

    /// Alguien toca: la membrana ondula desde su lado.
    pub fn golpe(&self, de: Persona, fondo: &Fondo) {
        let puesto = self
            .ahora
            .puestos
            .iter()
            .find(|p| p.quien == Quien::Persona(de));
        let (x, y) = puesto.map_or((1., 0.2), |p| p.sitio.lugar);
        fondo.con(|s| s.golpear(x, y));
    }

    /// Las burbujas que se tocan, se arrastran y reciben el foco. Va antes de todo lo que flota encima.
    pub fn tocar(&mut self, ui: &Ui, fondo: &Fondo, t: &Frases, tapado: bool) -> Option<Gesto> {
        let mut gesto = None;
        let mut encima = None;
        let puntero = ui.input(|i| i.pointer.interact_pos());
        for p in &self.ahora.puestos {
            let Some(l) = fondo.con(|s| s.lugar(p.quien.clave())).flatten() else {
                continue;
            };
            let k = if p.membrana { MEMBRANA_CHICA } else { 1. };
            let caja = Rect::from_center_size(pos2(l.x, l.y), Vec2::splat(2. * l.r * k));
            // Con una hoja abierta se pueden tocar, pero el tabulador se queda en la hoja.
            let sentido = match (tapado, p.se_arrastra) {
                (true, _) => Sense::CLICK,
                (_, true) => Sense::click_and_drag(),
                _ => Sense::click(),
            };
            let (id, dice) = (id_de(p.quien), nombre_entero(p, t));
            let t = Toque::con_sentido(ui, caja, id, true, sentido, || {
                WidgetInfo::labeled(Role::Button, true, &dice)
            });
            // La zona es un cuadro y la burbuja un círculo: en las esquinas no hay nada que tocar.
            let atina = |q: Pos2| q.distance(caja.center()) < (l.r * k * 1.04).max(22.);
            let sobre = puntero.is_some_and(atina);
            if (t.r.hovered() && sobre) || t.foco > 0.5 {
                encima = Some(p.quien);
            }
            // Con el teclado o un lector de pantalla no importa dónde ande el ratón.
            if t.r.clicked() && (sobre || !t.r.clicked_by(PointerButton::Primary)) {
                gesto = Some(Gesto::Toco(p.quien, caja));
            }
            let quien = p.quien;
            if t.r.drag_started() && sobre {
                self.mano = Some(quien);
                // En la mano va delante de todas; al soltarla vuelve a su distancia.
                acercar(fondo, quien, AL_FRENTE);
            }
            if self.mano == Some(quien) {
                if let (true, Some(q)) = (t.r.dragged(), puntero) {
                    fondo.con(|s| {
                        s.tomar(quien.clave(), q.x, q.y);
                        let fuerza = if s.dentro(q.x, q.y) { 0.6 } else { 0.25 };
                        s.aviso_membrana(AGUA, fuerza);
                    });
                    encima = Some(quien);
                } else {
                    self.mano = None;
                    acercar(fondo, quien, p.sitio.prof);
                    let dentro = puntero.is_some_and(|q| {
                        fondo.con(|s| {
                            s.soltar(quien.clave());
                            s.dentro(q.x, q.y)
                        }) == Some(true)
                    });
                    if let (true, Quien::Persona(id)) = (dentro, quien) {
                        gesto = Some(Gesto::Metio(id));
                    }
                }
            }
            let e = Estilo::de(ui.ctx());
            t.anillo(ui.painter(), &e, caja, l.r * k);
        }
        fondo.con(|s| s.resaltar(encima.map(Quien::clave)));
        gesto
    }
}

const AL_FRENTE: f32 = 6.6;
fn acercar(fondo: &Fondo, q: Quien, prof: f32) {
    let cambio = Poner {
        prof: Some(prof),
        ..Default::default()
    };
    fondo.con(|s| s.poner(q.clave(), cambio));
}

pub fn id_de(q: Quien) -> Id {
    Id::unique(("burbuja", q.clave()))
}

/// Dónde está y dónde va a quedar una burbuja, en puntos de la ventana.
#[derive(Clone, Copy, Debug)]
pub struct Donde {
    pub ahora: Lugar,
    pub meta: Pos2,
    pub meta_r: f32,
}
impl Donde {
    /// De 0 a 1: ya llegó a su lugar. Lo que cuelga de una burbuja espera a que deje de viajar.
    pub fn llego(&self) -> f32 {
        let falta = pos2(self.ahora.x, self.ahora.y).distance(self.meta);
        (1. - (falta - 24.) / 40.).clamp(0., 1.)
    }
}

pub fn donde(ctx: &Context, fondo: &Fondo, p: &Puesto) -> Option<Donde> {
    let k = if p.membrana { MEMBRANA_CHICA } else { 1. };
    let alto = ctx.viewport_rect().height();
    fondo
        .con(|s| {
            let mut ahora = s.lugar(p.quien.clave())?;
            ahora.r *= k;
            let (x, y) = s.a_ventana(p.sitio.lugar.0, p.sitio.lugar.1);
            Some(Donde {
                ahora,
                meta: pos2(x, y),
                meta_r: p.sitio.radio * k / TAN * alto / 2.,
            })
        })
        .flatten()
}

fn nombre_entero(p: &Puesto, t: &Frases) -> String {
    let insignia = p.insignia.map(|i| i.dice(t));
    let partes = [Some(p.nombre.as_str()), p.detalle.as_deref(), insignia];
    partes.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// De dónde sale alguien que no estaba: si entra a la burbuja, de fuera de ella; si está fuera, de la orilla del mar.
fn desde_donde(p: &Puesto, esc: &Escenario) -> Option<(f32, f32)> {
    let (x, y) = p.sitio.lugar;
    match p.quien {
        Quien::Persona(_) if esc.abierta => Some((if x < 0. { -0.52 } else { 0.52 }, y * 0.6)),
        // Suben desde el horizonte, cerca de su lugar.
        Quien::Persona(_) if p.brillo > 0. => Some((x * 1.25, y - 0.10)),
        _ => None,
    }
}

fn igual_en_la_escena(a: &Puesto, b: &Puesto) -> bool {
    (a.sitio, a.brillo, a.aro, a.membrana) == (b.sitio, b.brillo, b.aro, b.membrana)
}
