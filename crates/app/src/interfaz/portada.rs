//! La portada de un juego. Sirve una vertical de tienda, un encabezado ancho o un icono: ninguno se deforma.
use super::horizonte::{self, Tono};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::Peso,
    piezas::{Imagen, Toque, estampa, poner, renglon_de},
    tema::{Estilo, con, letra, mezclar},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, CornerRadius, Id, Painter, Rect, Response, Role, Ui, Vec2, pos2, vec2,
};

const RADIO: f32 = 18.;
const ROTULO: f32 = 30.;

pub fn alto_imagen(ancho: f32) -> f32 {
    (ancho * 4. / 3.).round()
}
/// Con el nombre debajo.
pub fn alto(ancho: f32) -> f32 {
    alto_imagen(ancho) + ROTULO
}

/// Una portada que se toca, con su nombre.
pub fn ficha(
    ui: &mut Ui,
    donde: Rect,
    id: Id,
    nombre: &str,
    (imagen, tono): (Option<Imagen>, Tono),
    con_capsula: bool,
) -> Response {
    let e = Estilo::de(ui.ctx());
    let t = Toque::nuevo(ui, donde, id, true, nombre, Role::Button);
    let caja = Rect::from_min_size(donde.min, vec2(donde.width(), alto_imagen(donde.width())));
    let sube = vec2(0., -3. * t.encima);
    let vista = t.encogida(caja, 0.97).translate(sube);
    pintar(ui, vista, nombre, imagen, tono, t.encima);
    let p = ui.painter();
    if con_capsula {
        let centro = vista.right_top() + vec2(-17., 17.);
        let sello = Vidrio {
            linea: (0., 1., con(Color32::from_rgb(12, 78, 112), 0.3)),
            ..Vidrio::liso(12., con(Color32::WHITE, 0.94))
        };
        sello.pintar(
            p,
            &e.vidriera,
            Rect::from_center_size(centro, Vec2::splat(24.)),
        );
        let azul = Color32::from_rgb(0x0f, 0x5f, 0x88);
        iconos::pintar(p, Icono::Capsula, centro, 17., 2.1, azul);
    }
    let color = mezclar(e.c.tinta, e.c.honda, t.encima);
    let ancho = donde.width() - 4.;
    let g = renglon_de(p, nombre, Peso::Normal, letra::DETALLE, color, ancho);
    let centro = pos2(donde.center().x, caja.bottom() + 17.);
    poner(p, centro, Align2::CENTER_CENTER, g, letra::DETALLE, color);
    t.anillo(ui.painter(), &e, caja, RADIO);
    t.r
}

pub fn pintar(ui: &Ui, caja: Rect, nombre: &str, imagen: Option<Imagen>, tono: Tono, encima: f32) {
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
    let entera = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
    match imagen {
        Some((t, m)) if m.x / m.y < 0.95 => estampa(p, caja, RADIO, (t, m)),
        Some((t, m)) if m.x / m.y > 1.25 => {
            // Un encabezado ancho: entero, sobre sí mismo ampliado y oscurecido.
            estampa(p, caja, RADIO, (t, m));
            let velo = con(mezclar(color, Color32::BLACK, 0.35), 0.72);
            p.rect_filled(caja, CornerRadius::same(RADIO as u8), velo);
            let alto = caja.width() * m.y / m.x;
            let franja = Rect::from_center_size(caja.center(), vec2(caja.width(), alto));
            p.image(t, franja, entera, Color32::WHITE);
        }
        Some((t, m)) => {
            horizonte::pintar(p, &e, caja, RADIO, nombre, tono);
            let lado = m.max_elem().min(caja.width() * 0.58);
            let centro = caja.center_top() + vec2(0., caja.height() * CENTRO);
            let icono = Rect::from_center_size(centro, m / m.max_elem() * lado);
            p.image(t, icono, entera, Color32::WHITE);
        }
        None => {
            horizonte::pintar(p, &e, caja, RADIO, nombre, tono);
            inicial(p, &e, caja, nombre, color);
        }
    }
    Vidrio {
        filo: (1., con(Color32::WHITE, 0.38)),
        linea: (0., 1., con(e.c.linea, 0.7)),
        ..Vidrio::liso(RADIO, Color32::TRANSPARENT)
    }
    .pintar(p, &e.vidriera, caja);
}

/// A qué altura va la letra o el icono sobre el horizonte: en el cielo, sin tocar el agua.
const CENTRO: f32 = 0.42;

/// La primera letra del nombre, flotando en el cielo. Si no tiene, un mando.
fn inicial(p: &Painter, e: &Estilo, caja: Rect, nombre: &str, color: Color32) {
    let centro = caja.center_top() + vec2(0., caja.height() * CENTRO);
    let talla = (caja.width() * 0.46).round();
    // Una sombra del mismo tono la despega de lo claro del horizonte.
    let sombra = con(mezclar(color, Color32::BLACK, 0.45), 0.55);
    let nucleo = Rect::from_center_size(centro, Vec2::splat(talla * 0.4));
    Vidrio::bruma(talla * 0.2, talla * 0.7, sombra).pintar(p, &e.vidriera, nucleo);
    let letra = nombre.chars().find(|c| c.is_alphanumeric());
    let Some(letra) = letra else {
        return iconos::pintar(p, Icono::Mando, centro, talla, 3., Color32::WHITE);
    };
    let letra: String = letra.to_uppercase().collect();
    let ancho = caja.width();
    let g = renglon_de(p, &letra, Peso::Media, talla, Color32::WHITE, ancho);
    poner(p, centro, Align2::CENTER_CENTER, g, talla, Color32::WHITE);
}

/// El icono redondo de un juego dentro de su cápsula de vidrio, en la sala.
pub fn sello(
    p: &Painter,
    centro: eframe::egui::Pos2,
    lado: f32,
    nombre: &str,
    imagen: Option<Imagen>,
) {
    let e = Estilo::de(p.ctx());
    let caja = Rect::from_center_size(centro, Vec2::splat(lado));
    match imagen {
        Some(i) => estampa(p, caja, lado / 2., i),
        None => {
            Vidrio::liso(lado / 2., con(Color32::WHITE, 0.94)).pintar(p, &e.vidriera, caja);
            // Sobre blanco, el de día.
            let color = Tono::de(nombre).color(0.);
            iconos::pintar(p, Icono::Mando, centro, lado * 0.62, TRAZO, color);
        }
    }
}
