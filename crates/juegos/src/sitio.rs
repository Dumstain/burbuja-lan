//! Si el programa de un juego sigue en su sitio, y cómo se dice dónde está.
use crate::{Juego, mano::en_la_red, nombre};
use std::{io::ErrorKind, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sitio {
    Esta,
    /// Su disco sí está, y el archivo no.
    YaNo,
    /// Falta el disco entero, es una carpeta de red o el sistema no deja mirar: puede volver.
    NoSeSabe,
}

/// Con un disco dormido o una carpeta de red puede tardar medio minuto.
pub fn sitio(programa: &Path) -> Sitio {
    #[cfg(windows)]
    crate::windows::sin_ventana_de_unidad_vacia();
    if programa.is_file() {
        return Sitio::Esta;
    }
    // Primero el disco y otra vez el archivo: si volvió mientras se miraba, ya se ve.
    let con_disco = !en_la_red(programa) && disco_puesto(programa);
    match programa.metadata() {
        Ok(m) if m.is_file() => Sitio::Esta,
        Err(e) if con_disco && e.kind() == ErrorKind::NotFound => Sitio::YaNo,
        _ => Sitio::NoSeSabe,
    }
}

/// Si donde estaba es un disco de esta PC, y está puesto. Lo dice la carpeta más honda que queda; si es un enlace que ya no lleva a
/// nada, lo que falta es el disco al que llevaba.
fn disco_puesto(programa: &Path) -> bool {
    let queda = programa
        .ancestors()
        .find(|c| c.symlink_metadata().is_ok())
        .and_then(|c| c.canonicalize().ok());
    queda.is_some_and(|real| de_esta_pc(programa, &real))
}

#[cfg(windows)]
fn de_esta_pc(_: &Path, real: &Path) -> bool {
    en_su_unidad(real, crate::windows::es_fija)
}

/// Lo que queda de su ruta es de su mismo disco. Si solo queda la letra y no es fija, la pudo tomar otra memoria.
#[cfg(windows)]
fn en_su_unidad(real: &Path, es_fija: impl Fn(u8) -> bool) -> bool {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(p)) = real.components().next() else {
        return false;
    };
    // Una unidad de red con letra se vuelve `\\?\UNC\…`.
    let Prefix::VerbatimDisk(letra) = p.kind() else {
        return false;
    };
    real.parent().is_some() || es_fija(letra)
}

#[cfg(unix)]
fn de_esta_pc(programa: &Path, real: &Path) -> bool {
    let leer = |tabla| std::fs::read_to_string(tabla).unwrap_or_default();
    montado(
        programa,
        real,
        &leer("/proc/self/mounts"),
        &leer("/etc/fstab"),
    )
}

/// En Linux, al quitar un disco queda su carpeta vacía, o la de más arriba, que son del disco del sistema. `puestos` son los montajes de
/// ahora; `de_siempre`, los que debería haber.
#[cfg(any(unix, test))]
fn montado(programa: &Path, real: &Path, puestos: &str, de_siempre: &str) -> bool {
    let puestos: Vec<_> = montajes(puestos).collect();
    let suyo = puestos.iter().filter(|(punto, _)| real.starts_with(punto));
    let Some((punto, tipo)) = suyo.max_by_key(|(punto, _)| punto.components().count()) else {
        return false;
    };
    let de_red = ["nfs", "nfs4", "cifs", "smb3", "smbfs", "afs", "ceph"].contains(tipo)
        || tipo.starts_with("fuse.");
    let donde_van = ["/media", "/run/media", "/mnt"]
        .iter()
        .find(|d| programa.starts_with(d));
    let falta_uno = montajes(de_siempre)
        .any(|(p, _)| programa.starts_with(&p) && !puestos.iter().any(|(q, _)| *q == p));
    !de_red && !falta_uno && donde_van.is_none_or(|d| punto.starts_with(d))
}

/// Cada punto de montaje y su tipo. Un espacio va escrito `\040`.
#[cfg(any(unix, test))]
fn montajes(tabla: &str) -> impl Iterator<Item = (std::path::PathBuf, &str)> {
    let renglones = tabla.lines().filter(|l| !l.starts_with('#'));
    renglones.filter_map(|l| {
        let mut partes = l.split_whitespace().skip(1);
        let punto = partes.next()?.replace(r"\040", " ");
        Some((punto.into(), partes.next()?))
    })
}

impl Juego {
    /// Las dos últimas carpetas de su programa, de afuera hacia adentro. Se enseñan, así que ninguna es la de la persona ni lleva su
    /// nombre: ahí se corta.
    pub fn ultimas_carpetas(&self) -> Vec<String> {
        let casa = std::env::home_dir();
        let persona = casa.as_deref().and_then(Path::file_name);
        let es_suya = |c: &Path| {
            let encima = c.parent().and_then(Path::file_name);
            encima.is_some_and(|e| e == "home" || e.eq_ignore_ascii_case("users"))
                || c.file_name()
                    .zip(persona)
                    .is_some_and(|(n, p)| n.eq_ignore_ascii_case(p))
        };
        let programa = self.programa.as_deref().unwrap_or(Path::new(""));
        let mut nombres: Vec<String> = programa
            .ancestors()
            .skip(1)
            .take_while(|c| !es_suya(c))
            .filter_map(|c| nombre::limpio(&c.file_name()?.to_string_lossy()))
            .take(2)
            .collect();
        nombres.reverse();
        nombres
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Abrir, Origen, apoyo::Carpeta};
    use std::path::PathBuf;

    #[test]
    fn se_sabe_si_se_movio_y_no_si_falta_el_disco() {
        let c = Carpeta::nueva("sitio");
        let programa = c.escribir("Emuladores/Dolphin/Dolphin.exe", b"x");
        assert_eq!(sitio(&programa), Sitio::Esta);
        std::fs::remove_file(&programa).unwrap();
        assert_eq!(sitio(&programa), Sitio::YaNo);
        // Con todo y sus carpetas, hasta la de más afuera.
        std::fs::remove_dir_all(c.ruta.join("Emuladores")).unwrap();
        assert_eq!(sitio(&programa), Sitio::YaNo);
        let raiz = c.ruta.ancestors().last().unwrap();
        let de_hasta_afuera = raiz.join("burbuja no esta").join("Dolphin.exe");
        assert_eq!(sitio(&de_hasta_afuera), Sitio::YaNo);
        assert_eq!(sitio(&sin_disco()), Sitio::NoSeSabe);
        // Escrita como las de red, que empiezan igual.
        #[cfg(windows)]
        assert_eq!(
            sitio(Path::new(&format!(r"\\?\{}", programa.display()))),
            Sitio::NoSeSabe
        );
        assert_eq!(sitio(Path::new("")), Sitio::NoSeSabe);
    }

    /// Un programa en un disco que no está puesto.
    fn sin_disco() -> PathBuf {
        if !cfg!(windows) {
            return "/media/burbuja-no-esta/juegos/Dolphin".into();
        }
        let libre = ('D'..='Z')
            .rev()
            .find(|l| !Path::new(&format!(r"{l}:\")).exists());
        format!(r"{}:\juegos\Dolphin.exe", libre.expect("una letra libre")).into()
    }

    /// Se quitó una memoria y otra tomó su letra: de las carpetas de la primera no queda ninguna.
    #[cfg(windows)]
    #[test]
    fn otra_memoria_con_la_misma_letra() {
        for (queda, es_fija, es_la_suya) in [
            (r"\\?\E:\", false, false),
            (r"\\?\E:\Juegos", false, true),
            (r"\\?\E:\", true, true),
            (r"\\?\UNC\casa\juegos", true, false),
        ] {
            let dice = en_su_unidad(Path::new(queda), |letra| letra == b'E' && es_fija);
            assert_eq!(dice, es_la_suya, "{queda}, fija: {es_fija}");
        }
    }

    /// Una carpeta que en realidad es un enlace a otro disco: sin él, el enlace sigue ahí.
    #[cfg(unix)]
    #[test]
    fn un_enlace_a_un_disco_que_no_esta() {
        let c = Carpeta::nueva("sitio-enlace");
        let enlace = c.ruta.join("Juegos");
        std::os::unix::fs::symlink("/media/burbuja-no-esta", &enlace).unwrap();
        assert_eq!(sitio(&enlace.join("Dolphin")), Sitio::NoSeSabe);
    }

    #[test]
    fn los_discos_de_linux() {
        let puestos = "/dev/a / ext4 rw 0 0\n\
            tmpfs /run tmpfs rw 0 0\n\
            /dev/b /run/media/ana/Mis\\040Juegos fuseblk rw 0 0\n\
            casa:/juegos /home/ana/red nfs4 rw 0 0\n\
            ana@casa: /home/ana/lejos fuse.sshfs rw 0 0\n";
        let siempre = "# /etc/fstab: los discos\nUUID=1 / ext4 defaults 0 1\n\
            UUID=2 /home/ana/disco ext4 nofail 0 2\nUUID=3 none swap sw 0 0\n";
        for (programa, real, esta) in [
            ("/home/ana/juegos/x", "/home/ana/juegos", true),
            (
                "/run/media/ana/Mis Juegos/x",
                "/run/media/ana/Mis Juegos",
                true,
            ),
            // Quitados: queda la carpeta de más arriba, o la suya, vacía.
            ("/run/media/ana/Otro/x", "/run/media/ana", false),
            ("/mnt/x", "/mnt", false),
            ("/home/ana/disco/x", "/home/ana/disco", false),
            ("/home/ana/red/x", "/home/ana/red", false),
            ("/home/ana/lejos/x", "/home/ana/lejos", false),
        ] {
            let dice = montado(Path::new(programa), Path::new(real), puestos, siempre);
            assert_eq!(dice, esta, "{programa}");
        }
        let ya_puesto = format!("{puestos}/dev/c /home/ana/disco ext4 rw 0 0\n");
        let x = Path::new("/home/ana/disco/x");
        assert!(montado(
            x,
            Path::new("/home/ana/disco"),
            &ya_puesto,
            siempre
        ));
        assert!(!montado(x, x, "", ""), "no se pudo leer nada");
    }

    #[test]
    fn se_ensenan_dos_carpetas_y_nunca_el_nombre_de_la_persona() {
        let de = |ruta: PathBuf| {
            let juego = Juego {
                id: "mano:1".into(),
                nombre: "Dolphin".into(),
                origen: Origen::Mano,
                abrir: Abrir::Enlace(String::new()),
                carpeta: None,
                programa: Some(ruta),
                steam: None,
                portada: None,
                icono: None,
            };
            juego.ultimas_carpetas()
        };
        let raiz = PathBuf::from(if cfg!(windows) { r"D:\" } else { "/" });
        let ruta = |r: &str| r.split('/').fold(raiz.clone(), |r, p| r.join(p));
        assert_eq!(
            de(ruta("a/Emuladores/Dolphin/Dolphin.exe")),
            ["Emuladores", "Dolphin"]
        );
        assert_eq!(de(ruta("Dolphin/Dolphin.exe")), ["Dolphin"]);
        assert_eq!(de(ruta("Users/Ana/Juegos/x.exe")), ["Juegos"]);
        assert_eq!(de(ruta("home/ana/x")), [""; 0]);
        let casa = std::env::home_dir().unwrap();
        assert_eq!(de(casa.join("Juegos").join("x.exe")), ["Juegos"]);
        // En otro disco, con una carpeta que se llama como la persona.
        let persona = casa.file_name().unwrap().to_string_lossy().to_uppercase();
        assert_eq!(de(ruta(&format!("{persona}/Juegos/x.exe"))), ["Juegos"]);
    }
}
