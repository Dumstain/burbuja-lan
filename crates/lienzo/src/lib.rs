//! OpenGL sin ventana visible, para sacar fotos y grabar videos de la interfaz.
use std::sync::Arc;

use anyhow::{Context as _, anyhow, ensure};
use glow::HasContext as _;

mod comun;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod sistema;

fn sin_opengl() -> bool {
    std::env::var_os("BURBUJA_SIN_OPENGL").is_some_and(|v| v == "1")
}

/// Para las pruebas que dibujan. Las máquinas de Windows de GitHub solo traen OpenGL 1.1 y lo avisan con
/// `BURBUJA_SIN_OPENGL=1`: ahí se saltan, y queda escrito cuál. En cualquier otra máquina, no poder dibujar es un fallo.
pub fn se_salta() -> bool {
    if !sin_opengl() {
        return false;
    }
    let hilo = std::thread::current();
    // Directo a la salida: lo que imprime una prueba que pasa no se enseña.
    let aviso = format!("sin OpenGL, se salta: {}\n", hilo.name().unwrap_or("?"));
    let _ = std::io::Write::write_all(&mut std::io::stderr(), aviso.as_bytes());
    true
}

/// Un contexto de OpenGL 3.x con un lienzo propio (FBO RGBA8) que no depende de que haya una ventana en pantalla.
///
/// El contexto pertenece al hilo que lo creó: no se puede mandar a otro.
pub struct Lienzo {
    gl: Arc<glow::Context>,
    marco: glow::Framebuffer,
    color: glow::Texture,
    ancho: u32,
    alto: u32,
    // Va al final: el contexto se destruye después de borrar lo de arriba.
    sistema: sistema::Contexto,
}

impl Lienzo {
    pub fn nuevo(ancho: u32, alto: u32) -> anyhow::Result<Self> {
        ensure!(!sin_opengl(), "BURBUJA_SIN_OPENGL=1: aquí no se dibuja");
        ensure!(
            ancho > 0 && alto > 0,
            "un lienzo de {ancho}×{alto} no tiene nada que pintar"
        );
        let sistema = sistema::Contexto::nuevo()?;
        // SAFETY: el contexto acaba de quedar activo en este hilo y `buscar` pregunta por sus funciones.
        let gl = unsafe { glow::Context::from_loader_function_cstr(|n| sistema.buscar(n)) };
        let (marco, color) = crear_marco(&gl, ancho, alto)?;
        let lienzo = Self {
            gl: Arc::new(gl),
            marco,
            color,
            ancho,
            alto,
            sistema,
        };
        lienzo.enlazar();
        // SAFETY: contexto activo; el lienzo empieza transparente en vez de con basura.
        unsafe {
            lienzo.gl.clear_color(0., 0., 0., 0.);
            lienzo.gl.clear(glow::COLOR_BUFFER_BIT);
        }
        Ok(lienzo)
    }

    pub fn gl(&self) -> &Arc<glow::Context> {
        &self.gl
    }

    /// La textura con lo dibujado, para usarla en otra pasada. Vive tanto como el lienzo.
    pub fn textura(&self) -> glow::Texture {
        self.color
    }

    pub fn ancho(&self) -> u32 {
        self.ancho
    }

    pub fn alto(&self) -> u32 {
        self.alto
    }

    /// La línea `#version …` que piden los sombreadores en este contexto, con su salto de línea.
    pub fn cabecera(&self) -> &'static str {
        if self.gl.version().is_embedded {
            "#version 300 es\n"
        } else {
            "#version 140\n"
        }
    }

    /// La tarjeta gráfica que está dibujando y su versión de OpenGL.
    pub fn grafica(&self) -> String {
        self.activar();
        // SAFETY: contexto activo; son dos consultas de texto que siempre existen.
        unsafe {
            let quien = self.gl.get_parameter_string(glow::RENDERER);
            let version = self.gl.get_parameter_string(glow::VERSION);
            format!("{quien} (OpenGL {version})")
        }
    }

    /// Deja enlazado el lienzo, con el tamaño completo como área de dibujo.
    pub fn enlazar(&self) {
        self.activar();
        // SAFETY: contexto activo y un marco que vive tanto como `self`.
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(self.marco));
            self.gl.viewport(0, 0, self.ancho as i32, self.alto as i32);
            self.gl.disable(glow::SCISSOR_TEST);
        }
    }

    /// Lo dibujado, con el origen arriba a la izquierda. Los colores salen tal como están en el lienzo: si se pintó con
    /// alfa premultiplicado, así vienen.
    pub fn leer(&self) -> image::RgbaImage {
        self.activar();
        let gl = &self.gl;
        let renglon = self.ancho as usize * 4;
        let mut abajo_arriba = vec![0u8; renglon * self.alto as usize];
        // SAFETY: el búfer mide justo ancho·alto·4 bytes, y RGBA con renglones sin relleno ocupa eso.
        unsafe {
            let antes = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.marco));
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.pixel_store_i32(glow::PACK_ROW_LENGTH, 0);
            gl.read_pixels(
                0,
                0,
                self.ancho as i32,
                self.alto as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut abajo_arriba)),
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, antes);
        }
        let mut imagen = image::RgbaImage::new(self.ancho, self.alto);
        for (destino, origen) in imagen
            .chunks_exact_mut(renglon)
            .zip(abajo_arriba.chunks_exact(renglon).rev())
        {
            destino.copy_from_slice(origen);
        }
        imagen
    }

    fn activar(&self) {
        // Solo falla si el sistema perdió la gráfica; las llamadas de OpenGL quedan entonces sin efecto.
        let _ = self.sistema.activar();
    }
}

impl Drop for Lienzo {
    fn drop(&mut self) {
        self.activar();
        // SAFETY: contexto activo; nadie más conoce estos nombres.
        unsafe {
            self.gl.delete_framebuffer(self.marco);
            self.gl.delete_texture(self.color);
        }
    }
}

fn crear_marco(
    gl: &glow::Context,
    ancho: u32,
    alto: u32,
) -> anyhow::Result<(glow::Framebuffer, glow::Texture)> {
    // SAFETY: contexto activo; el tamaño se compara con el máximo de la gráfica antes de pedir memoria.
    unsafe {
        let tope = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).max(0) as u32;
        ensure!(
            ancho <= tope && alto <= tope,
            "{ancho}×{alto} pasa del máximo de esta gráfica ({tope})"
        );
        let color = gl
            .create_texture()
            .map_err(|e| anyhow!(e))
            .context("no se pudo crear el lienzo")?;
        gl.bind_texture(glow::TEXTURE_2D, Some(color));
        let vacio = glow::PixelUnpackData::Slice(None);
        let (an, al) = (ancho as i32, alto as i32);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            an,
            al,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            vacio,
        );
        for lado in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, lado, glow::LINEAR as i32);
        }
        gl.bind_texture(glow::TEXTURE_2D, None);
        let marco = gl
            .create_framebuffer()
            .map_err(|e| anyhow!(e))
            .context("no se pudo crear el lienzo")?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(marco));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(color),
            0,
        );
        let estado = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        ensure!(
            estado == glow::FRAMEBUFFER_COMPLETE,
            "la gráfica no aceptó el lienzo (estado {estado:#x})"
        );
        Ok((marco, color))
    }
}
