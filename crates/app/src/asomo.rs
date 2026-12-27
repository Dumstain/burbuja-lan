//! La primera imagen, cuanto antes.
//!
//! eframe enseña la ventana al terminar el primer cuadro, y en Windows el controlador de la gráfica se detiene ahí un
//! tercio de segundo, con la ventana en blanco: para mostrarla carga Direct3D entero. Aquí se enseña a mano, primero con
//! el cielo y luego con el cuadro ya pintado, y Direct3D se va cargando en otro hilo mientras se abre la ventana.
use eframe::{CreationContext, glow};
use winit::window::Window;

#[cfg(not(windows))]
pub struct Calor;

#[cfg(not(windows))]
pub fn calentar() -> Calor {
    Calor
}

#[cfg(not(windows))]
pub struct Asomo;

#[cfg(not(windows))]
impl Asomo {
    pub fn nuevo(_: &CreationContext, _: Calor) -> Option<Asomo> {
        None
    }
    pub fn cielo(&self, _: &glow::Context, _: &Window, _: bool) {}
    pub fn cuadro(&self, _: &glow::Context, _: [u32; 2]) {}
}

#[cfg(windows)]
pub use de_windows::{Asomo, Calor, calentar};

#[cfg(windows)]
mod de_windows {
    use super::{CreationContext, Window, glow};
    use crate::fondo::color_del_cielo;
    use glow::HasContext as _;
    use raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
        sync::mpsc::{Sender, channel},
    };
    use windows_sys::Win32::{
        Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
        UI::WindowsAndMessaging::{SW_MAXIMIZE, SW_SHOW, ShowWindow},
    };

    // windows-sys los trae en otros grupos; para tres funciones no hace falta.
    #[link(name = "opengl32")]
    unsafe extern "system" {
        fn wglGetCurrentDC() -> isize;
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn SwapBuffers(dc: isize) -> i32;
    }

    #[link(name = "d3d11")]
    unsafe extern "system" {
        fn D3D11CreateDevice(
            adaptador: *const c_void,
            tipo: i32,
            programa: *const c_void,
            banderas: u32,
            niveles: *const i32,
            cuantos: u32,
            version: u32,
            aparato: *mut *mut c_void,
            nivel: *mut i32,
            contexto: *mut *mut c_void,
        ) -> i32;
    }

    /// Mientras viva, Direct3D sigue cargado.
    pub struct Calor(#[allow(dead_code)] Sender<()>);

    /// Carga Direct3D en otro hilo. Si no se puede no pasa nada: la primera imagen tarda lo de siempre.
    pub fn calentar() -> Calor {
        let (vive, avisa) = channel();
        let _ = std::thread::Builder::new()
            .name("calentar".into())
            .spawn(move || {
                const GRAFICA: i32 = 1;
                const VERSION: u32 = 7;
                let mut aparato = null_mut::<c_void>();
                // SAFETY: lo que puede ir vacío va vacío, y `aparato` recibe un objeto nuestro o queda nulo.
                unsafe {
                    D3D11CreateDevice(
                        null(),
                        GRAFICA,
                        null(),
                        0,
                        null(),
                        0,
                        VERSION,
                        &mut aparato,
                        null_mut(),
                        null_mut(),
                    );
                }
                let _ = avisa.recv();
                if !aparato.is_null() {
                    type Soltar = unsafe extern "system" fn(*mut c_void) -> u32;
                    // SAFETY: es un objeto COM vivo, y el tercer lugar de su tabla es siempre `Release`.
                    unsafe {
                        let tabla = *aparato.cast::<*const Soltar>();
                        (*tabla.add(2))(aparato);
                    }
                }
            });
        Calor(vive)
    }

    pub struct Asomo {
        ventana: isize,
        _calor: Calor,
    }

    impl Asomo {
        pub fn nuevo(cc: &CreationContext, calor: Calor) -> Option<Asomo> {
            match cc.window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(w) => Some(Asomo {
                    ventana: w.hwnd.get(),
                    _calor: calor,
                }),
                _ => None,
            }
        }

        /// La ventana, con el cielo en franjas: no hace falta ningún sombreador.
        pub fn cielo(&self, gl: &glow::Context, w: &Window, noche: bool) {
            const FRANJAS: u32 = 96;
            // Mostrada pero tapada: el sistema la pinta de blanco hasta que le llega la primera imagen.
            self.tapar(true);
            let como = if w.is_maximized() {
                SW_MAXIMIZE
            } else {
                SW_SHOW
            };
            // SAFETY: la ventana es nuestra y está viva.
            unsafe { ShowWindow(self.ventana as _, como) };
            let (ancho, alto) = w.inner_size().into();
            // SAFETY: el contexto activo es el de esta ventana y todavía nadie ha pintado con él.
            unsafe {
                gl.enable(glow::SCISSOR_TEST);
                for i in 0..FRANJAS {
                    let y = |i: u32| alto * i as i32 / FRANJAS as i32;
                    let c =
                        color_del_cielo(1. - (i as f32 + 0.5) / FRANJAS as f32, noche as u8 as f32);
                    let [r, g, b, a] = c.to_normalized_gamma_f32();
                    gl.scissor(0, y(i), ancho, y(i + 1) - y(i));
                    gl.clear_color(r, g, b, a);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
                gl.disable(glow::SCISSOR_TEST);
                self.ensenar();
                gl.finish();
            }
            self.tapar(false);
            crate::ventana::en_la_barra(w, false);
        }

        fn tapar(&self, si: bool) {
            let valor = si as u32;
            // SAFETY: la ventana es nuestra y está viva; el valor es un entero de 32 bits, como pide el atributo.
            unsafe {
                DwmSetWindowAttribute(
                    self.ventana as _,
                    DWMWA_CLOAK as u32,
                    (&raw const valor).cast(),
                    4,
                )
            };
        }

        /// Enseña lo que ya está pintado y lo deja igual, porque eframe lo vuelve a enseñar cuando termina.
        pub fn cuadro(&self, gl: &glow::Context, [ancho, alto]: [u32; 2]) {
            let (ancho, alto) = (ancho as i32, alto as i32);
            // SAFETY: el contexto activo es el de esta ventana, y se deja pintando en ella. Lo creado aquí se borra aquí.
            unsafe {
                let (Ok(marco), Ok(copia)) = (gl.create_framebuffer(), gl.create_renderbuffer())
                else {
                    return;
                };
                gl.bind_renderbuffer(glow::RENDERBUFFER, Some(copia));
                gl.renderbuffer_storage(glow::RENDERBUFFER, glow::RGBA8, ancho, alto);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(marco));
                gl.framebuffer_renderbuffer(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::RENDERBUFFER,
                    Some(copia),
                );
                let sirve =
                    gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
                let copiar = |de, a| {
                    gl.disable(glow::SCISSOR_TEST);
                    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, de);
                    gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, a);
                    let filtro = glow::NEAREST;
                    let que = glow::COLOR_BUFFER_BIT;
                    gl.blit_framebuffer(0, 0, ancho, alto, 0, 0, ancho, alto, que, filtro);
                };
                if sirve {
                    copiar(None, Some(marco));
                    self.ensenar();
                    copiar(Some(marco), None);
                }
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.bind_renderbuffer(glow::RENDERBUFFER, None);
                gl.delete_framebuffer(marco);
                gl.delete_renderbuffer(copia);
            }
        }

        fn ensenar(&self) {
            // SAFETY: el contexto activo en este hilo es el de nuestra ventana, que está viva.
            unsafe { SwapBuffers(wglGetCurrentDC()) };
        }
    }
}
