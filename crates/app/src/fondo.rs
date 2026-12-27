//! La escena viva detrás de todo. Si la tarjeta gráfica no la puede dibujar, queda un cielo quieto.
use crate::{
    gasto::Cronometro,
    tema::{Colores, mezclar},
};
use eframe::{
    egui::{Color32, Mesh, PaintCallback, Rect, Shape, Ui, mutex::Mutex},
    egui_glow::{CallbackFn, ShaderVersion},
    glow,
};
use escena::{Clave, Escena, Zona};
use image::RgbaImage;
use std::sync::Arc;

#[derive(Default)]
struct Dentro {
    escena: Option<Escena>,
    /// Fotos por poner: subirlas necesita la gráfica, así que esperan al dibujo.
    fotos: Vec<(Clave, Option<Arc<RgbaImage>>)>,
    /// Ya se pintó una vez: lo que no hizo falta para la primera imagen se termina en la segunda.
    pintada: bool,
    cronometro: Cronometro,
}

#[derive(Clone, Default)]
pub struct Fondo(Arc<Mutex<Dentro>>);

impl Fondo {
    pub fn nuevo(gl: &glow::Context) -> Self {
        let version = ShaderVersion::get(gl);
        if !version.is_new_shader_interface() {
            return Self::default();
        }
        match Escena::nueva(gl, version.version_declaration()) {
            Ok(e) => Fondo(Arc::new(Mutex::new(Dentro {
                escena: Some(e),
                cronometro: Cronometro::nuevo(gl),
                ..Default::default()
            }))),
            Err(e) => {
                tracing::error!("la escena no se puede dibujar: {e:#}");
                Self::default()
            }
        }
    }

    /// Para hablarle a la escena. `None` si no hay.
    pub fn con<R>(&self, f: impl FnOnce(&mut Escena) -> R) -> Option<R> {
        self.0.lock().escena.as_mut().map(f)
    }

    /// Le pone foto a una burbuja que ya existe, o se la quita.
    pub fn retratar(&self, quien: Clave, foto: Option<Arc<RgbaImage>>) {
        self.0.lock().fotos.push((quien, foto));
    }

    /// Lo que tardó la gráfica en pintar la escena, en milisegundos, si hay una medida nueva.
    pub fn tardanza(&self) -> Option<f32> {
        self.0.lock().cronometro.ultima.take()
    }

    /// Avanza `dt` segundos y la pinta en toda la ventana. Va primero, antes que cualquier pieza.
    pub fn pintar(&self, ui: &Ui, c: &Colores, quieto: bool, dt: f32) {
        let caja = ui.ctx().viewport_rect();
        let raton = ui.input(|i| i.pointer.hover_pos());
        let hay = self.con(|e| {
            e.ventana(caja.width(), caja.height());
            e.quieta(quieto);
            e.noche(c.noche);
            if let Some(p) = raton {
                e.raton(p.x, p.y);
            }
            e.paso(dt);
        });
        if hay.is_none() {
            return cielo(ui, caja, c);
        }
        let dentro = self.0.clone();
        let f = CallbackFn::new(move |info, p| {
            let v = info.viewport_in_pixels();
            let mut guarda = dentro.lock();
            let Dentro {
                escena: Some(e),
                fotos,
                pintada,
                cronometro,
            } = &mut *guarda
            else {
                return;
            };
            for (quien, foto) in fotos.drain(..) {
                let datos = foto.as_ref().map(|f| (f.as_raw().as_slice(), f.width()));
                e.foto(p.gl(), quien, datos);
            }
            let zona = Zona {
                x: v.left_px,
                y: v.from_bottom_px,
                ancho: v.width_px,
                alto: v.height_px,
            };
            if std::mem::replace(pintada, true) {
                e.completar(p.gl());
            }
            cronometro.medir(p.gl(), || e.pintar(p.gl(), zona));
            if let Some(q) = e.queja() {
                tracing::error!("a la escena le falta una parte: {q}");
            }
        });
        ui.painter().add(PaintCallback {
            rect: caja,
            callback: Arc::new(f),
        });
    }

    pub fn destruir(&self, gl: &glow::Context) {
        let mut d = self.0.lock();
        d.cronometro.destruir(gl);
        if let Some(mut e) = d.escena.take() {
            e.destruir(gl);
        }
    }
}

/// El cielo quieto: a qué altura va cada color, de arriba abajo, de día y de noche.
const CIELO: [(f32, [u8; 3], [u8; 3]); 4] = [
    (0., [0x5f, 0xb9, 0xe6], [0x05, 0x12, 0x28]),
    (0.52, [0xd8, 0xf2, 0xfb], [0x1a, 0x4a, 0x6a]),
    (0.56, [0x6c, 0xc4, 0xde], [0x0c, 0x34, 0x50]),
    (1., [0x1f, 0x86, 0xb0], [0x04, 0x14, 0x24]),
];

/// `y`: de 0, arriba, a 1, abajo.
pub fn color_del_cielo(y: f32, noche: f32) -> Color32 {
    let en = |(_, dia, oscuro): (f32, [u8; 3], [u8; 3])| {
        let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        mezclar(color(dia), color(oscuro), noche)
    };
    let tramo = CIELO.windows(2).find(|t| y <= t[1].0);
    match tramo {
        Some([a, b]) => mezclar(en(*a), en(*b), (y - a.0) / (b.0 - a.0)),
        _ => en(CIELO[3]),
    }
}

fn cielo(ui: &Ui, caja: Rect, c: &Colores) {
    let mut m = Mesh::default();
    for (i, y) in CIELO.map(|f| f.0).into_iter().enumerate() {
        let color = color_del_cielo(y, c.noche);
        let y = caja.top() + caja.height() * y;
        m.colored_vertex(eframe::egui::pos2(caja.left(), y), color);
        m.colored_vertex(eframe::egui::pos2(caja.right(), y), color);
        if i > 0 {
            let k = 2 * i as u32;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    ui.painter().add(Shape::mesh(m));
}
