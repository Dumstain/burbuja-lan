//! La portada de un juego. Sirve una vertical de tienda, un encabezado ancho o un icono: ninguno se deforma.
use super::{
    horizonte::{self, Tono},
    momento::{en_un_disco, siguiente},
};
use crate::{
    iconos::{self, Icono},
    letra::Peso,
    piezas::{ENTERA, Esquina, Imagen, Pincel, Toque, capsula, estampa, marca, poner, renglon_de},
    tema::{Estilo, con, letra, mezclar},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, Id, Painter, Pos2, Rect, Response, Role, Ui, Vec2, pos2, vec2,
};

const RADIO: f32 = 18.;
const ROTULO: f32 = 30.;
/// Cada renglón de más, bajo el nombre.
pub const RENGLON: f32 = 20.;

pub fn alto_imagen(ancho: f32) -> f32 {
    (ancho * 4. / 3.).round()
}
/// Con el nombre debajo.
pub fn alto(ancho: f32) -> f32 {
    alto_imagen(ancho) + ROTULO
}

/// Un juego en la repisa.
pub struct Ficha<'a> {
    pub nombre: &'a str,
    /// Como la nombra un lector de pantalla, y como nombra su «…».
    pub dice: &'a str,
    pub mas: &'a str,
    pub imagen: Option<Imagen>,
    pub tono: Tono,
    pub con_capsula: bool,
    /// De 0 a 1: qué tan empañada va, porque no se encuentra.
    pub vaho: f32,
}

/// Una portada que se toca, con su nombre. Lo segundo: si se pidió lo demás, con su «…» o con clic derecho.
pub fn ficha(ui: &Ui, donde: Rect, id: Id, f: &Ficha) -> (Response, bool) {
    let e = Estilo::de(ui.ctx());
    let mut t = Toque::nuevo(ui, donde, id, true, f.dice, Role::Button);
    let caja = Rect::from_min_size(donde.min, vec2(donde.width(), alto_imagen(donde.width())));
    let esquina = caja.left_top() + vec2(20., 20.);
    let esquina = Esquina::nueva(ui, &mut t, esquina, Icono::Puntos, f.mas);
    let sube = vec2(0., -3. * t.encima);
    let vista = t.encogida(caja, 0.97).translate(sube);
    let como = (t.encima, f.vaho);
    pintar(ui, vista, f.nombre, f.imagen, f.tono, como);
    let p = ui.painter();
    if f.con_capsula {
        let centro = vista.right_top() + vec2(-17., 17.);
        marca(p, &e, centro, Icono::Capsula);
    }
    let color = mezclar(e.c.tinta, e.c.honda, t.encima);
    let ancho = donde.width() - 4.;
    let g = renglon_de(p, f.nombre, Peso::Normal, letra::DETALLE, color, ancho);
    let centro = pos2(donde.center().x, caja.bottom() + 17.);
    poner(p, centro, Align2::CENTER_CENTER, g, letra::DETALLE, color);
    esquina.pintar(p, &e, sube);
    t.anillo(p, &e, caja, RADIO);
    (t.r, esquina.tocada)
}

/// Solo el dibujo. De 0 a 1: el ratón está encima, y qué tan empañada va.
pub fn pintar(
    ui: &Ui,
    caja: Rect,
    nombre: &str,
    imagen: Option<Imagen>,
    tono: Tono,
    (encima, vaho): (f32, f32),
) {
    let (p, e) = (ui.painter(), Estilo::de(ui.ctx()));
    let sombra = if e.c.noche > 0.5 {
        con(Color32::from_rgb(0, 8, 20), 0.45)
    } else {
        con(Color32::from_rgb(10, 80, 120), 0.26)
    };
    let brillo = con(Color32::from_rgb(0x46, 0xc8, 0xfa), 0.7 * encima);
    let color = tono.color(e.c.noche);
    Vidrio {
        sombras: [
            Sombra::nueva(sombra, 3., 10.),
            Sombra::nueva(brillo, 0., 20.),
            Sombra::NO,
        ],
        ..Vidrio::liso(RADIO, color)
    }
    .pintar(p, &e.vidriera, caja);
    sola(&Pincel::nuevo(p), caja, RADIO, imagen, color, |con_letra| {
        horizonte::pintar(p, &e, caja, RADIO, nombre, tono);
        if con_letra {
            inicial(p, &e, caja, nombre, color);
        }
    });
    capsula::empanar(p, caja, RADIO, vaho);
    Vidrio {
        filo: (1., con(Color32::WHITE, 0.38)),
        linea: (0., 1., con(e.c.linea, 0.7)),
        ..Vidrio::liso(RADIO, Color32::TRANSPARENT)
    }
    .pintar(p, &e.vidriera, caja);
}

/// La portada sola: sin sombra ni línea, y con el radio que se pida. `mundo` pinta lo que va detrás de un icono y lo que va si no
/// hay imagen: entonces, con la inicial.
fn sola(
    t: &Pincel,
    caja: Rect,
    radio: f32,
    imagen: Option<Imagen>,
    color: Color32,
    mundo: impl FnOnce(bool),
) {
    let Some((textura, m)) = imagen else {
        return mundo(true);
    };
    let forma = m.x / m.y;
    if forma < 0.95 {
        return t.estampa(caja, radio, (textura, m));
    }
    if forma > 1.25 {
        // Un encabezado ancho: entero, sobre sí mismo ampliado y oscurecido.
        t.estampa(caja, radio, (textura, m));
        t.lisa(caja, radio, con(mezclar(color, Color32::BLACK, 0.35), 0.72));
        let franja = vec2(caja.width(), caja.width() / forma);
        let franja = Rect::from_center_size(caja.center(), franja);
        return t.imagen((textura, ENTERA), franja, 1.);
    }
    mundo(false);
    let lado = m.max_elem().min(caja.width() * 0.58);
    let icono = Rect::from_center_size(en_el_cielo(caja), m / m.max_elem() * lado);
    t.imagen((textura, ENTERA), icono, 1.);
}

/// La que va adentro de una cápsula, que puede ir girada. `color`, el del día aunque sea de noche: así se reconoce la misma.
pub fn en_vidrio(
    t: &Pincel,
    caja: Rect,
    radio: f32,
    nombre: &str,
    imagen: Option<Imagen>,
    (color, noche): (Color32, f32),
) {
    // La repisa de juegos las recorta. Aquí se ven enteras: una de 2 × 3 se aplasta un octavo y nada se queda bajo el agua.
    let entera = |(t, m): Imagen| {
        let forma = m.x / m.y;
        let cede = (caja.aspect_ratio() / forma).clamp(8. / 9., 9. / 8.);
        let k = if forma < 0.95 { cede } else { 1. };
        (t, vec2(m.x * k, m.y))
    };
    sola(t, caja, radio, imagen.map(entera), color, |con_letra| {
        horizonte::en_vidrio(t, caja, radio, nombre, color, noche);
        // De medio en medio punto: mientras la cápsula crece no se arma una letra nueva en cada cuadro.
        let talla = (caja.width() * 0.92).round() / 2.;
        let centro = en_el_cielo(caja) - vec2(0., 0.02 * talla);
        match primera(nombre) {
            _ if !con_letra => {}
            Some(letra) => {
                let (p, ancho) = (t.pintor(), caja.width());
                let g = renglon_de(p, &letra, Peso::Media, talla, Color32::WHITE, ancho);
                let sombra = con(Color32::from_rgb(5, 20, 42), 0.04);
                for i in 0..8 {
                    let v = Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                    t.letra(centro + v * talla * 0.035, &g, talla, sombra);
                }
                t.letra(centro, &g, talla, Color32::WHITE);
            }
            None => t.icono(Icono::Mando, centro, talla, 3., Color32::WHITE),
        }
    });
}

/// Dónde va la letra o el icono sobre el horizonte: en el cielo, sin tocar el agua.
fn en_el_cielo(caja: Rect) -> Pos2 {
    caja.center_top() + vec2(0., caja.height() * 0.42)
}
fn primera(nombre: &str) -> Option<String> {
    let letra = nombre.chars().find(|c| c.is_alphanumeric())?;
    Some(letra.to_uppercase().collect())
}

/// La primera letra del nombre, flotando en el cielo. Si no tiene, un mando.
fn inicial(p: &Painter, e: &Estilo, caja: Rect, nombre: &str, color: Color32) {
    let (centro, talla) = (en_el_cielo(caja), (caja.width() * 0.46).round());
    // Una sombra del mismo tono la despega de lo claro del horizonte.
    let sombra = con(mezclar(color, Color32::BLACK, 0.45), 0.55);
    let nucleo = Rect::from_center_size(centro, Vec2::splat(talla * 0.4));
    Vidrio::bruma(talla * 0.2, talla * 0.7, sombra).pintar(p, &e.vidriera, nucleo);
    let Some(letra) = primera(nombre) else {
        return iconos::pintar(p, Icono::Mando, centro, talla, 3., Color32::WHITE);
    };
    let ancho = caja.width();
    let g = renglon_de(p, &letra, Peso::Media, talla, Color32::WHITE, ancho);
    poner(p, centro, Align2::CENTER_CENTER, g, talla, Color32::WHITE);
}

/// El disco de un juego en su pastilla. Sin portada, el mismo pedazo de mundo que lleva su cápsula.
pub fn sello(
    p: &Painter,
    centro: Pos2,
    lado: f32,
    nombre: &str,
    imagen: Option<Imagen>,
    tono: Tono,
) {
    let caja = Rect::from_center_size(centro, Vec2::splat(lado));
    if let Some(i) = imagen {
        return estampa(p, caja, lado / 2., i);
    }
    let color = (tono.color(0.), Estilo::de(p.ctx()).c.noche);
    let desde = siguiente(p);
    en_vidrio(&Pincel::nuevo(p), caja, lado / 2., nombre, None, color);
    // Sus luces son las de una caja: en las esquinas se salen de un disco.
    en_un_disco(p, desde, centro, lado / 2.);
}
