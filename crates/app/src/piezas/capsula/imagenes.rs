//! Las imágenes del vidrio. Las abre el hilo de `Caras` la primera vez que hacen falta, y se quedan: son las mismas para todas las
//! cápsulas. Se sacan con los guiones de `herramientas/arte/capsula`.
//!
//! Van juntas en una textura, con la tinta del pincel: así una repisa llena sale en unas cuantas órdenes de dibujo, y no en ocho por
//! cápsula.
use crate::{piezas::pincel, tema::otro_cuadro};
use eframe::egui::{Color32, Context, Id, Rect, TextureHandle, TextureId, Vec2, vec2};
use image::{ImageFormat, RgbaImage, imageops};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lamina {
    Vaso,
    Tapa,
    /// Lo que del vaso queda delante de lo de adentro: reflejos, aro y agua.
    VasoFrente,
    TapaFrente,
    Vaho,
    /// La burbuja de la que está en uso.
    Pompa,
    Servidor,
    Ventana,
    Carpeta,
    Globo,
}
impl Lamina {
    pub(super) const TODAS: [Lamina; 10] = [
        Lamina::Vaso,
        Lamina::Tapa,
        Lamina::VasoFrente,
        Lamina::TapaFrente,
        Lamina::Vaho,
        Lamina::Pompa,
        Lamina::Servidor,
        Lamina::Ventana,
        Lamina::Carpeta,
        Lamina::Globo,
    ];

    pub(super) fn datos(self) -> &'static [u8] {
        macro_rules! lamina {
            ($n:literal) => {
                include_bytes!(concat!("../../../recursos/capsula/", $n, ".webp"))
            };
        }
        match self {
            Lamina::Vaso => lamina!("vaso"),
            Lamina::Tapa => lamina!("tapa"),
            Lamina::VasoFrente => lamina!("vaso-frente"),
            Lamina::TapaFrente => lamina!("tapa-frente"),
            Lamina::Vaho => lamina!("vaho"),
            Lamina::Pompa => lamina!("pompa"),
            Lamina::Servidor => lamina!("servidor"),
            Lamina::Ventana => lamina!("ventana"),
            Lamina::Carpeta => lamina!("carpeta"),
            Lamina::Globo => lamina!("globo"),
        }
    }

    /// Su esquina en la textura y lo que mide, en píxeles.
    pub(super) fn lugar(self) -> [u32; 4] {
        match self {
            Lamina::Vaho => [0, 0, 330, 510],
            Lamina::Pompa => [352, 0, 400, 400],
            Lamina::Servidor => [768, 0, 264, 243],
            Lamina::Ventana => [768, 264, 300, 208],
            Lamina::Carpeta => [1088, 0, 180, 134],
            Lamina::Globo => [1088, 152, 200, 200],
            Lamina::Vaso => [0, 512, 440, 680],
            Lamina::Tapa => [440, 512, 440, 680],
            Lamina::VasoFrente => [880, 512, 440, 680],
            // En la esquina: con la tapa levantada se busca más allá de su orilla, y ahí no hay nada.
            Lamina::TapaFrente => [1320, 512, 440, 680],
        }
    }
    pub(super) fn mide(self) -> Vec2 {
        let [.., ancho, alto] = self.lugar();
        vec2(ancho as f32, alto as f32)
    }
}

/// Lo que mide la textura, y dónde va en ella la tinta. Achicada se juntan los píxeles vecinos: por eso entre una cosa y otra hay
/// aire, y todas las esquinas son múltiplos de 8.
const TODA: [u32; 2] = [1760, 1200];
const TINTA: [u32; 2] = [1312, 0];

/// Qué parte de la textura es.
fn parte([x, y, ancho, alto]: [u32; 4]) -> Rect {
    let toda = vec2(TODA[0] as f32, TODA[1] as f32);
    let esquina = vec2(x as f32, y as f32) / toda;
    Rect::from_min_size(esquina.to_pos2(), vec2(ancho as f32, alto as f32) / toda)
}

/// La textura completa, con el alfa ya multiplicado. Abrir las diez tarda: va en el otro hilo.
pub(crate) fn armar() -> Option<RgbaImage> {
    let mut toda = RgbaImage::new(TODA[0], TODA[1]);
    for l in Lamina::TODAS {
        let una = image::load_from_memory_with_format(l.datos(), ImageFormat::WebP);
        let [x, y, ..] = l.lugar();
        imageops::replace(&mut toda, &una.ok()?.into_rgba8(), x.into(), y.into());
    }
    for p in toda.pixels_mut() {
        let [r, g, b, a] = p.0;
        p.0 = Color32::from_rgba_unmultiplied(r, g, b, a).to_array();
    }
    let ([x, y], [ancho, alto]) = (TINTA, pincel::TINTA.map(|v| v as u32));
    let tinta = pincel::dibujar_tinta().as_raw().to_vec();
    let tinta = RgbaImage::from_raw(ancho, alto, tinta)?;
    imageops::replace(&mut toda, &tinta, x.into(), y.into());
    Some(toda)
}

#[derive(Clone, Default)]
enum Estado {
    #[default]
    SinPedir,
    PorTraer,
    EnCamino,
    /// Y a qué hora llegó.
    Lista(TextureHandle, f64),
}

fn con_estado<R>(ctx: &Context, f: impl FnOnce(&mut Estado) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default(Id::unique("burbuja-laminas"))))
}

/// Que se vayan abriendo. Dibujar una cápsula también las pide; esto es para que ya estén cuando le toque salir.
pub fn preparar(ctx: &Context) {
    let nuevas = con_estado(ctx, |e| {
        let nuevas = matches!(e, Estado::SinPedir);
        if nuevas {
            *e = Estado::PorTraer;
        }
        nuevas
    });
    if nuevas {
        otro_cuadro(ctx);
    }
}

/// Si alguien las pidió y nadie ha ido por ellas. Se contesta que sí una sola vez.
pub(crate) fn por_traer(ctx: &Context) -> bool {
    con_estado(ctx, |e| {
        let si = matches!(e, Estado::PorTraer);
        if si {
            *e = Estado::EnCamino;
        }
        si
    })
}

pub(crate) fn llego(ctx: &Context, textura: TextureHandle) {
    let [ancho, alto] = pincel::TINTA.map(|v| v as u32);
    let tinta = parte([TINTA[0], TINTA[1], ancho, alto]);
    pincel::cambiar_tinta(ctx, textura.clone(), tinta);
    let ahora = ctx.input(|i| i.time);
    con_estado(ctx, |e| *e = Estado::Lista(textura, ahora));
}

#[derive(Clone, Copy)]
pub(super) struct Vidrios {
    textura: TextureId,
    /// Entran en .12 s: aparecer de golpe parecería un parpadeo.
    pub alfa: f32,
}
impl Vidrios {
    /// `None` mientras no lleguen.
    pub fn de(ctx: &Context) -> Option<Vidrios> {
        preparar(ctx);
        let (textura, desde) = con_estado(ctx, |e| match e {
            Estado::Lista(textura, desde) => Some((textura.id(), *desde)),
            _ => None,
        })?;
        let lleva = ctx.input(|i| i.time) - desde;
        let alfa = (lleva / 0.12).clamp(0., 1.) as f32;
        if alfa < 1. {
            otro_cuadro(ctx);
        }
        Some(Vidrios { textura, alfa })
    }
    /// Su textura y qué parte de ella es.
    pub fn imagen(self, cual: Lamina) -> (TextureId, Rect) {
        (self.textura, parte(cual.lugar()))
    }
}
