//! Las piezas de la interfaz. Todas se tocan con ratón y teclado, tienen nombre para lectores de pantalla y se dibujan
//! con el mismo vidrio (`crate::vidrio`).
//!
//! Las que van en el flujo de una hoja son `Widget` (`ui.add(Blanco::nuevo("Copiar"))`); las que tienen lugar fijo en la
//! ventana reciben dónde van.
mod aviso;
mod boton;
mod campo;
pub mod capsula;
mod cara;
mod columna;
mod eleccion;
mod esquina;
mod estampa;
mod gema;
mod hoja;
mod letrero;
mod orilla;
mod pincel;
mod renglon;
mod respiro;
mod rotulo;
mod techo;
mod visita;

pub use aviso::{Avisos, Clase, Oferta};
pub(crate) use boton::bruma;
pub use boton::{Blanco, Gel};
pub use campo::Campo;
pub use cara::{Cara, cara};
pub use columna::{Columna, Pieza, leido, letras};
pub use eleccion::{Interruptor, Opciones, ajuste, con_flechas};
pub use esquina::{Esquina, marca};
pub use estampa::{Imagen, estampa};
pub use gema::{Adorno, Gema, Lado, Lateral, Redondo};
pub use hoja::{
    BOTONES, Hojas, Pagina, Parte, Salida, cabe, entrada, lista, que_baja, sin_recorte,
};
pub use letrero::Letrero;
pub use orilla::{Orilla, loma, ola};
pub(crate) use pincel::{ENTERA, Pincel, Postura, parada, radio_de_sombra, redondeada};
pub use renglon::Renglon;
pub use respiro::{
    cambiantes, lista_con_respiro, recien_cambio, sin_contestar, ya_paso, ya_respiro,
};
pub use rotulo::{Junto, Rotulo, dicho, dura_dicho, frase};
pub use techo::{Techo, techo};
pub use visita::{PICO, RespuestaVisita, Visita};

use respiro::{Calma, hay_calma};

use crate::{
    letra::{self, Peso},
    resorte::{Resorte, fundido, olvidar, olvidar_lo_que_no_se_ve, resorte},
    tema::{Estilo, medida, otro_cuadro},
    vidrio::Vidrio,
};
use eframe::egui::{
    Align2, Color32, Context, CursorIcon, Event, Galley, Id, Key, Painter, Pos2, Rect, Response,
    Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo,
    emath::TSTransform,
    epaint::text::{LayoutJob, PlacedRow, TextFormat},
    vec2,
};
use std::sync::Arc;

/// Cómo está una pieza en este cuadro, ya suavizado.
pub struct Toque {
    pub r: Response,
    /// De 0 a 1: el ratón está encima.
    pub encima: f32,
    /// De 0 a 1: la están apretando.
    pub presion: f32,
    /// De 0 a 1: tiene el foco del teclado.
    pub foco: f32,
    pub activo: bool,
}

impl Toque {
    /// Registra una zona que se puede tocar, con su nombre para lectores de pantalla.
    pub fn nuevo(ui: &Ui, caja: Rect, id: Id, activo: bool, nombre: &str, papel: Role) -> Toque {
        Self::con_sentido(ui, caja, id, activo, Sense::click(), || {
            WidgetInfo::labeled(papel, activo && ui.is_enabled(), nombre)
        })
    }

    pub fn con_sentido(
        ui: &Ui,
        caja: Rect,
        id: Id,
        activo: bool,
        sentido: Sense,
        info: impl Fn() -> WidgetInfo,
    ) -> Toque {
        // La zona de toque nunca mide menos de 44, aunque la pieza se vea más chica.
        let zona = Rect::from_center_size(caja.center(), caja.size().max(Vec2::splat(44.)));
        Self::en_zona(ui, zona, id, activo, sentido, info)
    }

    fn en_zona(
        ui: &Ui,
        zona: Rect,
        id: Id,
        activo: bool,
        sentido: Sense,
        info: impl Fn() -> WidgetInfo,
    ) -> Toque {
        let (puede, calma) = (activo && ui.is_enabled(), hay_calma(ui.ctx()));
        let calla = calma != Calma::No;
        let activo = puede && !calla;
        let sentido = match (activo, puede) {
            (true, _) => sentido,
            // Sigue pudiendo tener el foco: si lo perdiera, quien va con el teclado volvería a empezar.
            (_, true) => Sense::focusable_noninteractive(),
            _ => Sense::hover(),
        };
        let r = ui.interact(zona, id, sentido);
        if r.gained_focus() {
            a_la_vista(ui, zona);
        }
        r.widget_info(|| {
            let mut info = info();
            info.enabled &= !(calla && puede);
            info
        });
        let ctx = ui.ctx();
        if r.clicked() {
            tocar(ctx);
        }
        let fingido = fingido(ctx, id);
        let si = |real: bool, f: Fingir| activo && fingido.map_or(real, |x| x == f);
        let abajo = r.is_pointer_button_down_on();
        let encima = si(r.hovered() || abajo, Fingir::Encima) || si(false, Fingir::Presionado);
        let por_teclado = con_teclado(ctx) && r.has_focus();
        Toque {
            encima: fundido(ctx, id.with("encima"), encima, 0.16),
            presion: resorte(
                ctx,
                id.with("presion"),
                si(abajo, Fingir::Presionado) as u8 as f32,
                Resorte::PRESION,
            )
            .clamp(0., 1.2),
            foco: fundido(ctx, id.with("foco"), si(por_teclado, Fingir::Foco), 0.12),
            r: if activo {
                r.on_hover_cursor(CursorIcon::PointingHand)
            } else {
                r
            },
            activo: puede && calma != Calma::Apagada,
        }
    }

    /// El anillo del foco alrededor de `caja`.
    pub fn anillo(&self, pintor: &Painter, e: &Estilo, caja: Rect, radio: f32) {
        if self.foco > 0. {
            let sep = medida::FOCO + (1. - self.foco) * 3.;
            let color = e.c.honda.gamma_multiply(self.foco);
            Vidrio::anillo(radio, sep, medida::FOCO, color).pintar(pintor, &e.vidriera, caja);
        }
    }

    /// La caja del vidrio, encogida hacia el centro mientras se aprieta. Solo el vidrio: escalar la letra la emborrona.
    pub fn encogida(&self, caja: Rect, cuanto: f32) -> Rect {
        let s = 1. - (1. - cuanto) * self.presion;
        Rect::from_center_size(caja.center(), caja.size() * s)
    }
}

/// Pasa el foco a la pieza de ese `id`, que ya se registró en este cuadro o en el anterior.
pub fn enfocar(ui: &Ui, id: Id) {
    // Se lee antes: egui, al leer una pieza, le quita el foco si el toque de este cuadro cayó en otra.
    let suya = ui.ctx().read_response(id);
    ui.memory_mut(|m| m.request_focus(id));
    if let Some(r) = suya {
        a_la_vista(ui, r.rect);
    }
}
/// Lo que se desplaza no sigue solo al foco. Lleva aire para no quedar bajo el desvanecido de la orilla.
fn a_la_vista(ui: &Ui, zona: Rect) {
    ui.scroll_to_rect(zona.expand(24.), None);
}

/// Si lo último que movió el foco fue una tecla. No basta con preguntarle a egui: cuando el foco lo pone el programa (una
/// flecha en la repisa, una hoja que se cierra) no recuerda por qué.
fn con_teclado(ctx: &Context) -> bool {
    // Los de `raw` siguen ahí aunque alguien ya haya consumido la tecla.
    let ultimo = ctx.input(|i| {
        i.raw.events.iter().rev().find_map(|e| match e {
            Event::Key {
                key:
                    Key::Tab
                    | Key::Escape
                    | Key::ArrowUp
                    | Key::ArrowDown
                    | Key::ArrowLeft
                    | Key::ArrowRight,
                pressed: true,
                ..
            } => Some(true),
            Event::PointerButton { pressed: true, .. } => Some(false),
            _ => None,
        })
    });
    let id = Id::unique("burbuja-con-teclado");
    ctx.data_mut(|d| {
        if let Some(teclado) = ultimo {
            d.insert_temp(id, teclado);
        }
        d.get_temp(id).unwrap_or(false)
    })
}

fn id_tocado() -> Id {
    Id::unique("burbuja-tocado")
}

/// En este cuadro se tocó una pieza.
fn tocar(ctx: &Context) {
    let pasada = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(id_tocado(), pasada));
}

/// Si en este cuadro se tocó alguna pieza. Para el sonido.
pub fn tocado(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<u64>(id_tocado())) == Some(ctx.cumulative_pass_nr())
}

fn id_cambio() -> Id {
    Id::unique("burbuja-cambio")
}

/// Un interruptor quedó encendido o apagado en este cuadro.
fn cambio(ctx: &Context, si: bool) {
    let pasada = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(id_cambio(), (pasada, si)));
}

/// Cómo quedó el interruptor que se movió en este cuadro. Para el sonido.
pub fn cambiado(ctx: &Context) -> Option<bool> {
    let (pasada, si) = ctx.data(|d| d.get_temp::<(u64, bool)>(id_cambio()))?;
    (pasada == ctx.cumulative_pass_nr()).then_some(si)
}

/// Un identificador para lo que sale y se va: una hoja, un aviso, una tarjeta. egui guarda cosas de cada uno para siempre, así que
/// se turnan entre unos pocos. Nunca toca el del que se acaba de ir, y empieza sin nada de quien lo usó antes.
pub fn turno(ctx: &Context, que: &str, cuenta: &mut u64, ocupado: impl Fn(Id) -> bool) -> Id {
    const TURNOS: u64 = 4;
    let id = |n: u64| Id::unique((que, n));
    *cuenta += 1;
    let desde = *cuenta;
    let mut n = desde % TURNOS;
    let mut van = 0;
    while ocupado(id(n)) {
        van += 1;
        n = if van < TURNOS {
            (desde + van) % TURNOS
        } else {
            van
        };
    }
    olvidar_lo_que_no_se_ve(ctx);
    olvidar(ctx, id(n));
    id(n)
}

/// Escalar `s` veces dejando quieto el punto `c`.
pub fn alrededor(c: Pos2, s: f32) -> TSTransform {
    TSTransform::new(c.to_vec2() * (1. - s), s)
}

/// Un estado fijado a mano, para las fotos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fingir {
    Encima,
    Presionado,
    Foco,
    Nada,
}
#[cfg(feature = "estudio")]
pub fn fingir(ctx: &Context, id: Id, que: Fingir) {
    ctx.data_mut(|d| d.insert_temp(id.with("fingir"), que));
}
#[cfg(feature = "estudio")]
fn fingido(ctx: &Context, id: Id) -> Option<Fingir> {
    ctx.data(|d| d.get_temp(id.with("fingir")))
}
#[cfg(not(feature = "estudio"))]
fn fingido(_: &Context, _: Id) -> Option<Fingir> {
    None
}

// --- Texto ---

/// Un renglón que se corta con «…» si no cabe en `ancho`.
pub fn renglon_de(
    pintor: &Painter,
    texto: &str,
    peso: Peso,
    talla: f32,
    color: Color32,
    ancho: f32,
) -> Arc<Galley> {
    pintor.layout_job(letra::trabajo(
        texto,
        peso.id(talla),
        color,
        ancho.max(0.),
        1,
    ))
}

/// Pinta un texto con sus mayúsculas centradas a lo alto en `punto`.
pub fn poner(
    pintor: &Painter,
    punto: Pos2,
    ancla: Align2,
    g: Arc<Galley>,
    talla: f32,
    color: Color32,
) -> Rect {
    let mut caja = ancla.anchor_size(punto, g.size());
    if ancla.y() == eframe::egui::Align::Center {
        caja = caja.translate(vec2(0., letra::ajuste_optico(talla)));
    }
    tinta(pintor, caja.min, g, color);
    caja
}

/// Pinta un párrafo sin que un renglón tape a otro. Los signos que van encima de una letra se apilan, y con cien llegarían hasta arriba
/// de la ventana: a lo más se salen un cuarto de renglón, que no alcanza las letras del de junto.
pub fn tinta(pintor: &Painter, en: Pos2, g: Arc<Galley>, color: Color32) {
    let sitio = |r: &PlacedRow| r.rect().expand(r.size.y / 4.);
    let cabe = |r: &PlacedRow| {
        let (suyo, sitio) = (r.visuals.mesh_bounds, sitio(r));
        sitio.top() <= r.pos.y + suyo.top() && r.pos.y + suyo.bottom() <= sitio.bottom()
    };
    if g.rows.iter().all(cabe) {
        pintor.galley(en, g, color);
        return;
    }
    let ventana = pintor.clip_rect();
    for r in &g.rows {
        let alto = sitio(r).translate(en.to_vec2()).y_range();
        let suyo = Rect::from_x_y_ranges(ventana.x_range(), alto).intersect(ventana);
        pintor.with_clip_rect(suyo).galley(en, g.clone(), color);
    }
}

/// El número de una persona: cifras grandes, separadas de cuatro en cuatro.
pub fn numero(ui: &mut Ui, cifras: &str) -> Response {
    let c = Estilo::de(ui.ctx()).c;
    // Son 16; el tope es por si llega otra cosa.
    let letras: Vec<char> = cifras.chars().take(24).collect();
    // Si no cabe a 40 se achica; partido en dos renglones costaría más dictarlo.
    let armar = |ui: &Ui, talla: f32| {
        let mut t = LayoutJob::default();
        for (i, grupo) in letras.chunks(4).enumerate() {
            let formato = TextFormat {
                extra_letter_spacing: talla * 0.02,
                ..TextFormat::simple(Peso::Fina.id(talla), c.tinta)
            };
            t.append(
                &grupo.iter().collect::<String>(),
                if i == 0 { 0. } else { talla * 0.42 },
                formato,
            );
        }
        ui.painter().layout_job(t)
    };
    let entero = armar(ui, crate::tema::letra::CIFRAS);
    let cabe = (ui.available_width() / entero.size().x.max(1.)).min(1.);
    let g = if cabe < 1. {
        armar(
            ui,
            (crate::tema::letra::CIFRAS * cabe)
                .floor()
                .max(crate::tema::letra::DETALLE),
        )
    } else {
        entero
    };
    let (caja, r) = ui.allocate_exact_size(g.size(), Sense::hover());
    r.widget_info(|| {
        WidgetInfo::labeled(
            Role::Label,
            true,
            letras
                .chunks(4)
                .map(String::from_iter)
                .collect::<Vec<_>>()
                .join(" "),
        )
    });
    ui.painter().galley(caja.min, g, c.tinta);
    r
}

/// Un párrafo dentro del flujo de una hoja. También lo leen los lectores de pantalla.
pub fn parrafo(ui: &mut Ui, texto: &str, peso: Peso, talla: f32, color: Color32) -> Response {
    let g = ui.painter().layout_job(letra::trabajo(
        texto,
        peso.id(talla),
        color,
        ui.available_width(),
        usize::MAX,
    ));
    let (caja, r) = ui.allocate_exact_size(
        vec2(g.size().x.min(ui.available_width()), g.size().y),
        Sense::hover(),
    );
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, leido(&g)));
    ui.painter().galley(caja.min, g, color);
    r
}

// --- Lo que se acomoda según lo que mide ---

/// Lo que midió de alto la vez pasada lo que lleva ese `id`: para saber dónde va antes de pintarlo.
pub fn medido(ctx: &Context, id: Id) -> f32 {
    ctx.data(|d| d.get_temp(id.with("mide")))
        .unwrap_or_default()
}

/// Pinta `contenido` en `caja`, de arriba hacia abajo y sin aire de más, y apunta cuánto midió. Si cambió, el cuadro se repite
/// antes de verse.
pub fn a_la_medida(ui: &mut Ui, id: Id, caja: Rect, contenido: impl FnOnce(&mut Ui)) {
    let mut suyo = ui.new_child(UiBuilder::new().max_rect(caja));
    suyo.spacing_mut().item_spacing.y = 0.;
    contenido(&mut suyo);
    let (ctx, alto) = (ui.ctx(), suyo.min_rect().height());
    if (medido(ctx, id) - alto).abs() > 0.1 {
        ctx.data_mut(|d| d.insert_temp(id.with("mide"), alto));
        ctx.request_discard("cambió lo que mide");
        otro_cuadro(ctx);
    }
}

#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_turnos;
