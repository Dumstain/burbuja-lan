//! Lo que la escena guarda en la gráfica: programas, mallas, fotos y el lienzo del mundo.
use glow::HasContext as _;

use crate::TAN;
use crate::numeros::{V3, mezcla};
use crate::ruido::{self, Ruido};
use crate::tuberia::{Estado, Marco, Programa, textura};

/// Cuántas burbujas se reflejan en el agua a la vez.
pub const MAX_ESFERAS: usize = 14;
const LADO_FOTO_MAX: u32 = 2048;

const COMUN: &str = include_str!("luz/comun.glsl");
const CIELO: &str = include_str!("luz/cielo.glsl");
const MUNDO: &str = include_str!("luz/mundo.frag");
const LLENO: &str = include_str!("luz/lleno.vert");
const PASO: &str = include_str!("luz/paso.frag");
const ESFERA_V: &str = include_str!("luz/esfera.vert");
const ESFERA_F: &str = include_str!("luz/esfera.frag");
const HILO_V: &str = include_str!("luz/hilo.vert");
const HILO_F: &str = include_str!("luz/hilo.frag");
const GOTA_V: &str = include_str!("luz/gota.vert");
const GOTA_F: &str = include_str!("luz/gota.frag");

const _: () = assert!(
    TAN > 0.3639 && TAN < 0.3641,
    "comun.glsl lleva el mismo valor escrito"
);

pub struct Pintor {
    pub mundo: Programa,
    pub paso: Programa,
    pub esfera: Programa,
    /// Estos dos los arma `completar`: la primera imagen casi nunca los usa y compilarlos la detiene.
    pub hilo: Option<Programa>,
    pub gota: Option<Programa>,
    /// La primera línea de los sombreadores que faltan, mientras falten.
    faltan: Option<String>,
    /// Un cuadrado que cubre todo.
    pub lleno: Malla,
    pub cinta: Malla,
    pub lluvia: Malla,
    pub ruido: glow::Texture,
    pub fondo: Option<Marco>,
    /// Fotos de burbujas que ya no están: se borran cuando haya contexto.
    basura: Vec<glow::Texture>,
    pub vertices: Vec<f32>,
}

/// Vértices de solo `f32`, con sus atributos en orden.
pub struct Malla {
    pub vao: glow::VertexArray,
    bufer: glow::Buffer,
}

impl Malla {
    unsafe fn nueva(gl: &glow::Context, atributos: &[i32]) -> anyhow::Result<Self> {
        // SAFETY: lo que pide `tuberia`.
        unsafe {
            let vao = gl.create_vertex_array().map_err(|e| anyhow::anyhow!(e))?;
            let bufer = gl.create_buffer().map_err(|e| anyhow::anyhow!(e))?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(bufer));
            let paso: i32 = atributos.iter().sum::<i32>() * 4;
            let mut desde = 0;
            for (i, n) in (0..).zip(atributos) {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, *n, glow::FLOAT, false, paso, desde);
                desde += n * 4;
            }
            Ok(Malla { vao, bufer })
        }
    }

    pub unsafe fn llenar(&self, gl: &glow::Context, datos: &[f32], uso: u32) {
        // SAFETY: lo que pide `tuberia`; un `f32` siempre se puede leer como cuatro bytes.
        unsafe {
            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.bufer));
            let bytes = std::slice::from_raw_parts(datos.as_ptr().cast::<u8>(), size_of_val(datos));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, uso);
        }
    }

    unsafe fn borrar(&self, gl: &glow::Context) {
        // SAFETY: lo que pide `tuberia`.
        unsafe {
            gl.delete_vertex_array(self.vao);
            gl.delete_buffer(self.bufer);
        }
    }
}

impl Pintor {
    pub fn nuevo(gl: &glow::Context, cabecera: &str, ruido: &Ruido) -> anyhow::Result<Self> {
        // SAFETY: quien llama da un contexto activo; se guarda y se repone su estado.
        unsafe {
            let antes = Estado::guardar(gl);
            Estado::limpio(gl);
            let nuevo = Self::crear(gl, cabecera, ruido);
            antes.restaurar(gl);
            nuevo
        }
    }

    unsafe fn crear(gl: &glow::Context, cabecera: &str, ruido: &Ruido) -> anyhow::Result<Self> {
        // SAFETY: lo que pide `tuberia`.
        unsafe {
            let mundo = format!(
                "#define MAX_ESFERAS {MAX_ESFERAS}\n{COMUN}{}",
                MUNDO.replace("//CIELO", CIELO)
            );
            let esfera = format!("{COMUN}{ESFERA_F}");
            let lado = ruido::LADO as i32;
            let nuevo = Pintor {
                mundo: Programa::nuevo(gl, cabecera, [LLENO, &mundo], &["aPos"])?,
                paso: Programa::nuevo(gl, cabecera, [LLENO, PASO], &["aPos"])?,
                esfera: Programa::nuevo(gl, cabecera, [ESFERA_V, &esfera], &["aPos"])?,
                hilo: None,
                gota: None,
                faltan: Some(cabecera.to_owned()),
                lleno: Malla::nueva(gl, &[2])?,
                cinta: Malla::nueva(gl, &[3, 1])?,
                lluvia: Malla::nueva(gl, &[2, 2, 2])?,
                ruido: textura(gl, [lado, lado], Some(&ruido.datos), glow::REPEAT)?,
                fondo: None,
                basura: Vec::new(),
                vertices: Vec::new(),
            };
            nuevo
                .lleno
                .llenar(gl, &[-1., -1., 1., -1., -1., 1., 1., 1.], glow::STATIC_DRAW);
            Ok(nuevo)
        }
    }

    /// Sube una foto y calcula el color que deja en el agua. `None` si no mide lo que dice.
    pub fn subir_foto(
        &self,
        gl: &glow::Context,
        rgba: &[u8],
        lado: u32,
    ) -> Option<(glow::Texture, V3)> {
        if lado == 0 || lado > LADO_FOTO_MAX || rgba.len() != lado as usize * lado as usize * 4 {
            return None;
        }
        let (opaca, tinte) = sobre_vidrio(rgba, lado as usize);
        // SAFETY: quien llama da un contexto activo; el tamaño ya se comprobó y el estado se repone.
        unsafe {
            let antes = Estado::guardar(gl);
            Estado::limpio(gl);
            let t = textura(gl, [lado as i32; 2], Some(&opaca), glow::CLAMP_TO_EDGE).ok();
            if t.is_some() {
                gl.generate_mipmap(glow::TEXTURE_2D);
                gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::LINEAR_MIPMAP_LINEAR as i32,
                );
            }
            antes.restaurar(gl);
            t.map(|t| (t, tinte))
        }
    }

    /// Aparta una textura para borrarla en cuanto se pueda.
    pub fn tirar(&mut self, t: Option<glow::Texture>) {
        self.basura.extend(t);
    }

    pub fn vaciar_basura(&mut self, gl: &glow::Context) {
        for t in self.basura.drain(..) {
            // SAFETY: la textura es de este contexto y nadie más la usa ya.
            unsafe { gl.delete_texture(t) };
        }
    }

    pub fn completar(&mut self, gl: &glow::Context) -> anyhow::Result<()> {
        let Some(c) = self.faltan.take() else {
            return Ok(());
        };
        // SAFETY: quien llama da un contexto activo; armar un programa no cambia lo que está puesto para pintar.
        unsafe {
            self.hilo = Some(Programa::nuevo(
                gl,
                &c,
                [HILO_V, HILO_F],
                &["aPunto", "aLargo"],
            )?);
            let datos = &["aPos", "aDentro", "aTipo"];
            self.gota = Some(Programa::nuevo(gl, &c, [GOTA_V, GOTA_F], datos)?);
        }
        Ok(())
    }

    pub fn destruir(&mut self, gl: &glow::Context) {
        self.vaciar_basura(gl);
        // SAFETY: todo es de este contexto; la escena no se vuelve a pintar.
        unsafe {
            for p in [&self.mundo, &self.paso, &self.esfera]
                .into_iter()
                .chain(&self.hilo)
                .chain(&self.gota)
            {
                gl.delete_program(p.id);
            }
            for m in [&self.lleno, &self.cinta, &self.lluvia] {
                m.borrar(gl);
            }
            gl.delete_texture(self.ruido);
            if let Some(f) = self.fondo.take() {
                f.borrar(gl);
            }
        }
    }

    pub unsafe fn cubrir(&self, gl: &glow::Context) {
        // SAFETY: lo que pide `tuberia`.
        unsafe {
            gl.bind_vertex_array(Some(self.lleno.vao));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }

    /// Deja listo el lienzo del mundo con el tamaño pedido. Falso si la gráfica no pudo.
    pub unsafe fn preparar_fondo(&mut self, gl: &glow::Context, tam: [i32; 2]) -> bool {
        if self.fondo.as_ref().is_some_and(|f| f.tam == tam) {
            return true;
        }
        // SAFETY: lo que pide `tuberia`.
        unsafe {
            if let Some(f) = self.fondo.take() {
                f.borrar(gl);
            }
            self.fondo = Marco::nuevo(gl, tam, glow::CLAMP_TO_EDGE).ok();
            if self.fondo.is_some() {
                let filtro = glow::LINEAR_MIPMAP_LINEAR as i32;
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filtro);
            }
        }
        self.fondo.is_some()
    }
}

/// La foto sobre el color del vidrio (por si trae transparencia) y el promedio de su centro.
fn sobre_vidrio(rgba: &[u8], lado: usize) -> (Vec<u8>, V3) {
    let vidrio = crate::burbuja::VIDRIO.map(|c| c * 255.);
    let mut opaca = Vec::with_capacity(rgba.len());
    let (mut suma, mut cuantos) = ([0f32; 3], 0f32);
    let centro = lado / 4..(lado - lado / 4).max(lado / 4 + 1);
    for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let a = f32::from(p[3]) / 255.;
        let c: V3 = std::array::from_fn(|k| mezcla(vidrio[k], f32::from(p[k]), a));
        if centro.contains(&(i % lado)) && centro.contains(&(i / lado)) {
            cuantos += 1.;
            suma = std::array::from_fn(|k| suma[k] + c[k]);
        }
        opaca.extend(c.map(|v| v.round() as u8));
        opaca.push(255);
    }
    (opaca, suma.map(|s| s / cuantos.max(1.) / 255.))
}
