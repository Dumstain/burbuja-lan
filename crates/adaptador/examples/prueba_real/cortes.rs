//! Finales de golpe: apagar la PC con la sala abierta y matar al ayudante.
use super::{APP, Informe, limpio, primera_linea, que, reglas};
use adaptador::{hay_restos, quitar_de_esta_pc};
use serde_json::json;
use std::{
    process::{Child, Command, Stdio},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, SMTO_NORMAL, SendMessageTimeoutW, WM_ENDSESSION,
        WM_QUERYENDSESSION,
    },
};

/// Otro proceso que abre la tarjeta y se queda con ella.
async fn app() -> (Child, String) {
    let yo = std::env::current_exe().unwrap();
    tokio::task::spawn_blocking(move || {
        let mut c = Command::new(yo);
        primera_linea(c.arg(APP).stdout(Stdio::piped()).spawn().unwrap())
    })
    .await
    .unwrap()
}
/// La ventana del ayudante y su proceso.
fn ayudante() -> Option<(HWND, u32)> {
    let clase = format!("{}-ayudante\0", comun::nombre_de_archivo());
    let clase: Vec<u16> = clase.encode_utf16().collect();
    let mut pid = 0;
    // SAFETY: texto terminado en cero y una salida válida.
    unsafe {
        let v = FindWindowExW(null_mut(), null_mut(), clase.as_ptr(), null());
        GetWindowThreadProcessId(v, &mut pid);
        (!v.is_null()).then_some((v, pid))
    }
}
/// Lo mismo que manda Windows. `true` si contestó.
fn apagar(v: HWND) -> bool {
    [(WM_QUERYENDSESSION, 0), (WM_ENDSESSION, 1)]
        .into_iter()
        .all(|(cual, w)| {
            let mut dijo = 0;
            // SAFETY: mensajes sin memoria de por medio.
            unsafe { SendMessageTimeoutW(v, cual, w, 0, SMTO_NORMAL, 20_000, &mut dijo) != 0 }
        })
}

pub async fn probar(i: &mut Informe) {
    let (mut a, linea) = app().await;
    let contesto = ayudante().is_some_and(|(v, _)| apagar(v));
    // Windows puede matarlo en cuanto contesta: las reglas ya no deben estar.
    i.paso(
        "al apagar la PC las reglas se quitan antes de contestar",
        que(
            contesto && reglas::cuantas() == 0,
            json!([linea.trim(), contesto, reglas::cuantas()]),
        ),
    );
    let _ = (a.kill(), a.wait());
    i.paso("después de apagar no queda nada", limpio().await);

    let (mut a, _) = app().await;
    i.paso(
        "lo de una sala abierta no son restos",
        que(!hay_restos(), reglas::cuantas()),
    );
    let matado = ayudante().is_some_and(|(_, pid)| {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/PID", &pid.to_string()]);
        c.status().is_ok_and(|s| s.success())
    });
    let _ = (a.kill(), a.wait());
    i.paso(
        "si matan al ayudante se nota que quedaron restos",
        que(matado && hay_restos(), json!([matado, reglas::cuantas()])),
    );
    let quitado = quitar_de_esta_pc().await;
    i.paso(
        "quitar de esta PC quita los restos",
        que(
            quitado.is_ok() && !hay_restos() && reglas::cuantas() == 0,
            format!("{quitado:?}, reglas: {}", reglas::cuantas()),
        ),
    );
}
