//! Lo que comparten Windows y Linux: pedir el contexto más moderno que haya.
use anyhow::anyhow;
use glutin::config::Config;
use glutin::context::{
    ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentContext, Version,
};
use glutin::display::Display;
use glutin::prelude::*;
use raw_window_handle::RawWindowHandle;

pub fn crear_contexto(
    pantalla: &Display,
    config: &Config,
    ventana: Option<RawWindowHandle>,
) -> anyhow::Result<NotCurrentContext> {
    let intentos = [
        (
            ContextApi::OpenGl(Some(Version::new(3, 3))),
            Some(GlProfile::Core),
        ),
        (ContextApi::OpenGl(Some(Version::new(3, 1))), None),
        (ContextApi::Gles(Some(Version::new(3, 0))), None),
    ];
    let mut ultimo = None;
    for (api, perfil) in intentos {
        let mut pedido = ContextAttributesBuilder::new().with_context_api(api);
        if let Some(p) = perfil {
            pedido = pedido.with_profile(p);
        }
        // SAFETY: si se pasa una ventana, quien llama la mantiene viva más tiempo que el contexto.
        match unsafe { pantalla.create_context(config, &pedido.build(ventana)) } {
            Ok(c) => return Ok(c),
            Err(e) => ultimo = Some(e),
        }
    }
    Err(anyhow!(
        "esta computadora no tiene OpenGL 3.1 ni OpenGL ES 3.0 ({ultimo:?})"
    ))
}
