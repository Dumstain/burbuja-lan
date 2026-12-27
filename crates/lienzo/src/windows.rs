//! Windows: WGL necesita una ventana para dar un contexto. Se usa una «solo de mensajes», que el sistema nunca enseña, no
//! sale en la barra ni recibe el foco.
use std::ffi::{CStr, c_void};
use std::num::{NonZeroIsize, NonZeroU32};
use std::ptr::{null, null_mut};

use anyhow::{Context as _, anyhow, ensure};
use glutin::config::ConfigTemplateBuilder;
use glutin::context::PossiblyCurrentContext;
use glutin::display::{Display, DisplayApiPreference};
use glutin::prelude::*;
use glutin::surface::{Surface, SurfaceAttributesBuilder, WindowSurface};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CS_OWNDC, CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_MESSAGE, RegisterClassW,
    WNDCLASSW, WS_POPUP,
};

use crate::comun;

pub struct Contexto {
    // El orden importa: contexto, superficie y al final la ventana.
    contexto: PossiblyCurrentContext,
    superficie: Surface<WindowSurface>,
    pantalla: Display,
    _ventana: Ventana,
}

impl Contexto {
    pub fn nuevo() -> anyhow::Result<Self> {
        let ventana = Ventana::nueva()?;
        let asa = ventana.asa;
        // SAFETY: `asa` es una ventana viva de este hilo, y dura más que todo lo que se crea con ella.
        unsafe {
            let pantalla = Display::new(
                RawDisplayHandle::Windows(WindowsDisplayHandle::new()),
                DisplayApiPreference::Wgl(Some(asa)),
            )
            .context("no se pudo encender OpenGL")?;
            let config = pantalla
                .find_configs(
                    ConfigTemplateBuilder::new()
                        .compatible_with_native_window(asa)
                        .build(),
                )
                .context("no se pudo encender OpenGL")?
                .next()
                .ok_or_else(|| anyhow!("la gráfica no ofrece ningún formato de color"))?;
            let contexto = comun::crear_contexto(&pantalla, &config, Some(asa))?;
            let pedido = SurfaceAttributesBuilder::<WindowSurface>::new().build(
                asa,
                NonZeroU32::MIN,
                NonZeroU32::MIN,
            );
            let superficie = pantalla.create_window_surface(&config, &pedido)?;
            let contexto = contexto
                .make_current(&superficie)
                .context("no se pudo activar OpenGL")?;
            Ok(Self {
                contexto,
                superficie,
                pantalla,
                _ventana: ventana,
            })
        }
    }

    pub fn activar(&self) -> glutin::error::Result<()> {
        if self.contexto.is_current() {
            Ok(())
        } else {
            self.contexto.make_current(&self.superficie)
        }
    }

    pub fn buscar(&self, nombre: &CStr) -> *const c_void {
        self.pantalla.get_proc_address(nombre)
    }
}

struct Ventana {
    asa: RawWindowHandle,
    hwnd: HWND,
}

impl Ventana {
    fn nueva() -> anyhow::Result<Self> {
        let clase: Vec<u16> = "BurbujaLienzo\0".encode_utf16().collect();
        // SAFETY: textos terminados en cero que viven durante la llamada; el procedimiento es el del sistema.
        let (hwnd, modulo) = unsafe {
            let modulo = GetModuleHandleW(null());
            let datos = WNDCLASSW {
                style: CS_OWNDC,
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: modulo,
                lpszClassName: clase.as_ptr(),
                ..std::mem::zeroed()
            };
            // Falla si la clase ya existe (segundo lienzo); da igual, porque es la misma.
            RegisterClassW(&datos);
            let hwnd = CreateWindowExW(
                0,
                clase.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                HWND_MESSAGE,
                null_mut(),
                modulo,
                null(),
            );
            (hwnd, modulo)
        };
        ensure!(
            !hwnd.is_null(),
            "no se pudo crear la ventana oculta: {}",
            std::io::Error::last_os_error()
        );
        let mut asa =
            Win32WindowHandle::new(NonZeroIsize::new(hwnd as isize).context("ventana vacía")?);
        asa.hinstance = NonZeroIsize::new(modulo as isize);
        Ok(Self {
            asa: RawWindowHandle::Win32(asa),
            hwnd,
        })
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        // SAFETY: la ventana es de este hilo (`Contexto` no se puede mandar a otro) y se destruye una sola vez.
        unsafe { DestroyWindow(self.hwnd) };
    }
}
