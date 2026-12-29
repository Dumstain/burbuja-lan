//! Lo que se dibuja junto a la cápsula cuando se pregunta si instalarla: por dónde se comunica, qué se queda encerrado y qué no.
use super::{Lamina, Luz, Vidrios};
use crate::{
    iconos::{self, Icono},
    piezas::{Pincel, Postura, radio_de_sombra, redondeada},
    tema::{Estilo, con, hex, mezclar},
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2, epaint::EllipseShape, pos2, vec2};

/// Un hilo de luz con su perla, como los que unen las burbujas. Sale y llega derecho, a lo ancho. `hasta`, de 0 a 1, es lo que ya
/// corrió. Color: `agua`, o `miel` si lo que sale no está encerrado.
pub fn hilo(p: &Painter, de: Pos2, a: Pos2, color: Color32, hasta: f32) {
    if hasta <= 0.01 {
        return;
    }
    const PARTES: u32 = 40;
    /// En qué parte del camino va la perla.
    const PERLA: f32 = 1. / 1.55;
    let (t, noche) = (Pincel::nuevo(p), Estilo::de(p.ctx()).c.noche);
    let sale = vec2((a.x - de.x) / 2., 0.);
    let (b, c) = (de + sale, a - sale);
    let en = |k: f32| {
        let (x, y, z) = (de.lerp(b, k), b.lerp(c, k), c.lerp(a, k));
        x.lerp(y, k).lerp(y.lerp(z, k), k)
    };
    let puntos: Vec<Pos2> = (0..=PARTES)
        .map(|i| en(i as f32 / PARTES as f32 * hasta.min(1.)))
        .collect();
    // De adentro hacia afuera: el alma casi blanca, el hilo lleno y dos halos.
    let alma = mezclar(color, mezclar(hex(0xeafaff), Color32::WHITE, noche), 0.95);
    let halos = [con(color, 0.28), con(color, 0.10)];
    let d = 0.5 / p.pixels_per_point();
    let mut aros = vec![(0., alma)];
    for (borde, dentro, fuera) in [
        (0.6, alma, color),
        (1.7, color, halos[0]),
        (3.5, halos[0], halos[1]),
        (6., halos[1], Color32::TRANSPARENT),
    ] {
        aros.extend([(f32::max(borde - d, 0.), dentro), (borde + d, fuera)]);
    }
    t.trazo(&puntos, &aros);
    if hasta >= PERLA {
        let centro = en(PERLA);
        t.mancha(centro, Vec2::splat(7.), con(Color32::WHITE, 0.9));
        t.disco(centro, 2.5, Color32::WHITE, (1., color));
    }
}

/// Por donde un hilo cruza el vidrio: un aro de luz en la pared.
pub fn puerto(p: &Painter, centro: Pos2, color: Color32, alfa: f32) {
    let (t, luz) = (Pincel::nuevo(p).tenue(alfa), luz_de(p));
    let brillo = luz.color((0x54c8f2, 0.6), (0x67d3f7, 0.6));
    t.mancha(centro, vec2(13., 16.), brillo);
    // Su línea se pinta por fuera.
    let mut aro = EllipseShape::filled(centro, vec2(3.4, 6.4), Color32::WHITE);
    aro.stroke = Stroke::new(2.2, color);
    t.pintor().add(aro);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chapa {
    /// Eso no lo puede tocar.
    Cerrado,
    /// Eso sí.
    Abierto,
}

/// La chapa de un dibujo, en su esquina de abajo a la derecha y un poco por fuera.
pub fn chapa(p: &Painter, caja: Rect, que: Chapa) {
    let (e, t, luz) = (Estilo::de(p.ctx()), Pincel::nuevo(p), luz_de(p));
    let centro = caja.right_bottom() - Vec2::splat(6.);
    let (fondo, linea) = match que {
        Chapa::Cerrado => (e.c.porcelana, e.c.agua),
        Chapa::Abierto => (luz.color((0xfdf3dc, 1.), (0x3a3018, 1.)), e.c.ojo),
    };
    t.disco(centro, 10.75, fondo, (1.5, linea));
    let p = t.pintor();
    match que {
        Chapa::Cerrado => iconos::pintar(p, Icono::Candado, centro, 15., 2.4, e.c.honda),
        Chapa::Abierto => iconos::pintar(p, Icono::Atencion, centro, 17., 2.3, e.c.ojo),
    }
}

/// El candado grande que cierra la cápsula de un servidor, en su aro. `lado` es lo que mide el disco.
pub fn candado(p: &Painter, centro: Pos2, lado: f32, alfa: f32) {
    let (e, t, luz) = (Estilo::de(p.ctx()), Pincel::nuevo(p).tenue(alfa), luz_de(p));
    let caja = Rect::from_center_size(centro, Vec2::splat(lado));
    let sombra = luz.color((0x0c486c, 0.36), (0x000814, 0.60));
    t.sombra(caja, lado / 2., 3., 9., sombra);
    let paradas = [
        (0., 0xffffff, 0x24607f),
        (0.47, 0xeefafe, 0x1b4f6b),
        (0.53, 0xd5f1fc, 0x174a66),
        (1., 0xeafaff, 0x1f5b78),
    ]
    .map(|(k, dia, noche)| (k, luz.color((dia, 1.), (noche, 1.))));
    t.caja(caja, lado / 2., &paradas);
    t.linea(caja, lado / 2., 1.6, e.c.agua);
    let icono = lado * 0.56;
    // El cuerpo del candado pesa más que su asa: así se ve centrado.
    let centro = centro - vec2(0., 0.4 * icono / 24.);
    iconos::pintar(t.pintor(), Icono::Candado, centro, icono, 2.1, e.c.honda);
}

/// Lo que mide de alto la ventana, en anchos.
pub(super) const VENTANA: f32 = 208. / 300.;
/// Sus esquinas, en el sentido del reloj: está un poco de lado.
const ESQUINAS: [Vec2; 4] = [
    vec2(0.003, 0.007),
    vec2(0.988, 0.),
    vec2(0.987, 0.933),
    vec2(0.012, 0.976),
];

/// El programa que una cápsula enciende: su ventana, afuera del vidrio, con un resplandor ámbar.
pub fn ventana(p: &Painter, centro: Pos2, ancho: f32, alfa: f32) {
    let (t, luz) = (Pincel::nuevo(p).tenue(alfa), luz_de(p));
    let Some(v) = Vidrios::de(p.ctx()) else {
        return;
    };
    let mide = vec2(ancho, ancho * VENTANA);
    let caja = Rect::from_center_size(centro, mide);
    let brillo = luz.color((0xf7c454, 0.40), (0xffcf70, 0.40));
    t.mancha(centro, vec2(0.74 * mide.x, 0.86 * mide.y), brillo);
    let sombra = luz.color((0x0c486c, 0.34), (0x000814, 0.60));
    let radio = radio_de_sombra(9., 12.);
    let silueta = ESQUINAS.map(|v| (caja.min + v * mide, radio));
    t.sombra_de(&redondeada(&silueta), 4., 12., sombra);
    t.imagen(v.imagen(Lamina::Ventana), caja, v.alfa);
}

/// Lo tuyo que una cápsula podría tocar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Objeto {
    /// Tus archivos.
    Carpeta,
    /// Internet.
    Globo,
    /// Tu burbuja: a quienes están en ella.
    Burbuja,
}

/// Su dibujo, entero y centrado en la caja.
pub fn objeto(p: &Painter, caja: Rect, que: Objeto) {
    let (t, noche) = (Pincel::nuevo(p), Estilo::de(p.ctx()).c.noche);
    let Some(v) = Vidrios::de(p.ctx()) else {
        return;
    };
    let alto = caja.height();
    let (cual, tope) = match que {
        Objeto::Carpeta => (Lamina::Carpeta, vec2(42., alto - 2.)),
        Objeto::Globo => (Lamina::Globo, Vec2::splat(alto - 2.)),
        Objeto::Burbuja => (Lamina::Pompa, Vec2::splat(alto)),
    };
    if que == Objeto::Burbuja && noche < 1. {
        let agua = con(hex(0x78cef0), 0.35 * (1. - noche));
        t.mancha(caja.center(), Vec2::splat(alto / 2.), agua);
    }
    let mide = cual.mide();
    let mide = mide * (tope.x / mide.x).min(tope.y / mide.y);
    let caja = Rect::from_center_size(caja.center(), mide);
    t.imagen(v.imagen(cual), caja, v.alfa);
}

/// Un archivo .burbuja: una hoja clara con la esquina doblada. `ancho`, lo que mide la hoja; de alto, 1.26 veces eso.
pub fn archivo(p: &Painter, centro: Pos2, ancho: f32) {
    let (t, luz, w) = (Pincel::nuevo(p), luz_de(p), ancho);
    let caja = Rect::from_center_size(centro, vec2(w, 1.26 * w));
    let (dobla, arriba) = (0.30 * w, caja.top());
    let (de, a) = (
        pos2(caja.right() - dobla, arriba),
        pos2(caja.right(), arriba + dobla),
    );
    let hoja = |radio: f32| {
        redondeada(&[
            (de, 0.),
            (a, 0.),
            (caja.right_bottom(), radio),
            (caja.left_bottom(), radio),
            (caja.left_top(), radio),
        ])
    };
    let (radio, difusa) = (0.12 * w, 0.22 * w);
    let sombra = luz.color((0x0c486c, 0.32), (0x000814, 0.60));
    let silueta = hoja(radio_de_sombra(radio, difusa));
    t.sombra_de(&silueta, 0.08 * w, difusa, sombra);
    let hoja = hoja(radio);
    let (blanco, celeste) = (Color32::WHITE, hex(0xd9f1fb));
    t.figura(&hoja, |q| {
        mezclar(blanco, celeste, (q.y - arriba) / caja.height())
    });
    let linea = con(hex(0x1478aa), 0.40);
    t.linea_de(&hoja, 1., linea);
    let doblez = redondeada(&[(de, 0.), (a, 0.), (pos2(de.x, a.y), 0.24 * dobla)]);
    t.figura(&doblez, |_| hex(0xa9def6));
    t.linea_de(&doblez, 1., linea);

    // La cápsula de los iconos.
    let medio = vec2(0.30, 0.165) * w;
    let centro = pos2(centro.x, arriba + caja.height() * 0.60);
    let t = t.en(Postura::nueva(centro, -45., Vec2::ZERO));
    let capsula = Rect::from_center_size(centro, medio * 2.);
    let (grosor, azul) = ((0.055 * w).max(1.4), hex(0x1784b4));
    t.lisa(capsula, medio.y, hex(0xe3f6fd));
    t.linea(capsula, medio.y, grosor, azul);
    let raya = Rect::from_center_size(centro, vec2(grosor, 2. * medio.y));
    t.lisa(raya, 0., azul);
}

fn luz_de(p: &Painter) -> Luz {
    Luz(Estilo::de(p.ctx()).c.noche)
}
