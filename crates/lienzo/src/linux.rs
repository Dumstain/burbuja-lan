//! Linux: EGL sin ventanas ni servidor gráfico. Se prueba cada gráfica que ofrezca el sistema (la última suele ser la de
//! programa de Mesa, así que también sirve en un servidor sin tarjeta).
use std::ffi::{CStr, c_void};

use anyhow::{Context as _, anyhow};
use glutin::api::egl::device::Device;
use glutin::api::egl::display::Display as DisplayEgl;
use glutin::config::{ConfigSurfaceTypes, ConfigTemplateBuilder};
use glutin::context::{NotCurrentContext, PossiblyCurrentContext};
use glutin::display::Display;
use glutin::prelude::*;

use crate::comun;

pub struct Contexto {
    contexto: PossiblyCurrentContext,
    pantalla: Display,
}

impl Contexto {
    pub fn nuevo() -> anyhow::Result<Self> {
        let mut ultimo = anyhow!("EGL no encontró ninguna gráfica");
        for aparato in Device::query_devices().context("EGL no puede listar las gráficas")? {
            match Self::en(&aparato) {
                Ok(c) => return Ok(c),
                Err(e) => ultimo = e,
            }
        }
        Err(ultimo)
    }

    fn en(aparato: &Device) -> anyhow::Result<Self> {
        // SAFETY: no se pasa ninguna ventana ni pantalla ajena; todo nace de este aparato.
        unsafe {
            let pantalla = Display::Egl(DisplayEgl::with_device(aparato, None)?);
            // Sin superficie: solo se pinta en el lienzo propio.
            let pedido = ConfigTemplateBuilder::new()
                .with_surface_type(ConfigSurfaceTypes::empty())
                .build();
            let config = pantalla
                .find_configs(pedido)?
                .next()
                .ok_or_else(|| anyhow!("la gráfica no ofrece ningún formato de color"))?;
            // En Linux glutin también trae GLX si otro crate lo pide; por EGL solo puede volver uno de EGL.
            #[allow(irrefutable_let_patterns)]
            let NotCurrentContext::Egl(contexto) = comun::crear_contexto(&pantalla, &config, None)?
            else {
                return Err(anyhow!("EGL devolvió un contexto de otro tipo"));
            };
            let contexto = PossiblyCurrentContext::Egl(contexto.make_current_surfaceless()?);
            Ok(Self { contexto, pantalla })
        }
    }

    pub fn activar(&self) -> glutin::error::Result<()> {
        if self.contexto.is_current() {
            return Ok(());
        }
        match &self.contexto {
            PossiblyCurrentContext::Egl(c) => c.make_current_surfaceless(),
            #[allow(unreachable_patterns)]
            _ => Ok(()),
        }
    }

    pub fn buscar(&self, nombre: &CStr) -> *const c_void {
        self.pantalla.get_proc_address(nombre)
    }
}
