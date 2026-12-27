//! Windows le avisa a cada ventana que se va a apagar, y termina el programa cuando todas contestaron. La que se ve contesta enseguida, así que hay
//! otra que nunca se enseña y no contesta hasta que todo quedó guardado.
use std::{
    io,
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy},
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GWLP_USERDATA, GetMessageW,
        GetWindowLongPtrW, MSG, RegisterClassW, SetWindowLongPtrW, WM_ENDSESSION,
        WM_QUERYENDSESSION, WNDCLASSW, WS_POPUP,
    },
};

struct Cuidado {
    apagar: Box<dyn Fn()>,
    dice: Box<dyn Fn() -> String>,
}

fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn clase() -> Vec<u16> {
    ancho(&format!("{}-apagon", comun::nombre_de_archivo()))
}

/// La ventana y su hilo duran lo que dure el programa.
pub fn atender(
    apagar: impl Fn() + Send + 'static,
    dice: impl Fn() -> String + Send + 'static,
) -> io::Result<()> {
    let (da, toma) = mpsc::channel();
    thread::Builder::new()
        .name("apagon".into())
        .spawn(move || {
            let cuidado = Cuidado {
                apagar: Box::new(apagar),
                dice: Box::new(dice),
            };
            let (clase, mut m) = (clase(), MSG::default());
            // SAFETY: los textos terminan en cero y viven aquí; `cuidado` vive más que el bucle, que es donde se atiende a la ventana.
            unsafe {
                let yo = GetModuleHandleW(null());
                let c = WNDCLASSW {
                    lpfnWndProc: Some(mensaje),
                    hInstance: yo,
                    lpszClassName: clase.as_ptr(),
                    ..Default::default()
                };
                // Falla si ya está; da igual, porque es la misma.
                RegisterClassW(&c);
                // No sirve una de las «solo para mensajes»: a esas no les llega el aviso de apagado.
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
                if v.is_null() {
                    let _ = da.send(Err(io::Error::last_os_error()));
                    return;
                }
                SetWindowLongPtrW(v, GWLP_USERDATA, (&raw const cuidado) as isize);
                let _ = da.send(Ok(()));
                while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&m);
                }
            }
        })?;
    toma.recv().unwrap_or_else(|e| Err(io::Error::other(e)))
}

unsafe extern "system" fn mensaje(v: HWND, cual: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: lo que hay guardado en la ventana es el `Cuidado` que puso `atender`, vivo mientras se atiendan sus mensajes, o cero.
    unsafe {
        let cuidado = (GetWindowLongPtrW(v, GWLP_USERDATA) as *const Cuidado).as_ref();
        match (cual, cuidado) {
            // Todavía se puede arrepentir, si otro programa tiene algo sin guardar: aquí no se apaga nada.
            (WM_QUERYENDSESSION, Some(c)) => {
                ShutdownBlockReasonCreate(v, ancho(&(c.dice)()).as_ptr());
                1
            }
            (WM_ENDSESSION, _) if w == 0 => {
                ShutdownBlockReasonDestroy(v);
                0
            }
            // Al volver de aquí, Windows puede terminar el programa en cualquier momento.
            (WM_ENDSESSION, Some(c)) => {
                (c.apagar)();
                ShutdownBlockReasonDestroy(v);
                0
            }
            _ => DefWindowProcW(v, cual, w, l),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{
        sync::{
            Arc,
            atomic::{AtomicU32, Ordering},
        },
        time::{Duration, Instant},
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, SMTO_NORMAL, SendMessageTimeoutW,
    };

    fn la_mia() -> HWND {
        let (clase, mut v) = (clase(), null_mut());
        loop {
            let mut de = 0;
            // SAFETY: solo se buscan ventanas.
            unsafe {
                v = FindWindowExW(null_mut(), v, clase.as_ptr(), null());
                assert!(!v.is_null(), "no hay ventana");
                GetWindowThreadProcessId(v, &mut de);
            }
            if de == std::process::id() {
                return v;
            }
        }
    }

    /// Lo mismo que manda Windows, a nuestra ventana y a ninguna otra.
    #[test]
    fn windows_espera_a_que_todo_se_guarde() {
        let veces = Arc::new(AtomicU32::new(0));
        let suyas = veces.clone();
        let tarda = Duration::from_millis(400);
        let apagar = move || {
            thread::sleep(tarda);
            suyas.fetch_add(1, Ordering::SeqCst);
        };
        atender(apagar, || "Guardando".into()).unwrap();
        let v = la_mia();
        let mandar = |cual, w| {
            let mut dijo = 0;
            // SAFETY: mensajes sin memoria de por medio.
            let r = unsafe { SendMessageTimeoutW(v, cual, w, 0, SMTO_NORMAL, 20_000, &mut dijo) };
            assert_ne!(r, 0, "no contestó");
            dijo
        };
        // Preguntó y se arrepintió: no se apaga nada.
        assert_eq!(mandar(WM_QUERYENDSESSION, 0), 1);
        mandar(WM_ENDSESSION, 0);
        assert_eq!(veces.load(Ordering::SeqCst), 0);
        // Va en serio: no contesta hasta terminar.
        assert_eq!(mandar(WM_QUERYENDSESSION, 0), 1);
        let desde = Instant::now();
        mandar(WM_ENDSESSION, 1);
        assert!(desde.elapsed() >= tarda);
        assert_eq!(veces.load(Ordering::SeqCst), 1);
    }
}
