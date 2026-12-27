//! Los hilos del motor. Mientras hay sala van con prioridad algo más alta: con el procesador lleno por el juego, un paquete
//! esperaba su turno detrás de él.
use std::sync::{Arc, Mutex, PoisonError};

/// Los que mueven paquetes.
#[derive(Clone, Default)]
pub(crate) struct Hilos(Arc<Mutex<Vec<u32>>>);

impl Hilos {
    /// Se llama desde cada hilo de tokio al nacer. Los primeros `cuantos` son los que trabajan siempre; los demás solo hacen
    /// tareas que esperan al disco, y esos no deben ir por delante del juego.
    pub fn nace(&self, cuantos: usize) {
        let mut v = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if v.len() < cuantos {
            v.push(este());
        }
    }
    pub fn con_prisa(&self, si: bool) {
        for id in self.0.lock().unwrap_or_else(PoisonError::into_inner).iter() {
            poner(*id, si);
        }
    }
}

#[cfg(windows)]
pub(crate) use de_windows::com_para_siempre;
#[cfg(windows)]
use de_windows::{este, poner};
#[cfg(windows)]
mod de_windows {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::{
            Com::CoIncrementMTAUsage,
            Threading::{
                GetCurrentThreadId, OpenThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
                THREAD_PRIORITY_NORMAL, THREAD_SET_INFORMATION,
            },
        },
    };

    /// iroh pregunta por WMI desde hilos que no abren COM: usa el que tenga abierto otro. Si ese lo cierra a media
    /// pregunta, Windows descarga lo que se estaba usando y el proceso se cae. Aquí se abre una vez y no se cierra nunca.
    pub fn com_para_siempre() {
        static UNA: std::sync::Once = std::sync::Once::new();
        UNA.call_once(|| {
            let mut cuenta = std::ptr::null_mut();
            // SAFETY: la salida es válida. Si falla, todo queda como si no se hubiera llamado.
            let r = unsafe { CoIncrementMTAUsage(&mut cuenta) };
            if r < 0 {
                tracing::warn!("no se pudo dejar abierto COM: {r:#x}");
            }
        });
    }
    pub fn este() -> u32 {
        // SAFETY: no recibe nada y no falla.
        unsafe { GetCurrentThreadId() }
    }
    pub fn poner(id: u32, prisa: bool) {
        // SAFETY: el hilo es nuestro y vive tanto como el motor; el identificador se cierra aquí mismo.
        unsafe {
            let h = OpenThread(THREAD_SET_INFORMATION, 0, id);
            if !h.is_null() {
                SetThreadPriority(
                    h,
                    if prisa {
                        THREAD_PRIORITY_ABOVE_NORMAL
                    } else {
                        THREAD_PRIORITY_NORMAL
                    },
                );
                CloseHandle(h);
            }
        }
    }
}

// Linux no deja subir la prioridad sin permisos de administrador, y no se van a pedir para esto.
#[cfg(not(windows))]
fn este() -> u32 {
    0
}
#[cfg(not(windows))]
fn poner(_: u32, _: bool) {}

#[cfg(all(test, windows))]
mod pruebas {
    use std::{ptr::null, thread};
    use windows_sys::Win32::System::Com::{
        COINIT_MULTITHREADED, CoGetApartmentType, CoInitializeEx, CoUninitialize,
    };

    #[test]
    fn com_sigue_abierto_aunque_otro_lo_cierre() {
        super::com_para_siempre();
        // SAFETY: se abre y se cierra en el mismo hilo.
        let otro = || unsafe {
            assert!(CoInitializeEx(null(), COINIT_MULTITHREADED as u32) >= 0);
            CoUninitialize();
        };
        thread::spawn(otro).join().unwrap();
        let (mut tipo, mut detalle) = (0, 0);
        // SAFETY: salidas válidas.
        let mira = move || unsafe { CoGetApartmentType(&mut tipo, &mut detalle) };
        assert_eq!(
            thread::spawn(mira).join().unwrap(),
            0,
            "nadie lo tiene abierto"
        );
    }
}
