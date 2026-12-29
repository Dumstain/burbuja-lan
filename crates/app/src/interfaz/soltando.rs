//! Mientras se traen cápsulas arrastrando: una hoja que dice qué va a pasar si se sueltan aquí. No contesta nada, ni cierra la que esté abierta.
use super::{
    Hoja, Interfaz,
    hojas::{dos, nombre_de_archivo},
    soltados::es_capsula,
};
use crate::{
    letra::{Peso, trabajo},
    piezas::{Columna, Letrero, Pieza, capsula, que_baja},
    tema::{Estilo, letra},
};
use eframe::egui::{Context, Ui};
use std::path::Path;
use textos::Frases;

/// La columna del vidrio es más ancha que al instalar: la tapa va levantada.
const VIDRIO: f32 = 184.;
const JUNTA: f32 = 16.;

#[derive(Clone, Debug, PartialEq)]
enum Traen {
    Una(String),
    Varias(u32),
}

#[derive(Default)]
pub struct Soltando {
    letrero: Letrero,
    /// Lo último que se trajo: se sigue leyendo mientras la hoja se va.
    ultimo: Option<Traen>,
    esta: bool,
}
impl Soltando {
    /// La hoja está puesta: lo de abajo no es de ahora.
    pub fn esta(&self) -> bool {
        self.esta
    }

    pub fn mostrar(&mut self, ctx: &Context, t: &Frases) {
        let Some(traen) = &self.ultimo else { return };
        let titulo = match traen {
            Traen::Una(_) => t.sueltala,
            Traen::Varias(_) => t.sueltalas,
        };
        let alto = capsula::alto_por_soltar(que_baja(ctx.viewport_rect()));
        let llena = |ui: &mut Ui| dentro(ui, t, traen);
        if !self.letrero.mostrar(ctx, self.esta, titulo, alto, llena) {
            self.ultimo = None;
        }
    }
}

/// La cápsula abierta, con el archivo entre la tapa y el vaso, y qué se va a poder leer antes de decidir.
fn dentro(ui: &mut Ui, t: &Frases, traen: &Traen) {
    let c = Estilo::de(ui.ctx()).c;
    let (baja, alto) = (que_baja(ui.ctx().viewport_rect()), ui.available_height());
    let mut derecha = Columna::nueva(ui.available_width() - VIDRIO - JUNTA);
    let arma = |dice: &str, peso: Peso, talla: f32, renglones: usize| {
        let g = trabajo(dice, peso.id(talla), c.tinta, derecha.ancho, renglones);
        ui.painter().layout_job(g)
    };
    let (que, explica) = match traen {
        Traen::Una(nombre) => (nombre, format!("{} {}", t.todavia_nada, t.primero_ves)),
        Traen::Varias(n) => (&t.varias_capsulas(*n), t.todavia_nada.to_owned()),
    };
    let explica = arma(&explica, Peso::Normal, letra::TEXTO, usize::MAX);
    // El nombre se queda con lo que sobre.
    let caben = (alto - 8. - explica.size().y) / (letra::NOMBRE * 1.35);
    let que = arma(que, Peso::Media, letra::NOMBRE, (caben as usize).max(1));
    derecha.pon(0., Pieza::parrafo(que));
    derecha.pon(8., Pieza::parrafo(explica));
    dos(ui, derecha, JUNTA, alto, |p, columna, _| {
        capsula::por_soltar(p, columna, baja);
    });
}

impl Interfaz {
    /// Mira qué se trae arrastrando en este cuadro.
    pub(super) fn mirar_lo_que_traen(&mut self, ctx: &Context) {
        let traen = self.traen(ctx);
        self.soltando.esta = traen.is_some();
        if traen.is_some() {
            self.soltando.ultimo = traen;
            capsula::preparar(ctx);
        }
    }

    /// Solo si todo son cápsulas y soltarlas aquí las miraría: con una pregunta abierta significa otra cosa, y no todos los sistemas dicen
    /// qué archivo es antes de soltarlo.
    fn traen(&self, ctx: &Context) -> Option<Traen> {
        if self.nacer.is_some() || self.hojas.cual().is_some_and(Hoja::pregunta) {
            return None;
        }
        ctx.input(|i| {
            let archivos = &i.raw.hovered_files;
            let una = |r: &Path| es_capsula(r).then(|| nombre_de_archivo(r));
            let mut nombres = archivos.iter().map(|f| una(f.path.as_deref()?));
            let primero = nombres.next()??;
            nombres
                .all(|n| n.is_some())
                .then_some(match archivos.len() {
                    1 => Traen::Una(primero),
                    n => Traen::Varias(n as u32),
                })
        })
    }
}
