//! La conexión entre dos cables: conversación de control y paquetes del juego.
use crate::{
    Hilo, Puentes, Senas,
    cierre::{Cierre, Error, Motivo},
    puentes::nombre_corto,
    registro::{Ficha, Registro},
    trozos::{self, Armador, Paquete},
};
use bytes::Bytes;
use comun::{Id, api::Camino};
use iroh::{
    TransportAddr,
    endpoint::{Connection, PathId, SendDatagramError, WeakConnectionHandle},
};
use n0_future::StreamExt;
use std::{
    collections::VecDeque,
    net::IpAddr,
    sync::{
        Arc,
        atomic::{AtomicU16, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::{Mutex, watch},
    time::interval_at,
};

/// Datagramas que se recogen de una vez.
const TANDA: usize = 32;
/// Rato sin camino directo antes de pedir el faro cercano. Si se puede ir directo, para entonces ya se sabe.
const SIN_DIRECTO: Duration = Duration::from_secs(4);
/// Los caminos se numeran según se abren; el que se pierde es siempre de los primeros.
const PRIMEROS_CAMINOS: u32 = 16;

/// Lo que se avisa de un enlace. Ver [`Enlace::avisos`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EstadoEnlace {
    /// `Directo`, `Puente`, o `Buscando` si en este momento no hay ninguno. Al cerrarse, `Perdido`.
    pub camino: Camino,
    /// Ya terminó, y por qué.
    pub cierre: Option<Cierre>,
}

/// Foto de cómo va el enlace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vista {
    pub camino: Camino,
    /// Por el faro cercano. Para quien mira es un faro como los demás, y por eso `camino` dice `Puente`.
    pub cercano: bool,
    pub ida_y_vuelta: Option<Duration>,
    /// Bytes de paquetes del juego recibidos desde que se abrió. No cuenta cifrado ni control.
    pub entrada: u64,
    pub salida: u64,
    /// Lo que ha llegado de la otra punta, contando lo que solo mantiene vivo el enlace: mientras esté ahí sube cada segundo.
    /// Es la forma de notar que calló mucho antes de que se dé por cortado.
    pub oidos: u64,
}

struct Receptor {
    armador: Armador,
    listos: VecDeque<Paquete>,
}

/// Enlace con otra persona de la sala. Se puede compartir con `Arc`; al soltarlo se corta.
pub struct Enlace {
    control: Hilo,
    receptor: Mutex<Receptor>,
    siguiente: AtomicU16,
    entrada: AtomicU64,
    salida: AtomicU64,
    avisos: watch::Receiver<EstadoEnlace>,
    registro: Arc<Registro>,
}

impl Enlace {
    pub(crate) async fn abrir(
        conn: Connection,
        ficha: Arc<Ficha>,
        registro: Arc<Registro>,
        llame_yo: bool,
    ) -> Result<Enlace, Error> {
        let control = Hilo::abrir(conn, ficha.clone(), llame_yo).await?;
        let conn = control.conexion();
        // Primero suscribirse y luego mirar: así no se escapa un cambio entre medias.
        let cambios = conn.path_events();
        // Recién abierto siempre hay por dónde. iroh puede tener elegido el directo de una conexión anterior y no haberlo visto en esta (ver
        // `directo_sin_ver`): se quedaría «Buscando» para siempre.
        let camino = match camino_de(conn, &registro) {
            Camino::Buscando => Camino::Puente,
            c => c,
        };
        let (tx, avisos) = watch::channel(EstadoEnlace {
            camino,
            cierre: None,
        });
        tokio::spawn(vigilar(
            conn.weak_handle(),
            cambios,
            control.id(),
            registro.clone(),
            ficha,
            tx,
            llame_yo,
        ));
        Ok(Enlace {
            control,
            receptor: Mutex::new(Receptor {
                armador: Armador::default(),
                listos: VecDeque::new(),
            }),
            siguiente: AtomicU16::new(0),
            entrada: AtomicU64::new(0),
            salida: AtomicU64::new(0),
            avisos,
            registro,
        })
    }

    /// La llave de este cable de la otra persona (no la de identidad).
    pub fn id(&self) -> Id {
        self.control.id()
    }
    /// Los mensajes confiables de la sala.
    pub fn control(&self) -> &Hilo {
        &self.control
    }

    /// Manda un paquete IP de 1 a [`crate::PAQUETE_MAXIMO`] bytes. Nunca espera: si la red no da abasto se tiran los
    /// paquetes más viejos de la cola. `false`: este no salió, porque el tamaño no vale o el enlace se cerró.
    pub fn mandar_paquete(&self, para: u8, difusion: bool, datos: &[u8]) -> bool {
        let conn = self.control.conexion();
        // El tamaño que cabe puede bajar entre preguntar y mandar.
        for _ in 0..2 {
            let Some(cabe) = conn.max_datagram_size() else {
                return false;
            };
            let id = self.siguiente.fetch_add(1, Relaxed);
            let Some((mut v, n)) = trozos::partir(para, difusion, datos, cabe, id) else {
                return false;
            };
            let r = match n {
                1 => conn.send_datagram(std::mem::take(&mut v[0])),
                n => conn.send_many_datagrams(&v[..n]).map(drop),
            };
            match r {
                Ok(()) => {
                    self.salida.fetch_add(datos.len() as u64, Relaxed);
                    return true;
                }
                Err(SendDatagramError::TooLarge) => {}
                Err(_) => return false,
            }
        }
        false
    }

    /// El siguiente paquete, ya armado. Cancelar la espera no pierde ninguno. Lo que no se entiende se ignora.
    pub async fn recibir_paquete(&self) -> Result<Paquete, Cierre> {
        let mut r = self.receptor.lock().await;
        loop {
            if let Some(p) = r.listos.pop_front() {
                self.entrada.fetch_add(p.datos.len() as u64, Relaxed);
                return Ok(p);
            }
            let mut tanda: [Bytes; TANDA] = Default::default();
            let n = match self
                .control
                .conexion()
                .read_many_datagrams(&mut tanda)
                .await
            {
                Ok(n) => n,
                Err(_) => return Err(self.control.terminado().await),
            };
            let ahora = Instant::now();
            let Receptor { armador, listos } = &mut *r;
            listos.extend(
                tanda
                    .into_iter()
                    .take(n)
                    .filter_map(|d| armador.recibir(d, ahora)),
            );
        }
    }

    pub fn vista(&self) -> Vista {
        let caminos = self.control.conexion().paths();
        let elegido = caminos.iter().find(|p| p.is_selected());
        let camino = self.avisos.borrow().camino;
        Vista {
            camino,
            cercano: camino == Camino::Puente && elegido.as_ref().is_some_and(|p| p.is_ip()),
            ida_y_vuelta: elegido.map(|p| p.rtt()),
            entrada: self.entrada.load(Relaxed),
            salida: self.salida.load(Relaxed),
            oidos: self.control.conexion().stats().udp_rx.datagrams,
        }
    }

    /// Un datagrama que la otra punta ignora. Lo que se tarda se mide con lo que sale de aquí, y mientras la otra punta mande mucho, lo que mantiene vivo el
    /// enlace no sale nunca: sin esto, donde solo se recibe se queda la medida vieja.
    pub fn latir(&self) {
        let _ = self
            .control
            .conexion()
            .send_datagram(Bytes::from_static(&[0]));
    }

    /// Lo que se tardaría por el puente donde espera esa persona, si puede competir y aquí solo está de respaldo. `va`: lo que se tarda ahora. Cada quien
    /// contesta por el camino que usa: de lo que iroh mide por el puente solo la ida es suya, y la vuelta es la mitad de `va`.
    pub fn por_el_faro(&self, puentes: &Puentes, suyas: &Senas, va: Duration) -> Option<Duration> {
        let suyo = suyas.puente().filter(|u| puentes.compite(u))?;
        let caminos = self.control.conexion().paths();
        let es_ese = |a: &TransportAddr| matches!(a, TransportAddr::Relay(u) if *u == suyo);
        let faro = (caminos.iter()).find(|p| !p.is_selected() && es_ese(p.remote_addr()))?;
        Some((faro.rtt() * 2).saturating_sub(va))
    }

    /// Hay un camino directo abierto y aquí se sigue por el puente. Le pasa a quien contesta si su PC está tan ocupada que el camino se abre antes
    /// de que iroh empiece a oír sus avisos: no se entera nunca, y quien llamó no lo nota porque de su lado ya es directo. Se arregla llamándole.
    pub fn directo_sin_ver(&self) -> bool {
        let conn = self.control.conexion();
        let vistos = conn.paths();
        self.avisos.borrow().camino == Camino::Puente
            && (1..=PRIMEROS_CAMINOS)
                .map(PathId::from)
                .any(|id| conn.rtt(id).is_some() && vistos.get(id).is_none())
    }

    /// Las direcciones de la otra PC a las que se llega sin puente. No son para enseñarlas ni para el registro.
    pub fn ips_directas(&self) -> Vec<IpAddr> {
        let ip = |a: &TransportAddr| match a {
            TransportAddr::Ip(a) if !self.registro.es_prestada(*a) => Some(a.ip()),
            _ => None,
        };
        let caminos = self.control.conexion().paths();
        caminos.iter().filter_map(|p| ip(p.remote_addr())).collect()
    }

    /// Cambia con cada cambio de camino y cuando el enlace se cierra.
    pub fn avisos(&self) -> watch::Receiver<EstadoEnlace> {
        self.avisos.clone()
    }

    /// Espera a que se cierre, por lo que sea.
    pub async fn terminado(&self) -> Cierre {
        self.control.terminado().await
    }
    /// Se despide y corta. Los mensajes de control pendientes alcanzan a salir.
    pub async fn cerrar(&self) {
        self.control.cerrar().await
    }
}

/// El faro cercano es para iroh una dirección cualquiera, pero no es ir directo.
fn camino_de(conn: &Connection, registro: &Registro) -> Camino {
    match conn.paths().iter().find(|p| p.is_selected()) {
        Some(p) => match p.remote_addr() {
            TransportAddr::Ip(a) if !registro.es_prestada(*a) => Camino::Directo,
            _ => Camino::Puente,
        },
        None => Camino::Buscando,
    }
}

/// Para el registro: sin direcciones, pero que se sepa cuál de los faros. De uno propio no se dice.
pub(crate) fn por_donde(conn: &Connection, camino: Camino) -> String {
    let caminos = conn.paths();
    let elegido = caminos.iter().find(|p| p.is_selected());
    match (camino, elegido.as_ref().map(|p| p.remote_addr())) {
        (Camino::Directo, _) => "directo".into(),
        (Camino::Puente, Some(TransportAddr::Ip(_))) => "por el faro cercano".into(),
        (Camino::Puente, Some(TransportAddr::Relay(u))) if let Some(n) = nombre_corto(u) => {
            format!("por un faro lejano ({n})")
        }
        (Camino::Puente, _) => "por un faro lejano".into(),
        _ => "sin camino".into(),
    }
}

async fn vigilar(
    debil: WeakConnectionHandle,
    cambios: iroh::endpoint::PathEventStream,
    id: Id,
    registro: Arc<Registro>,
    ficha: Arc<Ficha>,
    tx: watch::Sender<EstadoEnlace>,
    llame_yo: bool,
) {
    let mut antes = String::new();
    let mut pulso = interval_at(tokio::time::Instant::now() + SIN_DIRECTO, SIN_DIRECTO);
    let mut fin = std::pin::pin!(debil.closed());
    let mut cambios = std::pin::pin!(cambios.fuse());
    loop {
        if let Some(conn) = debil.upgrade() {
            for p in conn.paths().iter() {
                if let TransportAddr::Ip(a) = p.remote_addr()
                    && !registro.es_prestada(*a)
                {
                    registro.recordar_ip(&id, a.ip());
                }
            }
            let camino = camino_de(&conn, &registro);
            let por = por_donde(&conn, camino);
            if por != antes {
                let ms = conn
                    .paths()
                    .iter()
                    .find(|p| p.is_selected())
                    .map(|p| p.rtt().as_millis());
                tracing::info!("{}: {por}, {} ms", id.corta(), ms.unwrap_or_default());
                antes = por;
            }
            // Entre un camino y otro hay un instante sin ninguno elegido: no merece un parpadeo en la pantalla.
            if camino != Camino::Buscando || conn.paths().is_empty() {
                tx.send_if_modified(|e| std::mem::replace(&mut e.camino, camino) != camino);
            }
        }
        tokio::select! {
            c = &mut fin => {
                let cierre = match c {
                    Some(c) => Cierre::de(&c.reason, ficha.motivo()),
                    None => Cierre { motivo: ficha.motivo().unwrap_or(Motivo::Adios), de_este_lado: true },
                };
                tx.send_replace(EstadoEnlace { camino: Camino::Perdido, cierre: Some(cierre) });
                return;
            }
            Some(_) = cambios.next() => {}
            // La dirección la pide quien contestó: a quien llamó se la avisa iroh, y es él quien abre los caminos. Pero si aquí ya hay una,
            // también le sirve a quien llamamos. Se sigue avisando mientras se usa, o se devolvería.
            _ = pulso.tick() => {
                if let Some(c) = debil.upgrade()
                    && camino_de(&c, &registro) == Camino::Puente
                {
                    let lejano = c.paths().iter().any(|p| p.is_selected() && !p.is_ip());
                    registro.lejos(&id, lejano && !llame_yo);
                }
            }
        }
    }
}
