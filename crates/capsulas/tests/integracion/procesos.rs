//! Nadie queda vivo: ni el encerrado cuando muere Burbuja, ni el programa de la persona con sus hijos.
use crate::apoyo::{Carpeta, EJECUTABLE, PLAZO, escribir, libre};
use capsulas::DatosSala;
use comun::api::EstadoServidor;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

/// Los probadores vivos cuyo padre es `pid`. Solo ellos: Windows reparte otra vez los números, y un proceso cualquiera
/// puede tener por padre el número de alguien que murió hace días.
#[cfg(windows)]
pub fn hijos(pid: u32) -> Vec<u32> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };
    let mut v = Vec::new();
    unsafe {
        let foto = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        let mut p = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut hay = Process32FirstW(foto, &mut p);
        while hay != 0 {
            let nombre: Vec<u16> = p
                .szExeFile
                .iter()
                .copied()
                .take_while(|c| *c != 0)
                .collect();
            let probador = EJECUTABLE.ends_with(&String::from_utf16_lossy(&nombre));
            if p.th32ParentProcessID == pid && probador && vive(p.th32ProcessID) {
                v.push(p.th32ProcessID);
            }
            hay = Process32NextW(foto, &mut p);
        }
        CloseHandle(foto);
    }
    v
}
/// Windows sigue listando a un muerto mientras alguien (el antivirus, por ejemplo) tenga un manejador suyo.
#[cfg(windows)]
fn vive(pid: u32) -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError, WAIT_OBJECT_0},
        System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    };
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return GetLastError() != ERROR_INVALID_PARAMETER;
        }
        let acabo = WaitForSingleObject(h, 0) == WAIT_OBJECT_0;
        CloseHandle(h);
        !acabo
    }
}
#[cfg(unix)]
pub fn hijos(pid: u32) -> Vec<u32> {
    let de = |p: u32| {
        fs::read_to_string(format!("/proc/{p}/stat"))
            .ok()
            .and_then(|s| {
                s.rsplit_once(')')?
                    .1
                    .split_whitespace()
                    .nth(1)?
                    .parse::<u32>()
                    .ok()
            })
    };
    fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .filter(|p| de(*p) == Some(pid))
        .collect()
}

/// Lo que ha usado del procesador en toda su vida, o `None` si ya no está.
#[cfg(windows)]
pub fn procesador(pid: u32) -> Option<Duration> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    let mut t = [FILETIME::default(); 4];
    let [nacio, murio, nucleo, suyo] = &mut t;
    // SAFETY: el manejador se comprueba y se cierra; lo demás escribe en variables propias.
    let bien = unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        !h.is_null() && {
            let bien = GetProcessTimes(h, nacio, murio, nucleo, suyo) != 0;
            CloseHandle(h);
            bien
        }
    };
    // Van en décimas de microsegundo.
    let suma = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32) + u64::from(t.dwLowDateTime);
    bien.then(|| Duration::from_nanos((suma(&t[2]) + suma(&t[3])) * 100))
}
#[cfg(unix)]
pub fn procesador(pid: u32) -> Option<Duration> {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let campos = s.rsplit_once(')')?.1.split_whitespace().skip(11).take(2);
    let tics: u64 = campos.filter_map(|c| c.parse::<u64>().ok()).sum();
    // SAFETY: solo pregunta un número.
    let por_segundo = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    Some(Duration::from_secs_f64(tics as f64 / por_segundo))
}

/// Espera a que se vayan todos los hijos de `pid`.
fn se_fueron(pid: u32) -> bool {
    let desde = Instant::now();
    while !hijos(pid).is_empty() {
        if desde.elapsed() > PLAZO {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// El probador encendido aparte, como lo usaría quien hace una cápsula: así se le puede buscar a su encerrado. Al soltarlo muere.
pub struct Probador {
    padre: Child,
    oye: mpsc::Receiver<String>,
    _carpeta: Carpeta,
}
impl Probador {
    pub fn nuevo(guion: &str) -> Self {
        let c = capsula_ocupada(guion);
        let mut padre = Command::new(EJECUTABLE)
            .arg(&c.0)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let salida = BufReader::new(padre.stdout.take().unwrap()).lines();
        let (avisa, oye) = mpsc::channel();
        std::thread::spawn(move || {
            for r in salida.map_while(Result::ok) {
                let _ = avisa.send(r);
            }
        });
        Probador {
            padre,
            oye,
            _carpeta: c,
        }
    }
    /// Si antes de ese plazo dice un renglón que empiece así. Los de antes se gastan.
    pub fn dice(&self, que: &str, plazo: Duration) -> bool {
        let hasta = Instant::now() + plazo;
        while let Ok(r) = self
            .oye
            .recv_timeout(hasta.saturating_duration_since(Instant::now()))
        {
            if r.starts_with(que) {
                return true;
            }
        }
        false
    }
    pub fn hijo(&self) -> u32 {
        let [hijo] = hijos(self.padre.id())[..] else {
            panic!("se esperaba un solo hijo")
        };
        hijo
    }
}
impl Drop for Probador {
    fn drop(&mut self) {
        let _ = self.padre.kill();
        let _ = self.padre.wait();
    }
}

fn capsula_ocupada(guion: &str) -> Carpeta {
    let c = Carpeta::nueva();
    escribir(&c.0, guion, libre(), libre(), 32);
    c
}

/// Varias pruebas abren hijos con hijos y los buscan por su padre: juntas se confundirían.
pub static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[test]
fn si_muere_burbuja_muere_el_encerrado() {
    let _turno = TURNO.blocking_lock();
    // Uno tranquilo y uno dando vueltas, que no se enteraría de que le cerraron la entrada.
    for guion in [
        "registro('ya')",
        "registro('ya'); tras(10, () => { while (true) {} });",
    ] {
        let c = capsula_ocupada(guion);
        let mut padre = Command::new(EJECUTABLE)
            .arg(&c.0)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut salida = BufReader::new(padre.stdout.take().unwrap()).lines();
        assert!(salida.any(|r| r.unwrap().starts_with("Listo")));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(hijos(padre.id()).len(), 1, "{guion}");
        padre.kill().unwrap(); // de golpe, sin que alcance a despedirse
        padre.wait().unwrap();
        assert!(se_fueron(padre.id()), "quedó vivo: {:?}", hijos(padre.id()));
    }
}

#[tokio::test]
async fn el_programa_muere_con_la_sala_y_con_sus_hijos() {
    let _turno = TURNO.lock().await;
    // El «servidor de la persona» es el propio probador, que a su vez abre un hijo.
    let c = capsula_ocupada("registro('ya')");
    let programa = Path::new(EJECUTABLE);
    let nombre = programa.file_name().unwrap().to_str().unwrap();
    let ficha = Carpeta::nueva();
    let escribir_ficha = |argumento: &str, listo: &str| {
        let toml = format!(
            "formato = 1\nid = \"prog\"\nnombre = \"P\"\nautor = \"A\"\nversion = \"1\"\nlicencia = \"MIT\"\nclase = \"programa\"\n[resumen]\nes = \"x\"\n[programa]\nnombre = {{ es = \"S\" }}\nbusca = [\"{nombre}\"]\nargumentos = ['{argumento}']\n{listo}"
        );
        fs::write(ficha.0.join("capsula.toml"), toml).unwrap();
        capsulas::leer(&ficha.0).unwrap()
    };
    let sala = DatosSala {
        soy_anfitrion: true,
        anfitrion: "Ana".into(),
        ip_anfitrion: crate::apoyo::YO,
        mi_nombre: "Ana".into(),
        mi_ip: crate::apoyo::YO,
    };

    let p = escribir_ficha(c.0.to_str().unwrap(), "listo = \"Listo\"");
    let orden = capsulas::preparar(&p, programa, &sala).unwrap();
    let mut marcha = orden.encender().await.unwrap();
    assert_eq!(marcha.estado(), EstadoServidor::Encendiendo);
    assert_eq!(
        tokio::time::timeout(PLAZO, marcha.cambio()).await.unwrap(),
        EstadoServidor::Listo,
        "{:?}",
        marcha.registro()
    );
    let suyo = hijos(std::process::id())
        .into_iter()
        .find(|h| !hijos(*h).is_empty())
        .expect("el programa y su hijo");
    marcha.apagar().await;
    assert!(!hijos(std::process::id()).contains(&suyo));
    assert!(se_fueron(suyo), "el nieto quedó vivo");

    // Uno que se cierra solo: no se queda diciendo que funciona, y se alcanza a leer por qué.
    let p = escribir_ficha("no-existe", "");
    let mut marcha = capsulas::preparar(&p, programa, &sala)
        .unwrap()
        .encender()
        .await
        .unwrap();
    assert_eq!(marcha.cambio().await, EstadoServidor::Cayo);
    let dijo = marcha.registro();
    assert!(
        matches!(&dijo[..], [porque, codigo] if porque.contains("no existe") && codigo.contains("código 1")),
        "{dijo:?}"
    );
}

/// Dos dudas que solo Linux contesta. Una: si las puertas del encerrado (`/proc/<pid>/fd`) se pueden mirar; si no, el
/// escudo tomaría por ajeno a un proceso de la persona. Otra: si el filtro cubre a todos sus hilos, también al del guion.
#[cfg(target_os = "linux")]
#[test]
fn el_encerrado_se_deja_mirar_y_no_tiene_red() {
    let _turno = TURNO.blocking_lock();
    let c = capsula_ocupada("registro('ya')");
    let mut padre = Command::new(EJECUTABLE)
        .arg(&c.0)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut salida = BufReader::new(padre.stdout.take().unwrap()).lines();
    assert!(salida.any(|r| r.unwrap().starts_with("Listo")));
    let [encerrado] = hijos(padre.id())[..] else {
        panic!("se esperaba un solo hijo: {:?}", hijos(padre.id()))
    };
    let suya = Path::new("/proc").join(encerrado.to_string());
    let mirar = || -> std::io::Result<_> {
        let puertas = fs::read_dir(suya.join("fd"))?
            .map(|e| Ok(fs::read_link(e?.path())?.to_string_lossy().into_owned()))
            .collect::<std::io::Result<Vec<_>>>()?;
        let hilos = fs::read_dir(suya.join("task"))?
            .map(|e| fs::read_to_string(e?.path().join("status")))
            .collect::<std::io::Result<Vec<_>>>()?;
        Ok((fs::read_link(suya.join("exe"))?, puertas, hilos))
    };
    let visto = mirar();
    padre.kill().unwrap();
    padre.wait().unwrap();
    let (exe, puertas, hilos) = visto.expect("el núcleo no deja mirar al encerrado");
    assert_eq!(exe, fs::canonicalize(EJECUTABLE).unwrap());
    assert!(puertas.len() >= 2, "{puertas:?}");
    // Los puertos son de Burbuja: el encerrado no hereda ninguno.
    assert!(
        !puertas.iter().any(|p| p.starts_with("socket:")),
        "{puertas:?}"
    );
    assert!(hilos.len() >= 2, "el de la entrada y el del guion");
    for h in hilos {
        let tiene = |que: &str| h.lines().any(|l| l.split_whitespace().eq(que.split(' ')));
        assert!(tiene("NoNewPrivs: 1") && tiene("Seccomp: 2"), "{h}");
    }
}
