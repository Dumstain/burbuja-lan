//! Quién puede estar conectado y quién lo está. La puerta y el cable comparten estas reglas.
use crate::{cierre::Motivo, prestada::de_cloudflare, senas::privada};
use comun::Id;
use iroh::endpoint::{Connection, WeakConnectionHandle};
use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::sync::Notify;

/// Conexiones entrantes a la vez de una misma persona conocida: deja sitio a quien vuelve antes de que se note
/// que la anterior murió.
const POR_CONOCIDO: usize = 3;
/// Direcciones que se recuerdan de cada persona permitida en el cable.
const IPS_POR_PERSONA: usize = 32;
/// Mientras no haya camino directo se avisa cada pocos segundos. Con este rato sin avisos, ya no le hace falta el faro cercano.
const SIGUE_LEJOS: Duration = Duration::from_secs(60);

/// Lo que se le aguanta a quien toca la puerta.
#[derive(Clone, Copy, Debug)]
pub struct Limites {
    /// Desconocidos conectados a la vez.
    pub desconocidos: usize,
    /// Tiempo que puede estar un desconocido sin que haya un solo mensaje entero.
    pub callado: Duration,
    /// Tiempo que puede quedarse un desconocido que llamó, diga lo que diga.
    pub vida: Duration,
    /// Bytes por mensaje con quien no es amigo.
    pub mensaje_desconocido: usize,
    /// Bytes por mensaje con un amigo o con alguien de la sala.
    pub mensaje_amigo: usize,
}
impl Default for Limites {
    fn default() -> Self {
        Limites {
            desconocidos: 16,
            callado: Duration::from_secs(60),
            vida: Duration::from_secs(120),
            mensaje_desconocido: 4 * 1024,
            mensaje_amigo: 256 * 1024,
        }
    }
}

/// Lo que se sabe de una conexión y cambia mientras vive.
pub(crate) struct Ficha {
    conocido: AtomicBool,
    limites: Limites,
    nacio: Instant,
    /// Cuándo dijo algo por última vez la otra persona. Lo que se le manda no cuenta.
    hablo: Mutex<Instant>,
    motivo: OnceLock<Motivo>,
    /// Se decidió cortarla antes de que terminara de saludar.
    fuera: Notify,
}

impl Ficha {
    pub(crate) fn conocido(&self) -> bool {
        self.conocido.load(Relaxed)
    }
    pub(crate) fn tope(&self) -> usize {
        if self.conocido() {
            self.limites.mensaje_amigo
        } else {
            self.limites.mensaje_desconocido
        }
    }
    pub(crate) fn hablo(&self) {
        *candado(&self.hablo) = Instant::now();
    }
    /// Por qué cerramos nosotros, si fuimos nosotros.
    pub(crate) fn motivo(&self) -> Option<Motivo> {
        self.motivo.get().copied()
    }
    /// Termina si se la echa mientras aún se saludan.
    pub(crate) async fn echada(&self) {
        self.fuera.notified().await
    }
    /// El primer motivo gana.
    pub(crate) fn cortar(&self, conn: &Connection, m: Motivo) {
        let _ = self.motivo.set(m);
        conn.close(m.codigo(), b"");
    }
}

struct Viva {
    turno: u64,
    id: Id,
    entrante: bool,
    ficha: Arc<Ficha>,
    /// Vacío mientras se saludan.
    conn: Option<WeakConnectionHandle>,
}

impl Viva {
    fn cortar(&self, m: Motivo) {
        match self.conn.as_ref().and_then(|c| c.upgrade()) {
            Some(c) => self.ficha.cortar(&c, m),
            None => {
                let _ = self.ficha.motivo.set(m);
                self.ficha.fuera.notify_one();
            }
        }
    }
}

#[derive(Default)]
struct Dentro {
    conocidos: HashSet<Id>,
    ips: HashMap<Id, Vec<IpAddr>>,
    /// Trajeron su propio faro: no se les pone otro.
    con_faro: HashSet<Id>,
    /// Con quién no hay camino directo, y cuándo se vio por última vez.
    lejos: HashMap<Id, Instant>,
    vivas: Vec<Viva>,
    ultimo: u64,
}

pub(crate) struct Registro {
    /// La puerta atiende a desconocidos con límites; el cable no.
    recibe_desconocidos: bool,
    limites: Limites,
    dentro: Mutex<Dentro>,
    /// Las del faro cercano: iroh las toma por directas y no lo son.
    prestadas: Mutex<HashSet<SocketAddr>>,
    /// Alguien sigue por un faro lejano.
    pub(crate) falta_faro: Notify,
    /// Milisegundos que se finge tardar entre saludar a quien llama y apuntarlo.
    #[cfg(any(test, feature = "pruebas"))]
    pub(crate) tarda: std::sync::atomic::AtomicU64,
}

/// Un sitio ocupado. Al soltarlo queda libre.
pub(crate) struct Turno {
    registro: Arc<Registro>,
    numero: u64,
    pub(crate) ficha: Arc<Ficha>,
}

pub(crate) fn candado<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Registro {
    pub(crate) fn nuevo(
        recibe_desconocidos: bool,
        limites: Limites,
        conocidos: HashSet<Id>,
    ) -> Arc<Registro> {
        let dentro = Mutex::new(Dentro {
            conocidos,
            ..Dentro::default()
        });
        Arc::new(Registro {
            recibe_desconocidos,
            limites,
            dentro,
            prestadas: Mutex::default(),
            falta_faro: Notify::new(),
            #[cfg(any(test, feature = "pruebas"))]
            tarda: Default::default(),
        })
    }

    pub(crate) fn conoce(&self, id: &Id) -> bool {
        candado(&self.dentro).conocidos.contains(id)
    }
    pub(crate) fn conocidos(&self) -> Vec<Id> {
        candado(&self.dentro).conocidos.iter().copied().collect()
    }
    /// Alguna persona permitida ha usado esa IP o la puso en sus señas.
    pub(crate) fn conoce_ip(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        candado(&self.dentro).ips.values().any(|v| v.contains(&ip))
    }
    /// No hace nada si esa persona ya no está permitida.
    pub(crate) fn recordar_ip(&self, id: &Id, ip: IpAddr) {
        let mut d = candado(&self.dentro);
        if !d.conocidos.contains(id) {
            return;
        }
        let (v, ip) = (d.ips.entry(*id).or_default(), ip.to_canonical());
        if v.len() < IPS_POR_PERSONA && !v.contains(&ip) {
            v.push(ip);
        }
    }

    pub(crate) fn trae_faro(&self, id: &Id, trae: bool) {
        let suyos = &mut candado(&self.dentro).con_faro;
        if trae {
            suyos.insert(*id);
        } else {
            suyos.remove(id);
        }
    }
    /// Con esa persona no hay camino directo. `falta`: tampoco va por el faro cercano, y toca pedirlo aquí. Sin saber ninguna IP suya no serviría: va en
    /// Oculta, o es su segundo cable, que solo usa su faro.
    pub(crate) fn lejos(&self, id: &Id, falta: bool) {
        let mut d = candado(&self.dentro);
        d.lejos.insert(*id, Instant::now());
        if falta && d.ips.contains_key(id) {
            self.falta_faro.notify_one();
        }
    }
    /// Desde dónde escriben las personas sin camino directo, las únicas a las que se les abre el faro cercano. No sale nadie que vaya en
    /// Oculta, porque de esa persona no se sabe ninguna IP, ni quien trajo su propio faro, porque ya eligió. Tampoco van las direcciones que se
    /// repiten en todas las casas.
    pub(crate) fn ips_lejos(&self, ahora: Instant, prueba: bool) -> Vec<Ipv4Addr> {
        let d = candado(&self.dentro);
        let sigue = |id: &Id, t: &Instant| {
            ahora.saturating_duration_since(*t) < SIGUE_LEJOS && !d.con_faro.contains(id)
        };
        let mut v: Vec<Ipv4Addr> = (d.lejos.iter())
            .filter(|(id, t)| sigue(id, t))
            .filter_map(|(id, _)| d.ips.get(id))
            .flatten()
            .filter_map(|ip| match ip {
                IpAddr::V4(v) if prueba || !(privada(*ip) || v.is_loopback()) => Some(*v),
                _ => None,
            })
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    pub(crate) fn prestar(&self, a: SocketAddr) {
        candado(&self.prestadas).insert(a);
    }
    /// La dirección que nos prestaron, o una de las puertas por las que entra lo que llega a ella.
    pub(crate) fn es_puerta(&self, a: SocketAddr) -> bool {
        candado(&self.prestadas).contains(&SocketAddr::new(a.ip().to_canonical(), a.port()))
    }
    /// Quien usa WARP también sale por la red de Cloudflare y sí llega directo: su IP viene en sus señas, y la prestada nunca.
    pub(crate) fn es_prestada(&self, a: SocketAddr) -> bool {
        self.es_puerta(a) || (de_cloudflare(a.ip()) && !self.conoce_ip(a.ip()))
    }

    pub(crate) fn poner(&self, conocidos: HashSet<Id>) {
        let mut d = candado(&self.dentro);
        d.conocidos = conocidos;
        self.aplicar(&mut d);
    }
    pub(crate) fn agregar(&self, id: Id) {
        let mut d = candado(&self.dentro);
        d.conocidos.insert(id);
        self.aplicar(&mut d);
    }
    pub(crate) fn quitar(&self, id: &Id) {
        let mut d = candado(&self.dentro);
        d.conocidos.remove(id);
        self.aplicar(&mut d);
    }
    fn aplicar(&self, d: &mut Dentro) {
        let Dentro {
            conocidos,
            ips,
            con_faro,
            lejos,
            vivas,
            ..
        } = d;
        ips.retain(|id, _| conocidos.contains(id));
        con_faro.retain(|id| conocidos.contains(id));
        lejos.retain(|id, _| conocidos.contains(id));
        for v in vivas {
            let conocido = conocidos.contains(&v.id);
            v.ficha.conocido.store(conocido, Relaxed);
            if !conocido && !self.recibe_desconocidos {
                v.cortar(Motivo::NoPermitido);
            }
        }
    }

    /// Pide sitio para una conexión con `id`. `None`: no se le permite, o ya no caben más.
    pub(crate) fn turno(self: &Arc<Self>, id: Id, entrante: bool) -> Option<Turno> {
        let mut d = candado(&self.dentro);
        let conocido = d.conocidos.contains(&id);
        if !conocido && !self.recibe_desconocidos {
            return None;
        }
        if entrante {
            let entrantes = || d.vivas.iter().filter(|v| v.entrante);
            // Uno de más por persona: al confirmarse, la conexión nueva desplaza a la vieja.
            let de_esa = entrantes().filter(|v| v.id == id).count();
            let caben = if conocido { POR_CONOCIDO } else { 1 };
            if de_esa > caben {
                return None;
            }
            let mut extranos =
                entrantes().filter(|v| !v.ficha.conocido() && v.ficha.motivo().is_none());
            // Quien ya ocupa un sitio puede volver a llamar aunque esté lleno: va a dejar el que tenía. Si no, sale el
            // más antiguo: las llaves son gratis, y rechazar al nuevo dejaría que unas pocas taparan la puerta.
            if !conocido && de_esa == 0 && extranos.clone().count() >= self.limites.desconocidos {
                extranos.next()?.cortar(Motivo::Callado);
            }
        }
        d.ultimo += 1;
        let numero = d.ultimo;
        let ficha = Arc::new(Ficha {
            conocido: AtomicBool::new(conocido),
            limites: self.limites,
            nacio: Instant::now(),
            hablo: Mutex::new(Instant::now()),
            motivo: OnceLock::new(),
            fuera: Notify::new(),
        });
        d.vivas.push(Viva {
            turno: numero,
            id,
            entrante,
            ficha: ficha.clone(),
            conn: None,
        });
        Some(Turno {
            registro: self.clone(),
            numero,
            ficha,
        })
    }

    /// Cierra a los desconocidos que llevan demasiado sin decir nada, o demasiado ocupando un sitio.
    pub(crate) fn despedir_callados(&self) {
        let Limites { callado, vida, .. } = self.limites;
        for v in &candado(&self.dentro).vivas {
            let harto = candado(&v.ficha.hablo).elapsed() >= callado
                || (v.entrante && v.ficha.nacio.elapsed() >= vida);
            if !v.ficha.conocido() && harto {
                v.cortar(Motivo::Callado);
            }
        }
    }
}

impl Turno {
    /// Ata la conexión ya identificada a su sitio, que se libera solo cuando la conexión muera. `None` si mientras
    /// se saludaban dejó de estar permitida.
    pub(crate) fn confirmar(self, conn: &Connection) -> Option<Arc<Ficha>> {
        let ficha = self.ficha.clone();
        {
            let mut d = candado(&self.registro.dentro);
            let debil = conn.weak_handle();
            let v = d.vivas.iter_mut().find(|v| v.turno == self.numero)?;
            v.conn = Some(debil.clone());
            let (id, entrante) = (v.id, v.entrante);
            let conocido = d.conocidos.contains(&id);
            ficha.conocido.store(conocido, Relaxed);
            if ficha.motivo().is_some() || (!conocido && !self.registro.recibe_desconocidos) {
                drop(d);
                ficha.cortar(conn, ficha.motivo().unwrap_or(Motivo::NoPermitido));
                return None;
            }
            if entrante {
                let caben = if conocido { POR_CONOCIDO } else { 1 };
                let suyas: Vec<&Viva> = d
                    .vivas
                    .iter()
                    .filter(|v| v.id == id && v.entrante && v.conn.is_some())
                    .collect();
                for vieja in suyas.iter().take(suyas.len().saturating_sub(caben)) {
                    vieja.cortar(Motivo::Reemplazado);
                }
            }
        }
        let fin = conn.weak_handle().closed();
        tokio::spawn(async move {
            fin.await;
            drop(self);
        });
        Some(ficha)
    }
}

impl Drop for Turno {
    fn drop(&mut self) {
        candado(&self.registro.dentro)
            .vivas
            .retain(|v| v.turno != self.numero);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use tokio::time::timeout;

    /// Quien todavía se está saludando también suelta su sitio, sin esperar a que se le agote el tiempo.
    #[tokio::test]
    async fn al_llenarse_sale_el_mas_antiguo() {
        let limites = Limites {
            desconocidos: 2,
            ..Limites::default()
        };
        let amigo = Id([200; 32]);
        let r = Registro::nuevo(true, limites, [amigo].into_iter().collect());
        let suyo = r.turno(amigo, true).unwrap();
        let turnos: Vec<Turno> = (0..100u8)
            .map(|n| r.turno(Id([n; 32]), true).unwrap())
            .collect();
        for (n, t) in turnos.iter().enumerate() {
            let echada = timeout(Duration::from_millis(1), t.ficha.echada()).await;
            assert_eq!(echada.is_ok(), n < 98, "{n}");
        }
        assert_eq!(suyo.ficha.motivo(), None);
        drop(turnos);
        assert_eq!(candado(&r.dentro).vivas.len(), 1);
    }
}
