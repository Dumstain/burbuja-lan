//! La pantalla de Burbuja: la ventana, las piezas y lo que las sostiene. No conoce la red: solo habla con un
//! `comun::api::Motor`.
pub mod aplicacion;
pub mod arranque;
pub mod asomo;
pub mod ayudantes;
pub mod bocina;
pub mod encender;
#[cfg(feature = "estudio")]
pub mod estudio;
#[cfg(feature = "completa")]
pub mod faro;
pub mod fondo;
pub mod gasto;
pub mod iconos;
pub mod interfaz;
pub mod letra;
mod letras_del_sistema;
pub mod licencias;
#[cfg(feature = "completa")]
pub mod novedad;
pub mod oficina;
#[cfg(feature = "completa")]
pub mod perfil;
pub mod piezas;
pub mod registro;
pub mod resorte;
pub mod sistema;
pub mod tema;
#[cfg(feature = "estudio")]
pub mod toma;
pub mod unica;
pub mod ventana;
pub mod vidrio;
