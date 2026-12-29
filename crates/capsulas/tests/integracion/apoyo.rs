use capsulas::{Marcha, Paquete, Persona};
use comun::api::EstadoServidor;
use std::{
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};
use tokio::time::timeout;

pub const EJECUTABLE: &str = env!("CARGO_BIN_EXE_check-capsule");
pub const YO: Ipv4Addr = Ipv4Addr::LOCALHOST;
/// Solo se agota si algo no pasa nunca: con la PC llena, el encerrado va detrás de los demás y todo tarda.
pub const PLAZO: Duration = Duration::from_secs(60);

/// Carpeta junto a lo compilado que se borra sola.
pub struct Carpeta(pub PathBuf);
impl Carpeta {
    pub fn nueva() -> Self {
        static CUENTA: AtomicU32 = AtomicU32::new(0);
        let ruta = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "capsulas-{}-{}",
            std::process::id(),
            CUENTA.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&ruta).unwrap();
        Carpeta(ruta)
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Un puerto libre en UDP y en TCP que ninguna otra prueba va a recibir. Antes del 28790, que es de Burbuja y ninguna cápsula puede pedir.
pub fn libre() -> u16 {
    static SIGUIENTE: AtomicU32 = AtomicU32::new(0);
    loop {
        let puerto = 21000
            + ((std::process::id() + SIGUIENTE.fetch_add(1, Ordering::Relaxed)) % 7000) as u16;
        let nadie_lo_usa = || {
            std::net::UdpSocket::bind((YO, puerto)).is_ok()
                && std::net::TcpListener::bind((YO, puerto)).is_ok()
        };
        // Dos veces: en Linux, el proceso que otra prueba lance justo al mirarlo se lo queda un instante.
        if nadie_lo_usa() && nadie_lo_usa() {
            return puerto;
        }
    }
}

/// Escribe una cápsula con ese guion. En él, `UDP` y `TCP` se cambian por los puertos.
pub fn escribir(carpeta: &Path, guion: &str, udp: u16, tcp: u16, memoria: u32) {
    let toml = format!(
        "format = 1\nid = \"prueba\"\nname = \"Prueba\"\nauthor = \"A\"\nversion = \"1\"\nlicense = \"MIT\"\nkind = \"server\"\n[summary]\nes = \"x\"\n[server]\nfile = \"s.js\"\nlisten = [\"udp/{udp}\", \"tcp/{tcp}\"]\nmemory_mb = {memoria}\n"
    );
    fs::write(carpeta.join("capsule.toml"), toml).unwrap();
    fs::write(
        carpeta.join("s.js"),
        guion
            .replace("UDP", &udp.to_string())
            .replace("TCP", &tcp.to_string()),
    )
    .unwrap();
}

pub struct Prueba {
    pub marcha: Marcha,
    pub udp: u16,
    pub tcp: u16,
    _carpeta: Carpeta,
}
impl Prueba {
    pub async fn encender(guion: &str) -> Self {
        Self::con_memoria(guion, 32).await
    }
    pub async fn con_memoria(guion: &str, memoria: u32) -> Self {
        let (carpeta, udp, tcp) = (Carpeta::nueva(), libre(), libre());
        escribir(&carpeta.0, guion, udp, tcp, memoria);
        let p: Paquete = capsulas::leer(&carpeta.0).unwrap();
        let gente = vec![Persona {
            nombre: "Ana".into(),
            ip: YO,
            anfitrion: true,
        }];
        let marcha = capsulas::encender(&p, Path::new(EJECUTABLE), YO, gente)
            .await
            .unwrap();
        Prueba {
            marcha,
            udp,
            tcp,
            _carpeta: carpeta,
        }
    }
    pub async fn listo(mut self) -> Self {
        self.hasta(EstadoServidor::Listo).await;
        self
    }
    #[track_caller]
    pub fn hasta(&mut self, estado: EstadoServidor) -> impl Future<Output = ()> {
        let quien = std::panic::Location::caller();
        async move {
            let espera = async {
                while self.marcha.estado() != estado {
                    self.marcha.cambio().await;
                }
            };
            if timeout(PLAZO, espera).await.is_err() {
                panic!(
                    "{quien}: nunca llegó a {estado:?}; {:?} {:?}",
                    self.marcha.motivo(),
                    self.marcha.registro()
                );
            }
        }
    }
    /// Espera a que el registro tenga un renglón que contenga `que`.
    pub async fn dice(&self, que: &str) {
        let espera = async {
            while !self.marcha.registro().iter().any(|r| r.contains(que)) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        if timeout(PLAZO, espera).await.is_err() {
            panic!("nunca dijo «{que}»: {:?}", self.marcha.registro());
        }
    }
}
