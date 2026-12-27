//! Una PC de mentira, con sus programas, y paquetes escritos a mano.
#![allow(dead_code)]
use comun::{
    api::Puerta,
    paquete::{ICMP, TCP, Vista, nuevo_udp},
};
use escudo::{Causa, Dueno, Escucha, Escudo, Origen, Programa, Veredicto};
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddrV4},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const YO: &str = "192.168.213.2";
pub const ANA: &str = "192.168.213.1";
pub const BETO: &str = "192.168.213.7";
pub const TODOS: &str = "255.255.255.255";

pub fn ip(s: &str) -> Ipv4Addr {
    s.parse().unwrap()
}

/// PID que ningún proceso real tiene: el de la propia prueba contaría como Burbuja.
pub const PID: u32 = 4_000_000_000;

/// Hora en que se crea el escudo, y la de los programas que ya corrían o se abrieron luego.
pub const AL_ENTRAR: u64 = 1_000;
pub const YA_CORRIA: Option<u64> = Some(AL_ENTRAR);
pub const LUEGO: Option<u64> = Some(AL_ENTRAR + 1);

/// Abierto después de entrar. Para otra cosa, cambiar `nacio`.
pub fn escucha(udp: bool, donde: &str, puerto: u16, ruta: &str, dueno: Dueno) -> Escucha {
    let nombre = ruta.rsplit(['\\', '/']).next().unwrap_or_default();
    let ruta_completa = (!ruta.is_empty()).then(|| PathBuf::from(ruta));
    let programa = Arc::new(Programa::con_nombre(
        PID + puerto as u32,
        ruta_completa,
        nombre,
        dueno,
    ));
    Escucha {
        udp,
        ip: donde.parse::<IpAddr>().unwrap(),
        puerto,
        programa,
        nacio: LUEGO,
    }
}
pub fn ya_corria(mut e: Escucha) -> Escucha {
    e.nacio = YA_CORRIA;
    e
}

#[derive(Default)]
pub struct Falsa {
    pub escuchas: Vec<Escucha>,
    pub bloqueados: Vec<PathBuf>,
    pub falla: bool,
    pub lecturas: u32,
    /// Hora en que nació cada proceso; el que no está nació en 0.
    pub nacidos: HashMap<u32, u64>,
    pub hora: Option<u64>,
    pub corriendo: Vec<Escucha>,
}
pub struct Enchufe(pub Arc<Mutex<Falsa>>);
impl Origen for Enchufe {
    fn leer(&mut self) -> Option<Vec<Escucha>> {
        let mut f = self.0.lock().unwrap();
        f.lecturas += 1;
        (!f.falla).then(|| f.escuchas.clone())
    }
    fn nacio(&mut self, pid: u32) -> Option<u64> {
        Some(*self.0.lock().unwrap().nacidos.get(&pid).unwrap_or(&0))
    }
    fn ahora(&mut self) -> Option<u64> {
        self.0.lock().unwrap().hora
    }
    fn corriendo(&mut self) -> Vec<(Arc<Programa>, Option<u64>)> {
        let f = self.0.lock().unwrap();
        let v = f.corriendo.iter();
        v.map(|e| (e.programa.clone(), e.nacio)).collect()
    }
    fn bloqueados(&mut self) -> Vec<PathBuf> {
        self.0.lock().unwrap().bloqueados.clone()
    }
}

/// Escudo con reloj propio.
pub struct Banco {
    pub escudo: Escudo,
    pub pc: Arc<Mutex<Falsa>>,
    pub ahora: Instant,
}
impl Banco {
    pub fn nuevo(escuchas: Vec<Escucha>) -> Self {
        let corriendo = escuchas.iter().filter(|e| e.nacio <= YA_CORRIA);
        Self::con(Falsa {
            corriendo: corriendo.cloned().collect(),
            escuchas,
            hora: Some(AL_ENTRAR),
            ..Falsa::default()
        })
    }
    pub fn con(pc: Falsa) -> Self {
        let pc = Arc::new(Mutex::new(pc));
        let ahora = Instant::now();
        Banco {
            escudo: Escudo::con_origen(ip(YO), Box::new(Enchufe(pc.clone())), ahora),
            pc,
            ahora,
        }
    }
    /// Cambia quién escucha y vuelve a mirar.
    pub fn ahora_escuchan(&mut self, escuchas: Vec<Escucha>) {
        self.pc.lock().unwrap().escuchas = escuchas;
        self.pasan(1_000);
        self.escudo.refrescar(self.ahora);
    }
    pub fn puerta(&self, puerto: u16, udp: bool) -> Puerta {
        let v = self.escudo.vista().puertas;
        let p = v.into_iter().find(|p| (p.puerto, p.udp) == (puerto, udp));
        p.expect("no hay esa puerta")
    }
    pub fn pasan(&mut self, ms: u64) {
        self.ahora += Duration::from_millis(ms);
    }
    pub fn entra(&self, p: &[u8]) -> Result<(), Causa> {
        a_resultado(
            self.escudo
                .entra(&Vista::leer(p).expect("paquete mal hecho"), self.ahora),
        )
    }
    pub fn sale(&self, p: &[u8]) -> Result<(), Causa> {
        a_resultado(
            self.escudo
                .sale(&Vista::leer(p).expect("paquete mal hecho"), self.ahora),
        )
    }
}
fn a_resultado(v: Veredicto) -> Result<(), Causa> {
    match v {
        Veredicto::Pasa => Ok(()),
        Veredicto::Detenido(c) => Err(c),
    }
}

pub fn ipv4(proto: u8, de: &str, para: &str, cuerpo: &[u8]) -> Vec<u8> {
    let mut p = vec![0u8; 20];
    p[0] = 0x45;
    p[2..4].copy_from_slice(&(20 + cuerpo.len() as u16).to_be_bytes());
    p[8] = 64;
    p[9] = proto;
    p[12..16].copy_from_slice(&ip(de).octets());
    p[16..20].copy_from_slice(&ip(para).octets());
    p.extend_from_slice(cuerpo);
    p
}

pub fn udp(de: &str, puerto_de: u16, para: &str, puerto_para: u16) -> Vec<u8> {
    nuevo_udp(
        SocketAddrV4::new(ip(de), puerto_de),
        SocketAddrV4::new(ip(para), puerto_para),
        b"hola",
    )
}

pub fn tcp(de: &str, puerto_de: u16, para: &str, puerto_para: u16, banderas: u8) -> Vec<u8> {
    let mut c = [0u8; 20];
    c[..2].copy_from_slice(&puerto_de.to_be_bytes());
    c[2..4].copy_from_slice(&puerto_para.to_be_bytes());
    c[12] = 5 << 4;
    c[13] = banderas;
    ipv4(TCP, de, para, &c)
}

pub fn icmp(de: &str, para: &str, tipo: u8, id: u16, dentro: &[u8]) -> Vec<u8> {
    let [a, b] = id.to_be_bytes();
    let mut c = vec![tipo, 0, 0, 0, a, b, 0, 1];
    c.extend_from_slice(dentro);
    ipv4(ICMP, de, para, &c)
}

/// Convierte un paquete en trozo: `posicion` en bytes (múltiplo de 8) y si faltan más.
pub fn trozo(mut p: Vec<u8>, id: u16, posicion: u16, mas: bool) -> Vec<u8> {
    p[4..6].copy_from_slice(&id.to_be_bytes());
    p[6..8].copy_from_slice(&((posicion / 8) | ((mas as u16) << 13)).to_be_bytes());
    p
}

pub const JUEGO: &str = r"C:\Juegos\Cometa\Cometa.exe";
pub const FABRICA: &str = r"C:\Juegos\Fabrica\bin\fabrica.exe";
pub const NODE: &str = r"C:\Program Files\nodejs\node.exe";
pub const JAVA: &str = r"C:\Java\bin\java.exe";
pub const DROPBOX: &str = r"C:\Program Files\Dropbox\Client\Dropbox.exe";
pub const SVCHOST: &str = r"C:\Windows\System32\svchost.exe";

/// Una PC con de todo.
pub fn pc() -> Banco {
    use Dueno::*;
    Banco::nuevo(vec![
        escucha(true, "0.0.0.0", 50001, JUEGO, Persona),
        escucha(false, "::", 7777, JUEGO, Persona),
        escucha(true, "224.0.2.60", 4445, JUEGO, Persona),
        escucha(false, "127.0.0.1", 9000, JUEGO, Persona),
        escucha(false, "192.168.1.50", 9001, JUEGO, Persona),
        escucha(false, "::1", 9002, JUEGO, Persona),
        escucha(false, "::ffff:192.168.213.2", 9003, JUEGO, Persona),
        escucha(false, "0.0.0.0", 445, JUEGO, Persona),
        escucha(false, "0.0.0.0", 3000, NODE, Persona),
        escucha(
            false,
            "::",
            5432,
            r"C:\Program Files\PostgreSQL\17\bin\postgres.exe",
            Persona,
        ),
        escucha(true, "0.0.0.0", 17500, DROPBOX, Persona),
        escucha(false, "0.0.0.0", 25565, JAVA, Persona),
        escucha(true, "0.0.0.0", 5050, SVCHOST, Ajeno),
        escucha(false, "0.0.0.0", 8000, r"C:\Juegos\servicio.exe", Ajeno),
        escucha(false, "0.0.0.0", 8001, "", Persona),
        ya_corria(escucha(true, "0.0.0.0", 34197, FABRICA, Persona)),
        ya_corria(escucha(false, "0.0.0.0", 34197, FABRICA, Persona)),
    ])
}
