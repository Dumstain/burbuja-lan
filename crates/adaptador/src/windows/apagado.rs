//! Al apagar la PC o cerrar la sesión, Windows termina sin avisar a los procesos que no tienen ventana, y las reglas del
//! firewall se quedarían puestas. Por eso el ayudante tiene una, que nunca se ve: con ella se entera y pide que lo esperen.
//!
//! Un programa sin permisos no puede fingir ese aviso: Windows no le deja mandar mensajes a la ventana de uno que los tiene.
use super::nucleo::{Evento, ancho, esperar};
use std::{
    ptr::{null, null_mut},
    sync::{
        OnceLock,
        mpsc::{Sender, channel},
    },
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy},
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetMessageW,
        GetWindowLongPtrW, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SetWindowLongPtrW,
        WM_CLOSE, WM_DESTROY, WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_POPUP,
    },
};

/// El nombre que Windows le da a la ventana del ayudante. Con «Burbuja» a secas podría ser la de otro programa.
pub fn clase() -> String {
    format!("{}-ayudante", comun::nombre_de_archivo())
}
/// Windows se cansa antes; es solo para no quedarse aquí pase lo que pase.
const PACIENCIA: Duration = Duration::from_secs(20);

struct Atento<'a> {
    fin: &'a Evento,
    limpio: Evento,
}

/// Hace el trabajo y, si mientras tanto Windows se apaga, pone `fin` y no lo deja seguir hasta que el trabajo termine.
/// Si la ventana no se puede crear, el trabajo se hace igual.
pub fn con_aviso<R>(fin: &Evento, trabajo: impl FnOnce() -> R) -> R {
    let Ok(limpio) = Evento::fijo() else {
        return trabajo();
    };
    let atento = Atento { fin, limpio };
    thread::scope(|s| {
        let (da, toma) = channel();
        s.spawn(|| atender(&atento, da));
        let _al_salir = AlSalir {
            atento: &atento,
            ventana: toma.recv().unwrap_or(0),
        };
        trabajo()
    })
}

/// También si el trabajo se cae: el hilo de la ventana tiene que terminar.
struct AlSalir<'a> {
    atento: &'a Atento<'a>,
    ventana: isize,
}
impl Drop for AlSalir<'_> {
    fn drop(&mut self) {
        self.atento.limpio.poner();
        if self.ventana != 0 {
            // SAFETY: la ventana es nuestra; si Windows ya la cerró, solo falla.
            unsafe { PostMessageW(self.ventana as HWND, WM_CLOSE, 0, 0) };
        }
    }
}

/// El hilo de la ventana: dice cuál es (o 0) y atiende sus mensajes hasta que se cierre.
fn atender(atento: &Atento, da: Sender<isize>) {
    static CLASE_LISTA: OnceLock<()> = OnceLock::new();
    let (clase, mut m) = (ancho(clase()), MSG::default());
    // SAFETY: los textos terminan en cero y viven aquí; `atento` vive más que la ventana, que se destruye en este mismo hilo
    // antes de salir del bucle; `m` es la única memoria que escribe Windows.
    unsafe {
        let yo = GetModuleHandleW(null());
        CLASE_LISTA.get_or_init(|| {
            let c = WNDCLASSW {
                lpfnWndProc: Some(mensaje),
                hInstance: yo,
                lpszClassName: clase.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&c);
        });
        // Nunca se enseña. No sirve una de las «solo para mensajes»: a esas no les llega el aviso de apagado.
        let v = CreateWindowExW(
            0,
            clase.as_ptr(),
            clase.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            yo,
            null(),
        );
        if !v.is_null() {
            SetWindowLongPtrW(v, GWLP_USERDATA, (&raw const *atento) as isize);
        }
        let _ = da.send(v as isize);
        if !v.is_null() {
            while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&m);
            }
        }
    }
}

unsafe extern "system" fn mensaje(v: HWND, cual: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: lo que hay guardado en la ventana es el `Atento` que puso `atender`, vivo mientras ella exista, o cero.
    unsafe {
        let atento = (GetWindowLongPtrW(v, GWLP_USERDATA) as *const Atento).as_ref();
        match (cual, atento) {
            // Todavía se puede arrepentir (otro programa puede tener algo sin guardar): la tarjeta sigue puesta.
            (WM_QUERYENDSESSION, _) => {
                ShutdownBlockReasonCreate(v, ancho("Quitando la tarjeta de red").as_ptr());
                1
            }
            (WM_ENDSESSION, _) if w == 0 => {
                ShutdownBlockReasonDestroy(v);
                0
            }
            // Al volver de aquí, Windows puede terminar el proceso en cualquier momento.
            (WM_ENDSESSION, Some(a)) => {
                a.fin.poner();
                esperar(&[a.limpio.asa()], Some(PACIENCIA));
                0
            }
            (WM_DESTROY, _) => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(v, cual, w, l),
        }
    }
}
