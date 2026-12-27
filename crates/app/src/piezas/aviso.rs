//! Avisos cortos arriba al centro, o abajo si hay una hoja. Los de error se quedan más tiempo y llevan un signo, no solo otro color. El que espera
//! respuesta va abajo, sobre el agua, y se queda hasta que la persona conteste o lo cierre: hay uno a la vez.
use super::{Redondo, Toque, hoja, ola, poner, renglon_de, respiro::en_calma, turno, ya_respiro};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::{self as tipo, Peso},
    resorte::{Resorte, fundido, olvidar, resorte, resorte_desde},
    tema::{Estilo, letra, mezclar, otro_cuadro},
    vidrio::{Vidrio, sombras_de_hoja},
};
use eframe::egui::{
    Align2, Area, Color32, Context, Galley, Id, LayerId, Order, Painter, Pos2, Rect, Role, Sense,
    Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clase {
    Normal,
    Bien,
    Mal,
}
impl Clase {
    fn dura(self) -> f64 {
        if self == Clase::Mal { 7. } else { 4. }
    }
}

/// Lo que ofrece un aviso que espera respuesta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Oferta {
    pub texto: String,
    /// Sin él solo cuenta cómo va algo, y cerrarlo lo cancela.
    pub boton: Option<&'static str>,
    pub cerrar: &'static str,
}

impl Aviso {
    fn vive(&self, ahora: f64) -> bool {
        self.hasta.is_none_or(|h| ahora < h)
    }
    fn se_queda(&self) -> bool {
        self.hasta == Some(f64::INFINITY)
    }
}

struct Aviso {
    id: Id,
    texto: String,
    clase: Clase,
    /// Cuándo empieza a irse; infinito en los que esperan respuesta. Se fija al pintarse la primera vez: el que llega con la
    /// ventana guardada espera a que alguien lo pueda leer.
    hasta: Option<f64>,
    oferta: Option<Oferta>,
    /// Desde cuándo se ve. El que espera respuesta no contesta de inmediato: sale en el lugar del que se acaba de contestar.
    desde: Option<f64>,
    caja: Rect,
    /// De qué lado de la ventana está: abajo o arriba. Nada mientras no se pinta.
    abajo: Option<bool>,
    /// Desde cuándo se está yendo de ese lado para entrar en el otro.
    se_muda: Option<f64>,
}

/// La pila de avisos, donde caben tres y el más viejo se va si llega otro, y el que espera respuesta.
#[derive(Default)]
pub struct Avisos {
    lista: Vec<Aviso>,
    espera: Option<Aviso>,
    cuenta: u64,
}

const SALE: f64 = 0.18;
const ALTO: f32 = 46.;
const TOPE: usize = 3;
/// Lo que separa a uno de otro, y de la ola o de la hoja.
const AIRE: f32 = 8.;
/// El alto de lo que se toca dentro de un aviso.
const TOCA: f32 = 44.;

impl Avisos {
    pub fn decir(&mut self, ctx: &Context, texto: impl Into<String>, clase: Clase) {
        let (texto, ahora) = (texto.into(), ctx.time());
        let mut vivos: Vec<&mut Aviso> = self.lista.iter_mut().filter(|a| a.vive(ahora)).collect();
        // Repetir el mismo no apila: solo renueva su tiempo.
        if let Some(a) = vivos.iter_mut().find(|a| a.texto == texto) {
            a.hasta = None;
            return;
        }
        let sobran = (vivos.len() + 1).saturating_sub(TOPE);
        for a in vivos.into_iter().take(sobran) {
            a.hasta = Some(ahora);
        }
        // Con la ventana guardada nadie los pinta: el que nadie vio no tiene que irse despacio.
        self.lista.retain(|a| a.vive(ahora) || a.desde.is_some());
        let nuevo = self.nuevo(ctx, texto, clase, None, None);
        self.lista.push(nuevo);
    }

    /// Lo que se pregunta ahora: lo pone, lo cambia por otro o, sin nada, lo guarda. Se dice en cada cuadro.
    pub fn preguntar(&mut self, ctx: &Context, oferta: Option<Oferta>) {
        if let Some(a) = &mut self.espera {
            if a.se_queda()
                && let (Some(antes), Some(o)) = (&a.oferta, &oferta)
                && antes != o
                && antes.boton.is_none()
                && o.boton.is_none()
            {
                // El que cuenta cómo va algo cambia lo que dice sin moverse de su lugar.
                (a.texto, a.oferta) = (o.texto.clone(), oferta);
                otro_cuadro(ctx);
            } else if a.se_queda() && a.oferta != oferta {
                a.hasta = Some(ctx.time());
                otro_cuadro(ctx);
            }
            // El que sigue espera a que este termine de irse: van en el mismo lugar.
            return;
        }
        if let Some(o) = oferta {
            let (texto, siempre) = (o.texto.clone(), Some(f64::INFINITY));
            self.espera = Some(self.nuevo(ctx, texto, Clase::Normal, siempre, Some(o)));
        }
    }

    fn nuevo(
        &mut self,
        ctx: &Context,
        texto: String,
        clase: Clase,
        hasta: Option<f64>,
        oferta: Option<Oferta>,
    ) -> Aviso {
        otro_cuadro(ctx);
        let puestos = || self.lista.iter().chain(&self.espera);
        let id = turno(ctx, "aviso", &mut self.cuenta, |id| {
            puestos().any(|a| a.id == id)
        });
        olvidar(ctx, id.with("fila"));
        Aviso {
            id,
            texto,
            clase,
            hasta,
            oferta,
            desde: None,
            caja: Rect::NOTHING,
            abajo: None,
            se_muda: None,
        }
    }

    #[cfg(test)]
    pub fn cuantos(&self) -> usize {
        self.lista.len()
    }

    pub fn hay(&self) -> bool {
        !self.lista.is_empty() || self.espera.is_some()
    }

    /// Lo que tapa el que se queda, para que nada importante se ponga debajo.
    pub fn ocupa(&self) -> Option<Rect> {
        let fijo = self.espera.as_ref().filter(|a| a.se_queda())?;
        Some(fijo.caja).filter(Rect::is_positive)
    }

    /// Los pinta. Si la persona contestó al que espera, dice si aceptó. `tapa`: hay una hoja abierta, que llega casi hasta el
    /// techo; entonces van en la franja que deja libre abajo, sobre la ola.
    pub fn mostrar(&mut self, ctx: &Context, tapa: bool) -> Option<bool> {
        let ahora = ctx.time();
        self.lista.retain(|a| a.vive(ahora - SALE));
        self.espera.take_if(|a| !a.vive(ahora - SALE));
        let ventana = ctx.viewport_rect();
        let mut fila = if tapa {
            let vivos = self.lista.iter().filter(|a| a.vive(ahora));
            let mide: f32 = vivos.map(|a| a.caja.height().max(ALTO) + AIRE).sum();
            (hoja::orilla(ventana) + AIRE).min(ventana.bottom() - mide)
        } else {
            74.
        };
        for a in &mut self.lista {
            let lugar = if a.mudar(ctx, tapa) {
                a.caja.top()
            } else {
                resorte(ctx, a.id.with("fila"), fila, Resorte::AVISO)
            };
            a.mostrar(ctx, |mide| pos2(ventana.center().x - mide.x / 2., lugar));
            if a.vive(ahora) {
                fila += a.caja.height() + AIRE;
            }
        }
        let a = self.espera.as_mut()?;
        let abajo = ola(ventana) - AIRE;
        a.abajo = Some(true);
        let r = a.mostrar(ctx, |mide| {
            pos2(ventana.center().x - mide.x / 2., abajo - mide.y)
        });
        if r.is_some() {
            a.hasta = Some(ahora);
        }
        r
    }
}

impl Aviso {
    /// Le toca estar de ese lado. Si estaba en el otro no cruza la ventana, por donde está la hoja: se va de ahí y luego entra
    /// en su lugar nuevo como si acabara de llegar. Dice si todavía se está yendo.
    fn mudar(&mut self, ctx: &Context, abajo: bool) -> bool {
        let ahora = ctx.time();
        if *self.abajo.get_or_insert(abajo) != abajo {
            self.se_muda.get_or_insert(ahora);
        }
        if self.se_muda.is_some_and(|desde| ahora - desde >= SALE) {
            (self.abajo, self.se_muda) = (Some(abajo), None);
            olvidar(ctx, self.id);
            olvidar(ctx, self.id.with("fila"));
        }
        self.se_muda.is_some()
    }

    /// `donde`: la esquina de su lugar, según lo que mida. Entra y sale por el lado de la ventana que le queda cerca.
    fn mostrar(&mut self, ctx: &Context, donde: impl FnOnce(Vec2) -> Pos2) -> Option<bool> {
        let ahora = ctx.time();
        let queda = *self.hasta.get_or_insert(ahora + self.clase.dura()) - ahora;
        let se_muda = self.se_muda.map_or(0., |desde| ahora - desde);
        let sale = ((-queda).max(se_muda) / SALE).clamp(0., 1.) as f32;
        if queda <= 0. || self.se_muda.is_some() {
            otro_cuadro(ctx);
        } else if queda.is_finite() {
            ctx.request_repaint_after_secs(queda as f32);
        }
        let entra = resorte_desde(ctx, self.id, 0., 1., Resorte::AVISO);
        let opaco = (entra * 1.5).clamp(0., 1.) * (1. - sale);
        let vivo = queda > 0.;
        let leido = ya_respiro(ctx, *self.desde.get_or_insert(ahora));

        let e = Estilo::de(ctx);
        let ventana = ctx.viewport_rect();
        let (color, icono) = match (self.clase, &self.oferta) {
            (Clase::Mal, _) => (e.c.mal, Some(Icono::Atencion)),
            (_, Some(Oferta { boton: None, .. })) => (e.c.tinta, Some(Icono::Girar)),
            (_, Some(_)) => (e.c.tinta, Some(Icono::Atencion)),
            (Clase::Bien, _) => (e.c.bien, Some(Icono::Palomita)),
            (Clase::Normal, _) => (e.c.tinta, None),
        };
        let pintor = ctx.layer_painter(LayerId::new(Order::Foreground, self.id));
        let antes = if icono.is_some() { 52. } else { 24. };
        let boton = self.oferta.as_ref().map(|o| {
            let peso = Peso::Media;
            o.boton.map_or(0., |b| {
                let g = renglon_de(&pintor, b, peso, letra::TEXTO, color, 200.);
                g.size().x + 32.
            })
        });
        // El botón, la equis y el aire de cada lado.
        let despues = boton.map_or(24., |b| 14. + b + 4. + TOCA + 8.);
        let tope = (ventana.width() * 0.9).min(if boton.is_some() { 940. } else { 640. });
        let g = parejo(&pintor, &self.texto, color, tope - antes - despues);
        let minimo = if boton.is_some() { TOCA + 12. } else { ALTO };
        let medida = vec2(antes + g.size().x + despues, (g.size().y + 22.).max(minimo));
        self.caja = Rect::from_min_size(donde(medida), medida);
        let lado = if self.abajo == Some(true) { 1. } else { -1. };
        let corre = lado * (18. * (1. - entra) + 8. * sale);
        let caja = self.caja.translate(vec2(0., corre));

        let area = Area::new(self.id)
            .order(Order::Foreground)
            .fixed_pos(caja.min)
            .constrain(false)
            .interactable(self.oferta.is_some())
            .fade_in(false);
        let dentro = area.show(ctx, |ui| {
            ui.set_clip_rect(ventana);
            ui.set_opacity(opaco);
            let r = ui.allocate_rect(caja, Sense::hover());
            let papel = if self.clase == Clase::Mal {
                Role::Alert
            } else {
                Role::Status
            };
            r.widget_info(|| WidgetInfo::labeled(papel, true, &self.texto));
            let p = ui.painter();
            Vidrio {
                filo: (1.5, e.c.canto),
                sombras: sombras_de_hoja(e.c.sombra),
                ..Vidrio::liso(minimo / 2., e.c.porcelana)
            }
            .pintar(p, &e.vidriera, caja);
            let y = caja.center().y;
            if let Some(i) = icono {
                iconos::pintar(p, i, pos2(caja.left() + 31., y), 22., TRAZO, color);
            }
            let donde = pos2(caja.left() + antes, y);
            poner(p, donde, Align2::LEFT_CENTER, g, letra::TEXTO, color);

            let (o, ancho) = (self.oferta.as_ref()?, boton?);
            let x = caja.right() - 8. - TOCA;
            let si = Rect::from_min_size(pos2(x - 4. - ancho, y - TOCA / 2.), vec2(ancho, TOCA));
            let no = Rect::from_center_size(pos2(x + TOCA / 2., y), Vec2::splat(TOCA));
            en_calma(ctx, !leido, || {
                let acepta = o
                    .boton
                    .is_some_and(|b| accion(ui, &e, si, self.id.with("si"), vivo, b));
                let mut hijo = ui.new_child(UiBuilder::new().max_rect(no));
                let equis = Redondo::nuevo(o.cerrar, Icono::Cerrar).id(self.id.with("no"));
                let cierra = hijo.place(no, equis).clicked() && vivo;
                (acepta || cierra).then_some(acepta)
            })
        });
        dentro.inner
    }
}

/// El texto en tres renglones a lo más. Si no cabe en uno, los reparte parejos en vez de dejar una palabra sola al final.
fn parejo(p: &Painter, texto: &str, color: Color32, ancho: f32) -> Arc<Galley> {
    let armar = |ancho: f32| {
        let fuente = Peso::Normal.id(letra::TEXTO);
        p.layout_job(tipo::trabajo(texto, fuente, color, ancho, 3))
    };
    let mut g = armar(ancho);
    let renglones = g.rows.len();
    let mut estrecho = ancho;
    while renglones > 1 && estrecho > ancho * 0.5 {
        estrecho -= 12.;
        let otro = armar(estrecho);
        if otro.rows.len() > renglones || otro.elided {
            break;
        }
        g = otro;
    }
    g
}

/// Un botón que es solo su texto; el fondo aparece al acercarse.
fn accion(ui: &Ui, e: &Estilo, caja: Rect, id: Id, activo: bool, dice: &str) -> bool {
    let t = Toque::nuevo(ui, caja, id, activo, dice, Role::Button);
    let fondo = mezclar(e.c.porcelana, e.c.bruma, t.encima);
    let prende = fundido(ui.ctx(), id.with("vivo"), t.activo, 0.18);
    let color = mezclar(e.c.suave, e.c.honda, prende);
    Vidrio::liso(TOCA / 2., fondo).pintar(ui.painter(), &e.vidriera, t.encogida(caja, 0.96));
    let g = renglon_de(
        ui.painter(),
        dice,
        Peso::Media,
        letra::TEXTO,
        color,
        caja.width(),
    );
    poner(
        ui.painter(),
        caja.center(),
        Align2::CENTER_CENTER,
        g,
        letra::TEXTO,
        color,
    );
    t.anillo(ui.painter(), e, caja, TOCA / 2.);
    t.r.clicked()
}
