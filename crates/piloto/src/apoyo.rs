//! Cosas que solo usan las pruebas.
use std::{
    cell::Cell,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

/// Carpeta junto al ejecutable de pruebas (o sea, donde va lo compilado) que se borra al soltarla.
pub struct Carpeta {
    pub ruta: PathBuf,
}
impl Carpeta {
    pub fn nueva(nombre: &str) -> Carpeta {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let nombre = format!("{nombre}-{}-{n}", std::process::id());
        let programa = std::env::current_exe().unwrap();
        let ruta = programa.parent().unwrap().join("tmp-piloto").join(nombre);
        std::fs::create_dir_all(&ruta).unwrap();
        Carpeta { ruta }
    }

    pub fn escribir(&self, relativa: &str, datos: &[u8]) -> PathBuf {
        let ruta = self.ruta.join(relativa);
        std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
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
    let mut uno = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 24) as u8
    };
    (0..largo).map(|_| uno()).collect()
}

/// Un archivo `.mo` de gettext con esas traducciones.
pub fn mo(textos: &[(&str, &str)]) -> Vec<u8> {
    let cuantos = textos.len() as u32;
    let mut v = Vec::new();
    for n in [0x9504_12de, 0, cuantos, 28, 28 + cuantos * 8, 0, 0] {
        v.extend(n.to_le_bytes());
    }
    let mut donde = 28 + cuantos * 16;
    let originales = textos.iter().map(|t| t.0);
    let todos: Vec<&str> = originales.chain(textos.iter().map(|t| t.1)).collect();
    for t in &todos {
        v.extend((t.len() as u32).to_le_bytes());
        v.extend(donde.to_le_bytes());
        donde += t.len() as u32 + 1;
    }
    for t in &todos {
        v.extend(t.as_bytes());
        v.push(0);
    }
    v
}

thread_local!(static RELOJ: Cell<Duration> = const { Cell::new(Duration::ZERO) });

/// Un reloj que solo avanza con [`sleep`]: las pruebas de lo que tarda no esperan de verdad, y siempre salen igual.
#[derive(Clone, Copy, Debug)]
pub struct Instant(Duration);

impl Instant {
    pub fn now() -> Self {
        Instant(ahora())
    }
    pub fn elapsed(self) -> Duration {
        ahora() - self.0
    }
}

pub fn ahora() -> Duration {
    RELOJ.get()
}

pub fn sleep(cuanto: Duration) {
    RELOJ.set(ahora() + cuanto);
}
