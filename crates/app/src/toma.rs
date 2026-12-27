//! Burbuja entera en el estudio: la interfaz de verdad con el motor de mentira y un reloj que avanza lo que se le diga.
use crate::{
    estudio::Estudio,
    interfaz::{Interfaz, caras::Caras, servicios::Servicios},
    piezas::{Techo, techo},
    tema::medida,
};
use anyhow::Context as _;
use comun::api::{Estado, Foto, Idioma, Motor, Orden, Resultado, Suceso};
use eframe::egui::{Id, Order, Pos2, Ui, Vec2, emath::TSTransform, layers::ShapeIdx, vec2};
use mentira::Mentira;
use std::{
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    time::Duration,
};

pub type Retoque = fn(&mut Estado);

/// El motor de mentira con el estado cambiado a gusto, para situaciones que sus escenas no traen.
struct Retocado {
    mentira: Arc<Mentira>,
    retoque: Retoque,
}
impl Motor for Retocado {
    fn estado(&self) -> Arc<Estado> {
        let mut e = (*self.mentira.estado()).clone();
        (self.retoque)(&mut e);
        Arc::new(e)
    }
    fn mandar(&self, orden: Orden) -> Receiver<Resultado> {
        self.mentira.mandar(orden)
    }
    fn sucesos(&self) -> Vec<Suceso> {
        self.mentira.sucesos()
    }
    fn imagen(&self, foto: &Foto) -> Option<PathBuf> {
        self.mentira.imagen(foto)
    }
    fn al_cambiar(&self, aviso: Arc<dyn Fn() + Send + Sync>) {
        self.mentira.al_cambiar(aviso);
    }
    fn apagar(&self) {}
}

pub struct Toma {
    pub estudio: Estudio,
    pub mentira: Arc<Mentira>,
    pub interfaz: Interfaz,
    /// Cuánto se apartan la orilla, el techo y los avisos para dejar solo el mar: 0 en su sitio, 1 fuera de la vista.
    pub retiro: f32,
    /// Cuánto se ven los nombres y todo lo que se lee sobre el mar, de 0 a 1.
    pub letreros: f32,
    /// Qué tanto se ve de grande mi burbuja abierta: 1 es su tamaño y menos es más lejos.
    pub cerca: f32,
}

/// Cómo se quiere la toma.
pub struct Plan<'a> {
    /// Una de `mentira::ESCENAS`.
    pub escena: &'a str,
    pub medida: Vec2,
    pub densidad: f32,
    pub idioma: Idioma,
    pub retoque: Retoque,
    pub servicios: Box<dyn Servicios>,
}

impl Toma {
    pub fn nueva(p: Plan) -> anyhow::Result<Toma> {
        let retoque = p.retoque;
        Self::con_motor(p, |mentira| Arc::new(Retocado { mentira, retoque }))
    }

    /// Con un motor propio, armado a partir de la escena que pide el plan. El retoque no se usa.
    pub fn con_motor(
        p: Plan,
        motor: impl FnOnce(Arc<Mentira>) -> Arc<dyn Motor>,
    ) -> anyhow::Result<Toma> {
        let mentira = Mentira::escena(p.escena)
            .map(Arc::new)
            .with_context(|| format!("no conozco la escena «{}»", p.escena))?;
        let ajustes = comun::api::Ajustes {
            idioma: p.idioma,
            leyo_confianza: true,
            ..mentira.estado().ajustes.clone()
        };
        mentira.mandar(Orden::Ajustar(ajustes));
        let estudio = Estudio::nuevo(p.medida, p.densidad)?;
        let motor = motor(mentira.clone());
        let caras = Caras::inmediatas(estudio.ctx());
        estudio.fondo.con(|e| e.calidad(escena::Calidad::Alta));
        Ok(Toma {
            interfaz: Interfaz::nueva(motor, p.servicios, caras),
            estudio,
            mentira,
            retiro: 0.,
            letreros: 1.,
            cerca: 1.,
        })
    }

    /// Avanza `dt` segundos y dibuja un cuadro.
    pub fn cuadro(&mut self, dt: f32) {
        self.mentira.avanzar(Duration::from_secs_f32(dt));
        let ahora = self.estudio.reloj();
        self.interfaz.logica(self.estudio.ctx(), ahora);
        let (i, retiro) = (&mut self.interfaz, self.retiro.clamp(0., 1.));
        let (cerca, medida) = (self.cerca.clamp(0.05, 1.), self.estudio.medida());
        // Con cero, egui no pinta nada: tampoco la escena.
        let letreros = self.letreros.clamp(0.001, 1.);
        self.estudio.cuadro(dt, |ui, fondo| {
            // La escena no hace caso de esta opacidad: solo lo que va encima.
            ui.multiply_opacity(letreros);
            i.cuadro(ui, fondo);
            let del_mar = cuantas(ui);
            let t = i.frases();
            let frase = i.frase();
            techo(
                ui,
                Techo {
                    frase: &frase,
                    minimizar: t.minimizar,
                    agrandar: t.agrandar,
                    cerrar: t.cerrar,
                    agrandada: false,
                },
            );
            if retiro > 0. {
                retirar(ui, del_mar, retiro);
            }
            if cerca < 1. {
                // La escena encoge la burbuja cuando la ventana es más angosta que 1.25 veces su alto. Aquí ya todo está
                // acomodado y falta pintarlo, así que solo cambia ella.
                fondo.con(|e| e.ventana(medida.y * 1.25 * cerca, medida.y));
            }
        });
    }

    pub fn correr(&mut self, segundos: f32) {
        for _ in 0..(segundos * 60.).ceil() as u32 {
            self.cuadro(1. / 60.);
        }
    }

    /// El centro de una pieza, por su identificador.
    pub fn donde(&self, id: Id) -> Option<Pos2> {
        let r = self.estudio.ctx().read_response(id);
        r.map(|r| r.rect.center())
    }

    /// Un toque de ratón, con el tiempo que tarda una mano.
    pub fn tocar(&mut self, id: Id) -> anyhow::Result<()> {
        let p = self
            .donde(id)
            .with_context(|| format!("no está en la pantalla: {id:?}"))?;
        self.estudio.raton(p.x, p.y);
        self.correr(0.05);
        self.estudio.boton(p.x, p.y, true);
        self.correr(0.05);
        self.estudio.boton(p.x, p.y, false);
        self.correr(0.05);
        Ok(())
    }
}

fn cuantas(ui: &Ui) -> ShapeIdx {
    let capa = ui.layer_id();
    ui.ctx()
        .graphics(|g| g.get(capa).map_or(ShapeIdx(0), |l| l.next_idx()))
}

/// Aparta lo que no es mar, ya dibujado. La orilla se reconoce por su sitio, porque nada más se pinta tan abajo; el techo es lo
/// que se dibujó después de `del_mar`, y los avisos tienen su propia capa.
fn retirar(ui: &Ui, del_mar: ShapeIdx, cuanto: f32) {
    /// Lo que el resplandor del filo se sale de la orilla.
    const FILO: f32 = 26.;
    /// Lo que la niebla de la frase se sale del techo.
    const NIEBLA: f32 = 100.;
    let ventana = ui.ctx().viewport_rect();
    let orilla = ventana.bottom() - medida::ORILLA - FILO;
    let abajo = vec2(0., (medida::ORILLA + FILO) * cuanto);
    let arriba = vec2(0., -(medida::TECHO + NIEBLA) * cuanto);
    let capa = ui.layer_id();
    let avisos: Vec<_> = ui.ctx().memory(|m| {
        let todas = m.layer_ids();
        todas.filter(|c| c.order == Order::Foreground).collect()
    });
    ui.ctx().graphics_mut(|g| {
        if let Some(lista) = g.get_mut(capa) {
            let suyas: Vec<usize> = lista
                .all_entries()
                .take(del_mar.0)
                .enumerate()
                .filter(|(_, f)| f.shape.visual_bounding_rect().top() > orilla)
                .map(|(i, _)| i)
                .collect();
            for i in suyas {
                let mueve = TSTransform::from_translation(abajo);
                lista.transform_after_rounding_range(ShapeIdx(i), ShapeIdx(i + 1), mueve);
            }
            let fin = lista.next_idx();
            let mueve = TSTransform::from_translation(arriba);
            lista.transform_after_rounding_range(del_mar, fin, mueve);
        }
        for c in avisos {
            if let Some(lista) = g.get_mut(c) {
                lista.transform_after_rounding(TSTransform::from_translation(arriba));
            }
        }
    });
}
