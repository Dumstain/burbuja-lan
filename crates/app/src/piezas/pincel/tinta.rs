//! La tinta del pincel: una textura blanca, para teñirla, con las luces difusas, el canto y un pedazo liso.
use super::ENTERA;
use eframe::egui::{
    Color32, ColorImage, Context, Id, Pos2, Rect, TextureHandle, TextureId, TextureOptions, lerp,
    pos2, vec2,
};

/// Lo que mide cada luz difusa, en píxeles, y el aire alrededor de lo demás.
pub const LADO: usize = 64;
pub const AIRE: usize = 16;
pub const TINTA: [usize; 2] = [2 * LADO, LADO + 2 * AIRE];
/// Un punto blanco y parejo.
pub const LISO: Pos2 = pos2(0.875, (LADO + AIRE + AIRE / 2) as f32 / TINTA[1] as f32);
/// Cuánto cubre cada una según la distancia: al centro, o a la orilla izquierda en el canto.
const MANCHA: &[(f32, f32)] = &[(0., 1.), (0.25, 0.74), (0.5, 0.36), (0.75, 0.10), (1., 0.)];
const DESTELLO: &[(f32, f32)] = &[(0., 1.), (0.35, 0.45), (1., 0.)];
const CANTO: &[(f32, f32)] = &[
    (0., 0.26),
    (0.10, 0.07),
    (0.24, 0.),
    (0.80, 0.),
    (0.92, 0.08),
    (1., 0.28),
];

/// Su textura y qué parte de ella es.
pub fn tinta(ctx: &Context) -> (TextureId, Rect) {
    let guardada = ctx.data(|d| d.get_temp::<(TextureHandle, Rect)>(Id::unique(GUARDADA)));
    if let Some((t, parte)) = guardada {
        return (t.id(), parte);
    }
    let t = ctx.load_texture("tinta", dibujar_tinta(), TextureOptions::LINEAR);
    cambiar_tinta(ctx, t.clone(), ENTERA);
    (t.id(), ENTERA)
}
const GUARDADA: &str = "burbuja-tinta";

/// Desde ahora la tinta es esa parte de esa textura: lo que se dibuja con ella y con sus vecinas sale junto.
pub fn cambiar_tinta(ctx: &Context, textura: TextureHandle, parte: Rect) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(GUARDADA), (textura, parte)));
}

/// La mancha y el destello, uno junto al otro; aire; y abajo, el canto y lo liso.
pub fn dibujar_tinta() -> ColorImage {
    let cubre = |paradas: &[(f32, f32)], x: f32| {
        let i = paradas.partition_point(|(k, _)| *k <= x);
        match (i.checked_sub(1).map(|i| paradas[i]), paradas.get(i)) {
            (Some((a, u)), Some((b, v))) => lerp(u..=*v, (x - a) / (b - a)),
            (Some((_, u)), None) => u,
            _ => 0.,
        }
    };
    let pixeles = (0..TINTA[0] * TINTA[1]).map(|i| {
        let (x, y) = (i % TINTA[0], i / TINTA[0]);
        let del_centro = |v: usize| (v as f32 + 0.5) / (LADO as f32 / 2.) - 1.;
        let lejos = vec2(del_centro(x % LADO), del_centro(y)).length();
        let alfa = if y < LADO {
            cubre(if x < LADO { MANCHA } else { DESTELLO }, lejos)
        } else if y < LADO + AIRE {
            0.
        } else if x < LADO + 2 * AIRE {
            // Sus dos orillas siguen un poco más allá.
            let x = (x as f32 - AIRE as f32) / (LADO - 1) as f32;
            cubre(CANTO, x.clamp(0., 1.))
        } else {
            1.
        };
        Color32::from_white_alpha((alfa * 255.).round() as u8)
    });
    ColorImage::new(TINTA, pixeles.collect())
}
