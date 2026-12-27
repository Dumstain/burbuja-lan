//! Cuando es el sistema quien cierra Burbuja: Windows se apaga o cierra la sesión, o en Linux llega un `kill`. Se despide y guarda igual que al
//! cerrar la ventana, hasta donde el sistema deje.
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod aviso;

use comun::api::Motor;
use std::{io, sync::Arc};

/// Desde aquí, si el sistema termina el programa, antes se apaga el motor. `dice`: lo que Windows le enseña a la persona mientras espera.
pub fn cuidar(
    motor: &Arc<dyn Motor>,
    dice: impl Fn() -> String + Send + 'static,
) -> io::Result<()> {
    // Sin adueñarse de él: si ya se fue, no hay nada que apagar.
    let motor = Arc::downgrade(motor);
    aviso::atender(
        move || {
            if let Some(m) = motor.upgrade() {
                tracing::info!("el sistema cierra Burbuja");
                m.apagar();
            }
        },
        dice,
    )
}
