//! Borrar mi perfil al quitar Burbuja. Solo se borra lo que Burbuja escribe, archivo por archivo: la carpeta puede ser
//! cualquiera (la que diga `--datos`), y lo demás que haya en ella no es nuestro.
use std::{fs, io::ErrorKind, path::Path};

/// Lo que escribe la ventana. Lo del motor lo dice él.
const SUELTOS: [&str; 5] = [
    "ventana.json",
    "ventana.json.nuevo",
    "abierta.cerrojo",
    "canal/aviso.sock",
    crate::licencias::ARCHIVO,
];

/// Borra lo mío de `datos` y, si no queda nada más, la carpeta. Lo que falla no detiene a lo demás: se dice al final.
pub fn borrar(datos: &Path) -> anyhow::Result<()> {
    let mio = motor::lo_mio(datos);
    let sueltos = SUELTOS.map(|s| datos.join(s));
    let mut fallas = vec![];
    for ruta in mio.archivos.iter().chain(&sueltos) {
        if let Err(e) = fs::remove_file(ruta)
            && e.kind() != ErrorKind::NotFound
        {
            let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
            fallas.push(format!("{nombre}: {e}"));
        }
    }
    let canal = datos.join("canal");
    for carpeta in mio.carpetas.iter().chain([&canal]) {
        si_quedo_vacia(carpeta);
    }
    si_quedo_vacia(datos);
    anyhow::ensure!(fallas.is_empty(), "{}", fallas.join("\n"));
    Ok(())
}

/// Un enlace a otra parte se queda: no lo hicimos nosotros.
fn si_quedo_vacia(carpeta: &Path) {
    if fs::symlink_metadata(carpeta).is_ok_and(|m| m.is_dir())
        && let Err(e) = fs::remove_dir(carpeta)
    {
        tracing::debug!("la carpeta se queda: {}", e.kind());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::PathBuf;

    struct Carpeta(PathBuf);
    impl Carpeta {
        fn nueva(nombre: &str) -> Carpeta {
            let c = std::env::temp_dir().join(format!("burbuja-p-{nombre}-{}", std::process::id()));
            fs::create_dir_all(&c).unwrap();
            Carpeta(c)
        }
        fn escribir(&self, nombres: &[&str]) {
            for n in nombres {
                let ruta = self.0.join(n);
                fs::create_dir_all(ruta.parent().unwrap()).unwrap();
                fs::write(ruta, "x").unwrap();
            }
        }
        fn quedan(&self) -> Vec<String> {
            let mut v = vec![];
            let mut por_ver = vec![self.0.clone()];
            while let Some(c) = por_ver.pop() {
                for x in fs::read_dir(c).into_iter().flatten().flatten() {
                    if x.path().is_dir() {
                        por_ver.push(x.path());
                    } else {
                        let r = x.path();
                        let r = r.strip_prefix(&self.0).unwrap().to_string_lossy();
                        v.push(r.replace('\\', "/"));
                    }
                }
            }
            v.sort();
            v
        }
    }
    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mios() -> Vec<String> {
        let huella = "0a".repeat(32);
        let mut v: Vec<String> = [
            "llave",
            "perfil.json",
            "amigos.json",
            "amigos.json.roto",
            "amigos.json.roto-2",
            "numeros.json",
            "pendientes.json",
            "juegos.json",
            "juegos.nuevo",
            "ajustes.json",
            "registro.txt",
            "registro.anterior.txt",
            "ventana.json",
            "abierta.cerrojo",
            "LICENCIAS.txt",
            "canal/aviso.sock",
            "capsulas/granja-feliz.burbuja",
            "capsulas/granja-feliz.nueva",
        ]
        .map(String::from)
        .to_vec();
        for (c, fin) in [
            ("imagenes", ""),
            ("iconos", ".png"),
            ("iconos", ".a-medias"),
        ] {
            v.push(format!("{c}/{huella}{fin}"));
        }
        v
    }

    #[test]
    fn borra_todo_lo_suyo_y_la_carpeta_vacia() {
        let c = Carpeta::nueva("todo");
        let mios = mios();
        c.escribir(&mios.iter().map(String::as_str).collect::<Vec<_>>());
        borrar(&c.0).unwrap();
        assert!(!c.0.exists(), "{:?}", c.quedan());
        // Ya no hay nada: tampoco es un error.
        borrar(&c.0).unwrap();
    }

    #[test]
    fn lo_ajeno_se_queda_aunque_se_parezca() {
        let c = Carpeta::nueva("ajeno");
        let ajenos = [
            "Documentos/tesis.docx",
            "capsulas/apuntes.txt",
            "capsulas/mia/granja.burbuja",
            "iconos/logo.png",
            "imagenes/vacaciones.jpg",
            "llave.txt",
            "perfil.json.bak",
        ];
        c.escribir(&ajenos);
        c.escribir(&mios().iter().map(String::as_str).collect::<Vec<_>>());
        borrar(&c.0).unwrap();
        assert_eq!(c.quedan(), ajenos);
    }

    #[test]
    fn no_sigue_un_enlace_a_otra_carpeta() {
        let (c, otra) = (Carpeta::nueva("enlace"), Carpeta::nueva("otra"));
        let huella = "0a".repeat(32);
        otra.escribir(&[&huella]);
        let enlace = c.0.join("imagenes");
        #[cfg(windows)]
        let hecho = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&enlace)
            .arg(&otra.0)
            .output()
            .is_ok_and(|s| s.status.success());
        #[cfg(unix)]
        let hecho = std::os::unix::fs::symlink(&otra.0, &enlace).is_ok();
        assert!(hecho, "no se pudo hacer el enlace");
        borrar(&c.0).unwrap();
        assert_eq!(otra.quedan(), [huella]);
        // Que limpiar la prueba no lo siga tampoco.
        let _ = fs::remove_dir(&enlace).or_else(|_| fs::remove_file(&enlace));
    }

    #[test]
    fn una_carpeta_con_el_nombre_de_un_archivo_se_dice_y_no_detiene_lo_demas() {
        let c = Carpeta::nueva("rara");
        c.escribir(&["llave/dentro.txt", "perfil.json", "ventana.json"]);
        let e = borrar(&c.0).unwrap_err().to_string();
        assert!(e.starts_with("llave: "), "{e}");
        assert_eq!(c.quedan(), ["llave/dentro.txt"]);
    }
}
