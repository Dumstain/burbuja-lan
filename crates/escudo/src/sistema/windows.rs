use super::{Escucha, Origen};
use crate::{Dueno, Programa, cortafuegos};
use std::{
    cell::OnceCell,
    collections::HashMap,
    ffi::OsString,
    mem::{offset_of, size_of},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE, INVALID_HANDLE_VALUE, NO_ERROR,
    },
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
        MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
        UDP_TABLE_OWNER_PID,
    },
    Networking::WinSock::{AF_INET, AF_INET6},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        RemoteDesktop::ProcessIdToSessionId,
        Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    },
};

pub struct Tablas {
    mi_sesion: Option<u32>,
    /// Por PID, con la hora en que nació: Windows reutiliza los números.
    vistos: HashMap<u32, (u64, Arc<Programa>)>,
}

impl Tablas {
    pub fn nuevas() -> Self {
        Tablas {
            mi_sesion: sesion(std::process::id()),
            vistos: HashMap::new(),
        }
    }

    fn programa(&self, pid: u32, nombres: &OnceCell<HashMap<u32, String>>) -> (u64, Arc<Programa>) {
        let proceso = Proceso::abrir(pid);
        // 0: el sistema no deja mirarlo. Es de los que se cierran, así que confundir a dos no abre nada.
        let nacio = proceso.as_ref().and_then(Proceso::nacio).unwrap_or(0);
        if let Some((n, p)) = self.vistos.get(&pid)
            && *n == nacio
        {
            return (nacio, p.clone());
        }
        let dueno = match sesion(pid) {
            Some(s) if s != 0 && Some(s) == self.mi_sesion && nacio != 0 => Dueno::Persona,
            _ => Dueno::Ajeno,
        };
        let programa = match proceso.as_ref().and_then(Proceso::ruta) {
            Some(ruta) => Programa::nuevo(pid, Some(ruta), dueno),
            None => {
                let nombre = nombres
                    .get_or_init(nombres_de_procesos)
                    .get(&pid)
                    .map_or("", String::as_str);
                Programa::con_nombre(pid, None, nombre, dueno)
            }
        };
        (nacio, Arc::new(programa))
    }
}

impl Origen for Tablas {
    fn leer(&mut self) -> Option<Vec<Escucha>> {
        let mut filas = Vec::with_capacity(256);
        for udp in [false, true] {
            filas.extend(leer_tabla(udp, false)?);
            // Con IPv6 apagado la consulta puede fallar: sin tabla no hay sockets.
            filas.extend(leer_tabla(udp, true).unwrap_or_default());
        }
        let mut ahora = HashMap::with_capacity(self.vistos.len());
        let nombres = OnceCell::new();
        let escuchas = filas
            .into_iter()
            .map(|(udp, ip, puerto, pid)| {
                let (nacio, programa) = ahora
                    .entry(pid)
                    .or_insert_with(|| self.programa(pid, &nombres));
                Escucha {
                    udp,
                    ip,
                    puerto,
                    programa: programa.clone(),
                    nacio: conocida(*nacio),
                }
            })
            .collect();
        self.vistos = ahora;
        Some(escuchas)
    }

    fn nacio(&mut self, pid: u32) -> Option<u64> {
        Proceso::abrir(pid)?.nacio()
    }

    /// Windows cuenta en décimas de microsegundo desde 1601.
    fn ahora(&mut self) -> Option<u64> {
        const DE_1601_A_1970: u64 = 116_444_736_000_000_000;
        let desde_1970 = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        Some((desde_1970.as_nanos() / 100) as u64 + DE_1601_A_1970)
    }

    fn corriendo(&mut self) -> Vec<(Arc<Programa>, Option<u64>)> {
        let nombres = nombres_de_procesos();
        let pids: Vec<u32> = nombres.keys().copied().collect();
        let nombres = OnceCell::from(nombres);
        for pid in pids {
            let visto = self.programa(pid, &nombres);
            // La primera lectura de los puertos ya no tiene que volver a mirarlos.
            self.vistos.insert(pid, visto);
        }
        self.vistos
            .values()
            .map(|(nacio, p)| (p.clone(), conocida(*nacio)))
            .collect()
    }

    fn bloqueados(&mut self) -> Vec<PathBuf> {
        cortafuegos::bloqueados()
    }
}

fn conocida(hora: u64) -> Option<u64> {
    Some(hora).filter(|h| *h != 0)
}

type Fila = (bool, IpAddr, u16, u32);

/// Sitio de la dirección, el puerto y el PID dentro de una fila, contado en palabras de 32 bits.
struct Forma {
    ancho: usize,
    ip: usize,
    puerto: usize,
    pid: usize,
}
macro_rules! forma {
    ($t:ty, $ip:ident) => {
        Forma {
            ancho: size_of::<$t>() / 4,
            ip: offset_of!($t, $ip) / 4,
            puerto: offset_of!($t, dwLocalPort) / 4,
            pid: offset_of!($t, dwOwningPid) / 4,
        }
    };
}

fn leer_tabla(udp: bool, v6: bool) -> Option<Vec<Fila>> {
    let palabras = pedir_tabla(udp, if v6 { AF_INET6 } else { AF_INET } as u32)?;
    let forma = match (udp, v6) {
        (false, false) => forma!(MIB_TCPROW_OWNER_PID, dwLocalAddr),
        (false, true) => forma!(MIB_TCP6ROW_OWNER_PID, ucLocalAddr),
        (true, false) => forma!(MIB_UDPROW_OWNER_PID, dwLocalAddr),
        (true, true) => forma!(MIB_UDP6ROW_OWNER_PID, ucLocalAddr),
    };
    let (cuantas, filas) = palabras.split_first()?;
    let leer = |f: &[u32]| {
        let ip = if v6 {
            let mut b = [0u8; 16];
            for (cuatro, p) in b
                .as_chunks_mut()
                .0
                .iter_mut()
                .zip(&f[forma.ip..forma.ip + 4])
            {
                *cuatro = p.to_ne_bytes();
            }
            Ipv6Addr::from(b).into()
        } else {
            Ipv4Addr::from(f[forma.ip].to_ne_bytes()).into()
        };
        // Solo valen los 16 bits bajos, en el orden de la red.
        (udp, ip, u16::from_be(f[forma.puerto] as u16), f[forma.pid])
    };
    Some(
        filas
            .chunks_exact(forma.ancho)
            .take(*cuantas as usize)
            .map(leer)
            .collect(),
    )
}

/// La tabla tal como la da Windows: cuántas filas y luego las filas.
fn pedir_tabla(udp: bool, familia: u32) -> Option<Vec<u32>> {
    let mut largo = 16 * 1024u32;
    // Entre pedir el tamaño y leer pueden nacer sockets: se reintenta con holgura.
    for _ in 0..6 {
        let mut b = vec![0u32; largo.div_ceil(4) as usize];
        let destino = b.as_mut_ptr().cast();
        // SAFETY: `destino` apunta a `largo` bytes propios, alineados a 4, y Windows no escribe más que eso.
        let r = unsafe {
            if udp {
                GetExtendedUdpTable(destino, &mut largo, 0, familia, UDP_TABLE_OWNER_PID, 0)
            } else {
                GetExtendedTcpTable(
                    destino,
                    &mut largo,
                    0,
                    familia,
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                )
            }
        };
        match r {
            NO_ERROR => return Some(b),
            ERROR_INSUFFICIENT_BUFFER => {
                largo = largo.saturating_add(largo / 4).next_multiple_of(4)
            }
            error => {
                tracing::warn!(udp, familia, error, "Windows no dio la tabla de puertos");
                return None;
            }
        }
    }
    None
}

fn sesion(pid: u32) -> Option<u32> {
    let mut s = 0;
    // SAFETY: `s` vive durante la llamada.
    (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
}

/// El nombre de todos los procesos, también de los que no se dejan abrir. Cuesta: solo se pide si hace falta.
fn nombres_de_procesos() -> HashMap<u32, String> {
    let mut nombres = HashMap::new();
    // SAFETY: no recibe punteros.
    let foto = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if foto == INVALID_HANDLE_VALUE {
        return nombres;
    }
    let foto = Abierto(foto);
    let mut p = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: `foto` está abierta y `p` lleva su tamaño puesto, como pide la función.
    let mut hay = unsafe { Process32FirstW(foto.0, &mut p) };
    while hay != 0 {
        let letras = p.szExeFile.split(|c| *c == 0).next().unwrap_or_default();
        nombres.insert(p.th32ProcessID, String::from_utf16_lossy(letras));
        // SAFETY: igual que arriba.
        hay = unsafe { Process32NextW(foto.0, &mut p) };
    }
    nombres
}

/// Se cierra solo.
struct Abierto(HANDLE);
impl Drop for Abierto {
    fn drop(&mut self) {
        // SAFETY: es nuestro y se cierra una sola vez.
        unsafe { CloseHandle(self.0) };
    }
}

struct Proceso(Abierto);
impl Proceso {
    fn abrir(pid: u32) -> Option<Self> {
        // SAFETY: no recibe punteros; el permiso pedido solo deja consultar.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!h.is_null()).then_some(Proceso(Abierto(h)))
    }

    fn nacio(&self) -> Option<u64> {
        let [mut nacio, mut a, mut b, mut c] = [FILETIME::default(); 4];
        // SAFETY: el proceso está abierto y los cuatro destinos son variables propias.
        let bien = unsafe { GetProcessTimes(self.0.0, &mut nacio, &mut a, &mut b, &mut c) };
        (bien != 0).then_some((nacio.dwHighDateTime as u64) << 32 | nacio.dwLowDateTime as u64)
    }

    fn ruta(&self) -> Option<PathBuf> {
        let mut letras = vec![0u16; 32 * 1024];
        let mut largo = letras.len() as u32;
        // SAFETY: `largo` dice cuántas letras caben, y al volver, cuántas se escribieron.
        let bien =
            unsafe { QueryFullProcessImageNameW(self.0.0, 0, letras.as_mut_ptr(), &mut largo) };
        let escrito = letras
            .get(..largo as usize)
            .filter(|l| bien != 0 && !l.is_empty())?;
        Some(OsString::from_wide(escrito).into())
    }
}
