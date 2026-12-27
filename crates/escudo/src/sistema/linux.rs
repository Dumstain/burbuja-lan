//! Las tablas de `/proc/net` dicen qué socket escucha y de qué usuario es; `/proc/<pid>/fd` dice qué programa lo tiene.
//! Lo que solo entiende texto se compila también en Windows para poder probarlo.
use crate::programa::MINECRAFT;
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::Path,
};

#[cfg(target_os = "linux")]
pub use tablas::Tablas;

#[derive(Debug, PartialEq)]
struct Fila {
    ip: IpAddr,
    puerto: u16,
    uid: u32,
    /// Número del socket.
    nodo: u64,
}

/// Una línea de `/proc/net/{tcp,udp}{,6}`. De TCP solo interesan los que escuchan.
fn leer_fila(linea: &str, udp: bool) -> Option<Fila> {
    const ESCUCHA: &str = "0A";
    let mut c = linea.split_ascii_whitespace();
    let (ip, puerto) = c.nth(1)?.split_once(':')?;
    let estado = c.nth(1)?;
    if !udp && estado != ESCUCHA {
        return None;
    }
    let uid = c.nth(3)?.parse().ok()?;
    let nodo = c.nth(1)?.parse().ok()?;
    Some(Fila {
        ip: leer_ip(ip)?,
        puerto: u16::from_str_radix(puerto, 16).ok()?,
        uid,
        nodo,
    })
}

/// El núcleo escribe la dirección en palabras de 32 bits con el orden de bytes de la máquina.
fn leer_ip(s: &str) -> Option<IpAddr> {
    let palabra = |i: usize| {
        Some(
            u32::from_str_radix(s.get(i * 8..i * 8 + 8)?, 16)
                .ok()?
                .to_ne_bytes(),
        )
    };
    match s.len() {
        8 => Some(Ipv4Addr::from(palabra(0)?).into()),
        32 => {
            let mut b = [0u8; 16];
            for (i, cuatro) in b.as_chunks_mut().0.iter_mut().enumerate() {
                *cuatro = palabra(i)?;
            }
            Some(Ipv6Addr::from(b).into())
        }
        _ => None,
    }
}

/// Lo que el núcleo añade a la ruta de un ejecutable que ya no está en su sitio.
const BORRADO: &str = " (deleted)";

/// Con qué nombre se conoce a un programa y, si es Wine, qué `.exe` corre dentro (vacío si no se sabe). Los juegos de Windows
/// corren todos dentro del mismo `wine-preloader`, y en Linux Minecraft usa el mismo `java` que las herramientas: en los
/// dos casos hay que mirar con qué se abrió.
fn conocer(exe: &Path, orden: &[u8]) -> (String, Option<String>) {
    let base = exe
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .trim_end_matches(BORRADO)
        .to_string();
    let orden = String::from_utf8_lossy(orden);
    if base.starts_with("wine") && base != "wineserver" {
        let juego = orden
            .split('\0')
            .find(|a| a.to_ascii_lowercase().ends_with(".exe"));
        let corto = juego.and_then(|a| a.rsplit(['\\', '/']).next());
        // `Z:` es la raíz de Linux vista desde Wine.
        let ruta = juego
            .map(|a| a.strip_prefix("Z:").or(a.strip_prefix("z:")).unwrap_or(a))
            .unwrap_or_default();
        return (corto.map_or(base, str::to_string), Some(ruta.into()));
    }
    if base == "java" && orden.to_ascii_lowercase().contains("minecraft") {
        return (MINECRAFT.into(), None);
    }
    (base, None)
}

/// En qué momento desde el arranque nació el proceso, según su `/proc/<pid>/stat`. El nombre va entre paréntesis y puede
/// llevar cualquier cosa, también paréntesis y espacios.
fn leer_nacio(stat: &str) -> Option<u64> {
    // Es el campo 22, y detrás del nombre sigue el 3.
    stat.rsplit_once(')')?
        .1
        .split_ascii_whitespace()
        .nth(19)?
        .parse()
        .ok()
}

/// Cuánto hace que arrancó la PC, según `/proc/uptime`, en la unidad de [`leer_nacio`]: el núcleo da las dos cosas en
/// centésimas de segundo.
fn leer_ahora(uptime: &str) -> Option<u64> {
    let (segundos, centesimas) = uptime.split_ascii_whitespace().next()?.split_once('.')?;
    let centesimas: u64 = centesimas.parse().ok().filter(|_| centesimas.len() == 2)?;
    segundos
        .parse::<u64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(centesimas)
}

#[cfg(target_os = "linux")]
mod tablas {
    use super::{BORRADO, Fila, conocer, leer_ahora, leer_fila, leer_nacio};
    use crate::{
        Dueno, Programa,
        sistema::{Escucha, Origen},
    };
    use std::{
        collections::HashMap,
        fs,
        os::unix::fs::MetadataExt,
        path::{Path, PathBuf},
        sync::Arc,
    };

    /// Buscar al dueño recorre todos los procesos: a un socket sin dueño visible se le busca estas veces y ya.
    const INTENTOS: u8 = 3;

    /// Con la hora en que nació el proceso.
    type Suyo = (Arc<Programa>, Option<u64>);

    pub struct Tablas {
        mi_uid: Option<u32>,
        ajeno: Arc<Programa>,
        /// Por número de socket. Uno heredado puede tener varios dueños.
        vistos: HashMap<u64, Vec<Suyo>>,
        sin_dueno: HashMap<u64, u8>,
    }

    impl Tablas {
        pub fn nuevas() -> Self {
            Tablas {
                mi_uid: fs::metadata("/proc/self").ok().map(|m| m.uid()),
                ajeno: Arc::new(Programa::nuevo(0, None, Dueno::Ajeno)),
                vistos: HashMap::new(),
                sin_dueno: HashMap::new(),
            }
        }

        /// Los de esta persona, cada uno con su carpeta de `/proc`.
        fn mis_procesos(&self) -> impl Iterator<Item = (u32, PathBuf)> + use<> {
            let mi_uid = self.mi_uid;
            let todos = fs::read_dir("/proc").into_iter().flatten().flatten();
            todos.filter_map(move |p| {
                let pid = p.file_name().to_str()?.parse().ok()?;
                (p.metadata().ok().map(|m| m.uid()) == mi_uid).then(|| (pid, p.path()))
            })
        }

        fn buscar_duenos(&mut self, filas: &[(bool, Fila)]) {
            let mios: Vec<u64> = filas
                .iter()
                .filter(|(_, f)| Some(f.uid) == self.mi_uid)
                .map(|(_, f)| f.nodo)
                .collect();
            self.vistos.retain(|n, _| mios.contains(n));
            self.sin_dueno.retain(|n, _| mios.contains(n));
            let mut faltan: HashMap<u64, Vec<Suyo>> = mios
                .iter()
                .filter(|n| {
                    !self.vistos.contains_key(*n)
                        && self.sin_dueno.get(*n).is_none_or(|i| *i < INTENTOS)
                })
                .map(|n| (*n, Vec::new()))
                .collect();
            if faltan.is_empty() {
                return;
            }
            for (pid, carpeta) in self.mis_procesos() {
                mirar(pid, &carpeta, &mut faltan);
            }
            for (nodo, mut duenos) in faltan {
                // Wine guarda en su servidor una copia de cada socket: el dueño de verdad es el juego.
                if duenos.iter().any(|(p, _)| p.nombre != "wineserver") {
                    duenos.retain(|(p, _)| p.nombre != "wineserver");
                }
                if duenos.is_empty() {
                    *self.sin_dueno.entry(nodo).or_default() += 1;
                } else {
                    self.vistos.insert(nodo, duenos);
                }
            }
        }
    }

    /// Anota a este proceso como dueño de los sockets que faltan y que tenga abiertos.
    fn mirar(pid: u32, carpeta: &Path, faltan: &mut HashMap<u64, Vec<Suyo>>) {
        let mut suyo = None;
        for fd in fs::read_dir(carpeta.join("fd"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let Ok(meta) = fs::read_link(fd.path()) else {
                continue;
            };
            let nodo = meta.to_str().and_then(|m| {
                m.strip_prefix("socket:[")?
                    .strip_suffix(']')?
                    .parse::<u64>()
                    .ok()
            });
            let Some(nodo) = nodo else { continue };
            let Some(duenos) = faltan.get_mut(&nodo) else {
                continue;
            };
            let suyo = suyo.get_or_insert_with(|| conocer_proceso(pid, carpeta));
            if !duenos.iter().any(|(d, _)| d.pid == pid) {
                duenos.push(suyo.clone());
            }
        }
    }

    fn conocer_proceso(pid: u32, carpeta: &Path) -> Suyo {
        let exe = fs::read_link(carpeta.join("exe")).ok();
        // Lo que se actualiza y se vuelve a abrir sigue siendo el mismo programa.
        let exe = exe.map(|e| match e.to_str().and_then(|e| e.strip_suffix(BORRADO)) {
            Some(e) => e.into(),
            None => e,
        });
        let orden = fs::read(carpeta.join("cmdline")).unwrap_or_default();
        let (nombre, en_wine) = exe
            .as_deref()
            .map(|e| conocer(e, &orden))
            .unwrap_or_default();
        let programa = Programa::con_nombre(pid, exe, &nombre, Dueno::Persona);
        let programa = match en_wine {
            Some(exe) => programa.en_wine(&exe),
            None => programa,
        };
        (Arc::new(programa), nacio(pid))
    }

    fn nacio(pid: u32) -> Option<u64> {
        let stat = fs::read(format!("/proc/{pid}/stat")).ok()?;
        leer_nacio(&String::from_utf8_lossy(&stat))
    }

    impl Origen for Tablas {
        fn leer(&mut self) -> Option<Vec<Escucha>> {
            let mut filas = Vec::new();
            for (udp, archivo) in [
                (false, "tcp"),
                (true, "udp"),
                (false, "tcp6"),
                (true, "udp6"),
            ] {
                match fs::read_to_string(format!("/proc/net/{archivo}")) {
                    Ok(t) => filas.extend(
                        t.lines()
                            .skip(1)
                            .filter_map(|l| Some((udp, leer_fila(l, udp)?))),
                    ),
                    // Con IPv6 apagado esos dos archivos no existen.
                    Err(_) if archivo.ends_with('6') => {}
                    Err(error) => {
                        tracing::warn!(archivo, %error, "no se pudo leer la tabla de puertos");
                        return None;
                    }
                }
            }
            self.buscar_duenos(&filas);
            let mut escuchas = Vec::with_capacity(filas.len());
            let nadie = [(self.ajeno.clone(), None)];
            for (udp, f) in filas {
                for (programa, nacio) in self.vistos.get(&f.nodo).map_or(&nadie[..], Vec::as_slice)
                {
                    escuchas.push(Escucha {
                        udp,
                        ip: f.ip,
                        puerto: f.puerto,
                        programa: programa.clone(),
                        nacio: *nacio,
                    });
                }
            }
            Some(escuchas)
        }

        fn nacio(&mut self, pid: u32) -> Option<u64> {
            nacio(pid)
        }

        fn ahora(&mut self) -> Option<u64> {
            leer_ahora(&fs::read_to_string("/proc/uptime").ok()?)
        }

        fn corriendo(&mut self) -> Vec<Suyo> {
            self.mis_procesos()
                .map(|(pid, carpeta)| conocer_proceso(pid, &carpeta))
                .collect()
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_las_tablas_del_nucleo() {
        let tcp = "   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 31337 1 0 100 0 0 10 0";
        let f = leer_fila(tcp, false).unwrap();
        assert_eq!(
            f,
            Fila {
                ip: "127.0.0.1".parse().unwrap(),
                puerto: 8080,
                uid: 1000,
                nodo: 31337
            }
        );
        assert_eq!(
            leer_fila(&tcp.replace(" 0A ", " 01 "), false),
            None,
            "una conexión hecha no escucha"
        );
        let udp = " 1234: 00000000:C351 00000000:0000 07 00000000:00000000 00:00000000 00000000  1000        0 99 2 0 0";
        let f = leer_fila(udp, true).unwrap();
        assert_eq!((f.ip, f.puerto), ("0.0.0.0".parse().unwrap(), 50001));
        let v6 = "   1: 0000000000000000FFFF000005D5A8C0:63DD 00000000000000000000000000000000:0000 0A 0:0 0:0 0 1000 0 7 1";
        assert_eq!(
            leer_fila(v6, false).unwrap().ip,
            "::ffff:192.168.213.5".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn lee_cuando_nacio() {
        let resto = "S 1 2 3 0 -1 4194560 5 6 7 8 9 10 11 12 20 0 1 0 987654 1000 200";
        for nombre in ["bash", "raro) S 1 (x", ""] {
            assert_eq!(
                leer_nacio(&format!("42 ({nombre}) {resto}\n")),
                Some(987654)
            );
        }
        for malo in ["", "42 (bash", "42 (bash) S 1 2", "42 (bash) "] {
            assert_eq!(leer_nacio(malo), None, "{malo}");
        }
    }

    #[test]
    fn lee_que_hora_es() {
        assert_eq!(leer_ahora("9876.54 12345.67\n"), Some(987654));
        assert_eq!(leer_ahora("0.05 0.00\n"), Some(5));
        for malo in ["", "9876", "9876.5 1.00", "a.54", "-1.00", "9.ab"] {
            assert_eq!(leer_ahora(malo), None, "{malo}");
        }
    }

    #[test]
    fn filas_rotas() {
        for mala in [
            "",
            "sl local_address",
            "0: 0100007F 0 0A",
            "0: ñññññ:1 a 0A b c 0 0 1",
            "0: 0100007F:99999 a 0A b c 0 0 1",
        ] {
            assert_eq!(leer_fila(mala, false), None, "{mala}");
        }
    }

    #[test]
    fn nombres_detras_de_wine_y_java() {
        let conocer = |exe: &str, orden: &str| conocer(Path::new(exe), orden.as_bytes());
        let n = |exe: &str, orden: &str| conocer(exe, orden).0;
        let proton = "/opt/proton/files/bin/wine64-preloader";
        assert_eq!(
            conocer(proton, "Z:\\juegos\\Cometa\\Cometa.exe\0-lan\0"),
            (
                "Cometa.exe".into(),
                Some("\\juegos\\Cometa\\Cometa.exe".into())
            )
        );
        assert_eq!(
            conocer(proton, "C:\\Cometa\\Cometa.exe\0"),
            ("Cometa.exe".into(), Some("C:\\Cometa\\Cometa.exe".into()))
        );
        assert_eq!(
            conocer(proton, ""),
            ("wine64-preloader".into(), Some(String::new())),
            "es Wine, y no se sabe con qué"
        );
        assert_eq!(n("/usr/bin/wineserver", "wineserver\0"), "wineserver");
        assert_eq!(
            n(
                "/usr/lib/jvm/21/bin/java",
                "java\0-cp\0a.jar\0net.minecraft.client.main.Main\0"
            ),
            "Minecraft"
        );
        assert_eq!(
            n("/usr/lib/jvm/21/bin/java", "java\0-jar\0kafka.jar\0"),
            "java"
        );
        assert_eq!(n("/home/a/juego (deleted)", ""), "juego");
    }
}
