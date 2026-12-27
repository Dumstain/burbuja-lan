//! La hoja: el único panel de Burbuja. Opaca, nace desde el botón que la abrió y solo hay una a la vez.
use super::{
    Redondo, alrededor, poner,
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
    Align2, Area, Color32, Context, Id, Key, LayerId, Mesh, Order, Pos2, Rect, Role, ScrollArea,
    Sense, Shape, Ui, UiBuilder, WidgetInfo, accesskit, emath::TSTransform, pos2,
    scroll_area::ScrollBarVisibility, vec2,
};

const SALE: f32 = 0.16;
/// Lo que tarda en verse una página que toma el lugar de otra.
const RELEVO: f32 = 0.14;
const CABEZA: f32 = 28.;
const PIE: f32 = 30.;

struct Abierta<P> {
    pagina: P,
    /// Dos hojas seguidas llevan uno distinto: así no comparten animación. Ver [`turno`].
    id: Id,
    origen: Pos2,
    desde: f64,
    /// Quién tenía el foco, para devolvérselo al cerrar.
    foco: Option<Id>,
    cerrando: Option<f64>,
    /// Lo último que dijo abierta. Mientras se va no se le vuelve a preguntar: de quien hablaba ya puede no estar.
    dicho: Option<Pagina>,
    /// Cuánto se ha desplazado.
    bajada: f32,
    /// La página de donde salió esta pregunta: contestada o no, se regresa a ella.
    detras: Option<Detras<P>>,
    /// Acaba de abrirse o de regresar, y todavía falta dejarla como va.
    regreso: Option<Regreso>,
    /// Tomó el lugar de otra página, y desde cuándo se ve: el segundo toque de un doble clic era para la de antes.
    relevo: bool,
    vista: Option<f64>,
}

struct Detras<P> {
    pagina: P,
    era: Regreso,
}

/// Cómo estaba una página antes de preguntar sobre ella.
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

/// Por qué se cerró la hoja en este cuadro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Salida {
    Boton,
    Fuera,
    Tecla,
}

/// Lo que se dibuja dentro: el título y la palabra para el botón de cerrar.
#[derive(Clone)]
pub struct Pagina {
    pub titulo: String,
    pub cerrar: String,
    /// Tocar el techo de la ventana no cuenta como tocar fuera.
    pub sin_techo: bool,
}

impl<P: Clone + PartialEq> Hojas<P> {
    /// Abre `pagina` naciendo de `origen`, el botón que se tocó. Si esa misma se acaba de cerrar con este toque, la deja
    /// cerrada: el botón que la abre también la guarda.
    pub fn abrir(&mut self, ctx: &Context, pagina: P, origen: Rect) {
        let ahora = ctx.time();
        let recien =
            |h: &Abierta<P>| h.pagina == pagina && h.cerrando.is_some_and(|t| ahora - t < 0.35);
        if self.lista.iter().any(recien) || self.cual() == Some(&pagina) {
            return;
        }
        let foco = ctx.memory(|m| m.focused());
        self.lista.iter_mut().for_each(|h| h.detras = None);
        self.cerrar(ctx);
        let id = turno(ctx, "hoja", &mut self.cuenta, |id| {
            self.lista.iter().any(|h| h.id == id)
        });
        olvidar(ctx, id.with("alto"));
        ctx.data_mut(|d| {
            d.remove::<f32>(alto_medido(id));
            d.remove::<bool>(enfocada(id));
            d.remove::<f64>(primera_fila(LayerId::new(ORDEN, id)));
        });
        self.lista.push(Abierta {
            pagina,
            id,
            origen: origen.center(),
            desde: ahora,
            foco,
            cerrando: None,
            dicho: None,
            bajada: 0.,
            detras: None,
            // Hasta arriba, aunque la que usó antes este identificador se haya quedado abajo.
            regreso: Some(Regreso {
                bajada: 0.,
                foco: None,
            }),
            relevo: false,
            vista: None,
        });
        otro_cuadro(ctx);
    }

    /// Cambia de página sin cerrar: el contenido se releva en la misma hoja y el alto se acomoda.
    pub fn pasar(&mut self, ctx: &Context, pagina: P) {
        if let Some(h) = self.lista.iter_mut().find(|h| h.cerrando.is_none()) {
            // El foco pasa al título de la nueva: si se quedara, otro `Enter` apretaría lo que cayó en el lugar del botón.
            if h.pagina != pagina {
                ctx.data_mut(|d| d.remove::<bool>(enfocada(h.id)));
            }
            h.pagina = pagina;
            (h.detras, h.regreso) = (None, None);
            (h.relevo, h.vista) = (true, None);
            otro_cuadro(ctx);
        }
    }

    /// Como [`Hojas::pasar`], pero al cerrar `pagina` se regresa a la que estaba, donde estaba.
    pub fn preguntar(&mut self, ctx: &Context, pagina: P) {
        let foco = ctx.memory(|m| m.focused());
        let Some(h) = self.lista.iter().find(|h| h.cerrando.is_none()) else {
            return;
        };
        let detras = Detras {
            pagina: h.pagina.clone(),
            era: Regreso {
                bajada: h.bajada,
                foco,
            },
        };
        self.pasar(ctx, pagina);
        if let Some(h) = self.lista.iter_mut().find(|h| h.cerrando.is_none()) {
            h.detras = Some(detras);
        }
    }

    /// Si la hoja es una pregunta que salió de otra página, regresa a esa. El foco va a `foco`; si eso no está, al título.
    pub fn regresar(&mut self, ctx: &Context, foco: Option<Id>) -> bool {
        let mut abierta = self.lista.iter_mut().filter(|h| h.cerrando.is_none());
        let Some(d) = abierta.find_map(|h| h.detras.take()) else {
            return false;
        };
        self.pasar(ctx, d.pagina);
        if let Some(h) = self.lista.iter_mut().find(|h| h.cerrando.is_none()) {
            h.regreso = Some(Regreso { foco, ..d.era });
        }
        true
    }

    /// El foco vuelve a donde estaba al abrirla, salvo que se haya cerrado con el ratón.
    pub fn cerrar(&mut self, ctx: &Context) {
        let abierta = self.lista.iter().find(|h| h.cerrando.is_none());
        let detras = abierta.and_then(|h| h.detras.as_ref());
        if self.regresar(ctx, detras.and_then(|d| d.era.foco)) {
            return;
        }
        let ahora = ctx.time();
        let con_raton = ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_released());
        for h in self.lista.iter_mut().filter(|h| h.cerrando.is_none()) {
            h.cerrando = Some(ahora);
            self.vuelve = h.foco.filter(|_| !con_raton).map(|f| (f, 3));
            otro_cuadro(ctx);
        }
    }

    /// Una se está yendo todavía.
    pub fn se_va(&self) -> bool {
        self.lista.iter().any(|h| h.cerrando.is_some())
    }

    pub fn cual(&self) -> Option<&P> {
        self.lista
            .iter()
            .find(|h| h.cerrando.is_none())
            .map(|h| &h.pagina)
    }

    /// Dibuja la hoja abierta. `pagina` da el título de cada una y `contenido` la llena.
    pub fn mostrar(
        &mut self,
        ctx: &Context,
        pagina: impl Fn(&P) -> Pagina,
        mut contenido: impl FnMut(&mut Ui, &P),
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
            let Some(dicho) = &h.dicho else { continue };
            let vista = *h.vista.get_or_insert(ahora);
            let recien = h.relevo && !ya_respiro(ctx, vista);
            let (sale, bajada) = dibujar(ctx, h, dicho, recien, |ui| {
                sin_contestar(ctx, recien, || contenido(ui, &h.pagina))
            });
            (h.bajada, h.regreso) = (bajada, None);
            if h.cerrando.is_none() {
                salida = sale;
            }
        }
        if salida.is_some() {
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

/// Hasta dónde llega la hoja por abajo.
pub(super) fn orilla(ventana: Rect) -> f32 {
    ventana.bottom() - medida::HOJA_ABAJO + 30. * que_baja(ventana)
}

const ORDEN: Order = Order::Middle;

/// Dónde se apunta cuánto mide de alto lo que lleva.
fn alto_medido(hoja: Id) -> Id {
    hoja.with("alto-medido")
}

/// Dónde se apunta que la hoja ya recibió el foco.
fn enfocada(hoja: Id) -> Id {
    hoja.with("enfocada")
}

/// `recien`: todavía no hace caso a ningún toque. Devuelve también cuánto está desplazada.
fn dibujar<P>(
    ctx: &Context,
    h: &Abierta<P>,
    pagina: &Pagina,
    recien: bool,
    contenido: impl FnOnce(&mut Ui),
) -> (Option<Salida>, f32) {
    let e = Estilo::de(ctx);
    let ventana = ctx.viewport_rect();
    let ancho = medida::HOJA_ANCHO.min(ventana.width() - 48.);
    let abajo = orilla(ventana);
    let tope = (abajo - medida::TECHO - 16. + 8. * que_baja(ventana)).max(160.);
    let id_alto = alto_medido(h.id);
    let medido = ctx.data(|d| d.get_temp::<f32>(id_alto));
    let entero = medido.unwrap_or(tope);
    let (querido, sobra) = (entero.min(tope), entero > tope + 0.5);
    let alto = if medido.is_some() {
        resorte(ctx, h.id.with("alto"), querido, Resorte::HOJA).clamp(80., tope)
    } else {
        querido
    };
    let caja = Rect::from_min_size(
        pos2(ventana.center().x - ancho / 2., abajo - alto),
        vec2(ancho, alto),
    );

    // Entrada con resorte, salida con hora fija.
    let (s, opacidad, cae) = match h.cerrando {
        _ if e.quieto => (1., 1., 0.),
        None if medido.is_none() => (1., 0., 0.),
        None => {
            let x = resorte_desde(ctx, h.id, 0., 1., Resorte::HOJA);
            (
                0.86 + 0.14 * x,
                ((ctx.time() - h.desde) as f32 / 0.12).clamp(0., 1.),
                46. * (1. - x),
            )
        }
        Some(t) => {
            otro_cuadro(ctx);
            let x = ((ctx.time() - t) as f32 / SALE).clamp(0., 1.);
            (1. - 0.07 * x * x, 1. - x, 26. * x * x)
        }
    };

    // Una página que toma el lugar de otra no mueve la hoja ni la trasluce: solo lo de adentro llega suave.
    let llega = match h.vista {
        Some(t) if h.relevo && !e.quieto => entra((ctx.time() - t) as f32 / RELEVO),
        _ => 1.,
    };
    if llega < 1. {
        otro_cuadro(ctx);
    }

    let (mut salida, mut bajada) = (None, h.bajada);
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
        let v = Vidrio {
            filo: (1.5, e.c.canto),
            sombras: sombras_de_hoja(e.c.sombra),
            ..Vidrio::liso(medida::HOJA_RADIO, e.c.porcelana)
        };
        v.pintar(ui.painter(), &e.vidriera, caja);

        let dentro = caja.shrink2(vec2(medida::HOJA_MARGEN, 0.));
        let titulo = tipo::trabajo(
            pagina.titulo.as_str(),
            Peso::Normal.id(letra::TITULO),
            e.c.tinta,
            dentro.width() - 40.,
            3,
        );
        let g = ui.painter().layout_job(titulo);
        let renglon = letra::TITULO * 1.35;
        // Con un renglón, el título se centra con el botón de cerrar; con más, crece hacia abajo.
        let alto_titulo = g.size().y;
        let centro = pos2(
            dentro.left(),
            caja.top() + 20. + 22. + (alto_titulo - renglon) / 2.,
        );
        let cabeza = ui.interact(
            Rect::from_min_size(pos2(dentro.left(), caja.top() + CABEZA), g.size()),
            h.id.with("titulo"),
            Sense::focusable_noninteractive(),
        );
        cabeza.widget_info(|| WidgetInfo::labeled(Role::Heading, true, &pagina.titulo));
        // El foco pasa a la hoja en cuanto se ve: el tabulador sigue por dentro y un lector de pantalla dice el título.
        // Antes no se puede: en su primer cuadro solo se mide.
        let ya = enfocada(h.id);
        if medido.is_some()
            && h.cerrando.is_none()
            && !ctx.data(|d| d.get_temp(ya).unwrap_or(false))
        {
            ctx.data_mut(|d| d.insert_temp(ya, true));
            cabeza.request_focus();
        }
        let mut pincel = ui.painter().clone();
        pincel.multiply_opacity(llega);
        poner(
            &pincel,
            centro,
            Align2::LEFT_CENTER,
            g,
            letra::TITULO,
            e.c.tinta,
        );

        let arriba = CABEZA + alto_titulo + 10.;
        let hueco = Rect::from_min_max(
            pos2(dentro.left(), caja.top() + arriba),
            pos2(dentro.right(), caja.bottom() - if sobra { 0. } else { PIE }),
        );
        // La barra de desplazamiento va en el margen, no sobre el contenido.
        const BARRA: f32 = 20.;
        let con_barra = Rect::from_min_max(hueco.min, hueco.max + vec2(BARRA, 0.));
        let mut hijo = ui.new_child(UiBuilder::new().max_rect(con_barra));
        hijo.multiply_opacity(llega);
        hijo.spacing_mut().item_spacing = vec2(12., 10.);
        // El foco y las sombras de las piezas se salen un poco de su caja: el recorte les deja ese margen a los lados.
        let recorte = Rect::from_min_max(
            pos2(caja.left() + 6., hueco.top() - if sobra { 0. } else { 8. }),
            pos2(caja.right() - 6., caja.bottom() - 2.),
        );
        hijo.set_clip_rect(recorte.intersect(ventana));
        let mut rollo = ScrollArea::vertical().id_salt(h.id);
        if let Some(r) = &h.regreso {
            rollo = rollo.vertical_scroll_offset(r.bajada);
        }
        let sale = rollo
            .max_height(hueco.height().max(1.))
            .auto_shrink(false)
            .scroll_bar_visibility(if sobra {
                ScrollBarVisibility::VisibleWhenNeeded
            } else {
                ScrollBarVisibility::AlwaysHidden
            })
            .show(&mut hijo, |ui| {
                ui.set_clip_rect(recorte.intersect(ventana));
                let ancho = hueco.width();
                ui.allocate_ui(vec2(ancho, 0.), |ui| {
                    ui.set_width(ancho);
                    contenido(ui);
                });
                if sobra {
                    ui.add_space(PIE - 10.);
                }
            });
        bajada = sale.state.clamped_offset().y;
        // Solo si todavía está: lo que se quitó no puede tener el foco.
        let suyo = h.regreso.as_ref().and_then(|r| r.foco);
        if let Some(r) = suyo.and_then(|f| ctx.read_response(f)) {
            r.request_focus();
        }
        let cuerpo = sale.content_size.y - if sobra { PIE } else { 0. };
        let nuevo = (arriba + cuerpo + PIE).round();
        if medido.is_none_or(|m| (m - nuevo).abs() > 0.5) {
            ctx.data_mut(|d| d.insert_temp(id_alto, nuevo));
            if medido.is_none() {
                ctx.request_discard("la hoja se mide antes de verse");
            }
            otro_cuadro(ctx);
        }
        if sobra {
            let y = sale.state.clamped_offset().y;
            let falta = (sale.content_size.y - sale.inner_rect.height() - y).max(0.);
            velo(
                ui,
                Rect::from_min_size(
                    pos2(caja.left() + 8., hueco.top()),
                    vec2(caja.width() - 16., 18.),
                ),
                e.c.porcelana,
                (y / 18.).min(1.),
                true,
            );
            velo(
                ui,
                Rect::from_min_max(
                    pos2(caja.left() + 34., caja.bottom() - 30.),
                    pos2(caja.right() - 34., caja.bottom() - 2.),
                ),
                e.c.porcelana,
                (falta / 18.).min(1.),
                false,
            );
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
            salida = Some(Salida::Tecla);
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
    (salida, bajada)
}

/// Un degradado de `color` a nada, para que lo que se desplaza no se corte de golpe.
fn velo(ui: &Ui, caja: Rect, color: Color32, fuerza: f32, arriba: bool) {
    if fuerza <= 0. {
        return;
    }
    let (lleno, nada) = (con(color, fuerza), con(color, 0.));
    let (a, b) = if arriba { (lleno, nada) } else { (nada, lleno) };
    let mut m = Mesh::default();
    for (p, c) in [
        (caja.left_top(), a),
        (caja.right_top(), a),
        (caja.left_bottom(), b),
        (caja.right_bottom(), b),
    ] {
        m.colored_vertex(p, c);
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
