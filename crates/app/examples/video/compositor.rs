//! Del lienzo ancho al cuadro del video, todo en la tarjeta gráfica: el recorte de la cámara, los títulos, el cursor y los
//! fundidos. Los cuadros se leen con varias lecturas en vuelo, para no detener a la tarjeta en cada uno.
use crate::cursor::Visto;
use anyhow::{Context as _, anyhow, ensure};
use app::estudio::Estudio;
use eframe::{
    egui::Rect,
    glow::{self, HasContext as _},
};
use std::{collections::VecDeque, sync::Arc};

const LLENO: &str = include_str!("lleno.vert");
const REDUCIR: &str = include_str!("reducir.frag");
const ESTAMPA: &str = include_str!("estampa.frag");
const CURSOR: &str = include_str!("cursor.frag");
const FINAL: &str = include_str!("final.frag");
const EN_VUELO: usize = 3;

/// Una textura en la que se pinta.
pub struct Marco {
    textura: glow::Texture,
    marco: glow::Framebuffer,
    medida: [i32; 2],
}

impl Marco {
    /// `interno`: `glow::RGBA8` o `glow::RGBA16F`.
    pub fn nuevo(gl: &glow::Context, medida: [i32; 2], interno: u32) -> anyhow::Result<Marco> {
        // SAFETY: el contexto del estudio está activo en este hilo, y los nombres son suyos.
        unsafe {
            let textura = gl.create_texture().map_err(|e| anyhow!(e))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(textura));
            let [ancho, alto] = medida;
            let (formato, tipo) = (glow::RGBA, glow::FLOAT);
            let vacia = glow::PixelUnpackData::Slice(None);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                interno as i32,
                ancho,
                alto,
                0,
                formato,
                tipo,
                vacia,
            );
            for (que, valor) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, que, valor as i32);
            }
            let marco = gl.create_framebuffer().map_err(|e| anyhow!(e))?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(marco));
            let (donde, clase) = (glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D);
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, donde, clase, Some(textura), 0);
            let estado = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            ensure!(
                estado == glow::FRAMEBUFFER_COMPLETE,
                "la gráfica no aceptó un lienzo de {medida:?}"
            );
            Ok(Marco {
                textura,
                marco,
                medida,
            })
        }
    }

    pub fn enlazar(&self, gl: &glow::Context) {
        // SAFETY: lo mismo que `nuevo`.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.marco));
            gl.viewport(0, 0, self.medida[0], self.medida[1]);
            gl.disable(glow::SCISSOR_TEST);
        }
    }
}

struct Programa(glow::Program);

impl Programa {
    fn nuevo(gl: &glow::Context, cabecera: &str, fragmento: &str) -> anyhow::Result<Programa> {
        // SAFETY: el contexto del estudio está activo en este hilo.
        unsafe {
            let p = gl.create_program().map_err(|e| anyhow!(e))?;
            for (clase, texto) in [
                (glow::VERTEX_SHADER, LLENO),
                (glow::FRAGMENT_SHADER, fragmento),
            ] {
                let s = gl.create_shader(clase).map_err(|e| anyhow!(e))?;
                gl.shader_source(s, &format!("{cabecera}precision highp float;\n{texto}"));
                gl.compile_shader(s);
                ensure!(
                    gl.get_shader_compile_status(s),
                    "sombreador: {}",
                    gl.get_shader_info_log(s)
                );
                gl.attach_shader(p, s);
                gl.delete_shader(s);
            }
            gl.link_program(p);
            ensure!(
                gl.get_program_link_status(p),
                "sombreador: {}",
                gl.get_program_info_log(p)
            );
            Ok(Programa(p))
        }
    }

    /// Lo activa con sus valores: cada uno lleva de uno a cuatro números.
    fn usar(&self, gl: &glow::Context, textura: Option<glow::Texture>, valores: &[(&str, &[f32])]) {
        // SAFETY: lo mismo; un nombre que el sombreador no usa se ignora.
        unsafe {
            gl.use_program(Some(self.0));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, textura);
            gl.uniform_1_i32(gl.get_uniform_location(self.0, "uImagen").as_ref(), 0);
            for (nombre, v) in valores {
                let sitio = gl.get_uniform_location(self.0, nombre);
                match **v {
                    [a] => gl.uniform_1_f32(sitio.as_ref(), a),
                    [a, b] => gl.uniform_2_f32(sitio.as_ref(), a, b),
                    [a, b, c] => gl.uniform_3_f32(sitio.as_ref(), a, b, c),
                    [a, b, c, d] => gl.uniform_4_f32(sitio.as_ref(), a, b, c, d),
                    _ => unreachable!("{nombre} no cabe en un uniforme"),
                }
            }
        }
    }
}

/// Lo que lleva un cuadro del video.
pub struct Plano<'a> {
    /// Lo que ve la cámara, en puntos de la ventana.
    pub recorte: Rect,
    /// Lo que va pegado encima: dónde, en píxeles del video, y con qué opacidad.
    pub estampas: Vec<(&'a Marco, Rect, f32)>,
    pub cursor: Option<Visto>,
    /// Fundido a un color, de 0 a 1.
    pub velo: ([f32; 3], f32),
}

pub struct Compositor {
    gl: Arc<glow::Context>,
    salida: [i32; 2],
    reducir: Programa,
    estampa: Programa,
    cursor: Programa,
    fin: Programa,
    vacio: glow::VertexArray,
    /// Ya angosto, todavía con el alto del lienzo.
    angosto: Marco,
    mezcla: Marco,
    cuadro: Marco,
    libres: Vec<glow::Buffer>,
    en_vuelo: VecDeque<glow::Buffer>,
}

impl Compositor {
    pub fn nuevo(e: &Estudio, salida: [u32; 2]) -> anyhow::Result<Compositor> {
        let (gl, cabecera) = (e.lienzo().gl().clone(), e.lienzo().cabecera());
        e.lienzo().enlazar();
        let salida = salida.map(|v| v as i32);
        // SAFETY: `enlazar` dejó activo el contexto en este hilo.
        let (vacio, libres) = unsafe {
            let vacio = gl.create_vertex_array().map_err(|e| anyhow!(e))?;
            let mut libres = vec![];
            for _ in 0..EN_VUELO {
                let b = gl.create_buffer().map_err(|e| anyhow!(e))?;
                gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(b));
                let bytes = salida[0] * salida[1] * 4;
                gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, bytes, glow::STREAM_READ);
                libres.push(b);
            }
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            (vacio, libres)
        };
        let alto_lienzo = e.lienzo().alto() as i32;
        Ok(Compositor {
            salida,
            reducir: Programa::nuevo(&gl, cabecera, REDUCIR)?,
            estampa: Programa::nuevo(&gl, cabecera, ESTAMPA)?,
            cursor: Programa::nuevo(&gl, cabecera, CURSOR)?,
            fin: Programa::nuevo(&gl, cabecera, FINAL)?,
            vacio,
            angosto: Marco::nuevo(&gl, [salida[0], alto_lienzo], glow::RGBA16F)?,
            mezcla: Marco::nuevo(&gl, salida, glow::RGBA16F)?,
            cuadro: Marco::nuevo(&gl, salida, glow::RGBA8)?,
            libres,
            en_vuelo: VecDeque::new(),
            gl,
        })
    }

    /// Arma un cuadro con lo que el estudio acaba de dibujar y empieza a leerlo. Si ya había demasiados en camino, devuelve el
    /// más viejo.
    pub fn componer(&mut self, e: &Estudio, plano: &Plano) -> anyhow::Result<Option<Vec<u8>>> {
        let listo = if self.libres.is_empty() {
            self.recoger()
        } else {
            None
        };
        let gl = self.gl.clone();
        let gl = &*gl;
        let [ancho, alto] = self.salida.map(|v| v as f32);
        let (densidad, r) = (e.densidad(), plano.recorte);
        let (x0, w) = (r.left() * densidad, r.width() * densidad);
        // El lienzo tiene el origen abajo.
        let (y0, h) = (
            (e.medida().y - r.bottom()) * densidad,
            r.height() * densidad,
        );
        e.lienzo().enlazar();
        // SAFETY: `enlazar` dejó activo el contexto en este hilo.
        unsafe {
            gl.bind_vertex_array(Some(self.vacio));
            gl.disable(glow::BLEND);
            gl.color_mask(true, true, true, true);
        }
        let entera = [0., 0., 1., 1.];
        let tubo = Some(e.lienzo().textura());
        // El ancho y el alto de la imagen que de verdad tiene dibujo.
        let ventana = e.medida() * densidad;
        self.angosto.enlazar(gl);
        let eje: &[f32] = &[1., 0.];
        self.reducir.usar(
            gl,
            tubo,
            &[
                ("uCaja", &entera),
                ("uEje", eje),
                ("uTramo", &[x0, w / ancho, ventana.x]),
            ],
        );
        self.pintar(gl);
        self.mezcla.enlazar(gl);
        let (tubo, eje) = (Some(self.angosto.textura), &[0., 1.]);
        self.reducir.usar(
            gl,
            tubo,
            &[
                ("uCaja", &entera),
                ("uEje", eje),
                ("uTramo", &[y0, h / alto, ventana.y]),
            ],
        );
        self.pintar(gl);

        // SAFETY: lo mismo.
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        for (marco, donde, alfa) in &plano.estampas {
            let caja = self.caja(*donde);
            self.estampa.usar(
                gl,
                Some(marco.textura),
                &[("uCaja", &caja), ("uAlfa", &[*alfa])],
            );
            self.pintar(gl);
        }
        if let Some(c) = &plano.cursor {
            let caja = self.caja(c.caja());
            let (medio, onda) = (
                c.caja().width() / 2.,
                [c.onda.0, c.onda.1, c.onda.2, c.onda.3],
            );
            let datos = [c.alfa, c.escala, medio];
            self.cursor.usar(
                gl,
                None,
                &[("uCaja", &caja), ("uCursor", &datos), ("uOnda", &onda)],
            );
            self.pintar(gl);
        }
        // SAFETY: lo mismo.
        unsafe { gl.disable(glow::BLEND) };
        self.cuadro.enlazar(gl);
        let ([r, g, b], cuanto) = plano.velo;
        let tubo = Some(self.mezcla.textura);
        self.fin.usar(
            gl,
            tubo,
            &[
                ("uCaja", &entera),
                ("uVelo", &[r, g, b, cuanto]),
                ("uAlto", &[alto]),
            ],
        );
        self.pintar(gl);

        let b = self.libres.pop().context("no quedan lecturas libres")?;
        // SAFETY: el búfer mide justo lo que ocupa el cuadro.
        unsafe {
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(b));
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            let [ancho, alto] = self.salida;
            let a_donde = glow::PixelPackData::BufferOffset(0);
            gl.read_pixels(0, 0, ancho, alto, glow::RGBA, glow::UNSIGNED_BYTE, a_donde);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
        }
        self.en_vuelo.push_back(b);
        Ok(listo)
    }

    /// Espera al cuadro más viejo que siga en camino. `None` si ya no hay.
    pub fn recoger(&mut self) -> Option<Vec<u8>> {
        let b = self.en_vuelo.pop_front()?;
        let mut datos = vec![0; self.salida[0] as usize * self.salida[1] as usize * 4];
        // SAFETY: `datos` mide lo mismo que el búfer.
        unsafe {
            self.gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(b));
            self.gl
                .get_buffer_sub_data(glow::PIXEL_PACK_BUFFER, 0, &mut datos);
            self.gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
        }
        self.libres.push(b);
        Some(datos)
    }

    /// De píxeles del cuadro, desde arriba a la izquierda, a la caja que piden los sombreadores: de 0 a 1 y desde abajo.
    fn caja(&self, r: Rect) -> [f32; 4] {
        let [ancho, alto] = self.salida.map(|v| v as f32);
        [
            r.left() / ancho,
            1. - r.bottom() / alto,
            r.right() / ancho,
            1. - r.top() / alto,
        ]
    }

    fn pintar(&self, gl: &glow::Context) {
        // SAFETY: el contexto está activo y hay un programa puesto; los vértices los inventa el sombreador.
        unsafe { gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4) }
    }
}
