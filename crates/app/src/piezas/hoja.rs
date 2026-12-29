//! La hoja: el único panel de Burbuja. Opaca, nace desde el botón que la abrió y solo hay una a la vez.
use super::{
    Blanco, Redondo, alrededor,
    letrero::alto_del_letrero,
    poner,
    respiro::{sin_contestar, ya_respiro},
    turno,
};
use crate::{
    iconos::Icono,
    letra::{self as tipo, Peso},
    resorte::{Resorte, entra, olvidar, resorte, resorte_desde},
    tema::{Estilo, con, letra, medida, otro_cuadro},
    vidrio::{Vidrio, sombras_de_hoja},
};
use eframe::egui::{
    Align, Align2, Area, Color32, Context, Galley, Id, IdSalt, Key, LayerId, Layout, Mesh,
    Modifiers, Order, Painter, Pos2, Rangef, Rect, Role, ScrollArea, Sense, Shape, Ui, UiBuilder,
    WidgetInfo, accesskit,
    emath::TSTransform,
    pos2,
    scroll_area::{ScrollBarVisibility, State},
    style::ScrollAnimation,
    vec2,
};
use std::sync::Arc;

pub(super) const SALE: f32 = 0.16;
/// Lo que tarda en verse una página que toma el lugar de otra.
const RELEVO: f32 = 0.14;
pub(super) const CABEZA: f32 = 28.;
/// El aire de abajo en una página sin botones fijos.
pub(super) const PIE: f32 = 30.;
/// Lo que mide una franja con un renglón de botones, para [`Pagina::pie`].
pub const BOTONES: f32 = 86.;
/// Lo menos que queda entre la cabeza y los botones. Si no cabe, van al final de lo que se desplaza.
const CUERPO: f32 = 140.;
/// Lo que tarda en bajar sola una pantalla.
const BAJA: f32 = 0.38;
/// Lo que se desvanece arriba de lo que se desplaza, y abajo mientras falta por ver.
const VELO: f32 = 18.;
const SIN_VER: f32 = 66.;
/// El renglón más alto. Al bajar una pantalla, el que quedó en la orilla se vuelve a ver entero.
const RENGLON: f32 = letra::NOMBRE * 1.35;

struct Abierta<P> {
    pagina: P,
    /// Dos hojas seguidas llevan uno distinto: así no comparten animación. Ver [`turno`].
    id: Id,
    origen: Pos2,
    desde: f64,
    /// Toma el lugar del letrero, que se quita en cuanto esta se ve.
    del_letrero: bool,
    /// Quién tenía el foco, para devolvérselo al cerrar.
    foco: Option<Id>,
    cerrando: Option<f64>,
    /// Lo último que dijo abierta. Mientras se va no se le vuelve a preguntar: de quien hablaba ya puede no estar.
    dicho: Option<Pagina>,
    /// Cuánto se ha desplazado.
    bajada: f32,
    /// Hasta dónde se ha visto de lo que se desplaza.
    leido: f32,
    /// Pidió bajar una pantalla, y a qué hora.
    baja: bool,
    bajo: f64,
    /// Las páginas de donde salió esta: se regresa a la última.
    detras: Vec<Detras<P>>,
    /// Acaba de cambiar de página, y todavía falta dejarla como va.
    regreso: Option<Regreso>,
    /// Tomó el lugar de otra página, y desde cuándo se ve: el segundo toque de un doble clic era para la de antes.
    relevo: bool,
    vista: Option<f64>,
}

struct Detras<P> {
    pagina: P,
    era: Regreso,
}

/// Cómo estaba una página antes de salir de ella.
#[derive(Default)]
struct Regreso {
    bajada: f32,
    foco: Option<Id>,
}

/// La hoja abierta y, por un instante, la que se va.
pub struct Hojas<P> {
    lista: Vec<Abierta<P>>,
    cuenta: u64,
    /// A quién devolverle el foco y en cuántos cuadros más: mientras la hoja se va, egui todavía no deja enfocar lo de abajo.
    vuelve: Option<(Id, u8)>,
}
impl<P> Default for Hojas<P> {
    fn default() -> Self {
        Hojas {
            lista: vec![],
            cuenta: 0,
            vuelve: None,
        }
    }
}

/// Por qué se cerró la hoja, o regresó una página, en este cuadro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Salida {
    Boton,
    Fuera,
    Tecla,
    /// La flecha, o `Escape` donde la hay.
    Volver,
}

/// Lo que se dibuja dentro: el título, la palabra para el botón de cerrar y lo que la página pida de más.
#[derive(Clone, Default)]
pub struct Pagina {
    pub titulo: String,
    pub cerrar: String,
    /// Tocar el techo de la ventana no cuenta como tocar fuera.
    pub sin_techo: bool,
    /// La página pinta su propio renglón de arriba: hasta dónde llega. El título se lee, pero no se ve.
    pub cabeza: Option<f32>,
    /// Lo que mide la franja de los botones, que no se desplaza: casi siempre [`BOTONES`]. En una ventana baja encoge 12.
    pub pie: Option<f32>,
    /// Con qué palabra se regresa a la página de donde salió. Si salió de otra, hay flecha a la izquierda del título: ella y
    /// `Escape` regresan una; el botón de cerrar y tocar fuera, todas.
    pub volver: Option<String>,
    /// No se puede aceptar sin haber llegado al final: lo que dice el botón que lleva allá, una pantalla en cada toque.
    pub hasta_el_final: Option<String>,
    /// Ocupa todo el alto aunque lleve poco. Donde se busca, el campo no se mueve mientras se escribe.
    pub entera: bool,
}

/// La parte de la página que se está llenando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parte {
    /// El renglón de arriba, si la página pinta el suyo.
    Cabeza,
    /// Lo que se desplaza.
    Cuerpo,
    /// Los botones de abajo, en fila. `visto`: ya se llegó al final, o la página no lo pide.
    Pie { visto: bool },
}

impl<P: Clone + PartialEq> Hojas<P> {
    fn abierta(&self) -> Option<&Abierta<P>> {
        self.lista.iter().find(|h| h.cerrando.is_none())
    }
    fn abierta_mut(&mut self) -> Option<&mut Abierta<P>> {
        self.lista.iter_mut().find(|h| h.cerrando.is_none())
    }

    /// Abre `pagina` naciendo de `origen`, el botón que se tocó. Si se acaba de cerrar con este toque, la deja cerrada: el
    /// botón que la abre también la guarda.
    pub fn abrir(&mut self, ctx: &Context, pagina: P, origen: Rect) {
        let ahora = ctx.time();
        let recien = |h: &Abierta<P>| {
            let suya = h.pagina == pagina || h.detras.iter().any(|d| d.pagina == pagina);
            suya && h.cerrando.is_some_and(|t| ahora - t < 0.35)
        };
        if self.lista.iter().any(recien) || self.cual() == Some(&pagina) {
            return;
        }
        let foco = ctx.memory(|m| m.focused());
        self.irse(ctx);
        let id = turno(ctx, "hoja", &mut self.cuenta, |id| {
            self.lista.iter().any(|h| h.id == id)
        });
        olvidar(ctx, id.with("alto"));
        ctx.data_mut(|d| {
            d.remove::<f32>(alto_medido(id));
            d.remove::<bool>(enfocada(id));
            d.remove::<f64>(primera_fila(LayerId::new(ORDEN, id)));
        });
        let del_letrero = sigue_al_letrero(ctx, id);
        self.lista.push(Abierta {
            pagina,
            id,
            origen: origen.center(),
            // La que toma su lugar no vuelve a entrar.
            desde: if del_letrero { ahora - 1. } else { ahora },
            foco,
            cerrando: None,
            dicho: None,
            bajada: 0.,
            leido: 0.,
            baja: false,
            bajo: f64::NEG_INFINITY,
            detras: vec![],
            // Hasta arriba, aunque la que usó antes este identificador se haya quedado abajo.
            regreso: Some(Regreso::default()),
            relevo: del_letrero,
            del_letrero,
            vista: None,
        });
        otro_cuadro(ctx);
    }

    /// Cambia de página sin cerrar: el contenido se releva en la misma hoja y el alto se acomoda. Las de atrás se olvidan.
    pub fn pasar(&mut self, ctx: &Context, pagina: P) {
        self.relevar(ctx, pagina, vec![], Regreso::default());
    }

    /// Como [`Hojas::pasar`], pero desde `pagina` se regresa a la que estaba, donde estaba.
    pub fn preguntar(&mut self, ctx: &Context, pagina: P) {
        let foco = ctx.memory(|m| m.focused());
        let Some(h) = self.abierta_mut() else { return };
        let mut detras = std::mem::take(&mut h.detras);
        // Si acaba de tomar el lugar de otra, lo desplazado todavía es de aquella.
        let bajada = h.regreso.as_ref().map_or(h.bajada, |r| r.bajada);
        detras.push(Detras {
            pagina: h.pagina.clone(),
            era: Regreso { bajada, foco },
        });
        self.relevar(ctx, pagina, detras, Regreso::default());
    }

    /// Regresa a la página de donde salió esta, si salió de otra. El foco va a `foco`; si eso no está, al título.
    pub fn regresar(&mut self, ctx: &Context, foco: Option<Id>) -> bool {
        let Some(h) = self.abierta_mut() else {
            return false;
        };
        let mut detras = std::mem::take(&mut h.detras);
        let Some(Detras { pagina, era }) = detras.pop() else {
            return false;
        };
        self.relevar(ctx, pagina, detras, Regreso { foco, ..era });
        true
    }

    /// Lo mismo, con el foco donde estaba al salir de ella.
    pub fn volver(&mut self, ctx: &Context) -> bool {
        let foco = self.abierta().and_then(|h| h.detras.last()?.era.foco);
        self.regresar(ctx, foco)
    }

    /// Olvida las de atrás que ya no tienen qué enseñar: al regresar se saltan.
    pub fn podar(&mut self, sigue: impl Fn(&P) -> bool) {
        if let Some(h) = self.abierta_mut() {
            h.detras.retain(|d| sigue(&d.pagina));
        }
    }

    fn relevar(&mut self, ctx: &Context, pagina: P, detras: Vec<Detras<P>>, regreso: Regreso) {
        let Some(h) = self.abierta_mut() else { return };
        // El foco pasa al título de la nueva: si se quedara, otro `Enter` apretaría lo que cayó en el lugar del botón.
        if h.pagina != pagina {
            ctx.data_mut(|d| d.remove::<bool>(enfocada(h.id)));
        }
        (h.pagina, h.detras, h.regreso) = (pagina, detras, Some(regreso));
        (h.leido, h.baja) = (0., false);
        (h.relevo, h.vista) = (true, None);
        h.del_letrero = sigue_al_letrero(ctx, h.id);
        otro_cuadro(ctx);
    }

    /// Lo que hacen el botón de cerrar y tocar fuera. Una pregunta regresa a la página de donde salió; una con flecha se cierra
    /// con todo y las de atrás.
    pub fn cerrar(&mut self, ctx: &Context) {
        let con_flecha = |h: &Abierta<P>| h.dicho.as_ref().is_some_and(|d| d.volver.is_some());
        if self.abierta().is_some_and(con_flecha) || !self.volver(ctx) {
            self.irse(ctx);
        }
    }

    /// El foco vuelve a donde estaba al abrirla, salvo que se haya cerrado con el ratón.
    fn irse(&mut self, ctx: &Context) {
        let con_raton = ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_released());
        let Some(h) = self.abierta_mut() else { return };
        h.cerrando = Some(ctx.time());
        self.vuelve = h.foco.filter(|_| !con_raton).map(|f| (f, 3));
        otro_cuadro(ctx);
    }

    /// Una se está yendo todavía.
    pub fn se_va(&self) -> bool {
        self.lista.iter().any(|h| h.cerrando.is_some())
    }

    pub fn cual(&self) -> Option<&P> {
        self.abierta().map(|h| &h.pagina)
    }

    /// Dibuja la hoja abierta. `pagina` dice cómo es cada una y `contenido` llena sus partes, hasta tres por cuadro.
    pub fn mostrar(
        &mut self,
        ctx: &Context,
        pagina: impl Fn(&P) -> Pagina,
        mut contenido: impl FnMut(&mut Ui, &P, Parte),
    ) -> Option<Salida> {
        let ahora = ctx.time();
        let quieto = Estilo::de(ctx).quieto;
        let dura = if quieto { 0. } else { SALE as f64 };
        let habia = self.lista.len();
        (self.lista).retain(|h| h.cerrando.is_none_or(|t| ahora - t < dura));
        if self.lista.len() < habia {
            // Quien esperaba a que terminara de irse lo nota en el que sigue.
            otro_cuadro(ctx);
        }
        let mut salida = None;
        for h in &mut self.lista {
            if h.cerrando.is_none() || h.dicho.is_none() {
                h.dicho = Some(pagina(&h.pagina));
            }
            let vista = *h.vista.get_or_insert(ahora);
            let recien = h.relevo && !ya_respiro(ctx, vista);
            let sale = dibujar(ctx, h, recien, &mut contenido);
            if h.cerrando.is_none() {
                salida = sale;
            }
        }
        if salida == Some(Salida::Volver) {
            self.volver(ctx);
        } else if salida.is_some() {
            self.cerrar(ctx);
        } else if let Some((f, faltan)) = self.vuelve.take()
            && self.cual().is_none()
        {
            ctx.memory_mut(|m| m.request_focus(f));
            if faltan > 1 {
                self.vuelve = Some((f, faltan - 1));
                otro_cuadro(ctx);
            }
        }
        salida
    }
}

/// De 0 a 1: la ventana es de las más bajas, donde cada renglón cuenta.
pub fn que_baja(ventana: Rect) -> f32 {
    ((700. - ventana.height()) / 100.).clamp(0., 1.)
}

/// Para pintar en la hoja por fuera del recorte de lo que se desplaza.
pub fn sin_recorte(ui: &Ui) -> Painter {
    let mut p = ui.painter().clone();
    p.set_clip_rect(ui.ctx().viewport_rect());
    p
}

/// Hasta dónde llega la hoja por abajo.
pub(super) fn orilla(ventana: Rect) -> f32 {
    ventana.bottom() - medida::HOJA_ABAJO + 30. * que_baja(ventana)
}

/// Lo más que puede medir de alto.
pub(super) fn tope(ventana: Rect) -> f32 {
    (orilla(ventana) - medida::TECHO - 16. + 8. * que_baja(ventana)).max(160.)
}

/// Lo más que puede medir lo que lleva la hoja sin tener que desplazarse. Se pregunta mientras se llena.
pub fn cabe(ui: &Ui) -> f32 {
    let id = lo_que_cabe(ui.layer_id());
    ui.data(|d| d.get_temp(id)).unwrap_or(f32::INFINITY)
}
fn lo_que_cabe(hoja: LayerId) -> Id {
    Id::unique("hoja-cabe").with(hoja)
}

/// Cómo va una hoja que entra, con resorte, o que se va, con hora fija: su escala, su opacidad y lo que le falta por subir.
pub(super) fn vuelo(ctx: &Context, id: Id, desde: f64, cerrando: Option<f64>) -> (f32, f32, f32) {
    let van = |t: f64| (ctx.time() - t) as f32;
    match cerrando {
        _ if Estilo::de(ctx).quieto => (1., 1., 0.),
        None => {
            let x = resorte_desde(ctx, id, 0., 1., Resorte::HOJA);
            let opacidad = (van(desde) / 0.12).clamp(0., 1.);
            (0.86 + 0.14 * x, opacidad, 46. * (1. - x))
        }
        Some(t) => {
            otro_cuadro(ctx);
            let x = (van(t) / SALE).clamp(0., 1.);
            (1. - 0.07 * x * x, 1. - x, 26. * x * x)
        }
    }
}

/// El vidrio de una hoja.
pub(super) fn panel(ui: &Ui, e: &Estilo, caja: Rect) {
    let v = Vidrio {
        filo: (1.5, e.c.canto),
        sombras: sombras_de_hoja(e.c.sombra),
        ..Vidrio::liso(medida::HOJA_RADIO, e.c.porcelana)
    };
    v.pintar(ui.painter(), &e.vidriera, caja);
}

/// El título de una hoja, en tres renglones a lo más.
pub(super) fn titular(p: &Painter, dice: &str, color: Color32, ancho: f32) -> Arc<Galley> {
    let fuente = Peso::Normal.id(letra::TITULO);
    p.layout_job(tipo::trabajo(dice, fuente, color, ancho, 3))
}
/// Lo pone en la hoja, y dice dónde quedó. Con un renglón se centra con el botón de cerrar; con más, crece hacia abajo.
pub(super) fn poner_titular(
    p: &Painter,
    hoja: Rect,
    x: f32,
    g: Arc<Galley>,
    color: Color32,
) -> Rect {
    let (mide, renglon) = (g.size(), letra::TITULO * 1.35);
    let centro = pos2(x, hoja.top() + 20. + 22. + (mide.y - renglon) / 2.);
    poner(p, centro, Align2::LEFT_CENTER, g, letra::TITULO, color);
    Rect::from_min_size(pos2(x, hoja.top() + CABEZA), mide)
}

const ORDEN: Order = Order::Middle;

/// Si el letrero está puesto, esta hoja sigue desde lo que él mide, y solo llega lo de adentro.
fn sigue_al_letrero(ctx: &Context, hoja: Id) -> bool {
    let alto = ctx.data(|d| d.get_temp::<f32>(alto_del_letrero()));
    let Some(alto) = alto.filter(|_| !Estilo::de(ctx).quieto) else {
        return false;
    };
    resorte_desde(ctx, hoja, 1., 1., Resorte::HOJA);
    resorte_desde(ctx, hoja.with("alto"), alto, alto, Resorte::HOJA);
    true
}

/// Dónde se apunta cuánto mide de alto lo que lleva.
fn alto_medido(hoja: Id) -> Id {
    hoja.with("alto-medido")
}

/// Dónde se apunta que la hoja ya recibió el foco.
fn enfocada(hoja: Id) -> Id {
    hoja.with("enfocada")
}

/// `recien`: todavía no hace caso a ningún toque.
fn dibujar<P>(
    ctx: &Context,
    h: &mut Abierta<P>,
    recien: bool,
    contenido: &mut dyn FnMut(&mut Ui, &P, Parte),
) -> Option<Salida> {
    let pagina = h.dicho.as_ref()?;
    let e = Estilo::de(ctx);
    let ventana = ctx.viewport_rect();
    let ancho = medida::HOJA_ANCHO.min(ventana.width() - 48.);
    let (abajo, tope) = (orilla(ventana), tope(ventana));
    let id_alto = alto_medido(h.id);
    let medido = ctx.data(|d| d.get_temp::<f32>(id_alto));
    if medido.is_some() && std::mem::take(&mut h.del_letrero) {
        ctx.data_mut(|d| d.remove::<f32>(alto_del_letrero()));
    }
    let entero = medido.unwrap_or(tope);
    let querido = if pagina.entera {
        tope
    } else {
        entero.min(tope)
    };
    let sobra = entero > tope + 0.5;
    let alto = if medido.is_some() {
        resorte(ctx, h.id.with("alto"), querido, Resorte::HOJA).clamp(80., tope)
    } else {
        querido
    };
    let caja = Rect::from_min_size(
        pos2(ventana.center().x - ancho / 2., abajo - alto),
        vec2(ancho, alto),
    );

    let (s, opacidad, cae) = if medido.is_none() && h.cerrando.is_none() && !e.quieto {
        (1., 0., 0.)
    } else {
        vuelo(ctx, h.id, h.desde, h.cerrando)
    };

    // Una página que toma el lugar de otra no mueve la hoja ni la trasluce: solo lo de adentro llega suave.
    let llega = match h.vista {
        Some(t) if h.relevo && !e.quieto => entra((ctx.time() - t) as f32 / RELEVO),
        _ => 1.,
    };
    if llega < 1. {
        otro_cuadro(ctx);
    }

    let flecha = pagina.volver.as_ref().filter(|_| !h.detras.is_empty());
    let mut llena =
        |ui: &mut Ui, parte| sin_contestar(ctx, recien, || contenido(ui, &h.pagina, parte));
    let mut salida = None;
    let (mut bajada, mut leido, mut baja) = (h.bajada, h.leido, h.baja);
    let area = Area::new(h.id)
        .order(ORDEN)
        .fixed_pos(caja.min)
        .constrain(false)
        .fade_in(false)
        .role(Role::Dialog)
        .accessible_name(pagina.titulo.clone())
        .interactable(h.cerrando.is_none());
    let capa = area.layer();
    if h.cerrando.is_none() {
        // El tabulador no sale de la hoja mientras esté abierta.
        ctx.memory_mut(|m| m.set_modal_layer(capa));
    }
    area.show(ctx, |ui| {
        ui.set_opacity(opacidad);
        ui.set_clip_rect(ventana);
        // Sin esto, para un lector de pantalla la hoja mide cero.
        let limites = accesskit::Rect {
            x0: caja.left().into(),
            y0: caja.top().into(),
            x1: caja.right().into(),
            y1: caja.bottom().into(),
        };
        ctx.accesskit_node_builder(ui.unique_id(), |n| n.set_bounds(limites));
        ui.allocate_rect(caja, Sense::hover());
        panel(ui, &e, caja);

        let dentro = caja.shrink2(vec2(medida::HOJA_MARGEN, 0.));
        let mut suyo = ui.new_child(UiBuilder::new());
        suyo.multiply_opacity(llega);
        suyo.spacing_mut().item_spacing = vec2(12., 10.);

        // Con flecha, el título empieza después de ella.
        let (x, ancho) = match flecha {
            Some(_) => (dentro.left() + 58., dentro.width() - 100.),
            None => (dentro.left(), dentro.width() - 40.),
        };
        let (arriba, lugar) = match pagina.cabeza {
            Some(alto) => {
                let fin = pos2(dentro.right(), caja.top() + alto);
                (alto, Rect::from_min_max(pos2(x, caja.top()), fin))
            }
            None => {
                let g = titular(suyo.painter(), &pagina.titulo, e.c.tinta, ancho);
                let lugar = poner_titular(suyo.painter(), caja, x, g, e.c.tinta);
                (CABEZA + lugar.height() + 10., lugar)
            }
        };
        let titulo = ui.interact(
            lugar,
            h.id.with("titulo"),
            Sense::focusable_noninteractive(),
        );
        titulo.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &pagina.titulo));
        // El foco pasa a la hoja en cuanto se ve: el tabulador sigue por dentro y un lector de pantalla dice el título.
        // Antes no se puede: en su primer cuadro solo se mide.
        let ya = enfocada(h.id);
        if medido.is_some()
            && h.cerrando.is_none()
            && !ctx.data(|d| d.get_temp(ya).unwrap_or(false))
        {
            ctx.data_mut(|d| d.insert_temp(ya, true));
            titulo.request_focus();
        }
        if let Some(dice) = flecha {
            let lugar = Rect::from_min_size(pos2(dentro.left(), caja.top() + 20.), vec2(44., 44.));
            let volver = Redondo::nuevo(dice, Icono::Volver).id(h.id.with("volver"));
            if sin_contestar(ctx, recien, || suyo.place(lugar, volver)).clicked() {
                salida = Some(Salida::Volver);
            }
        }
        if pagina.cabeza.is_some() {
            let suya = UiBuilder::new().max_rect(lugar);
            llena(&mut suyo.new_child(suya), Parte::Cabeza);
        }

        // Los botones de abajo, o el aire que va en su lugar: fijos, o al final de lo que se desplaza.
        let (pie, fijo) = match pagina.pie {
            Some(alto) => {
                let alto = alto - 12. * que_baja(ventana);
                (alto, tope - arriba - alto >= CUERPO)
            }
            None => (PIE, !sobra),
        };
        ctx.data_mut(|d| d.insert_temp(lo_que_cabe(capa), tope - arriba - pie));
        let (queda, cola) = if fijo { (pie, 0.) } else { (0., pie) };
        let hueco = Rect::from_min_max(
            pos2(dentro.left(), caja.top() + arriba),
            pos2(dentro.right(), caja.bottom() - queda),
        );
        // El foco y las sombras de las piezas se salen un poco de su caja: el recorte les deja ese margen a los lados.
        let con_partes = pagina.cabeza.is_some() || pagina.pie.is_some() || pagina.volver.is_some();
        let sube = match (sobra, con_partes) {
            (false, _) => 8.,
            // El aro de una cara sale 2.5.
            (_, true) => 4.,
            _ => 0.,
        };
        let fondo = match pagina.pie {
            Some(_) if fijo && sobra => hueco.bottom(),
            Some(_) if fijo => hueco.bottom() + 8.,
            _ => caja.bottom() - 2.,
        };
        let recorte = Rect::from_min_max(
            pos2(caja.left() + 6., hueco.top() - sube),
            pos2(caja.right() - 6., fondo),
        );
        let recorte = recorte.intersect(ventana);
        // Donde queda muy poco, el desvanecido de abajo no se come lo que falta por leer.
        let sin_ver = SIN_VER.min(hueco.height() * 0.35);
        // La barra de desplazamiento va en el margen, no sobre el contenido.
        let margen = if con_partes { 25. } else { 20. };
        let con_barra = Rect::from_min_max(hueco.min, hueco.max + vec2(margen, 0.));
        let mut hijo = suyo.new_child(UiBuilder::new().max_rect(con_barra));
        hijo.set_clip_rect(recorte);
        let mut rollo = ScrollArea::vertical().id_salt(h.id);
        if let Some(r) = &h.regreso {
            // Lo que egui recuerda es de la página de antes. Si era más corta, regresaría esta a donde aquella terminaba.
            State::default().store(ctx, hijo.make_persistent_id(IdSalt::new(h.id)));
            rollo = rollo.vertical_scroll_offset(r.bajada);
        }
        if con_partes {
            // Se ve siempre, y no llega a la curva de la esquina ni a los botones.
            let barra = &mut hijo.spacing_mut().scroll;
            barra.floating_width = 5.;
            (barra.dormant_handle_opacity, barra.active_handle_opacity) = (0.42, 0.42);
            barra.active_background_opacity = 0.;
            hijo.visuals_mut().widgets.inactive.fg_stroke.color = e.c.suave;
            // Sin botones fijos, ahí termina la hoja: se queda antes de la curva de su esquina.
            let fin = hueco.bottom() - if fijo { 12. } else { 22. };
            rollo = rollo.scroll_bar_rect(hueco.with_max_y(fin));
        }
        let mut visto = true;
        let sale = rollo
            .max_height(hueco.height().max(1.))
            .auto_shrink(false)
            .scroll_bar_visibility(if sobra {
                ScrollBarVisibility::VisibleWhenNeeded
            } else {
                ScrollBarVisibility::AlwaysHidden
            })
            .show(&mut hijo, |ui| {
                ui.set_clip_rect(recorte);
                let ancho = hueco.width();
                // El aire entre renglones es cosa de la página: entre ella y la cola no va ninguno.
                let aire = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
                let suya = ui.allocate_ui(vec2(ancho, 0.), |ui| {
                    ui.set_width(ancho);
                    ui.spacing_mut().item_spacing.y = aire;
                    llena(ui, Parte::Cuerpo);
                });
                let suya = suya.response.rect;
                if medido.is_some() {
                    leido = leido.max(hueco.bottom() - suya.top());
                }
                visto = pagina.hasta_el_final.is_none() || leido + 1. >= suya.height() + cola;
                let (_, franja) = ui.allocate_space(vec2(ancho, cola));
                if pagina.pie.is_some() && !fijo {
                    en_fila(ui, franja, |ui| {
                        // Si el tabulador llegara a ellos, bajaría de un salto hasta aquí.
                        if !visto {
                            ui.disable();
                        }
                        llena(ui, Parte::Pie { visto });
                    });
                }
                if pagina.hasta_el_final.is_some() {
                    // Es para leer: sin botones adentro, el tabulador no la mueve.
                    let una = (hueco.height() - sin_ver - RENGLON).max(10.);
                    for (tecla, cuanto) in [(Key::PageUp, una), (Key::PageDown, -una)] {
                        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, tecla)) {
                            ui.scroll_with_delta(vec2(0., cuanto));
                        }
                    }
                }
                if std::mem::take(&mut baja) {
                    let anima = if e.quieto {
                        ScrollAnimation::none()
                    } else {
                        ScrollAnimation::duration(BAJA)
                    };
                    let se_lee = (fondo - sin_ver) - (recorte.top() + VELO);
                    let falta = franja.bottom() - hueco.bottom();
                    let cuanto = (se_lee - RENGLON).max(10.).min(falta);
                    ui.scroll_with_delta_animation(vec2(0., -cuanto), anima);
                }
            });
        bajada = sale.state.clamped_offset().y;
        let nuevo = (arriba + sale.content_size.y - cola + pie).round();
        if medido.is_none_or(|m| (m - nuevo).abs() > 0.5) {
            ctx.data_mut(|d| d.insert_temp(id_alto, nuevo));
            if medido.is_none() {
                ctx.request_discard("la hoja se mide antes de verse");
            }
            otro_cuadro(ctx);
        }

        let bajar = h.id.with("hasta-el-final");
        if sobra {
            let falta = (sale.content_size.y - sale.inner_rect.height() - bajada).max(0.);
            let porcelana = |fuerza| con(e.c.porcelana, fuerza);
            let techo = hueco.top() - sube;
            // Hasta donde llega la sombra de una cara, sin tocar la barra.
            let junto = dentro.x_range().expand(10.);
            let (de_arriba, de_abajo) = if con_partes {
                (junto, junto)
            } else {
                (caja.shrink2(vec2(8., 0.)).x_range(), dentro.x_range())
            };
            velo(
                ui,
                de_arriba,
                (techo, porcelana((bajada / VELO).min(1.))),
                (techo + VELO, porcelana(0.)),
            );
            let asoma = (falta / VELO).min(1.);
            let lleno = porcelana(asoma);
            match &pagina.hasta_el_final {
                Some(dice) if !visto => {
                    let medio = fondo - sin_ver * 0.42;
                    velo(
                        ui,
                        de_abajo,
                        (fondo - sin_ver, porcelana(0.)),
                        (medio, lleno),
                    );
                    velo(ui, de_abajo, (medio, lleno), (fondo, lleno));
                    let mut encima = suyo.new_child(UiBuilder::new());
                    encima.multiply_opacity(asoma);
                    let boton = Blanco::chico(dice).icono(Icono::Abajo).flota().id(bajar);
                    let lugar = Rect::from_x_y_ranges(dentro.x_range(), fondo - 31. ..=fondo - 3.);
                    // Contesta otra vez cuando ya se vio a dónde llegó: un doble clic baja una sola pantalla.
                    let calla = recien || !ya_respiro(ctx, h.bajo);
                    baja = sin_contestar(ctx, calla, || encima.place(lugar, boton)).clicked();
                }
                _ => {
                    let alto = if con_partes { 34. } else { 28. };
                    velo(ui, de_abajo, (fondo - alto, porcelana(0.)), (fondo, lleno));
                }
            }
        }
        if visto && ctx.memory(|m| m.has_focus(bajar)) {
            // Llegó con el teclado, y el botón ya se quitó: el que sigue es el que acepta.
            titulo.request_focus();
        }
        if pagina.pie.is_some() && fijo {
            let franja = dentro.with_min_y(hueco.bottom());
            en_fila(&mut suyo, franja, |ui| llena(ui, Parte::Pie { visto }));
        }
        // Solo si todavía está: lo que se quitó no puede tener el foco.
        let quien = h.regreso.as_ref().and_then(|r| r.foco);
        if let Some(r) = quien.and_then(|f| ctx.read_response(f)) {
            r.request_focus();
        }

        let boton = Rect::from_min_size(pos2(caja.right() - 64., caja.top() + 20.), vec2(44., 44.));
        let cerrar = Redondo::nuevo(&pagina.cerrar, Icono::Cerrar).id(h.id.with("cerrar"));
        if sin_contestar(ctx, recien, || ui.place(boton, cerrar)).clicked() {
            salida = Some(Salida::Boton);
        }
    });
    if h.cerrando.is_none() {
        let (tocado, donde) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        // Un toque en otra capa por encima (un menú, un aviso) no cierra la hoja.
        let libre = |p: Pos2| {
            !caja.contains(p)
                && !(pagina.sin_techo && p.y < ventana.top() + medida::TECHO)
                && ctx.layer_id_at(p).is_none_or(|l| l.order <= Order::Middle)
        };
        if tocado && donde.is_some_and(libre) && ctx.time() > h.desde && !recien {
            salida = Some(Salida::Fuera);
        }
        if ctx.input_mut(|i| i.consume_key(eframe::egui::Modifiers::NONE, Key::Escape)) {
            salida = Some(match flecha {
                Some(_) => Salida::Volver,
                None => Salida::Tecla,
            });
        }
    }
    if s != 1. || cae != 0. {
        // Crece desde abajo, del lado del botón que la abrió.
        let ancla = pos2(
            h.origen.x.clamp(caja.left() + 40., caja.right() - 40.),
            caja.bottom(),
        );
        ctx.transform_layer_shapes_after_rounding(
            capa,
            TSTransform::from_translation(vec2(0., cae)) * alrededor(ancla, s),
        );
    }
    (h.bajada, h.leido, h.baja, h.regreso) = (bajada, leido, baja, None);
    if baja {
        h.bajo = ctx.time();
    }
    salida
}

/// Los botones de una hoja, en fila, dentro de su franja.
fn en_fila(ui: &mut Ui, franja: Rect, botones: impl FnOnce(&mut Ui)) {
    let aire = 14. - 4. * que_baja(ui.ctx().viewport_rect());
    let caja = Rect::from_min_size(franja.min + vec2(0., aire), vec2(franja.width(), 50.));
    let fila = Layout::left_to_right(Align::Center);
    let mut hijo = ui.new_child(UiBuilder::new().max_rect(caja).layout(fila));
    hijo.spacing_mut().item_spacing.x = 10.;
    botones(&mut hijo);
}

/// Un degradado de una altura y su color a otra, para que lo que se desplaza no se corte de golpe.
fn velo(ui: &Ui, x: Rangef, (y0, a): (f32, Color32), (y1, b): (f32, Color32)) {
    let mut m = Mesh::default();
    for (y, c) in [(y0, a), (y1, b)] {
        m.colored_vertex(pos2(x.min, y), c);
        m.colored_vertex(pos2(x.max, y), c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    ui.painter().add(Shape::mesh(m));
}

/// Renglones juntos, con el poco aire que llevan entre ellos.
pub fn lista<R>(ui: &mut Ui, contenido: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        contenido(ui)
    })
    .inner
}

/// Dónde se apunta a qué hora salió la primera fila de la hoja que va en esa capa.
fn primera_fila(hoja: LayerId) -> Id {
    Id::unique("hoja-entrada").with(hoja)
}

/// Una fila del contenido de una hoja: entra escalonada, 25 ms después de la anterior y sin pasar de 200.
pub fn entrada<R>(ui: &mut Ui, indice: usize, contenido: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let id = primera_fila(ui.layer_id());
    let ahora = ctx.time();
    // Se borra al abrir la hoja, así que la primera fila que se dibuja marca la hora.
    let desde = ctx.data_mut(|d| *d.get_temp_mut_or(id, ahora));
    let t = (ahora - desde) as f32 - 0.06 - (indice as f32 * 0.025).min(0.2);
    if Estilo::de(&ctx).quieto || t >= 0.26 {
        return contenido(ui);
    }
    otro_cuadro(&ctx);
    let x = entra(t / 0.26);
    ui.scope(|ui| {
        ui.multiply_opacity(x);
        ui.with_visual_transform(
            TSTransform::from_translation(vec2(0., 12. * (1. - x))),
            contenido,
        )
        .inner
    })
    .inner
}
