//! Escribe los títulos, una sola vez cada uno, al doble del tamaño en que se ven. Después solo se mueven y se funden.
use crate::{compositor::Marco, curva::tramo};
use anyhow::anyhow;
use app::{
    aplicacion::vestir,
    estudio::Estudio,
    iconos::{self, Icono},
    letra::{self, Peso},
    tema::Colores,
    vidrio::{Vidrio, sombras_de_hoja},
};
use eframe::{
    egui::{
        Align, ClippedPrimitive, Context, LayerId, Pos2, RawInput, Rect, TextFormat, TexturesDelta,
        Vec2, ViewportId, ViewportInfo, pos2, text::LayoutJob, vec2,
    },
    egui_glow::Painter,
    glow::{self, HasContext as _},
};

/// Cuántos píxeles de la estampa hay en cada píxel del video.
const FINURA: f32 = 2.;
const ENTRA: f64 = 0.55;
const SALE: f64 = 0.35;
/// Lo que sube al entrar.
const SUBE: f32 = 14.;
/// Dónde queda el centro de los títulos, en fracciones de lo alto: un poco arriba, para que no descansen sobre la isla.
const ALTURA: f32 = 0.45;

#[derive(Clone, Copy)]
pub enum Sitio {
    /// A 132 píxeles del borde izquierdo, con el centro a [`ALTURA`] de lo alto.
    Izquierda,
    /// Centrado a lo ancho, con el centro del renglón a esta altura.
    Centro(f32),
}

pub struct Titulo {
    /// Cuándo empieza a verse y cuándo ya no queda nada.
    pub de: f64,
    pub a: f64,
    pub texto: &'static str,
    pub talla: f32,
    pub sitio: Sitio,
    pub noche: bool,
    /// En vez de `texto`, la marca como va en el techo.
    pub marca: bool,
}

/// Un título listo para ponerse encima del cuadro.
pub struct Estampa {
    pub marco: Marco,
    /// Dónde va, en píxeles del video, con todo y su niebla.
    pub caja: Rect,
    de: f64,
    a: f64,
}

impl Estampa {
    /// Dónde va en ese segundo y con qué opacidad. `None` si no se ve.
    pub fn en(&self, t: f64) -> Option<(&Marco, Rect, f32)> {
        let entra = tramo(t, self.de, self.de + ENTRA) as f32;
        let sale = tramo(t, self.a - SALE, self.a) as f32;
        let alfa = entra * (1. - sale);
        let donde = self.caja.translate(vec2(0., SUBE * (1. - entra)));
        (alfa > 0.001).then_some((&self.marco, donde, alfa))
    }
}

pub struct Rotulista {
    ctx: Context,
    pintor: Painter,
}

impl Rotulista {
    pub fn nuevo(e: &Estudio) -> anyhow::Result<Self> {
        let gl = e.lienzo().gl();
        e.lienzo().enlazar();
        let ctx = Context::default();
        letra::instalar(&ctx);
        Ok(Rotulista {
            ctx,
            pintor: Painter::new(gl.clone(), "", None, true).map_err(|e| anyhow!("{e}"))?,
        })
    }

    pub fn escribir(&mut self, e: &Estudio, t: &Titulo, salida: Vec2) -> anyhow::Result<Estampa> {
        let c = if t.noche {
            Colores::noche()
        } else {
            Colores::dia()
        };
        let formato = |peso: Peso, color| TextFormat {
            line_height: Some((t.talla * 1.08).round()),
            font_id: peso.id(t.talla),
            color,
            ..Default::default()
        };
        let mut trabajo = LayoutJob::default();
        if t.marca {
            // El apellido, más ligero y del color del agua.
            let (nombre, apellido) = comun::marca();
            trabajo.append(&nombre, 0., formato(Peso::Normal, c.rotulo));
            trabajo.append(&apellido, t.talla * 0.25, formato(Peso::Fina, c.honda));
        } else {
            trabajo.append(t.texto, 0., formato(Peso::Fina, c.rotulo));
        }
        trabajo.wrap.max_width = f32::INFINITY;
        if matches!(t.sitio, Sitio::Centro(_)) {
            trabajo.halign = Align::Center;
        }
        // La letra se mide antes de pintarla con su lugar. El primer cuadro es para que la letra se haga con el tema puesto.
        let mut texto = None;
        for _ in 0..2 {
            let (_, mut letras) = self.cuadro(Vec2::splat(64.), &c, |ctx| {
                texto = Some(ctx.fonts_mut(|f| f.layout_job(trabajo.clone())));
            });
            e.lienzo().enlazar();
            self.pintor
                .paint_and_update_textures([64, 64], FINURA, &[], &mut letras);
        }
        let texto = texto.ok_or_else(|| anyhow!("no se pudo medir «{}»", t.texto))?;
        let niebla = t.talla * 2.;
        let margen = (niebla * 1.5).ceil() + 8.;
        let mide = texto.size().ceil();
        let medida = mide + Vec2::splat(2. * margen);
        let vidriera = e.vidriera().clone();
        let marco = self.estampar(e, medida, &c, |p| {
            let en = Rect::from_min_size(pos2(margen, margen), mide);
            // Primero toda la niebla: la de un renglón no debe aclarar las letras del de arriba.
            for r in &texto.rows {
                let renglon = r.rect();
                let ancho = renglon.width();
                let x = match t.sitio {
                    Sitio::Izquierda => en.left() + ancho / 2.,
                    Sitio::Centro(_) => en.center().x,
                };
                let centro = pos2(x, en.top() + renglon.center().y);
                let caja = Rect::from_center_size(centro, vec2(ancho, t.talla * 0.5));
                for (k, fuerza) in [(1., 0.55), (0.45, 0.4)] {
                    let color = c.niebla.gamma_multiply(fuerza);
                    Vidrio::bruma(t.talla * 0.4, niebla * k, color).pintar(p, &vidriera, caja);
                }
            }
            let donde = match t.sitio {
                Sitio::Izquierda => en.min,
                Sitio::Centro(_) => pos2(en.center().x, en.top()),
            };
            p.galley(donde, texto.clone(), c.rotulo);
        })?;
        let arriba = match t.sitio {
            Sitio::Izquierda => pos2(132., (salida.y * ALTURA - mide.y / 2.).round()),
            Sitio::Centro(y) => pos2(
                ((salida.x - mide.x) / 2.).round(),
                (y - mide.y / 2.).round(),
            ),
        };
        Ok(Estampa {
            marco,
            caja: Rect::from_min_size(arriba - Vec2::splat(margen), medida),
            de: t.de,
            a: t.a,
        })
    }

    /// El icono de un archivo de cápsula con su nombre, para colgarlo del cursor. Su caja se cuenta desde la punta.
    pub fn archivo(&mut self, e: &Estudio, nombre: &str) -> anyhow::Result<Estampa> {
        const MEDIDA: Vec2 = vec2(300., 230.);
        let (c, vidriera) = (Colores::dia(), e.vidriera().clone());
        let marco = self.estampar(e, MEDIDA, &c, |p| {
            let hoja = Rect::from_center_size(pos2(150., 90.), vec2(88., 108.));
            Vidrio {
                filo: (1.5, c.canto),
                linea: (0., 1., c.linea),
                sombras: sombras_de_hoja(c.sombra),
                ..Vidrio::liso(18., c.porcelana)
            }
            .pintar(p, &vidriera, hoja);
            iconos::pintar(p, Icono::Capsula, hoja.center(), 50., 2., c.agua);
            let trabajo = letra::trabajo(nombre, Peso::Media.id(25.), c.tinta, 280., 1);
            let texto = p.layout_job(trabajo);
            let caja = Rect::from_center_size(pos2(150., 180.), texto.size() + vec2(28., 6.));
            Vidrio {
                sombras: sombras_de_hoja(c.sombra),
                ..Vidrio::liso(20., c.porcelana)
            }
            .pintar(p, &vidriera, caja);
            let donde = caja.center() - texto.size() / 2. + vec2(0., letra::ajuste_optico(25.));
            p.galley(donde, texto, c.tinta);
        })?;
        Ok(Estampa {
            marco,
            caja: Rect::from_min_size(pos2(-150. + 34., -90. + 46.), MEDIDA),
            de: 0.,
            a: 0.,
        })
    }

    /// Pinta sobre una textura nueva y transparente.
    fn estampar(
        &mut self,
        e: &Estudio,
        medida: Vec2,
        c: &Colores,
        mut pinta: impl FnMut(&eframe::egui::Painter),
    ) -> anyhow::Result<Marco> {
        let (figuras, mut texturas) = self.cuadro(medida, c, |ctx| {
            pinta(&ctx.layer_painter(LayerId::background()));
        });
        let px = medida * FINURA;
        let gl = e.lienzo().gl();
        e.lienzo().enlazar();
        let marco = Marco::nuevo(gl, [px.x as i32, px.y as i32], glow::RGBA16F)?;
        marco.enlazar(gl);
        // SAFETY: `enlazar` dejó activo el contexto en este hilo.
        unsafe {
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        let px = [px.x as u32, px.y as u32];
        self.pintor
            .paint_and_update_textures(px, FINURA, &figuras, &mut texturas);
        Ok(marco)
    }

    fn cuadro(
        &mut self,
        medida: Vec2,
        c: &Colores,
        mut pinta: impl FnMut(&Context),
    ) -> (Vec<ClippedPrimitive>, TexturesDelta) {
        let mut entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, medida)),
            max_texture_side: Some(self.pintor.max_texture_side()),
            ..Default::default()
        };
        let ventana = ViewportInfo {
            native_pixels_per_point: Some(FINURA),
            ..Default::default()
        };
        entrada.viewports.insert(ViewportId::ROOT, ventana);
        let sale = self.ctx.run_ui(entrada, |ui| {
            vestir(ui.ctx(), c);
            pinta(ui.ctx());
        });
        let figuras = self.ctx.tessellate(sale.shapes, sale.pixels_per_point);
        (figuras, sale.textures_delta)
    }

    pub fn terminar(mut self) {
        self.pintor.destroy();
    }
}
