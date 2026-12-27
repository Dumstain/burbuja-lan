//! Lo que la interfaz le pide a esta PC de verdad: el selector de archivos y la instalación.
use crate::{
    interfaz::servicios::{AlCerrar, Copia, QueArchivo, Servicios, terminaciones},
    licencias, registro,
};
use eframe::{CreationContext, egui::Context};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WindowHandle,
};
use std::{
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        mpsc::{Receiver, channel},
    },
};

/// La ventana, para que el selector salga encima de ella y no la deje tocar mientras tanto.
struct Duena(RawWindowHandle, RawDisplayHandle);
impl HasWindowHandle for Duena {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: la ventana vive hasta que termina el programa, igual que esta copia de su identificador.
        Ok(unsafe { WindowHandle::borrow_raw(self.0) })
    }
}
impl HasDisplayHandle for Duena {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: lo mismo que la ventana.
        Ok(unsafe { DisplayHandle::borrow_raw(self.1) })
    }
}

pub struct Oficina {
    ctx: Context,
    duena: Option<Duena>,
    /// Falso con el motor de mentira: ahí nada debe tocar la PC.
    de_verdad: bool,
    datos: PathBuf,
    encargo: Encargo,
}

/// Se llena si la persona pidió quitar algo de esta PC. Se cumple al terminar.
pub type Encargo = Arc<OnceLock<AlCerrar>>;

impl Oficina {
    pub fn nueva(cc: &CreationContext, de_verdad: bool, datos: PathBuf, encargo: Encargo) -> Self {
        let ventana = cc.window_handle().map(|h| h.as_raw());
        let pantalla = cc.display_handle().map(|h| h.as_raw());
        Oficina {
            ctx: cc.egui_ctx.clone(),
            duena: ventana.ok().zip(pantalla.ok()).map(|(v, p)| Duena(v, p)),
            de_verdad,
            datos,
            encargo,
        }
    }

    /// Hace en su propio hilo algo que tarda, y despierta a la ventana al acabar. El canal se cierra vacío si no hubo respuesta.
    fn aparte<T: Send + 'static>(
        &self,
        que: &str,
        hacer: impl FnOnce() -> Option<T> + Send + 'static,
    ) -> Receiver<T> {
        let (manda, canal) = channel();
        let ctx = self.ctx.clone();
        let hilo = std::thread::Builder::new().name(que.into()).spawn(move || {
            if let Some(r) = hacer() {
                let _ = manda.send(r);
            }
            drop(manda);
            ctx.request_repaint();
        });
        if let Err(e) = hilo {
            tracing::warn!("no arrancó el hilo «{que}»: {e}");
        }
        canal
    }
}

impl Servicios for Oficina {
    fn elegir(&self, que: QueArchivo, titulo: &str) -> Receiver<PathBuf> {
        let mut d = rfd::FileDialog::new().set_title(titulo);
        d = match que {
            QueArchivo::Imagen => {
                d.add_filter("PNG, JPG, WebP", &["png", "jpg", "jpeg", "webp", "bmp"])
            }
            QueArchivo::Capsula => d.add_filter(".burbuja", &["burbuja"]),
            // En Linux un programa no tiene terminación: se enseña todo.
            QueArchivo::Programa if cfg!(windows) => {
                d.add_filter(".exe, .lnk, .url", &["exe", "lnk", "url"])
            }
            QueArchivo::Programa => d,
            QueArchivo::Llamado(nombres) => match terminaciones(&nombres) {
                Some(t) => d.add_filter(nombres.join(", "), &t),
                None => d,
            },
        };
        if let Some(v) = &self.duena {
            d = d.set_parent(v);
        }
        self.aparte("elegir", move || d.pick_file())
    }
    fn copia(&self) -> Copia {
        if self.de_verdad {
            registro::copia()
        } else {
            Copia::AlDia
        }
    }
    fn instalar(&self) -> anyhow::Result<()> {
        registro::instalar()
    }
    fn se_puede_quitar(&self) -> bool {
        self.de_verdad && registro::se_puede_quitar()
    }
    fn pedira_permiso(&self) -> Receiver<bool> {
        #[cfg(feature = "completa")]
        if self.de_verdad {
            return self.aparte("restos", || Some(adaptador::hay_que_quitar()));
        }
        channel().1
    }
    fn quitar_con_permiso(&self) -> Receiver<()> {
        #[cfg(feature = "completa")]
        if self.de_verdad {
            return self.aparte("quitar", || {
                quitar_tarjeta();
                Some(())
            });
        }
        channel().1
    }
    fn al_cerrar(&self, que: AlCerrar) {
        let _ = self.encargo.set(que);
    }
    fn abrir_licencias(&self) -> anyhow::Result<()> {
        licencias::abrir(&self.datos)
    }
    fn numero_de(&self, quien: comun::Id) -> Receiver<String> {
        self.aparte("numero", move || {
            #[cfg(feature = "completa")]
            return calcular(quien)
                .inspect_err(|e| tracing::warn!("no se pudo calcular un número: {e}"))
                .ok();
            #[cfg(not(feature = "completa"))]
            {
                let _ = quien;
                None
            }
        })
    }
}

/// La persona puede decir que no: lo demás se quita igual, y no se le vuelve a preguntar.
#[cfg(feature = "completa")]
fn quitar_tarjeta() {
    if !adaptador::hay_que_quitar() {
        return;
    }
    let turnos = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let r = turnos.map(|t| t.block_on(adaptador::quitar_de_esta_pc()));
    match r {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!("la tarjeta de red se queda: {e}"),
        Err(e) => tracing::warn!("no se pudo quitar la tarjeta de red: {e}"),
    }
}

/// Las 16 cifras que salen de una llave. Tarda a propósito: es lo que impide fabricar números parecidos.
#[cfg(feature = "completa")]
fn calcular(quien: comun::Id) -> std::io::Result<String> {
    let turnos = tokio::runtime::Builder::new_current_thread().build()?;
    Ok(turnos.block_on(red::Numero::de(&quien)).to_string())
}

#[cfg(all(test, feature = "completa"))]
mod pruebas {
    #[test]
    fn el_numero_de_una_llave_se_puede_ensenar() {
        let n = super::calcular(comun::Id([7; 32])).unwrap();
        let ensenado = crate::interfaz::palabras::numero(&n);
        assert!(ensenado.is_some(), "{n}");
    }
}
