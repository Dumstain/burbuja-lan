//! El respiro: lo que acaba de salir, o de cambiar de lugar, tarda un momento en aceptar un toque. Así nadie contesta sin leer,
//! ni el segundo toque de un doble clic cae en lo que subió al lugar de lo primero.
use super::{lista, tocado};
use eframe::egui::{Context, Id, Key, Ui};
use std::hash::{DefaultHasher, Hash, Hasher};

const RESPIRO: f64 = 0.6;

/// Ya pasó el respiro contado desde esa hora. Si no, pide el cuadro en que termina.
pub fn ya_respiro(ctx: &Context, desde: f64) -> bool {
    ya_paso(ctx, desde, RESPIRO)
}

/// Lo mismo, con otro plazo.
pub fn ya_paso(ctx: &Context, desde: f64, plazo: f64) -> bool {
    let falta = desde + plazo - ctx.time();
    if falta > 0. {
        ctx.request_repaint_after_secs(falta as f32);
    }
    falta <= 0.
}

/// Lo de `id` va a cambiar porque la persona lo pidió, y mientras tanto estuvo apagado: en cuanto cambie, contesta.
pub(super) fn sin_respiro(ctx: &Context, id: Id) {
    ctx.data_mut(|d| d.remove::<(String, f64)>(id));
}

/// Lo de `id`, que no se mueve de su lugar, acaba de cambiar de texto: quien ya iba a tocarlo quería lo de antes.
pub fn recien_cambio(ctx: &Context, id: Id, texto: &str) -> bool {
    let antes = ctx.data(|d| d.get_temp::<(String, f64)>(id));
    let desde = match antes {
        Some((mismo, desde)) if mismo == texto => desde,
        Some(_) => ctx.time(),
        None => f64::NEG_INFINITY,
    };
    ctx.data_mut(|d| d.insert_temp(id, (texto.to_owned(), desde)));
    !ya_respiro(ctx, desde)
}

/// Dibuja unos botones que cambian donde están: con otro `oficio` miden otra cosa y uno queda en el lugar de otro. Recién
/// cambiados no contestan, porque quien ya iba a tocarlos quería lo de antes.
pub fn cambiantes<R>(
    ui: &mut Ui,
    lugar: Id,
    oficio: &str,
    contenido: impl FnOnce(&mut Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let cambio = recien_cambio(&ctx, lugar, oficio);
    sin_contestar(&ctx, cambio, || contenido(ui))
}

fn id_calma() -> Id {
    Id::unique("burbuja-calma")
}

/// Si lo que se está dibujando contesta.
#[derive(Clone, Copy, Default, PartialEq, PartialOrd)]
pub(super) enum Calma {
    #[default]
    No,
    /// No contesta, y se ve como siempre.
    Callada,
    /// No contesta, y se ve apagado.
    Apagada,
}

pub(super) fn hay_calma(ctx: &Context) -> Calma {
    ctx.data(|d| d.get_temp(id_calma())).unwrap_or_default()
}

/// Dibuja `contenido` sin que nada suyo conteste, si `calma`. Se ve apagado, pero no pierde el foco del teclado.
pub(super) fn en_calma<R>(ctx: &Context, calma: bool, contenido: impl FnOnce() -> R) -> R {
    con_calma(ctx, calma.then_some(Calma::Apagada), contenido)
}

/// Igual, sin que se note: para lo que nadie alcanza a leer antes de que conteste.
pub fn sin_contestar<R>(ctx: &Context, calma: bool, contenido: impl FnOnce() -> R) -> R {
    con_calma(ctx, calma.then_some(Calma::Callada), contenido)
}

fn con_calma<R>(ctx: &Context, calma: Option<Calma>, contenido: impl FnOnce() -> R) -> R {
    let antes = hay_calma(ctx);
    let calma = calma.filter(|c| *c > antes).unwrap_or(antes);
    ctx.data_mut(|d| d.insert_temp(id_calma(), calma));
    let r = contenido();
    ctx.data_mut(|d| d.insert_temp(id_calma(), antes));
    r
}

#[derive(Clone, Copy)]
struct Lista {
    claves: u64,
    /// Cuándo cambió o se tocó.
    desde: f64,
}

/// Una [`lista`] cuyos renglones se van al tocarlos: el de abajo sube justo a donde quedó el puntero. Al tocar algo de ella,
/// y cuando cambia cuáles son (`claves`, en su orden), nada suyo contesta por un respiro. Con `Enter` sostenido, hasta un
/// respiro después de soltarlo. Las que van en dos partes de la hoja comparten `id`.
pub fn lista_con_respiro<R>(
    ui: &mut Ui,
    id: Id,
    claves: impl IntoIterator<Item = impl Hash>,
    contenido: impl FnOnce(&mut Ui) -> R,
) -> R {
    let ctx = ui.ctx().clone();
    let ahora = ctx.time();
    let mut cuenta = DefaultHasher::new();
    claves.into_iter().for_each(|c| c.hash(&mut cuenta));
    let claves = cuenta.finish();
    let nueva = Lista {
        claves,
        desde: f64::NEG_INFINITY,
    };
    let mut l = ctx.data(|d| d.get_temp::<Lista>(id)).unwrap_or(nueva);
    if l.claves != claves {
        l = Lista {
            claves,
            desde: ahora,
        };
    }
    let mut calma = !ya_respiro(&ctx, l.desde);
    if calma && ctx.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space)) {
        l.desde = ahora;
    }
    let antes = tocado(&ctx);
    let r = en_calma(&ctx, calma, || lista(ui, contenido));
    if !antes && tocado(&ctx) {
        l.desde = ahora;
        calma = true;
    }
    if calma {
        // Se vuelve a contar desde aquí: si nadie mueve el ratón, no hay otro cuadro que las encienda.
        ya_respiro(&ctx, l.desde);
    }
    ctx.data_mut(|d| d.insert_temp(id, l));
    r
}
