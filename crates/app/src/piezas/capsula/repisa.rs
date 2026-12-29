//! La tabla de vidrio donde se apoyan las cápsulas.
use super::Luz;
use crate::{
    piezas::{Pincel, parada, redondeada},
    tema::{Estilo, con, hex},
};
use eframe::egui::{Color32, Painter, Pos2, Rangef, Rect, Vec2, pos2, vec2};

/// Cuánto se ve de la cara de arriba por detrás y por delante de la línea de apoyo, y lo que mide el canto.
const ATRAS: f32 = 6.;
const FRENTE: f32 = 5.;
const CANTO: f32 = 8.;

/// De orilla a orilla en `ancho`, con la línea donde se apoyan en `piso`. Se enciende debajo de cada cápsula: `centros`, y su `d`.
pub fn tabla(p: &Painter, ancho: Rangef, piso: f32, centros: &[f32], d: f32) {
    let e = Estilo::de(p.ctx());
    let (t, luz, noche) = (Pincel::nuevo(p), Luz(e.c.noche), e.c.noche);
    let (atras, frente) = (piso - ATRAS, piso + FRENTE);
    let canto = Rect::from_x_y_ranges(ancho, frente..=frente + CANTO);
    let cara = Rect::from_x_y_ranges(ancho, atras..=frente + 1.);

    // La cara de arriba: casi aire atrás, clara adelante. Va en perspectiva, con las esquinas de atrás redondas.
    let paradas = [
        (0., luz.color((0x96d4ee, 0.30), (0x6ec4e6, 0.10))),
        (0.5, luz.color((0xb2e2f5, 0.42), (0x73c9ea, 0.22))),
        (1., luz.color((0xcef0fc, 0.85), (0x78ceee, 0.34))),
    ];
    let color = |q: Pos2| parada(&paradas, (q.y - atras) / (frente - atras));
    let lado = derecha_de_la_cara(cara);
    t.silueta(&lado, cara.center().x, color);
    let linea = luz.color((0x5cb0d4, 0.40), (0x96dcf6, 0.34));
    let espejo = |q: &Pos2| pos2(2. * cara.center().x - q.x, q.y);
    let puntos: Vec<Pos2> = lado.iter().map(|(q, _)| *q).collect();
    let vuelta: Vec<Pos2> = (puntos.iter().copied())
        .chain(puntos.iter().rev().map(espejo))
        .collect();
    t.linea_de(&vuelta, 0.8, linea);
    let en_la_cara = t.dentro(cara);
    for &x in centros {
        let sombra = luz.color((0x14608c, 0.20), (0x000814, 0.50));
        en_la_cara.mancha(pos2(x, piso + 2.), vec2(0.62 * d, 7.), sombra);
        let brillo = luz.color((0x6edafa, 0.75), (0x60d8fa, 0.55));
        en_la_cara.mancha(pos2(x, frente), vec2(0.52 * d, 6.), brillo);
    }

    // El canto: ahí el vidrio tiene color.
    const RADIO: f32 = 3.5;
    let paradas = [
        (0., 0xeefbff, 0x8fd2ec),
        (0.20, 0xb4e3f6, 0x3a7f9e),
        (0.60, 0x8fd2ee, 0x1f5874),
        (1., 0xc4edfb, 0x4f9fbe),
    ]
    .map(|(k, dia, de_noche)| (k, luz.color((dia, 1.), (de_noche, 1.))));
    t.caja(canto, RADIO, &paradas);
    let en_el_canto = t.dentro(canto);
    let brillo = con(hex(0xf0feff), 0.90 - 0.40 * noche);
    for &x in centros {
        let centro = pos2(x, canto.top() + CANTO * 0.7);
        en_el_canto.mancha(centro, vec2(0.52 * d, CANTO * 1.1), brillo);
    }
    // En las dos puntas, donde se ve más vidrio junto, un poco más de color.
    const PUNTA: f32 = 9.;
    let punta = luz.color((0x40a0cc, 0.42), (0xaaeafc, 0.55));
    for (x, hacia) in [(canto.left(), PUNTA), (canto.right(), -PUNTA)] {
        let (arriba, abajo) = (canto.top(), canto.bottom());
        let mut esquinas = [
            (pos2(x, arriba), RADIO),
            (pos2(x + hacia, arriba), 0.),
            (pos2(x + hacia, abajo), 0.),
            (pos2(x, abajo), RADIO),
        ];
        if hacia < 0. {
            esquinas.reverse();
        }
        t.figura(&redondeada(&esquinas), |q| {
            punta.gamma_multiply(1. - ((q.x - x) / hacia).clamp(0., 1.))
        });
    }
    let raya = Rect::from_min_size(canto.min + vec2(2., 0.5), vec2(canto.width() - 4., 1.));
    t.lisa(raya, 0., con(Color32::WHITE, 1. - 0.45 * noche));
    let linea = luz.color((0x1478aa, 0.24), (0x0a2436, 0.70));
    t.linea(canto.expand(0.5), 4., 1., linea);
}

/// La orilla derecha de la cara: la esquina de atrás, redonda, y el borde que se abre hacia adelante.
fn derecha_de_la_cara(cara: Rect) -> Vec<(Pos2, Vec2)> {
    let en = |x: f32, y: f32| pos2(cara.right() - x, cara.top() + y);
    let (a, b, c) = (en(11.5, 0.), en(8.6, 0.), en(7.5, 2.4));
    let abajo = pos2(cara.right() - 1.5, cara.bottom());
    let afuera = (abajo - c).normalized().rot90();
    let mut v: Vec<_> = (0..=4)
        .map(|i| {
            let k = i as f32 / 4.;
            let q = a.lerp(b, k).lerp(b.lerp(c, k), k);
            (q, (Vec2::UP * (1. - k) + afuera * k).normalized())
        })
        .collect();
    // Uno a la mitad: ahí cambia el degradado.
    let mitad = (ATRAS + FRENTE) / 2. - 2.4;
    let k = mitad / (abajo.y - c.y);
    v.extend([(c.lerp(abajo, k), afuera), (abajo, afuera)]);
    v
}
