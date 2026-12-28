//! Una dirección prestada en el faro de Cloudflare (TURN, RFC 8656), para cuando dos PC no se alcanzan directo.
//!
//! La pide solo una de las dos, la que contestó. Lo que llega a esa dirección entra a iroh por un puerto de esta misma PC,
//! uno por cada quien: para iroh es un camino directo más, que él abre, mide y suelta. Quien llamó no tiene que hacer nada:
//! iroh le avisa de la dirección por la conexión que ya tienen.
use crate::{Llave, registro::Registro};
use iroh::Endpoint;
use ring::hmac;
use std::{
    collections::HashMap,
    fmt,
    future::Future,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicU16, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::{
    net::{UdpSocket, lookup_host},
    task::JoinHandle,
    time::{MissedTickBehavior, interval, sleep, timeout, timeout_at},
};
use tracing::info;

/// Segundos que se le piden a la dirección. Se renueva a la mitad.
const VIVE: u32 = 600;
/// Los permisos duran 5 minutos y los canales 10.
const RENOVAR_CADA: Duration = Duration::from_secs(240);
const PULSO: Duration = Duration::from_millis(250);
const REPETIR: Duration = Duration::from_millis(500);
const VECES: u8 = 6;
/// Un permiso que no se dio se vuelve a pedir pronto.
const NO_SE_DIO: Duration = Duration::from_secs(10);
/// Mientras alguien siga por un faro lejano teniendo esta dirección, cada cuánto se comprueba que sirva.
const REVISAR_CADA: Duration = Duration::from_secs(15);
/// Direcciones de otros a la vez: en una sala caben 16 personas y cada quien usa una o dos. Una sola casa no puede ocuparlas todas.
const VECINOS: usize = 64;
const VECINOS_POR_CASA: usize = 16;
const CALLADO: Duration = Duration::from_secs(180);
/// Un paquete de internet no pasa de 1500.
const PAQUETE: usize = 2048;
/// El otro puerto donde también atiende, por si el primero está cerrado.
const OTRO_PUERTO: u16 = 443;

// --- El idioma del faro ---

const GALLETA: u32 = 0x2112_A442;
const PEDIR: u16 = 0x003;
const RENOVAR: u16 = 0x004;
const PERMITIR: u16 = 0x008;
const ABRIR_CANAL: u16 = 0x009;
const MANDAR: u16 = 0x016;
const LLEGA: u16 = 0x017;
/// Lo que se le suma a lo pedido en la respuesta.
const BIEN: u16 = 0x100;
const MAL: u16 = 0x110;

const USUARIO: u16 = 0x006;
const FIRMA: u16 = 0x008;
const ERROR: u16 = 0x009;
const CANAL: u16 = 0x00C;
const VIDA: u16 = 0x00D;
const QUIEN: u16 = 0x012;
const DATOS: u16 = 0x013;
const DOMINIO: u16 = 0x014;
const SELLO: u16 = 0x015;
const PRESTADA: u16 = 0x016;
const TRANSPORTE: u16 = 0x019;
/// El error de quien pregunta por una dirección que el faro ya no tiene.
const NO_ES_SUYA: u16 = 437;

fn mensaje(tipo: u16, numero: &[u8; 12]) -> Vec<u8> {
    let mut b = Vec::with_capacity(160);
    b.extend(tipo.to_be_bytes());
    b.extend([0, 0]);
    b.extend(GALLETA.to_be_bytes());
    b.extend(numero);
    b
}

fn poner(b: &mut Vec<u8>, tipo: u16, v: &[u8]) {
    b.extend(tipo.to_be_bytes());
    b.extend((v.len() as u16).to_be_bytes());
    b.extend(v);
    b.resize(b.len().next_multiple_of(4), 0);
    largo(b, 0);
}

fn largo(b: &mut [u8], falta: usize) {
    let n = (b.len() - 20 + falta) as u16;
    b[2..4].copy_from_slice(&n.to_be_bytes());
}

fn tipo(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

fn leer(b: &[u8], cual: u16) -> Option<&[u8]> {
    let mut r = b.get(20..)?;
    loop {
        let (t, n) = (r.get(..2)?, r.get(2..4)?);
        let n = usize::from(u16::from_be_bytes([n[0], n[1]]));
        let v = r.get(4..4 + n)?;
        if t == cual.to_be_bytes() {
            return Some(v);
        }
        r = r.get(4 + n.next_multiple_of(4)..)?;
    }
}

fn codigo(b: &[u8]) -> u16 {
    match leer(b, ERROR) {
        Some([_, _, cientos, resto, ..]) => u16::from(cientos & 7) * 100 + u16::from(*resto),
        _ => 0,
    }
}

fn dura(b: &[u8]) -> Duration {
    let s = leer(b, VIDA).and_then(|v| v.try_into().ok());
    Duration::from_secs(s.map_or(VIVE, u32::from_be_bytes).into())
}

fn direccion(v: &[u8]) -> Option<SocketAddrV4> {
    let [_, 1, p0, p1, ip @ ..] = v else {
        return None;
    };
    let ip = u32::from_be_bytes(ip.try_into().ok()?) ^ GALLETA;
    let puerto = u16::from_be_bytes([*p0, *p1]) ^ (GALLETA >> 16) as u16;
    Some(SocketAddrV4::new(ip.into(), puerto))
}

fn tapada(a: SocketAddrV4) -> [u8; 8] {
    let p = (a.port() ^ (GALLETA >> 16) as u16).to_be_bytes();
    let ip = (u32::from(*a.ip()) ^ GALLETA).to_be_bytes();
    [0, 1, p[0], p[1], ip[0], ip[1], ip[2], ip[3]]
}

/// El protocolo lo pide para juntar usuario, dominio y clave. No protege nada más: los pases duran unas horas.
fn md5(m: &[u8]) -> [u8; 16] {
    const GIROS: [[u32; 4]; 4] = [
        [7, 12, 17, 22],
        [5, 9, 14, 20],
        [4, 11, 16, 23],
        [6, 10, 15, 21],
    ];
    let mut e = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    let mut t = m.to_vec();
    t.push(0x80);
    t.resize((t.len() + 8).next_multiple_of(64) - 8, 0);
    t.extend((m.len() as u64 * 8).to_le_bytes());
    for trozo in t.as_chunks::<64>().0 {
        let w = trozo.as_chunks::<4>().0;
        let [mut a, mut b, mut c, mut d] = e;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), 5 * i + 1),
                2 => (b ^ c ^ d, 3 * i + 5),
                _ => (c ^ (b | !d), 7 * i),
            };
            let k = (((i + 1) as f64).sin().abs() * 4_294_967_296.0) as u32;
            let s = a
                .wrapping_add(f)
                .wrapping_add(k)
                .wrapping_add(u32::from_le_bytes(w[g % 16]));
            (a, d, c, b) = (d, c, b, b.wrapping_add(s.rotate_left(GIROS[i / 16][i % 4])));
        }
        for (x, y) in e.iter_mut().zip([a, b, c, d]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut r = [0; 16];
    for (x, y) in r.as_chunks_mut::<4>().0.iter_mut().zip(e) {
        *x = y.to_le_bytes();
    }
    r
}

// --- El pase ---

/// Permiso temporal para pedir una dirección. Lo reparte el servicio de la carpeta `faro/`.
#[derive(Clone)]
pub struct Pase {
    nombre: String,
    puerto: u16,
    usuario: String,
    clave: String,
    pub dura: Duration,
}
impl fmt::Debug for Pase {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Pase")
    }
}
impl Pase {
    /// Cuatro renglones: `servidor:puerto`, usuario, clave y los segundos que sirve.
    pub fn leer(s: &str) -> Option<Pase> {
        let mut r = s.lines().map(str::trim);
        let mut uno = || r.next().filter(|s| (1..=512).contains(&s.len()));
        let (nombre, puerto) = uno()?.rsplit_once(':')?;
        Some(Pase {
            nombre: Some(nombre).filter(|n| !n.is_empty())?.to_owned(),
            puerto: puerto.parse().ok().filter(|p| *p != 0)?,
            usuario: uno()?.to_owned(),
            clave: uno()?.to_owned(),
            dura: Duration::from_secs(uno()?.parse::<u32>().ok()?.into()),
        })
    }
}

type Futuro<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// De dónde salen los pases. Este crate no habla con páginas web: se lo da el programa.
#[derive(Clone)]
pub struct Pases(Arc<dyn Fn() -> Futuro<Option<Pase>> + Send + Sync>);
impl fmt::Debug for Pases {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Pases")
    }
}
impl Pases {
    pub fn de<F: Future<Output = Option<Pase>> + Send + 'static>(
        pide: impl Fn() -> F + Send + Sync + 'static,
    ) -> Pases {
        Pases(Arc::new(move || Box::pin(pide())))
    }
    /// El que sigue, a la mitad de la vida del que se usa. Si no lo dan, insiste cada minuto.
    async fn siguiente(&self, dura: Duration) -> Pase {
        sleep(dura / 2).await;
        loop {
            if let Some(p) = (self.0)().await {
                return p;
            }
            sleep(Duration::from_secs(60)).await;
        }
    }
}

struct Credencial {
    usuario: String,
    clave: String,
    dominio: Vec<u8>,
    sello: Vec<u8>,
    llave: [u8; 16],
}
impl Credencial {
    /// El faro dice su dominio y un sello que caduca: con eso se firma lo que sigue.
    fn aprender(&mut self, b: &[u8]) -> bool {
        let Some(sello) = leer(b, SELLO) else {
            return false;
        };
        self.sello = sello.to_vec();
        if let Some(d) = leer(b, DOMINIO) {
            self.dominio = d.to_vec();
        }
        self.mezclar();
        true
    }
    /// Otro pase para la misma dirección: el dominio y el sello son del faro, no del pase.
    fn cambiar(&mut self, pase: Pase) {
        (self.usuario, self.clave) = (pase.usuario, pase.clave);
        self.mezclar();
    }
    fn mezclar(&mut self) {
        let junto = [
            self.usuario.as_bytes(),
            &self.dominio,
            self.clave.as_bytes(),
        ]
        .join(&b':');
        self.llave = md5(&junto);
    }
    fn firmar(&self, b: &mut Vec<u8>) {
        poner(b, USUARIO, self.usuario.as_bytes());
        poner(b, DOMINIO, &self.dominio);
        poner(b, SELLO, &self.sello);
        let f = firma(b, &self.llave);
        poner(b, FIRMA, &f);
    }
}

/// Se firma como si la firma ya estuviera puesta.
fn firma(b: &mut [u8], llave: &[u8; 16]) -> [u8; 20] {
    largo(b, 24);
    let k = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, llave);
    let mut f = [0; 20];
    f.copy_from_slice(hmac::sign(&k, b).as_ref());
    f
}

// --- La dirección ---

struct Salida {
    afuera: UdpSocket,
    semilla: [u8; 32],
    van: AtomicU64,
}
impl Salida {
    /// Con él se reconoce cada respuesta: nadie de fuera lo puede adivinar.
    fn numero(&self) -> [u8; 12] {
        let n = self.van.fetch_add(1, Relaxed).to_le_bytes();
        let mut r = [0; 12];
        r.copy_from_slice(&blake3::keyed_hash(&self.semilla, &n).as_bytes()[..12]);
        r
    }

    async fn preguntar(&self, m: &[u8], numero: &[u8; 12]) -> Option<Vec<u8>> {
        let mut b = vec![0; PAQUETE];
        for vez in 0..3 {
            let _ = self.afuera.send(m).await;
            let fin = tokio::time::Instant::now() + Duration::from_millis(400 << vez);
            while let Ok(r) = timeout_at(fin, self.afuera.recv(&mut b)).await {
                match r {
                    Ok(n) if n >= 20 && b[8..20] == numero[..] => {
                        b.truncate(n);
                        return Some(b);
                    }
                    Ok(_) => {}
                    Err(_) => sleep(Duration::from_millis(20)).await,
                }
            }
        }
        None
    }
}

/// La puerta por la que entra a iroh lo de una persona, y por la que sale lo que iroh le contesta.
struct Vecino {
    casa: Arc<UdpSocket>,
    /// 0 hasta que el faro acepta el canal, que ahorra 32 bytes por paquete.
    canal: Arc<AtomicU16>,
    numero: u16,
    renovar: Instant,
    oido: Instant,
    lee: JoinHandle<()>,
}
impl Drop for Vecino {
    fn drop(&mut self) {
        self.lee.abort();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Que {
    Renovar,
    Permitir(Ipv4Addr),
    Canal(SocketAddrV4, u16),
}
struct Pendiente {
    numero: [u8; 12],
    que: Que,
    bytes: Vec<u8>,
    veces: u8,
    toca: Instant,
    /// Sellos vencidos seguidos: si no sirve ni el nuevo, el pase se acabó.
    rechazos: u8,
}

pub(crate) struct Prestada {
    pub(crate) direccion: SocketAddrV4,
    salida: Arc<Salida>,
    cred: Credencial,
    registro: Arc<Registro>,
    /// Dónde escucha iroh en esta PC.
    a_iroh: SocketAddr,
    prueba: bool,
    vecinos: HashMap<SocketAddrV4, Vecino>,
    canales: HashMap<u16, SocketAddrV4>,
    siguiente: u16,
    permisos: HashMap<Ipv4Addr, Instant>,
    /// A quiénes les hace falta ahora.
    lejos: Vec<Ipv4Addr>,
    pendientes: Vec<Pendiente>,
    renovar: Instant,
    revisada: Instant,
}

impl Prestada {
    pub(crate) async fn pedir(
        pase: &Pase,
        a_iroh: SocketAddr,
        registro: Arc<Registro>,
        prueba: bool,
    ) -> Option<Prestada> {
        let busca = lookup_host((pase.nombre.as_str(), pase.puerto));
        let ip = timeout(Duration::from_secs(5), busca)
            .await
            .ok()?
            .ok()?
            .find(SocketAddr::is_ipv4)?
            .ip();
        for puerto in [pase.puerto, OTRO_PUERTO] {
            let afuera = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
            afuera.connect((ip, puerto)).await.ok()?;
            let mut semilla = [0; 32];
            semilla.copy_from_slice(&Llave::nueva().secreto()[..]);
            let salida = Arc::new(Salida {
                afuera,
                semilla,
                van: AtomicU64::new(0),
            });
            let mut cred = Credencial {
                usuario: pase.usuario.clone(),
                clave: pase.clave.clone(),
                dominio: vec![],
                sello: vec![],
                llave: [0; 16],
            };
            for _ in 0..4 {
                let numero = salida.numero();
                let mut m = mensaje(PEDIR, &numero);
                poner(&mut m, TRANSPORTE, &[17, 0, 0, 0]);
                poner(&mut m, VIDA, &VIVE.to_be_bytes());
                if !cred.sello.is_empty() {
                    cred.firmar(&mut m);
                }
                let Some(r) = salida.preguntar(&m, &numero).await else {
                    break;
                };
                if tipo(&r) == PEDIR | BIEN {
                    return Some(Prestada {
                        direccion: leer(&r, PRESTADA).and_then(direccion)?,
                        salida,
                        cred,
                        registro,
                        a_iroh,
                        prueba,
                        vecinos: HashMap::new(),
                        canales: HashMap::new(),
                        siguiente: 0x4000,
                        permisos: HashMap::new(),
                        lejos: vec![],
                        pendientes: vec![],
                        renovar: Instant::now() + dura(&r) / 2,
                        revisada: Instant::now(),
                    });
                }
                if !matches!(codigo(&r), 401 | 438) || !cred.aprender(&r) {
                    info!("faro cercano: no prestó una dirección ({})", codigo(&r));
                    return None;
                }
            }
        }
        info!("faro cercano: no contesta");
        None
    }

    /// Hasta que a nadie le haga falta, el faro ya no la reconozca, o el pase se acabe sin otro con qué seguir.
    pub(crate) async fn vivir(&mut self, pases: &Pases, dura: Duration) {
        let (salida, registro) = (self.salida.clone(), self.registro.clone());
        // Uno más grande que el espacio da error en Windows: que nadie frene a los demás mandando de esos.
        let mut b = vec![0; 1 << 16];
        let mut pulso = interval(PULSO);
        pulso.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let hasta = |dura: Duration| Instant::now() + dura - dura / 20;
        let (mut vence, mut otro) = (hasta(dura), Box::pin(pases.siguiente(dura)));
        while Instant::now() < vence {
            let sigue = tokio::select! {
                r = salida.afuera.recv(&mut b) => match r {
                    Ok(n) => self.llego(&b[..n]).await,
                    Err(_) => {
                        sleep(Duration::from_millis(20)).await;
                        true
                    }
                },
                _ = pulso.tick() => self.latir().await,
                // La PC cambió de red, o el faro la olvidó: la renovación lo dice. De paso, el módem no cierra el hueco por donde llega todo.
                () = registro.falta_faro.notified() => {
                    if self.revisada.elapsed() >= REVISAR_CADA {
                        (self.revisada, self.renovar) = (Instant::now(), Instant::now());
                    }
                    true
                }
                pase = &mut otro => {
                    (vence, otro) = (hasta(pase.dura), Box::pin(pases.siguiente(pase.dura)));
                    self.cred.cambiar(pase);
                    self.renovar = Instant::now();
                    true
                }
            };
            if !sigue {
                return;
            }
        }
    }

    async fn llego(&mut self, b: &[u8]) -> bool {
        if b.len() >= 4 && b[0] >> 6 == 1 {
            let n = usize::from(u16::from_be_bytes([b[2], b[3]]));
            if let (Some(q), Some(datos)) = (self.canales.get(&tipo(b)), b.get(4..4 + n)) {
                self.a_casa(*q, datos).await;
            }
            return true;
        }
        if b.len() < 20 || b[4..8] != GALLETA.to_be_bytes() {
            return true;
        }
        if tipo(b) != LLEGA {
            return self.contesto(b).await;
        }
        if let (Some(q), Some(datos)) = (leer(b, QUIEN).and_then(direccion), leer(b, DATOS)) {
            self.a_casa(q, datos).await;
        }
        true
    }

    async fn a_casa(&mut self, quien: SocketAddrV4, datos: &[u8]) {
        if !self.vecinos.contains_key(&quien) {
            let de_ahi = self.vecinos.keys().filter(|v| v.ip() == quien.ip());
            if de_ahi.count() >= VECINOS_POR_CASA
                || self.vecinos.len() >= VECINOS
                || !self.lejos.contains(quien.ip())
            {
                return;
            }
            let Some(casa) = abrir_casa(self.a_iroh).await else {
                return;
            };
            if let Ok(a) = casa.local_addr() {
                self.registro.prestar(a);
            }
            let (casa, canal) = (Arc::new(casa), Arc::new(AtomicU16::new(0)));
            let sale = hacia_afuera(casa.clone(), self.salida.clone(), quien, canal.clone());
            // El faro recuerda diez minutos qué canal le tocó a cada quien y no acepta otro: si ya tuvo uno, es el mismo.
            let suyo = self.canales.iter().find(|(_, a)| **a == quien);
            let (numero, ahora) = (suyo.map_or(self.siguiente, |(n, _)| *n), Instant::now());
            if numero == self.siguiente {
                self.siguiente = if numero == 0x4FFF { 0x4000 } else { numero + 1 };
            }
            self.canales.insert(numero, quien);
            let v = Vecino {
                casa,
                canal,
                numero,
                renovar: ahora + RENOVAR_CADA,
                oido: ahora,
                lee: tokio::spawn(sale),
            };
            self.vecinos.insert(quien, v);
            self.preguntar(Que::Canal(quien, numero), 0).await;
        }
        if let Some(v) = self.vecinos.get_mut(&quien) {
            v.oido = Instant::now();
            let _ = v.casa.send(datos).await;
        }
    }

    async fn preguntar(&mut self, que: Que, rechazos: u8) {
        let numero = self.salida.numero();
        let mut b = match que {
            Que::Renovar => {
                let mut b = mensaje(RENOVAR, &numero);
                poner(&mut b, VIDA, &VIVE.to_be_bytes());
                b
            }
            Que::Permitir(ip) => {
                let mut b = mensaje(PERMITIR, &numero);
                poner(&mut b, QUIEN, &tapada(SocketAddrV4::new(ip, 0)));
                b
            }
            Que::Canal(a, n) => {
                let (mut b, n) = (mensaje(ABRIR_CANAL, &numero), n.to_be_bytes());
                poner(&mut b, CANAL, &[n[0], n[1], 0, 0]);
                poner(&mut b, QUIEN, &tapada(a));
                b
            }
        };
        self.cred.firmar(&mut b);
        let _ = self.salida.afuera.send(&b).await;
        self.pendientes.push(Pendiente {
            numero,
            que,
            bytes: b,
            veces: 1,
            toca: Instant::now() + REPETIR,
            rechazos,
        });
    }

    /// `false`: el faro ya no reconoce la dirección.
    async fn contesto(&mut self, b: &[u8]) -> bool {
        let Some(i) = self.pendientes.iter().position(|p| b[8..20] == p.numero) else {
            return true;
        };
        let Pendiente { que, rechazos, .. } = self.pendientes.swap_remove(i);
        let ahora = Instant::now();
        let mal = tipo(b) & MAL == MAL;
        if mal && matches!(codigo(b), 401 | 438) && rechazos < 4 && self.cred.aprender(b) {
            self.preguntar(que, rechazos + 1).await;
            return true;
        }
        if mal && (que == Que::Renovar || codigo(b) == NO_ES_SUYA) {
            return false;
        }
        match que {
            Que::Renovar => self.renovar = ahora + dura(b) / 2,
            Que::Permitir(ip) => {
                let sirve = if mal { NO_SE_DIO } else { RENOVAR_CADA };
                self.permisos.insert(ip, ahora + sirve);
            }
            Que::Canal(a, n) => {
                if let Some(v) = self.vecinos.get_mut(&a) {
                    v.canal.store(if mal { 0 } else { n }, Relaxed);
                    v.renovar = ahora + RENOVAR_CADA;
                }
            }
        }
        true
    }

    /// Lo que toca cada poco: repetir lo que no contestaron, renovar y dejar pasar a quien le hace falta.
    async fn latir(&mut self) -> bool {
        let (ahora, mut sin_respuesta) = (Instant::now(), false);
        for p in self.pendientes.iter_mut().filter(|p| p.toca <= ahora) {
            if p.veces >= VECES {
                sin_respuesta |= p.que == Que::Renovar;
                continue;
            }
            let _ = self.salida.afuera.send(&p.bytes).await;
            p.toca = ahora + REPETIR * u32::from(p.veces);
            p.veces += 1;
        }
        self.lejos = self.registro.ips_lejos(ahora, self.prueba);
        if sin_respuesta || self.lejos.is_empty() {
            return false;
        }
        self.pendientes
            .retain(|p| p.veces < VECES || p.toca > ahora);

        let lejos = &self.lejos;
        self.vecinos
            .retain(|a, v| v.oido.elapsed() < CALLADO && lejos.contains(a.ip()));
        let mut toca: Vec<Que> = (lejos.iter().copied())
            .filter(|ip| self.permisos.get(ip).is_none_or(|t| *t <= ahora))
            .map(Que::Permitir)
            .collect();
        toca.extend(
            self.vecinos
                .iter()
                .filter(|(_, v)| v.renovar <= ahora)
                .map(|(a, v)| Que::Canal(*a, v.numero)),
        );
        if self.renovar <= ahora {
            toca.push(Que::Renovar);
        }
        for que in toca {
            if !self.pendientes.iter().any(|p| p.que == que) {
                self.preguntar(que, 0).await;
            }
        }
        true
    }
}

/// Solo habla con iroh: otro programa de esta PC no puede meter nada por aquí.
async fn abrir_casa(a_iroh: SocketAddr) -> Option<UdpSocket> {
    let s = UdpSocket::bind((a_iroh.ip(), 0)).await.ok()?;
    s.connect(a_iroh).await.ok()?;
    Some(s)
}

async fn hacia_afuera(
    casa: Arc<UdpSocket>,
    salida: Arc<Salida>,
    quien: SocketAddrV4,
    canal: Arc<AtomicU16>,
) {
    let mut b = vec![0; PAQUETE];
    loop {
        let Ok(n) = casa.recv(&mut b[4..]).await else {
            sleep(Duration::from_millis(20)).await;
            continue;
        };
        let _ = match canal.load(Relaxed) {
            0 => {
                let mut m = mensaje(MANDAR, &salida.numero());
                poner(&mut m, QUIEN, &tapada(quien));
                poner(&mut m, DATOS, &b[4..4 + n]);
                salida.afuera.send(&m).await
            }
            c => {
                b[..2].copy_from_slice(&c.to_be_bytes());
                b[2..4].copy_from_slice(&(n as u16).to_be_bytes());
                salida.afuera.send(&b[..4 + n]).await
            }
        };
    }
}

/// Mientras viva el cable: si con alguien no hay camino directo, pide una dirección y se la da a iroh.
pub(crate) async fn atender(ep: Endpoint, registro: Arc<Registro>, pases: Pases, prueba: bool) {
    let Some(a_iroh) = ep.bound_sockets().into_iter().find(SocketAddr::is_ipv4) else {
        return;
    };
    let a_iroh = match a_iroh.ip().is_unspecified() {
        true => (Ipv4Addr::LOCALHOST, a_iroh.port()).into(),
        false => a_iroh,
    };
    let mut espera = 60;
    loop {
        registro.falta_faro.notified().await;
        let empezo = Instant::now();
        // Un aviso viejo, o de alguien a quien no serviría de nada.
        if registro.ips_lejos(empezo, prueba).is_empty() {
            continue;
        }
        let pase = (pases.0)().await;
        if pase.is_none() {
            info!("faro cercano: no hay pase");
        } else if let Some(pase) = pase
            && let Some(mut p) = Prestada::pedir(&pase, a_iroh, registro.clone(), prueba).await
        {
            info!("faro cercano: listo en {} ms", empezo.elapsed().as_millis());
            let a = SocketAddr::from(p.direccion);
            registro.prestar(a);
            ep.add_external_addr(a).await;
            p.vivir(&pases, pase.dura).await;
            ep.remove_external_addr(&a).await;
            info!(
                "faro cercano: devuelto a los {} s",
                empezo.elapsed().as_secs()
            );
        }
        // Mientras tanto la partida sigue por los faros de siempre.
        espera = otra_espera(espera, empezo.elapsed() > Duration::from_secs(30));
        sleep(Duration::from_secs(espera)).await;
    }
}

/// Segundos hasta volver a pedirla. Si la última sirvió, quizá solo se fue el internet: se insiste pronto, y luego cada vez menos. Quien
/// nunca logró una espera un minuto.
fn otra_espera(antes: u64, vivio: bool) -> u64 {
    if vivio { 1 } else { (antes * 4).min(60) }
}

/// Las direcciones de Cloudflare: a quien llama, la prestada le llega como una más.
pub(crate) fn de_cloudflare(ip: IpAddr) -> bool {
    const REDES: [(u32, u32); 14] = [
        (0x6810_0000, 12),
        (0xAC40_0000, 13),
        (0xA29E_0000, 15),
        (0xC629_8000, 17),
        (0x8D65_4000, 18),
        (0x6CA2_C000, 18),
        (0xADF5_3000, 20),
        (0xBC72_6000, 20),
        (0xBE5D_F000, 20),
        (0x6715_F400, 22),
        (0x6716_C800, 22),
        (0x671F_0400, 22),
        (0xC5EA_F000, 22),
        (0x8300_4800, 22),
    ];
    let IpAddr::V4(ip) = ip.to_canonical() else {
        return false;
    };
    REDES
        .iter()
        .any(|(red, n)| u32::from(ip) >> (32 - n) == red >> (32 - n))
}

#[cfg(test)]
#[path = "pruebas/prestada.rs"]
mod pruebas;
