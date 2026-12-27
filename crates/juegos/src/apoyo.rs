//! Cosas que solo usan las pruebas: carpetas de usar y tirar y archivos de ejemplo.
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

/// Carpeta junto al ejecutable de pruebas (o sea, donde va lo compilado) que se borra al soltarla.
pub struct Carpeta {
    pub ruta: PathBuf,
}
impl Carpeta {
    pub fn nueva(nombre: &str) -> Carpeta {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let ruta = base
            .join("tmp-juegos")
            .join(format!("{nombre}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ruta);
        std::fs::create_dir_all(&ruta).unwrap();
        Carpeta { ruta }
    }

    pub fn escribir(&self, relativa: &str, datos: &[u8]) -> PathBuf {
        let ruta = relativa
            .split('/')
            .fold(self.ruta.clone(), |r, p| r.join(p));
        std::fs::create_dir_all(ruta.parent().unwrap_or(Path::new("."))).unwrap();
        std::fs::write(&ruta, datos).unwrap();
        ruta
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ruta);
    }
}

/// Números pseudoaleatorios repetibles para echar basura a los lectores.
pub fn basura(semilla: u64, largo: usize) -> Vec<u8> {
    let mut x = semilla.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    (0..largo)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

fn alinear4(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}

/// Un ejecutable mínimo con una sola sección de recursos: `(tipo, número, datos)`, ordenados por tipo y número.
pub fn pe(de_64: bool, recursos: &[(u32, u32, &[u8])]) -> Vec<u8> {
    const VA: u32 = 0x1000;
    let mut tipos: Vec<u32> = recursos.iter().map(|r| r.0).collect();
    tipos.dedup();
    // Primero los directorios (raíz, uno por tipo y uno por recurso), luego las fichas y al final los datos.
    let raiz = 16 + 8 * tipos.len();
    let de_tipos: usize = tipos
        .iter()
        .map(|t| 16 + 8 * recursos.iter().filter(|r| r.0 == *t).count())
        .sum();
    let fichas = raiz + de_tipos + recursos.len() * 24;
    let mut datos_en = fichas + recursos.len() * 16;

    let directorio = |v: &mut Vec<u8>, entradas: &[(u32, u32)]| {
        v.extend([0; 14]);
        v.extend((entradas.len() as u16).to_le_bytes());
        for (a, b) in entradas {
            v.extend(a.to_le_bytes());
            v.extend(b.to_le_bytes());
        }
    };
    let sub = |d: usize| 0x8000_0000 | d as u32;
    let mut seccion = Vec::new();
    let (mut en, mut entradas) = (raiz, Vec::new());
    for t in &tipos {
        entradas.push((*t, sub(en)));
        en += 16 + 8 * recursos.iter().filter(|r| r.0 == *t).count();
    }
    directorio(&mut seccion, &entradas);
    let mut i = 0;
    for t in &tipos {
        let mut entradas = Vec::new();
        for r in recursos.iter().filter(|r| r.0 == *t) {
            entradas.push((r.1, sub(raiz + de_tipos + i * 24)));
            i += 1;
        }
        directorio(&mut seccion, &entradas);
    }
    for i in 0..recursos.len() {
        directorio(&mut seccion, &[(0x409, (fichas + i * 16) as u32)]);
    }
    for r in recursos {
        seccion.extend((VA + datos_en as u32).to_le_bytes());
        seccion.extend((r.2.len() as u32).to_le_bytes());
        seccion.extend([0; 8]);
        datos_en += r.2.len();
    }
    for r in recursos {
        seccion.extend(r.2);
    }

    let opcional: u16 = if de_64 { 240 } else { 224 };
    let directorios = if de_64 { 112 } else { 96 };
    let mut v = vec![0; 64];
    v[..2].copy_from_slice(b"MZ");
    v[0x3c] = 64;
    v.extend(b"PE\0\0");
    v.extend([0, 0, 1, 0]); // máquina y una sección
    v.extend([0; 12]);
    v.extend(opcional.to_le_bytes());
    v.extend([0; 2]);
    let inicio = v.len();
    v.resize(inicio + opcional as usize, 0);
    v[inicio..inicio + 2].copy_from_slice(&if de_64 { 0x20bu16 } else { 0x10b }.to_le_bytes());
    v[inicio + directorios + 16..inicio + directorios + 20].copy_from_slice(&VA.to_le_bytes());
    let posicion = (v.len() + 40) as u32;
    v.extend(b".rsrc\0\0\0");
    for n in [seccion.len() as u32, VA, seccion.len() as u32, posicion] {
        v.extend(n.to_le_bytes());
    }
    v.extend([0; 16]);
    v.extend(seccion);
    v
}

/// El recurso de versión con esos textos.
pub fn version(textos: &[(&str, &str)]) -> Vec<u8> {
    fn nodo(clave: &str, tipo: u16, largo_valor: u16, valor: &[u8], hijos: &[Vec<u8>]) -> Vec<u8> {
        let mut v = vec![0, 0];
        v.extend(largo_valor.to_le_bytes());
        v.extend(tipo.to_le_bytes());
        v.extend(clave.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        alinear4(&mut v);
        v.extend(valor);
        for h in hijos {
            alinear4(&mut v);
            v.extend(h);
        }
        let largo = v.len() as u16;
        v[..2].copy_from_slice(&largo.to_le_bytes());
        v
    }
    let cadenas: Vec<_> = textos
        .iter()
        .map(|(c, t)| {
            let valor: Vec<u8> = t
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            nodo(c, 1, (valor.len() / 2) as u16, &valor, &[])
        })
        .collect();
    let tabla = nodo("040904b0", 1, 0, &[], &cadenas);
    let bloque = nodo("StringFileInfo", 1, 0, &[], &[tabla]);
    nodo("VS_VERSION_INFO", 0, 52, &[0; 52], &[bloque])
}

/// Un icono en mapa de bits de 32 bits, con un color por fila de arriba abajo.
pub fn dib32(lado: u32, color: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    let mut v = cabecera_dib(lado, 32);
    for y in (0..lado).rev() {
        for x in 0..lado {
            let [r, g, b, a] = color(x, y);
            v.extend([b, g, r, a]);
        }
    }
    v.resize(v.len() + (lado.div_ceil(32) * 4 * lado) as usize, 0);
    v
}

pub fn cabecera_dib(lado: u32, bits: u16) -> Vec<u8> {
    let mut v = Vec::new();
    for n in [40, lado, lado * 2] {
        v.extend(n.to_le_bytes());
    }
    v.extend(1u16.to_le_bytes());
    v.extend(bits.to_le_bytes());
    v.resize(40, 0);
    v
}

/// Un archivo `.ico` con esas imágenes: `(lado, bits, datos)`.
pub fn ico(imagenes: &[(u32, u16, Vec<u8>)]) -> Vec<u8> {
    let mut v = vec![0, 0, 1, 0];
    v.extend((imagenes.len() as u16).to_le_bytes());
    let mut posicion = 6 + 16 * imagenes.len();
    for (lado, bits, datos) in imagenes {
        v.extend([*lado as u8, *lado as u8, 0, 0, 1, 0]);
        v.extend(bits.to_le_bytes());
        v.extend((datos.len() as u32).to_le_bytes());
        v.extend((posicion as u32).to_le_bytes());
        posicion += datos.len();
    }
    for i in imagenes {
        v.extend(&i.2);
    }
    v
}

/// Un `.lnk` como los que hace el Explorador: con su ruta local y sus textos en UTF-16.
pub fn lnk(destino: &str, argumentos: &str, trabajo: &str) -> Vec<u8> {
    let ancho = |t: &str| -> Vec<u8> { t.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let mut v = vec![0; 0x4c];
    v[..4].copy_from_slice(&0x4cu32.to_le_bytes());
    v[4..20].copy_from_slice(&[1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    // Lista de identificadores, información del enlace, ruta relativa, carpeta de trabajo, argumentos y UTF-16.
    v[20..24].copy_from_slice(&0xbbu32.to_le_bytes());
    v.extend([4, 0, 1, 2, 3, 4]);

    let ruta = [ancho(destino), vec![0, 0]].concat();
    let (cabecera, largo_ruta) = (0x24u32, ruta.len() as u32);
    for n in [
        cabecera + largo_ruta + 2,
        cabecera,
        1,
        0,
        0,
        0,
        0,
        cabecera,
        cabecera + largo_ruta,
    ] {
        v.extend(n.to_le_bytes());
    }
    v.extend(ruta);
    v.extend([0, 0]);

    for texto in [r".\juego.exe", trabajo, argumentos] {
        v.extend((texto.encode_utf16().count() as u16).to_le_bytes());
        v.extend(ancho(texto));
    }
    v.extend([0; 4]);
    v
}
