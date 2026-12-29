//! Los juegos que vienen en un Flatpak. Su programa va adentro, y el que se abre es `flatpak run`, el mismo para todos. Y los AppImage, que
//! llevan la versión en el nombre.
use crate::{Abrir, Juego, acceso};
use std::path::{Path, PathBuf};

impl Juego {
    /// Cuál es, como `org.DolphinEmu.dolphin-emu`.
    fn flatpak(&self) -> Option<String> {
        let Abrir::Programa { argumentos, .. } = &self.abrir else {
            return None;
        };
        let es = self.programa.as_deref().and_then(Path::file_name) == Some("flatpak".as_ref());
        let mut palabras = acceso::partir(argumentos).into_iter();
        if !es || palabras.next().as_deref() != Some("run") {
            return None;
        }
        // Va en una ruta: solo lo que puede llevar el nombre de un Flatpak.
        let vale = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        let id = palabras.find(|p| !p.starts_with('-'))?;
        (id.contains('.') && !id.contains("..") && id.chars().all(vale)).then_some(id)
    }

    /// Su ejecutable, para reconocerlo por el nombre. El de un Flatpak se llama como el final del suyo: `dolphin-emu`. A un AppImage se le
    /// quita la versión: `dolphin-2612-x64.AppImage` es `dolphin.AppImage`.
    pub fn ejecutable(&self) -> Option<PathBuf> {
        if let Some(id) = self.flatpak() {
            return id.rsplit('.').next().map(PathBuf::from);
        }
        let programa = self.programa.as_ref()?;
        let archivo = programa.file_name()?.to_string_lossy();
        let (nombre, tipo) = archivo.rsplit_once('.').unwrap_or_default();
        let sin_version = nombre.split(['-', '_']).next().unwrap_or_default();
        match tipo.eq_ignore_ascii_case("appimage") {
            true => Some(format!("{sin_version}.AppImage").into()),
            false => Some(programa.clone()),
        }
    }

    /// Lo mismo, donde está de verdad en el disco.
    pub fn ejecutable_en_disco(&self) -> Option<PathBuf> {
        let Some(id) = self.flatpak() else {
            return self.programa.clone();
        };
        let casa = std::env::var_os("HOME").map(PathBuf::from);
        let suyos = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
        let suyos = suyos
            .filter(|s| s.is_absolute())
            .or_else(|| Some(casa?.join(".local/share")));
        let raices = [suyos, Some("/var/lib".into())];
        raices
            .into_iter()
            .flatten()
            .find_map(|raiz| en_raiz(&raiz, &id))
    }
}

fn en_raiz(raiz: &Path, id: &str) -> Option<PathBuf> {
    let suya = raiz.join("flatpak/app").join(id);
    let programa = suya.join("current/active/files/bin");
    let programa = programa.join(id.rsplit('.').next()?);
    // Pasa por enlaces: al actualizarse queda en otra carpeta.
    programa.canonicalize().ok().filter(|p| p.is_file())
}

/// Los argumentos de siempre, con permiso para leer además esas carpetas. Vale solo por esa vez.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn que_vea(argumentos: &mut Vec<String>, carpetas: &[&Path]) {
    if argumentos.first().is_some_and(|a| a == "run") {
        let permiso = |c: &&Path| {
            let c = c.to_str()?.replace('\\', r"\\").replace(':', r"\:");
            Some(format!("--filesystem={c}:ro"))
        };
        argumentos.splice(1..1, carpetas.iter().filter_map(permiso));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Origen, apoyo::Carpeta};

    const LINEA: &str = r#""run" "--branch=stable" "--command=dolphin-emu-wrapper" "--file-forwarding" "org.DolphinEmu.dolphin-emu" "@@u" "@@""#;

    fn juego(programa: &str, argumentos: &str) -> Juego {
        Juego {
            id: "mano:x".into(),
            nombre: "x".into(),
            origen: Origen::Mano,
            abrir: Abrir::Programa {
                argumentos: argumentos.into(),
                trabajo: None,
            },
            carpeta: None,
            programa: Some(programa.into()),
            steam: None,
            portada: None,
            icono: None,
        }
    }

    #[test]
    fn se_reconoce_por_el_programa_de_adentro() {
        let es = |programa, argumentos| juego(programa, argumentos).ejecutable();
        assert_eq!(es("/usr/bin/flatpak", LINEA), Some("dolphin-emu".into()));
        for (programa, argumentos) in [
            ("/usr/bin/flatpak", "update org.a.b"),
            ("/usr/bin/flatpak", "run ../../b"),
            ("/usr/bin/flatpak", "run"),
            ("/usr/bin/dolphin-emu", LINEA),
        ] {
            assert_eq!(es(programa, argumentos), Some(programa.into()));
        }
        for (archivo, sale) in [
            ("/casa/dolphin-2612-x64.AppImage", "dolphin.AppImage"),
            ("/casa/Dolphin_Emulator.appimage", "Dolphin.AppImage"),
        ] {
            assert_eq!(es(archivo, ""), Some(sale.into()));
        }
    }

    #[test]
    fn lo_encuentra_en_el_disco() {
        let c = Carpeta::nueva("flatpak");
        let id = "org.DolphinEmu.dolphin-emu";
        assert_eq!(en_raiz(&c.ruta, id), None);
        let suyo = format!("flatpak/app/{id}/current/active/files/bin/dolphin-emu");
        let suyo = c.escribir(&suyo, b"x").canonicalize().unwrap();
        assert_eq!(en_raiz(&c.ruta, id), Some(suyo));
    }

    #[test]
    fn se_le_deja_ver_solo_lo_que_hace_falta() {
        let mut con = acceso::partir(LINEA);
        que_vea(&mut con, &["/casa/Mis juegos".as_ref(), "/a:b".as_ref()]);
        assert_eq!(
            con[..4],
            [
                "run",
                "--filesystem=/casa/Mis juegos:ro",
                r"--filesystem=/a\:b:ro",
                "--branch=stable"
            ]
        );
        let mut otro = vec!["-u".to_string()];
        que_vea(&mut otro, &["/casa".as_ref()]);
        assert_eq!(otro, ["-u"]);
    }
}
