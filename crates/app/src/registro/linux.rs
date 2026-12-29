use crate::interfaz::servicios::Copia;
use anyhow::{Context, ensure};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Cómo se llaman el acceso del menú y su icono. La ventana dice el mismo: así el escritorio sabe que es suya.
fn menu() -> String {
    format!("{}.desktop", comun::nombre_de_archivo())
}

fn datos() -> anyhow::Result<PathBuf> {
    let de = |v: &str| {
        std::env::var_os(v)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    de("XDG_DATA_HOME")
        .or_else(|| de("HOME").map(|p| p.join(".local/share")))
        .context("falta $HOME")
}
fn archivos() -> anyhow::Result<[PathBuf; 2]> {
    let d = datos()?;
    Ok([
        d.join("applications").join(menu()),
        d.join("icons/hicolor/256x256/apps")
            .join(format!("{}.png", comun::nombre_de_archivo())),
    ])
}

/// El archivo del menú. `%u` llega como un solo argumento, así que un enlace no puede colar otras opciones.
fn texto(programa: &Path) -> String {
    let p = programa
        .display()
        .to_string()
        .replace('\\', r"\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%");
    let (nombre, archivo) = (comun::NOMBRE, comun::nombre_de_archivo());
    format!(
        "[Desktop Entry]\nType=Application\nName={nombre}\nComment=Juega en LAN con tus amigos, estén donde estén\nComment[en]=Play LAN games with your friends, wherever they are\n\
         Exec=\"{p}\" {} %u\nIcon={archivo}\nTerminal=false\nCategories=Game;\nStartupWMClass={archivo}\nMimeType=x-scheme-handler/burbuja;\n",
        crate::arranque::ABRIR
    )
}

/// Registra este ejecutable. Se puede repetir: actualiza la ruta si Burbuja cambió de carpeta.
pub fn instalar() -> anyhow::Result<()> {
    // Dentro de un AppImage el programa vive en una carpeta temporal: lo que hay que abrir es el archivo de fuera.
    let programa = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .map_or_else(std::env::current_exe, Ok)?;
    ensure!(
        !programa.to_string_lossy().contains('\n'),
        "la carpeta de Burbuja tiene un nombre que el menú no acepta"
    );
    let [acceso, icono] = archivos()?;
    for (ruta, contenido) in [
        (&acceso, texto(&programa).into_bytes()),
        (&icono, include_bytes!("../../recursos/icono.png").to_vec()),
    ] {
        std::fs::create_dir_all(ruta.parent().context("ruta sin carpeta")?)?;
        std::fs::write(ruta, contenido)?;
    }
    let _ = Command::new("update-desktop-database")
        .arg(acceso.parent().context("ruta sin carpeta")?)
        .status();
    let _ = Command::new("xdg-mime")
        .args(["default", &menu(), "x-scheme-handler/burbuja"])
        .status();
    Ok(())
}

/// Aquí el acceso lo pone el paquete, y él mismo lo actualiza: no se ofrece.
pub fn copia() -> Copia {
    Copia::AlDia
}

/// No hay una copia aparte: el menú abre este mismo programa.
pub fn pasar_a_la_instalada(_: Option<&str>, _: impl Fn() -> bool) -> bool {
    false
}
pub fn limpiar() {}

pub fn se_puede_quitar() -> bool {
    let actual = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .map_or_else(std::env::current_exe, Ok);
    actual.is_ok_and(|p| {
        archivos()
            .is_ok_and(|[menu, _]| std::fs::read_to_string(menu).is_ok_and(|t| t == texto(&p)))
    })
}

/// Aquí un programa abierto sí se puede borrar. `arriba`: las que la contienen, que se van en ese orden si no les quedó nada.
pub fn borrar_al_terminar(carpeta: &Path, arriba: &[&Path]) -> anyhow::Result<()> {
    std::fs::remove_dir_all(carpeta)?;
    for una in arriba {
        let _ = std::fs::remove_dir(una);
    }
    Ok(())
}

/// Quita el esquema y el acceso. Si son de otra copia de Burbuja, los deja como están.
pub fn quitar() -> anyhow::Result<()> {
    if se_puede_quitar() {
        let [menu, icono] = archivos()?;
        for ruta in [&menu, &icono] {
            match std::fs::remove_file(ruta) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        let _ = Command::new("update-desktop-database")
            .arg(menu.parent().context("ruta sin carpeta")?)
            .status();
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ruta_va_entre_comillas_y_escapada() {
        let t = texto(Path::new("/home/ana/mis juegos/100% \"bur\"$x"));
        assert!(
            t.contains("Exec=\"/home/ana/mis juegos/100%% \\\"bur\\\"\\$x\" --abrir %u\n"),
            "{t}"
        );
        let (nombre, icono) = (comun::NOMBRE, comun::nombre_de_archivo());
        for linea in [format!("Name={nombre}\n"), format!("Icon={icono}\n")] {
            assert!(t.contains(&linea), "{t}");
        }
    }
}
