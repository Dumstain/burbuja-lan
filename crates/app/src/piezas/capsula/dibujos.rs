//! Los dibujos grandes de las hojas: lo que se queda encerrado, lo que solo trae pasos, lo que anda suelto y el archivo por soltar.
//!
//! Primero se pregunta dónde va en su columna, centrado a lo ancho, y luego se pinta ahí. `baja`, de 0 a 1, es lo que da
//! [`crate::piezas::que_baja`]. `lleva` son los segundos desde que se abrió la hoja: el vidrio está desde el principio y la luz llega por
//! partes. Con `f32::MAX`, todo en su lugar.
use super::{
    Adentro, Luz, MEDIO, Pose, afuera::VENTANA, alto, archivo, candado, hilo, pintar, puerto,
    unidad, ventana,
};
use crate::{
    piezas::Pincel,
    resorte::{Resorte, entre},
    tema::{Estilo, otro_cuadro},
};
use eframe::egui::{Painter, Pos2, Rect, lerp, pos2, vec2};

/// Dónde va una cerrada y de qué tamaño: arriba, junto al título, si a la derecha hay mucho que leer.
pub fn cerrada(columna: Rect, baja: f32) -> (Pos2, f32) {
    let d = lerp(116. ..=100., baja).min((columna.height() - 14.) / alto(1.));
    let y = ((columna.height() - 6.) / 2.).min(alto(d) / 2. + 24.);
    (pos2(columna.center().x, columna.top() + y), d)
}

/// Un servidor corre adentro del vidrio cerrado, con su candado en el aro. Lo único que cruza la pared es el hilo de mi burbuja:
/// `puerta` es la mitad de la orilla izquierda de su dibujo.
pub fn encerrado(p: &Painter, centro: Pos2, d: f32, puerta: Option<Pos2>, lleva: f32) {
    let lleva = hora(p, lleva);
    let pose = Pose {
        luz: 0.8 * entre(0.02, 0.34, lleva),
        ..Pose::default()
    };
    pintar(p, centro, d, &Adentro::Servidor, &pose);
    cruza(p, centro, d, puerta, lleva);
    if lleva > 0.14 {
        let cae = Resorte {
            tarda: 0.30,
            freno: 0.72,
        };
        let falta = 22. * (1. - cae.a_los(lleva - 0.14));
        let aro = centro + vec2(0., 0.11 * unidad(d) - falta);
        candado(p, aro, 0.27 * d, ((lleva - 0.14) / 0.08).min(1.));
    }
}

/// Una que solo trae instrucciones: cerrada, con su hoja de pasos. Nada corre.
pub fn con_pasos(p: &Painter, centro: Pos2, d: f32, puerta: Option<Pos2>, lleva: f32) {
    pintar(p, centro, d, &Adentro::Instrucciones, &Pose::default());
    cruza(p, centro, d, puerta, hora(p, lleva));
}

/// Lo que mide de ancho la ventana de un programa junto a su cápsula.
fn ancho_ventana(d: f32) -> f32 {
    1.5 * d - 10.
}
/// Dónde va una abierta con su programa afuera, y de qué tamaño. Todo junto, a media altura: la ventana le tapa el fondo al vaso.
pub fn abierta(columna: Rect, baja: f32) -> (Pos2, f32) {
    let d = lerp(88. ..=76., baja);
    let u = unidad(d);
    let alta = alto(d) + 0.42 * u + 0.42 * ancho_ventana(d) * VENTANA;
    let arriba = columna.top() + ((columna.height() - alta) / 2.).clamp(0., 24.);
    let centro = pos2(columna.center().x - 4., arriba + (0.42 + MEDIO) * u);
    (centro, d)
}

/// Un programa: la cápsula se abre y queda afuera, sin vidrio de por medio, con un hilo a cada cosa que puede tocar.
pub fn suelto(p: &Painter, centro: Pos2, d: f32, toca: &[Pos2], lleva: f32) {
    let lleva = hora(p, lleva);
    let ancho = ancho_ventana(d);
    let ventana_alta = ancho * VENTANA;
    let resorte = |tarda| Resorte { tarda, freno: 0.74 };
    let pose = Pose {
        tapa: resorte(0.34).a_los(lleva - 0.02),
        separa: 0.42,
        gira: 14.,
        luz: 0.5,
        ..Pose::default()
    };
    pintar(p, centro, d, &Adentro::Nada, &pose);
    let sale = resorte(0.36).a_los(lleva - 0.16);
    let en = centro + vec2(8., (MEDIO * unidad(d) - 0.08 * ventana_alta) * sale);
    let color = Estilo::de(p.ctx()).c.miel;
    for (i, a) in toca.iter().enumerate() {
        let y = -0.10 + 0.17 * (i as f32 - 1.);
        let de = en + vec2(0.44 * ancho, y * ventana_alta);
        hilo(p, de, *a + vec2(2., 0.), color, entre(0.36, 0.74, lleva));
    }
    ventana(p, en, ancho, (sale * 1.6).min(1.));
}

/// Lo que mide de ancho la que espera un archivo.
fn ancho_abierta(baja: f32) -> f32 {
    lerp(112. ..=96., baja)
}
/// Cuánto se levanta la tapa de la que espera un archivo.
const SEPARA: f32 = 0.92;
/// Lo que mide de alto con la tapa levantada.
fn alta(d: f32) -> f32 {
    alto(d) + SEPARA * unidad(d)
}
/// Lo que ocupa a lo alto, con su aire.
pub fn alto_por_soltar(baja: f32) -> f32 {
    alta(ancho_abierta(baja)) + 16.
}

/// Un archivo .burbuja flota entre la tapa y el vaso: si se suelta, entra. En una columna más baja se encoge.
pub fn por_soltar(p: &Painter, columna: Rect, baja: f32) {
    let d = ancho_abierta(baja).min((columna.height() - 16.) / alta(1.));
    let u = unidad(d);
    let centro = pos2(columna.center().x, columna.bottom() - 14. - MEDIO * u);
    let flota = centro - vec2(0., 0.36 * u);
    let luz = Luz(Estilo::de(p.ctx()).c.noche);
    let brillo = luz.color((0x60d0f6, 0.42), (0x78defc, 0.40));
    Pincel::nuevo(p).mancha(flota, vec2(1., 0.9) * u, brillo);
    let pose = Pose {
        tapa: 1.,
        separa: SEPARA,
        gira: 12.,
        luz: 0.7,
        ..Pose::default()
    };
    pintar(p, centro, d, &Adentro::Nada, &pose);
    archivo(p, flota, 0.50 * u);
}

/// El hilo de mi burbuja, que cruza la pared del vidrio.
fn cruza(p: &Painter, centro: Pos2, d: f32, puerta: Option<Pos2>, lleva: f32) {
    let Some(puerta) = puerta else { return };
    let (color, va) = (Estilo::de(p.ctx()).c.agua, entre(0.26, 0.62, lleva));
    let y = lerp(centro.y + 0.20 * d..=puerta.y, 0.30);
    let pared = pos2(centro.x + d / 2. - 1., y);
    hilo(p, pared, puerta + vec2(3., 0.), color, 2. * va - 0.8);
    puerto(p, pared, color, va);
}

/// La hora que se dibuja, y otro cuadro mientras falte algo por llegar.
fn hora(p: &Painter, lleva: f32) -> f32 {
    const DURA: f32 = 1.;
    if lleva >= DURA || Estilo::de(p.ctx()).quieto {
        return DURA;
    }
    otro_cuadro(p.ctx());
    lleva
}
