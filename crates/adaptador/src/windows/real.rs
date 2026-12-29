//! La tarjeta de verdad: junta Wintun, IP Helper, el firewall y la captura de avisos. Solo aquí hacen falta permisos.
use super::{
    ayudante::Aparato,
    caminos::DeLaPc,
    captura,
    carpeta::{self, Carpeta},
    cortafuegos::{self, Reglas},
    nucleo::{Codigo, Evento, Permisos, ancho, esperar, sistema},
    red, registro,
    wintun::{Adaptador, Dll, Sesion},
};
use crate::{
    Config, Fallo, MAX_PAQUETE,
    avisos::{Antirrepeticion, reescribir},
    mensaje::{LOTE, poner_paquete},
    otras::{Otras, Puestas, REPASO},
};
use comun::paquete::es_difusion;
use std::{
    net::Ipv4Addr,
    os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{Arc, Mutex, PoisonError, RwLock},
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError};
use windows_sys::Win32::System::{
    LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories},
    Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, CreateMutexExW, GetCurrentProcess, MUTEX_MODIFY_STATE,
        OpenMutexW, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, ReleaseMutex, SetPriorityClass, SetProcessInformation,
    },
};

/// Lo que se espera a que un ayudante anterior termine de limpiar, por si se sale de una sala y se entra a otra.
const RELEVO: Duration = Duration::from_secs(8);
/// Lo que se espera a que Windows devuelva una tarjeta que quitó para reinstalarla. Casi siempre son unas centésimas de segundo.
pub const VOLVER: Duration = Duration::from_secs(10);

/// Lo primero que hace el proceso con permisos.
pub fn al_empezar() {
    let s = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    // SAFETY: ajustes de este proceso, con el tamaño correcto. Si alguno falla, se sigue sin él.
    unsafe {
        // Las que se carguen de aquí en adelante. Las que el ejecutable pide al nacer las cuida `quien::enlazado_seguro`.
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        // Sin ventana y con un juego al frente, Windows lo mandaría al final de la fila.
        SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const s).cast(),
            size_of_val(&s) as u32,
        );
    }
}

/// El candado que comparten los ayudantes de todas las cuentas de esta PC.
fn candado() -> Vec<u16> {
    ancho(format!(r"Global\{}-adaptador", comun::nombre_de_archivo()))
}

/// ¿Hay un ayudante trabajando en esta PC? Lo puede preguntar cualquiera.
pub fn hay_ayudante() -> bool {
    // SAFETY: nombre terminado en cero; si se abre, se cierra al soltarlo.
    unsafe {
        let h = OpenMutexW(MUTEX_MODIFY_STATE, 0, candado().as_ptr());
        if h.is_null() {
            // Lo normal es que exista y no me deje: es solo para administradores.
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        drop(OwnedHandle::from_raw_handle(h));
        true
    }
}

/// Mientras exista, ningún otro ayudante toca el sistema.
struct Unico(OwnedHandle);
impl Unico {
    /// Otro programa podría crear antes un mutex con este nombre. Solo lograría que Burbuja diga que ya hay otra.
    fn tomar() -> Result<Self, Fallo> {
        const ESPERAR: u32 = 0x0010_0000; // SYNCHRONIZE
        let permisos = Permisos::de("D:P(A;;GA;;;BA)(A;;GA;;;SY)")
            .map_err(|e| sistema("armar permisos", e))?;
        // SAFETY: nombre terminado en cero, permisos vivos durante la llamada; se comprueba antes de adueñarse.
        let h = unsafe {
            CreateMutexExW(
                &permisos.atributos(),
                candado().as_ptr(),
                0,
                MUTEX_MODIFY_STATE | ESPERAR,
            )
        };
        if h.is_null() {
            return Err(Fallo::YaHayOtra);
        }
        // SAFETY: recién abierto.
        let u = unsafe { OwnedHandle::from_raw_handle(h) };
        match esperar(&[u.as_handle()], Some(RELEVO)) {
            Some(_) => Ok(Unico(u)),
            None => Err(Fallo::YaHayOtra),
        }
    }
}
impl Drop for Unico {
    fn drop(&mut self) {
        // SAFETY: solo se construye después de tomarlo, y se suelta en el mismo hilo.
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

/// Enciende la tarjeta y le pone su dirección. Si Windows la quita a la mitad para reinstalarla, espera a que vuelva y empieza otra vez.
/// Devuelve también lo que falló sin ser grave.
fn encender(
    tarjeta: &Arc<Adaptador>,
    ip: Ipv4Addr,
    mtu: u16,
    sigue: impl Fn() -> bool,
) -> Result<(Sesion, Option<String>), Fallo> {
    let limite = Instant::now() + VOLVER;
    loop {
        tarjeta.asentar();
        let r = tarjeta.empezar().and_then(|sesion| {
            let sirve = || sesion.recibir(|_| {}).map(drop);
            let nota = red::configurar(tarjeta.luid(), ip, mtu, sirve)?;
            Ok((sesion, nota))
        });
        match r {
            Err(Fallo::Sistema(_)) if sigue() && Instant::now() < limite => {
                sleep(Duration::from_millis(20));
            }
            r => return r,
        }
    }
}

/// El orden de los campos es el orden en que se deshace.
pub struct Real {
    _reglas: Reglas,
    /// `None` mientras se vuelve a encender.
    sesion: RwLock<Option<Sesion>>,
    tarjeta: Arc<Adaptador>,
    _carpeta: Carpeta,
    _unico: Unico,
    ip: Ipv4Addr,
    mtu: u16,
    grupos: RwLock<Vec<Ipv4Addr>>,
    /// La última lista que pidió la app, si todavía no se atiende.
    otras: Mutex<Option<Vec<Ipv4Addr>>>,
    hay_otras: Evento,
    puestas: Puestas,
    repetidos: Mutex<Antirrepeticion>,
    notas: Vec<String>,
}
impl Real {
    pub fn abrir(c: &Config) -> Result<Self, Fallo> {
        let unico = Unico::tomar()?;
        let base = carpeta::archivos_de_programa()?;
        carpeta::limpiar(&base);
        let carpeta = Carpeta::nueva(&base, carpeta::SOLO_ADMINISTRADORES)?;
        let dll = Dll::cargar(&carpeta.dll())?;
        let ip = c.ip;
        let hay_otras = Evento::suelto().map_err(|e| sistema("preparar las esperas", e))?;
        let marca = registro::marcar_controlador();
        let tarjeta = dll.crear_adaptador()?;
        let (sesion, nota) = encender(&tarjeta, ip, c.mtu, || true)?;
        let luid = tarjeta.luid();
        let (reglas, mut notas) = Reglas::poner(luid, ip);
        notas.extend(nota);
        if let Err(e) = marca {
            notas.push(format!(
                "no se pudo apuntar que el controlador es de Burbuja: {e}"
            ));
        }
        if let Err(e) = captura::se_puede(luid) {
            notas.push(format!(
                "no se pueden oír los avisos de otras tarjetas: {e}"
            ));
        }
        Ok(Real {
            _reglas: reglas,
            sesion: RwLock::new(Some(sesion)),
            tarjeta,
            _carpeta: carpeta,
            _unico: unico,
            ip,
            mtu: c.mtu,
            grupos: RwLock::new(c.grupos.clone()),
            otras: Mutex::default(),
            hay_otras,
            puestas: Puestas::default(),
            repetidos: Default::default(),
            notas,
        })
    }
    fn es_nuevo(&self, p: &[u8], via: Ipv4Addr) -> bool {
        self.repetidos
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pasa(p, via, Instant::now())
    }
}

impl Aparato for Real {
    fn leer(&self, fin: &Evento, lote: &mut Vec<u8>) -> Result<(), Fallo> {
        let sesion = self.sesion.read().unwrap_or_else(PoisonError::into_inner);
        let Some(sesion) = &*sesion else {
            return Err(Fallo::Sistema("la tarjeta está apagada".into()));
        };
        let esperas = [fin.asa(), sesion.hay_algo()];
        while !fin.puesto() {
            while lote.len() + MAX_PAQUETE + 3 <= LOTE
                && sesion.recibir(|p| {
                    // IPv6 y lo que no salga con mi dirección no es de la burbuja. `poner_paquete` revisa lo demás.
                    let (Some(de), Some(para)) = (p.get(12..16), p.get(16..20)) else {
                        return;
                    };
                    let todos = es_difusion(Ipv4Addr::new(para[0], para[1], para[2], para[3]));
                    if p[0] >> 4 == 4
                        && de == self.ip.octets()
                        && (!todos || self.es_nuevo(p, self.ip))
                    {
                        poner_paquete(lote, p);
                    }
                })?
            {}
            if !lote.is_empty() || esperar(&esperas, None) == Some(0) {
                break;
            }
        }
        Ok(())
    }
    fn reponer(&self, fin: &Evento) -> Result<(), Fallo> {
        let mut sesion = self.sesion.write().unwrap_or_else(PoisonError::into_inner);
        *sesion = None; // Wintun solo admite una a la vez
        let (nueva, _) = encender(&self.tarjeta, self.ip, self.mtu, || !fin.puesto())?;
        *sesion = Some(nueva);
        // Las rutas se fueron con la tarjeta; las reglas del firewall no.
        self.puestas.olvidar();
        self.hay_otras.poner();
        Ok(())
    }
    fn escribir(&self, paquete: &[u8]) {
        // Mientras se vuelve a encender no se espera.
        if let Ok(Some(sesion)) = self.sesion.try_read().as_deref() {
            sesion.enviar(paquete);
        }
    }
    fn poner_grupos(&self, grupos: Vec<Ipv4Addr>) {
        *self.grupos.write().unwrap_or_else(PoisonError::into_inner) = grupos;
    }
    fn poner_otras(&self, otras: Vec<Ipv4Addr>) {
        *self.otras.lock().unwrap_or_else(PoisonError::into_inner) = Some(otras);
        self.hay_otras.poner();
    }
    fn es_de_otra(&self, ip: Ipv4Addr) -> bool {
        self.puestas.tiene(ip)
    }
    fn cuidar_otras(&self, fin: &Evento, nota: &mut dyn FnMut(String)) {
        let caminos = DeLaPc {
            luid: self.tarjeta.luid(),
        };
        let mut otras = Otras::nuevas(caminos, self.ip, self.puestas.clone());
        loop {
            let tope = otras.hay().then_some(REPASO);
            if esperar(&[fin.asa(), self.hay_otras.asa()], tope) == Some(0) {
                return;
            }
            let nuevas = self
                .otras
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            otras
                .repasar(nuevas, Instant::now(), &|| !fin.puesto())
                .into_iter()
                .for_each(&mut *nota);
        }
    }
    fn vigilar(&self, fin: &Evento, sale: &mut dyn FnMut(&[u8])) {
        let mut trama = Vec::with_capacity(MAX_PAQUETE + 3);
        captura::vigilar(self.tarjeta.luid(), fin, &mut |p, por| {
            let nuevo = reescribir(
                p,
                por,
                self.ip,
                &self.grupos.read().unwrap_or_else(PoisonError::into_inner),
            );
            if let Some(nuevo) = nuevo.filter(|n| self.es_nuevo(n, por.ip)) {
                trama.clear();
                if poner_paquete(&mut trama, &nuevo) {
                    sale(&trama);
                }
            }
        });
    }
    fn notas(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notas)
    }
}

/// «Quitar de esta PC». Devuelve con qué número salir.
pub fn quitar() -> i32 {
    al_empezar();
    let r = (|| {
        let _unico = Unico::tomar()?;
        let reglas = cortafuegos::quitar();
        let base = carpeta::archivos_de_programa()?;
        carpeta::limpiar(&base);
        let libre = !registro::controlador_nuestro() || {
            let carpeta = Carpeta::nueva(&base, carpeta::SOLO_ADMINISTRADORES)?;
            Dll::cargar(&carpeta.dll())?.quitar_controlador()?
        };
        registro::olvidar_la_tarjeta();
        if libre {
            registro::olvidar_controlador();
        }
        // Lo demás se quita aunque las reglas no se hayan podido.
        Ok(if reglas.is_err() {
            Codigo::ReglasPuestas
        } else if libre {
            Codigo::Bien
        } else {
            Codigo::ControladorEnUso
        })
    })();
    r.unwrap_or_else(|f: Fallo| Codigo::de(&f)) as i32
}
