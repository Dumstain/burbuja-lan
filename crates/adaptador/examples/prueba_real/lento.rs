//! El servicio de Windows que instala aparatos, lento como en una PC muy cargada: mira la tarjeta nueva cuando todavía se está configurando, y
//! tarda en ponerse a trabajar. Entonces la quita y la vuelve a poner. En una PC tranquila eso pasa muy de vez en cuando.
use std::{
    hint::spin_loop,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    process::Command,
    ptr::null_mut,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    thread::{self, JoinHandle, sleep},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Devices::DeviceAndDriverInstallation::{
            CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CM_Query_And_Remove_SubTreeW,
            CM_REMOVE_NO_RESTART, CM_SETUP_DEVNODE_READY, CM_Setup_DevNode, CR_SUCCESS,
        },
        Foundation::HANDLE,
        System::Threading::{
            GetCurrentThread, OpenProcess, PROCESS_SUSPEND_RESUME, SetThreadPriority,
            THREAD_PRIORITY_TIME_CRITICAL,
        },
    },
    core::w,
};

const TARJETA: *const u16 = w!("SWD\\Wintun\\{3F0F6F0E-7C1B-4B7A-9D1E-B0BB0B0A5A1A}");

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSuspendProcess(proceso: HANDLE) -> i32;
    fn NtResumeProcess(proceso: HANDLE) -> i32;
}

/// El proceso del servicio, que solo vive unos minutos después de instalar algo.
fn servicio() -> OwnedHandle {
    let sc = |orden| {
        let r = Command::new("sc").args([orden, "DeviceInstall"]).output();
        String::from_utf8_lossy(&r.unwrap().stdout).into_owned()
    };
    sc("start"); // si ya corría no pasa nada
    let dice = sc("queryex");
    let pid = dice.split("PID").nth(1).unwrap().split_whitespace().nth(1);
    // SAFETY: si no se pudo abrir, no se usa.
    unsafe {
        let h = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid.unwrap().parse().unwrap());
        assert!(!h.is_null(), "{}", std::io::Error::last_os_error());
        OwnedHandle::from_raw_handle(h)
    }
}
/// Cuántas veces ha instalado Windows la tarjeta, según su propio diario.
pub fn instalaciones() -> usize {
    let diario = std::fs::read(r"C:\Windows\INF\setupapi.dev.log").unwrap_or_default();
    String::from_utf8_lossy(&diario)
        .matches(r"(Hardware initiated) - SWD\Wintun\{3F0F6F0E")
        .count()
}
/// Espera a que Windows ya conozca la tarjeta nueva.
fn aparece() -> u32 {
    let (desde, mut cual) = (Instant::now(), 0);
    // SAFETY: texto terminado en cero y salida válida.
    while unsafe { CM_Locate_DevNodeW(&mut cual, TARJETA, CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS
        && desde.elapsed() < Duration::from_secs(10)
    {
        spin_loop();
    }
    cual
}
fn girar(rato: Duration) {
    let desde = Instant::now();
    while desde.elapsed() < rato {
        spin_loop();
    }
}

/// Lo para desde ahora y hasta que haya otra tarjeta. Al terminar el hilo, el servicio ya está como siempre.
pub fn frenar() -> JoinHandle<()> {
    static VUELTA: AtomicU64 = AtomicU64::new(0);
    // La tarjeta pasa unos 2 ms «por reinstalar». Cuándo, depende de la máquina: cada vez se prueba un momento distinto.
    let espera = Duration::from_micros(2500 + 500 * (VUELTA.fetch_add(1, Relaxed) % 4));
    let servicio = servicio();
    // SAFETY: el proceso sigue abierto mientras viva `servicio`.
    unsafe { NtSuspendProcess(servicio.as_raw_handle()) };
    thread::spawn(move || {
        // SAFETY: un proceso abierto.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            aparece();
            girar(espera);
            NtResumeProcess(servicio.as_raw_handle());
            girar(Duration::from_millis(3));
            NtSuspendProcess(servicio.as_raw_handle());
            sleep(Duration::from_millis(150));
            NtResumeProcess(servicio.as_raw_handle());
        }
    })
}

/// Un rato después de que aparece, la quita y la devuelve enseguida, con los mismos pasos que Windows cuando la reinstala. `false`: en ese
/// momento no se dejó.
pub fn quitar(cuando: Duration) -> JoinHandle<bool> {
    thread::spawn(move || {
        let cual = aparece();
        girar(cuando);
        // SAFETY: el aparato que acaba de encontrar Windows; por qué se negó no se pide.
        unsafe {
            let nada = null_mut();
            let r = CM_Query_And_Remove_SubTreeW(cual, nada, null_mut(), 0, CM_REMOVE_NO_RESTART);
            sleep(Duration::from_millis(30));
            CM_Setup_DevNode(cual, CM_SETUP_DEVNODE_READY) == CR_SUCCESS && r == CR_SUCCESS
        }
    })
}
