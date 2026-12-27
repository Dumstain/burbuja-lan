//! El controlador de Wintun: se quita el que trajo Burbuja y no el de otro programa.
use super::{Informe, config, limpio, que, sistema};
use adaptador::{abrir, hay_que_quitar, quitar_de_esta_pc};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;

fn marca() -> String {
    format!(r"HKLM\SOFTWARE\{}-controlador", comun::NOMBRE)
}

fn puesto() -> bool {
    let (_, todos) = sistema("pnputil.exe", &["/enum-drivers"]);
    todos.to_lowercase().contains("wintun")
}
async fn una_sala() -> bool {
    match abrir(config(), unbounded_channel().0).await {
        Ok(t) => t.cerrar().await,
        Err(_) => return false,
    }
    limpio().await.is_ok()
}

/// Empieza sin controlador y así termina.
pub async fn probar(i: &mut Informe) {
    let vio = (puesto(), una_sala().await, puesto(), hay_que_quitar());
    i.paso(
        "después de una burbuja hay algo que quitar",
        que(vio == (false, true, true, true), json!(vio)),
    );

    // Como si lo hubiera traído otro programa.
    let sin_marca = sistema("reg.exe", &["delete", &marca(), "/f"]).0;
    let vio = (sin_marca, una_sala().await, hay_que_quitar());
    i.paso(
        "el controlador de otro programa no cuenta",
        que(vio == (true, true, false), json!(vio)),
    );
    let quitado = quitar_de_esta_pc().await.is_ok();
    i.paso(
        "quitar deja el controlador de otro programa",
        que(quitado && puesto(), json!([quitado, puesto()])),
    );

    let con_marca = sistema("reg.exe", &["add", &marca(), "/f"]).0;
    let quitado = quitar_de_esta_pc().await;
    let vio = (con_marca, puesto(), hay_que_quitar());
    i.paso(
        "quitar se lleva el que trajo Burbuja",
        que(
            quitado.is_ok() && vio == (true, false, false),
            format!("{quitado:?}, {vio:?}"),
        ),
    );
}
