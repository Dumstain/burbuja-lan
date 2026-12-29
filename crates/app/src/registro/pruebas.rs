//! Instalar, actualizar y quitar en carpetas y un registro de mentira.
use super::*;
use std::time::{Duration, Instant};
use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
use windows_sys::Win32::System::Registry::{
    KEY_ALL_ACCESS, RRF_RT_REG_DWORD, RegCloseKey, RegLoadAppKeyW,
};

/// Una carpeta y un registro de mentira. El registro es un archivo suelto que solo ve este proceso: nada de esto toca
/// el de la persona.
struct DeMentira {
    l: Lugares,
    base: PathBuf,
}
impl DeMentira {
    fn nueva(nombre: &str) -> Self {
        let base = crate::sistema::carpeta_de_prueba(nombre);
        let archivo = ancho(base.join("registro.dat"));
        let mut raiz: HKEY = null_mut();
        // SAFETY: la ruta termina en cero y `raiz` es propia; se cierra en `drop`.
        let r = unsafe { RegLoadAppKeyW(archivo.as_ptr(), &mut raiz, KEY_ALL_ACCESS, 0, 0) };
        assert_eq!(r, ERROR_SUCCESS);
        DeMentira {
            l: Lugares::en(raiz, &base.join(r"Inés\Local"), &base.join(r"Inés\Movil")),
            base,
        }
    }
}
impl Drop for DeMentira {
    fn drop(&mut self) {
        // SAFETY: la abrió `nueva` y nadie más la usa.
        unsafe { RegCloseKey(self.l.raiz) };
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn dice(texto: &str) -> Valor {
    Valor::Texto(texto.into())
}

#[test]
fn la_orden_protege_el_enlace() {
    let v = valores(Path::new(r"C:\Mis juegos\Burbuja-LAN.exe"));
    assert!(v.iter().all(|(clave, ..)| clave.starts_with(CLASE)));
    assert_eq!(
        v.last().unwrap().2,
        dice(r#""C:\Mis juegos\Burbuja-LAN.exe" --abrir "%1""#)
    );
    assert!(
        v.iter()
            .any(|(_, n, t)| *n == "URL Protocol" && *t == dice(""))
    );
}

#[test]
fn instalar_actualizar_y_quitar_no_dejan_rastro() {
    let m = DeMentira::nueva("instalar");
    let bajado = m.base.join("Burbuja-LAN (1).exe");
    std::fs::write(&bajado, b"primera").unwrap();
    assert!(!m.l.instalada());
    m.l.instalar(&bajado).unwrap();
    assert!(m.l.instalada() && m.l.menu.is_file());
    assert_eq!(std::fs::read(m.l.programa()).unwrap(), b"primera");
    let abre = m.l.orden_actual().unwrap();
    let fin = format!(r#"\{}.exe" --abrir "%1""#, comun::NOMBRE);
    assert!(abre.ends_with(&fin), "{abre}");

    std::fs::write(&bajado, b"segunda").unwrap();
    m.l.instalar(&bajado).unwrap();
    assert_eq!(std::fs::read(m.l.programa()).unwrap(), b"segunda");
    assert_eq!(std::fs::read_dir(&m.l.carpeta).unwrap().count(), 1);
    // Instalarse desde la propia copia instalada no la rompe.
    m.l.instalar(&m.l.programa()).unwrap();
    assert_eq!(std::fs::read(m.l.programa()).unwrap(), b"segunda");

    assert_eq!(m.l.quitar(&bajado).unwrap(), None);
    assert!(!m.l.menu.exists() && !m.l.carpeta.exists());
    assert_eq!(m.l.orden_actual(), None);
    assert!(bajado.exists(), "borró el archivo que bajó la persona");
    // Quitar lo que ya no está no es un error.
    m.l.quitar(&bajado).unwrap();
}

impl DeMentira {
    fn numero(&self, clave: &str, nombre: &str) -> u32 {
        let (clave, nombre, mut n, mut bytes) = (ancho(clave), ancho(nombre), 0u32, 4);
        // SAFETY: cadenas terminadas en cero, y `n` mide los 4 bytes que se dicen.
        let r = unsafe {
            RegGetValueW(
                self.l.raiz,
                clave.as_ptr(),
                nombre.as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&raw mut n).cast(),
                &mut bytes,
            )
        };
        assert_eq!(r, ERROR_SUCCESS);
        n
    }
}

const INSTALADAS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

#[test]
fn sale_en_aplicaciones_instaladas_y_se_va_al_quitar() {
    let m = DeMentira::nueva("aplicaciones");
    let suya = format!(r"{INSTALADAS}\{}", comun::NOMBRE);
    let bajado = m.base.join("Burbuja-LAN.exe");
    std::fs::write(&bajado, vec![0; 2049]).unwrap();
    m.l.instalar(&bajado).unwrap();
    let (carpeta, programa) = (m.l.carpeta.display(), m.l.programa());
    for (nombre, espera) in [
        ("DisplayName", comun::NOMBRE.to_owned()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").into()),
        ("DisplayIcon", programa.display().to_string()),
        ("InstallLocation", carpeta.to_string()),
        ("Publisher", "Dumstain".into()),
        (
            "URLInfoAbout",
            "https://github.com/Dumstain/burbuja-lan".into(),
        ),
        (
            "UninstallString",
            format!("\"{}\" --quitar", programa.display()),
        ),
    ] {
        assert_eq!(m.l.texto(&suya, nombre), Some(espera), "{nombre}");
    }
    for (nombre, espera) in [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", 3)] {
        assert_eq!(m.numero(&suya, nombre), espera, "{nombre}");
    }
    // Al cambiar la copia por otra dice la versión de la nueva. wintun.dll es la 0.14.1.
    let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../adaptador/recursos/wintun.dll");
    m.l.instalar(&dll).unwrap();
    let version = m.l.texto(&suya, "DisplayVersion");
    assert_eq!(version.as_deref(), Some("0.14.1"));
    // Con el programa abierto se va igual, aunque el archivo se borre después.
    assert!(m.l.quitar(&programa).unwrap().is_some());
    assert_eq!(m.l.texto(&suya, "DisplayName"), None);

    // Una con nuestro nombre que habla de otra carpeta no es nuestra.
    m.l.instalar(&bajado).unwrap();
    m.l.escribir(&suya, "InstallLocation", &dice(r"D:\Otra"))
        .unwrap();
    m.l.quitar(&bajado).unwrap();
    let nombre = m.l.texto(&suya, "DisplayName");
    assert_eq!(nombre.as_deref(), Some(comun::NOMBRE));
}

/// Existen otros programas llamados «Burbuja»: ni instalar ni quitar, ni borrar el perfil, tocan lo suyo.
#[test]
fn lo_de_otro_programa_llamado_burbuja_no_se_toca() {
    let m = DeMentira::nueva("otra-burbuja");
    let en = |r: &str| m.base.join("Inés").join(r);
    let archivos = [
        en(r"Local\Programs\Burbuja\Burbuja.exe"),
        en(r"Local\Programs\Burbuja\burbuja.viejo"),
        en(r"Movil\Burbuja\perfil.json"),
        en(r"Movil\Microsoft\Windows\Start Menu\Programs\Burbuja.lnk"),
    ];
    for a in &archivos {
        std::fs::create_dir_all(a.parent().unwrap()).unwrap();
        std::fs::write(a, "suyo").unwrap();
    }
    let suya = format!(r"{INSTALADAS}\Burbuja");
    let carpeta = en(r"Local\Programs\Burbuja").display().to_string();
    m.l.escribir(&suya, "InstallLocation", &dice(&carpeta))
        .unwrap();

    let bajado = m.base.join("Burbuja-LAN.exe");
    std::fs::write(&bajado, "x").unwrap();
    for corriendo in [&bajado, &m.l.programa()] {
        m.l.instalar(&bajado).unwrap();
        if m.l.quitar(corriendo).unwrap().is_some() {
            borrar_al_terminar(&m.l.carpeta, &[]).unwrap();
        }
        se_va(&m.l.carpeta);
    }
    #[cfg(feature = "completa")]
    {
        let mio = en("Movil").join(NOMBRE).join("perfil.json");
        std::fs::create_dir_all(mio.parent().unwrap()).unwrap();
        std::fs::write(&mio, "mío").unwrap();
        crate::perfil::borrar(mio.parent().unwrap()).unwrap();
        assert!(!mio.exists());
    }
    for a in &archivos {
        assert_eq!(std::fs::read(a).unwrap(), b"suyo", "{}", a.display());
    }
    assert_eq!(m.l.texto(&suya, "InstallLocation"), Some(carpeta));
}

#[test]
fn se_ofrece_cambiar_solo_por_una_mas_nueva() {
    // wintun.dll es la 0.14.1: sirve de programa instalado con versión conocida.
    let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../adaptador/recursos/wintun.dll");
    assert_eq!(version_de(&dll), Some([0, 14, 1, 0]));
    let m = DeMentira::nueva("version");
    assert_eq!(m.l.copia([0, 1, 0, 0]), Copia::Falta);
    m.l.instalar(&dll).unwrap();
    for (mia, sale) in [
        ([0, 14, 1, 0], Copia::AlDia),
        ([0, 14, 2, 0], Copia::Vieja),
        ([1, 0, 0, 0], Copia::Vieja),
        ([0, 2, 9, 0], Copia::AlDia),
    ] {
        assert_eq!(m.l.copia(mia), sale, "{mia:?}");
    }
    // Los enlaces los tomó otra copia: se ofrece recuperarlos, pero no con una más vieja.
    let otra = orden(Path::new(r"C:\otra\Burbuja-LAN.exe"));
    m.l.escribir(&format!(r"{CLASE}\shell\open\command"), "", &dice(&otra))
        .unwrap();
    assert_eq!(m.l.copia([0, 14, 1, 0]), Copia::Falta);
    assert_eq!(m.l.copia([0, 1, 0, 0]), Copia::AlDia);
    // Un programa que no dice su versión, o ninguno.
    let mudo = m.base.join("mudo.exe");
    std::fs::write(&mudo, b"nada").unwrap();
    assert_eq!(version_de(&mudo), None);
    assert_eq!(version_de(&m.base.join("no está.exe")), None);
}

#[test]
fn una_vieja_pasa_solo_a_la_instalada_y_si_es_mas_nueva() {
    // wintun.dll es la 0.14.1. Dice su versión, pero no se puede abrir.
    let dll = Path::new(env!("CARGO_MANIFEST_DIR")).join("../adaptador/recursos/wintun.dll");
    let m = DeMentira::nueva("mas-nueva");
    let (vieja, instalada) = (m.base.join("Burbuja-LAN.exe"), m.l.programa());
    std::fs::write(&vieja, b"vieja").unwrap();
    assert_eq!(m.l.mas_nueva([0, 1, 0, 0], &vieja), None, "no hay ninguna");
    m.l.instalar(&dll).unwrap();
    for (mia, pasa) in [
        ([0, 1, 3, 0], true),
        ([0, 14, 0, 0], true),
        ([0, 14, 1, 0], false),
        ([0, 15, 0, 0], false),
    ] {
        let a = m.l.mas_nueva(mia, &vieja);
        assert_eq!(a, pasa.then(|| instalada.clone()), "{mia:?}");
    }
    // Ella misma se queda, aunque los números no cuadren.
    assert_eq!(m.l.mas_nueva([0, 1, 0, 0], &instalada), None);
    // Si no abre, la vieja sigue como si no estuviera.
    assert!(!abrir(&instalada, Some("burbuja://sala/x"), || false).unwrap_or(false));
    // Los enlaces los tomó otra copia: ya no es la que Burbuja instaló.
    let otra = orden(Path::new(r"C:\otra\Burbuja-LAN.exe"));
    m.l.escribir(&format!(r"{CLASE}\shell\open\command"), "", &dice(&otra))
        .unwrap();
    assert_eq!(m.l.mas_nueva([0, 1, 0, 0], &vieja), None);
}

/// La que falla enseña su propio aviso, y no termina hasta que la persona lo cierra.
#[test]
fn si_la_instalada_no_abre_la_vieja_sigue_aunque_tarde_en_saberse() {
    let carpeta = crate::sistema::carpeta_de_prueba("falla-tarde");
    let (programa, termino) = (carpeta.join("falla.cmd"), carpeta.join("termino"));
    let tarda = "@ping -n 4 127.0.0.1 >nul\r\n@type nul >\"%~dp0termino\"\r\n@exit /b 1\r\n";
    std::fs::write(&programa, tarda).unwrap();
    assert!(!abrir(&programa, None, || false).unwrap());
    // A la que abre no se le espera más.
    std::fs::remove_file(&termino).unwrap();
    assert!(abrir(&programa, None, || true).unwrap());
    assert!(!termino.exists());
}

/// Al pasar a la nueva, la anterior tarda en soltar su programa: lo que no se pudo borrar entonces se borra después.
#[test]
fn la_copia_anterior_se_borra_cuando_ya_nadie_la_usa() {
    use std::os::windows::fs::OpenOptionsExt;
    let m = DeMentira::nueva("anterior");
    let bajado = m.base.join("b.exe");
    std::fs::write(&bajado, b"x").unwrap();
    m.l.instalar(&bajado).unwrap();
    let viejo = m.l.carpeta.join(VIEJO);
    std::fs::write(&viejo, b"anterior").unwrap();
    let abierto = std::fs::File::options()
        .read(true)
        .share_mode(1)
        .open(&viejo)
        .unwrap();
    m.l.limpiar();
    assert!(viejo.exists());
    drop(abierto);
    m.l.limpiar();
    assert!(!viejo.exists() && m.l.instalada());
}

#[test]
fn quitar_respeta_los_enlaces_de_otra_copia_y_lo_ajeno() {
    let m = DeMentira::nueva("ajeno");
    let bajado = m.base.join("b.exe");
    std::fs::write(&bajado, b"x").unwrap();
    m.l.instalar(&bajado).unwrap();
    let otra = orden(Path::new(r"C:\otra\Burbuja-LAN.exe"));
    m.l.escribir(&format!(r"{CLASE}\shell\open\command"), "", &dice(&otra))
        .unwrap();
    std::fs::write(m.l.carpeta.join("mis notas.txt"), "a").unwrap();
    m.l.quitar(&bajado).unwrap();
    assert_eq!(m.l.orden_actual(), Some(otra));
    assert!(m.l.carpeta.join("mis notas.txt").exists());
    assert!(!m.l.programa().exists());
}

/// El programa sigue abierto cuando se pide quitar: se borra en cuanto termina.
#[test]
fn la_copia_instalada_se_borra_al_terminar() {
    use std::os::windows::fs::OpenOptionsExt;
    let m = DeMentira::nueva("al terminar");
    let bajado = m.base.join("b.exe");
    std::fs::write(&bajado, b"x").unwrap();
    m.l.instalar(&bajado).unwrap();
    let programa = m.l.programa();
    let queda = m.l.quitar(&programa).unwrap();
    assert_eq!(queda.as_ref(), Some(&m.l.carpeta));
    // Como un programa abierto: nadie lo puede borrar.
    let abierto = std::fs::File::options()
        .read(true)
        .share_mode(1)
        .open(&programa)
        .unwrap();
    borrar_al_terminar(&m.l.carpeta, &[]).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(programa.exists());
    // Y con la carpeta todavía ocupada, como la deja un antivirus que la mira.
    let ocupada = std::fs::File::options()
        .read(true)
        .share_mode(3)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(&m.l.carpeta)
        .unwrap();
    drop(abierto);
    se_va(&programa);
    std::thread::sleep(Duration::from_millis(2500));
    assert!(m.l.carpeta.exists());
    drop(ocupada);
    se_va(&m.l.carpeta);
}

/// Lo que se bajó para actualizar vive dos carpetas adentro de los datos.
#[test]
fn las_carpetas_que_quedan_vacias_tambien_se_van() {
    let m = DeMentira::nueva("vacias");
    let datos = m.base.join("datos de Inés");
    let nuevas = datos.join("version-nueva");
    let suya = nuevas.join("9.9.9");
    for conserva in [true, false] {
        std::fs::create_dir_all(&suya).unwrap();
        std::fs::write(suya.join(programa()), "x").unwrap();
        let perfil = datos.join("perfil.json");
        std::fs::write(&perfil, "mío").unwrap();
        if !conserva {
            std::fs::remove_file(&perfil).unwrap();
        }
        borrar_al_terminar(&suya, &[&nuevas, &datos]).unwrap();
        se_va(if conserva { &nuevas } else { &datos });
        // Con algo de la persona adentro, se queda.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(perfil.exists(), conserva);
    }
}

/// Espera lo que aguanta la terminal con cada cosa: treinta intentos, uno por segundo.
fn se_va(que: &Path) {
    let limite = Instant::now() + Duration::from_secs(30);
    while que.exists() {
        assert!(Instant::now() < limite, "no se borró {}", que.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Quitar y volver a instalar enseguida: lo que sigue intentando borrar no se lleva lo nuevo.
#[test]
fn lo_que_se_instala_despues_de_quitar_no_se_borra() {
    let m = DeMentira::nueva("borrar-e-instalar");
    std::fs::create_dir_all(&m.l.carpeta).unwrap();
    let programa = m.l.programa();
    std::fs::write(&programa, "viejo").unwrap();
    let ajeno = m.l.carpeta.join("ajeno.txt");
    std::fs::write(&ajeno, "").unwrap();
    borrar_al_terminar(&m.l.carpeta, &[]).unwrap();
    se_va(&programa);
    std::thread::sleep(Duration::from_millis(500));
    std::fs::write(&programa, "nuevo").unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    assert!(programa.exists());
    // Ya vacía, la carpeta se va sola y la terminal termina.
    std::fs::remove_file(&programa).unwrap();
    std::fs::remove_file(&ajeno).unwrap();
    se_va(&m.l.carpeta);
}
