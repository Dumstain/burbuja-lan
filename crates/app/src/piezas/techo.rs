//! El techo: la marca, la frase de estado y los botones de la ventana. Todo él arrastra la ventana.
use super::{Toque, frase, poner, renglon_de};
use crate::{
    iconos::{self, Icono},
    letra::Peso,
    tema::{Estilo, letra, medida, mezclar},
    ventana::Accion,
    vidrio::Vidrio,
};
use eframe::egui::{
    Align2, Color32, ColorImage, Context, Id, Painter, PointerButton, Pos2, Rect, Role, Sense,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

/// Las palabras del techo. Los nombres son para lectores de pantalla.
#[derive(Clone, Copy)]
pub struct Techo<'a> {
    pub frase: &'a str,
    pub minimizar: &'a str,
    pub agrandar: &'a str,
    pub cerrar: &'a str,
    pub agrandada: bool,
}

/// Lo que mide la burbujita de la marca.
const LADO: f32 = 20.;

/// La burbujita, dibujada para cada escala de la pantalla: así cada píxel suyo cae en uno de los de verdad.
fn talla(escala: f32) -> (u32, &'static [u8]) {
    macro_rules! talla {
        ($n:literal) => {
            (
                $n,
                include_bytes!(concat!("../../recursos/marca/", $n, ".png")),
            )
        };
    }
    let mayor: (u32, &[u8]) = talla!(40);
    let menores: [(u32, &[u8]); 3] = [talla!(20), talla!(25), talla!(30)];
    let pide = LADO * escala;
    let alcanza = menores.into_iter().find(|t| t.0 as f32 > pide - 0.5);
    alcanza.unwrap_or(mayor)
}

fn textura(ctx: &Context, (lado, png): (u32, &[u8])) -> Option<TextureHandle> {
    let id = Id::unique(("marca", lado));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let i = image::load_from_memory(png).ok()?.into_rgba8();
    let color = ColorImage::from_rgba_unmultiplied([lado as usize; 2], i.as_raw());
    let t = ctx.load_texture("marca", color, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

fn burbujita(p: &Painter, centro: Pos2) {
    let escala = p.pixels_per_point();
    let cual = talla(escala);
    let Some(t) = textura(p.ctx(), cual) else {
        return;
    };
    // Una escala que no tiene la suya encoge la siguiente.
    let suya = cual.0 as f32 / escala;
    let lado = if (suya - LADO).abs() < 1. { suya } else { LADO };
    let esquina = centro - Vec2::splat(lado / 2.);
    let esquina = (esquina.to_vec2() * escala).round() / escala;
    let caja = Rect::from_min_size(esquina.to_pos2(), Vec2::splat(lado));
    let todo = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    p.image(t.id(), caja, todo, Color32::WHITE);
}

/// La burbujita y el nombre; el apellido, más ligero y del color del agua.
fn marca(p: &Painter, e: &Estilo, izquierda: Pos2) {
    burbujita(p, izquierda + vec2(LADO / 2., 0.));
    let (nombre, apellido) = comun::marca();
    let palabras = [
        (nombre, Peso::Normal, e.c.rotulo),
        (apellido, Peso::Fina, e.c.honda),
    ]
    .map(|(dice, peso, color)| {
        let g = renglon_de(p, &dice, peso, letra::NOMBRE, color, 200.);
        (g, color)
    });
    let mut x = izquierda.x + LADO + 9.;
    let ancho: f32 = palabras.iter().map(|(g, _)| g.size().x).sum();
    let nucleo = Rect::from_center_size(pos2(x + ancho / 2., izquierda.y), vec2(ancho, 14.));
    Vidrio::bruma(7., 26., e.c.niebla).pintar(p, &e.vidriera, nucleo);
    for (g, color) in palabras {
        let punto = pos2(x, izquierda.y);
        x += g.size().x + 5.;
        poner(p, punto, Align2::LEFT_CENTER, g, letra::NOMBRE, color);
    }
}

/// Dibuja el techo y dice qué pidió la persona. La ventana lo cumple con [`crate::ventana::cumplir`].
pub fn techo(ui: &mut Ui, t: Techo) -> Option<Accion> {
    let e = Estilo::de(ui.ctx());
    let v = ui.ctx().viewport_rect();
    let y = v.top() + medida::TECHO / 2.;
    let mut accion = None;

    // Primero la zona que arrastra: lo que va encima le gana.
    let zona = Rect::from_min_size(v.min, vec2(v.width(), medida::TECHO));
    let r = ui.interact(zona, Id::unique("techo"), Sense::CLICK | Sense::DRAG);
    if r.double_clicked() {
        accion = Some(Accion::Agrandar(!t.agrandada));
    } else if r.drag_started_by(PointerButton::Primary) {
        accion = Some(Accion::Arrastrar);
    }

    marca(ui.painter(), &e, pos2(v.left() + 24., y));

    if !t.frase.is_empty() {
        // Lo que queda libre a cada lado del centro, sin llegar a la marca.
        let cabe = (v.width() - 2. * 175.).max(0.);
        let caja = frase(ui.painter(), pos2(v.center().x, y), t.frase, cabe);
        let r = ui.interact(caja, Id::unique("frase"), Sense::hover());
        r.widget_info(|| eframe::egui::WidgetInfo::labeled(Role::Status, true, t.frase));
    }

    let botones = [
        (t.cerrar, Icono::Cerrar, Accion::Cerrar),
        (
            t.agrandar,
            if t.agrandada {
                Icono::Restaurar
            } else {
                Icono::Agrandar
            },
            Accion::Agrandar(!t.agrandada),
        ),
        (t.minimizar, Icono::Minimizar, Accion::Minimizar),
    ];
    // Se registran de izquierda a derecha para que el tabulador los recorra en ese orden.
    for (i, (nombre, icono, que)) in botones.into_iter().enumerate().rev() {
        let centro = pos2(v.right() - 18. - 18. - 44. * i as f32, y);
        let caja = Rect::from_center_size(centro, Vec2::splat(36.));
        let toque = Toque::nuevo(
            ui,
            caja,
            Id::unique(("techo", i)),
            true,
            nombre,
            Role::Button,
        );
        let [fondo, linea, sobre] = e.c.techo;
        let vidrio = Vidrio {
            filo: (1., linea),
            ..Vidrio::liso(18., mezclar(fondo, sobre, toque.encima))
        };
        vidrio.pintar(ui.painter(), &e.vidriera, toque.encogida(caja, 0.92));
        iconos::pintar(ui.painter(), icono, centro, 20., 2., e.c.rotulo);
        toque.anillo(ui.painter(), &e, caja, 18.);
        if toque.r.clicked() {
            accion = Some(que);
        }
    }
    accion
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_burbujita_trae_un_dibujo_para_cada_escala() {
        for (escala, lado) in [
            (1., 20),
            (1.25, 25),
            (1.5, 30),
            (2., 40),
            (1.1, 25),
            (1.75, 40),
            (3., 40),
        ] {
            let (suyo, png) = talla(escala);
            assert_eq!(suyo, lado, "a {escala}");
            let i = image::load_from_memory(png).unwrap();
            assert_eq!((i.width(), i.height()), (lado, lado));
        }
    }
}
