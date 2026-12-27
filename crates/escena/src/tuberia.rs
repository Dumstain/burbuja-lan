//! Trato con OpenGL: programas, texturas, el lienzo del mundo y dejar el estado como estaba.
//!
//! Todas las funciones `unsafe` de aquí piden lo mismo: que el contexto de `gl` sea el activo en este hilo y que los
//! nombres (texturas, marcos…) sean de ese contexto.
use std::collections::HashMap;

use anyhow::{anyhow, ensure};
use glow::HasContext as _;

use crate::numeros::V3;

pub struct Programa {
    pub id: glow::Program,
    sitios: HashMap<String, glow::UniformLocation>,
}

impl Programa {
    /// `atributos`, en orden de sitio: aquí no hay `layout(location)`, que no existe en GLSL 1.40.
    pub unsafe fn nuevo(
        gl: &glow::Context,
        cabecera: &str,
        [vertice, fragmento]: [&str; 2],
        atributos: &[&str],
    ) -> anyhow::Result<Self> {
        // SAFETY: lo que pide el módulo.
        unsafe {
            let id = gl.create_program().map_err(|e| anyhow!(e))?;
            for (tipo, cuerpo) in [
                (glow::VERTEX_SHADER, vertice),
                (glow::FRAGMENT_SHADER, fragmento),
            ] {
                let s = gl.create_shader(tipo).map_err(|e| anyhow!(e))?;
                let salto = if cabecera.ends_with('\n') { "" } else { "\n" };
                let precision = "precision highp float;\nprecision highp int;\n";
                gl.shader_source(s, &format!("{cabecera}{salto}{precision}{cuerpo}"));
                gl.compile_shader(s);
                ensure!(
                    gl.get_shader_compile_status(s),
                    "sombreador: {}",
                    gl.get_shader_info_log(s)
                );
                gl.attach_shader(id, s);
                // Se borra de verdad cuando se borre el programa.
                gl.delete_shader(s);
            }
            for (sitio, nombre) in (0..).zip(atributos) {
                gl.bind_attrib_location(id, sitio, nombre);
            }
            gl.link_program(id);
            ensure!(
                gl.get_program_link_status(id),
                "enlace: {}",
                gl.get_program_info_log(id)
            );
            let mut sitios = HashMap::new();
            for i in 0..gl.get_active_uniforms(id) {
                let Some(u) = gl.get_active_uniform(id, i) else {
                    continue;
                };
                if let Some(l) = gl.get_uniform_location(id, &u.name) {
                    sitios.insert(u.name.trim_end_matches("[0]").to_owned(), l);
                }
            }
            Ok(Programa { id, sitios })
        }
    }

    pub unsafe fn usar<'a>(&'a self, gl: &'a glow::Context) -> Usado<'a> {
        // SAFETY: lo que pide el módulo.
        unsafe { gl.use_program(Some(self.id)) };
        Usado { gl, p: self }
    }
}

/// Un programa ya activo, para ponerle valores. Un nombre que el sombreador no usa se ignora, como en OpenGL.
pub struct Usado<'a> {
    pub gl: &'a glow::Context,
    p: &'a Programa,
}

impl Usado<'_> {
    fn sitio(&self, n: &str) -> Option<&glow::UniformLocation> {
        self.p.sitios.get(n)
    }
    pub unsafe fn entero(&self, n: &str, v: i32) {
        unsafe { self.gl.uniform_1_i32(self.sitio(n), v) }
    }
    pub unsafe fn uno(&self, n: &str, v: f32) {
        unsafe { self.gl.uniform_1_f32(self.sitio(n), v) }
    }
    pub unsafe fn dos(&self, n: &str, v: [f32; 2]) {
        unsafe { self.gl.uniform_2_f32(self.sitio(n), v[0], v[1]) }
    }
    pub unsafe fn tres(&self, n: &str, v: V3) {
        unsafe { self.gl.uniform_3_f32(self.sitio(n), v[0], v[1], v[2]) }
    }
    pub unsafe fn cuatro(&self, n: &str, v: [f32; 4]) {
        unsafe { self.gl.uniform_4_f32(self.sitio(n), v[0], v[1], v[2], v[3]) }
    }
    pub unsafe fn cuartetos(&self, n: &str, v: &[[f32; 4]]) {
        unsafe { self.gl.uniform_4_f32_slice(self.sitio(n), v.as_flattened()) }
    }
    pub unsafe fn matriz(&self, n: &str, v: &[f32; 9]) {
        unsafe { self.gl.uniform_matrix_3_f32_slice(self.sitio(n), false, v) }
    }
    /// Pone una textura en una unidad y se la da al sombreador.
    pub unsafe fn textura(&self, n: &str, unidad: u32, t: glow::Texture) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + unidad);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(t));
            self.entero(n, unidad as i32);
        }
    }
}

/// Crea una textura RGBA8 con filtro lineal. Deja `TEXTURE_2D` cambiada.
pub unsafe fn textura(
    gl: &glow::Context,
    [ancho, alto]: [i32; 2],
    datos: Option<&[u8]>,
    orilla: u32,
) -> anyhow::Result<glow::Texture> {
    debug_assert!(datos.is_none_or(|d| d.len() == (ancho * alto * 4) as usize));
    // SAFETY: lo que pide el módulo; `datos` mide lo que dice el tamaño y los renglones no llevan relleno.
    unsafe {
        let t = gl.create_texture().map_err(|e| anyhow!(e))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        let px = glow::PixelUnpackData::Slice(datos);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            ancho,
            alto,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            px,
        );
        for (que, valor) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, orilla),
            (glow::TEXTURE_WRAP_T, orilla),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, que, valor as i32);
        }
        Ok(t)
    }
}

/// Una textura en la que se puede pintar.
pub struct Marco {
    pub tex: glow::Texture,
    pub marco: glow::Framebuffer,
    pub tam: [i32; 2],
}

impl Marco {
    pub unsafe fn nuevo(gl: &glow::Context, tam: [i32; 2], orilla: u32) -> anyhow::Result<Self> {
        // SAFETY: lo que pide el módulo.
        unsafe {
            let tex = textura(gl, tam, None, orilla)?;
            let marco = gl.create_framebuffer().map_err(|e| anyhow!(e))?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(marco));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            let nuevo = Marco { tex, marco, tam };
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                nuevo.borrar(gl);
                return Err(anyhow!(
                    "la gráfica no aceptó un lienzo de {}×{}",
                    tam[0],
                    tam[1]
                ));
            }
            Ok(nuevo)
        }
    }

    pub unsafe fn enlazar(&self, gl: &glow::Context) {
        // SAFETY: lo que pide el módulo.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.marco));
            gl.viewport(0, 0, self.tam[0], self.tam[1]);
        }
    }

    pub unsafe fn borrar(&self, gl: &glow::Context) {
        // SAFETY: lo que pide el módulo.
        unsafe {
            gl.delete_framebuffer(self.marco);
            gl.delete_texture(self.tex);
        }
    }
}

const INTERRUPTORES: [u32; 5] = [
    glow::BLEND,
    glow::SCISSOR_TEST,
    glow::DEPTH_TEST,
    glow::CULL_FACE,
    glow::STENCIL_TEST,
];
const UNIDADES: usize = 4;

/// Cómo estaba OpenGL antes de que pintáramos: quien nos llama sigue pintando después.
pub struct Estado {
    pintar_en: Option<glow::Framebuffer>,
    leer_de: Option<glow::Framebuffer>,
    vista: [i32; 4],
    programa: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    bufer: Option<glow::Buffer>,
    bufer_imagen: Option<glow::Buffer>,
    unidad: u32,
    texturas: [Option<glow::Texture>; UNIDADES],
    interruptores: [bool; INTERRUPTORES.len()],
    mezcla: [u32; 4],
    ecuacion: [u32; 2],
    mascara: [bool; 4],
    renglon: [i32; 2],
}

impl Estado {
    pub unsafe fn guardar(gl: &glow::Context) -> Self {
        // SAFETY: lo que pide el módulo; son consultas.
        unsafe {
            let n = |que| gl.get_parameter_i32(que) as u32;
            let mut vista = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut vista);
            let unidad = n(glow::ACTIVE_TEXTURE);
            Estado {
                pintar_en: gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING),
                leer_de: gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING),
                vista,
                programa: gl.get_parameter_program(glow::CURRENT_PROGRAM),
                vao: gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING),
                bufer: gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING),
                bufer_imagen: gl.get_parameter_buffer(glow::PIXEL_UNPACK_BUFFER_BINDING),
                unidad,
                texturas: std::array::from_fn(|i| {
                    gl.active_texture(glow::TEXTURE0 + i as u32);
                    gl.get_parameter_texture(glow::TEXTURE_BINDING_2D)
                }),
                interruptores: INTERRUPTORES.map(|i| gl.is_enabled(i)),
                mezcla: [
                    n(glow::BLEND_SRC_RGB),
                    n(glow::BLEND_DST_RGB),
                    n(glow::BLEND_SRC_ALPHA),
                    n(glow::BLEND_DST_ALPHA),
                ],
                ecuacion: [n(glow::BLEND_EQUATION_RGB), n(glow::BLEND_EQUATION_ALPHA)],
                mascara: gl.get_parameter_bool_array(glow::COLOR_WRITEMASK),
                renglon: [
                    gl.get_parameter_i32(glow::UNPACK_ALIGNMENT),
                    gl.get_parameter_i32(glow::UNPACK_ROW_LENGTH),
                ],
            }
        }
    }

    /// Lo que necesitan nuestras pasadas a un lienzo propio y las subidas de imágenes.
    pub unsafe fn limpio(gl: &glow::Context) {
        // SAFETY: lo que pide el módulo.
        unsafe {
            for i in INTERRUPTORES {
                gl.disable(i);
            }
            gl.color_mask(true, true, true, true);
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        }
    }

    /// Vuelve al framebuffer de quien nos llamó, con su recorte y su máscara de color.
    pub unsafe fn volver_al_destino(&self, gl: &glow::Context) {
        // SAFETY: lo que pide el módulo.
        unsafe {
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, self.pintar_en);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.leer_de);
            let [r, g, b, a] = self.mascara;
            gl.color_mask(r, g, b, a);
            if self.interruptores[1] {
                gl.enable(glow::SCISSOR_TEST);
            }
        }
    }

    pub unsafe fn restaurar(&self, gl: &glow::Context) {
        // SAFETY: lo que pide el módulo; los nombres salieron de este mismo contexto.
        unsafe {
            self.volver_al_destino(gl);
            let [x, y, w, h] = self.vista;
            gl.viewport(x, y, w, h);
            gl.use_program(self.programa);
            gl.bind_vertex_array(self.vao);
            gl.bind_buffer(glow::ARRAY_BUFFER, self.bufer);
            gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, self.bufer_imagen);
            for (i, t) in self.texturas.iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, *t);
            }
            gl.active_texture(self.unidad);
            for (que, encendido) in INTERRUPTORES.into_iter().zip(self.interruptores) {
                if encendido {
                    gl.enable(que)
                } else {
                    gl.disable(que)
                }
            }
            let [a, b, c, d] = self.mezcla;
            gl.blend_func_separate(a, b, c, d);
            gl.blend_equation_separate(self.ecuacion[0], self.ecuacion[1]);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, self.renglon[0]);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, self.renglon[1]);
        }
    }
}
