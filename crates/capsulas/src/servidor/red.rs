//! Los sockets del servidor de una cápsula. Solo en la IP virtual, solo en los puertos declarados.
use super::{
    Persona, de_la_burbuja, es_aviso,
    mensajes::{Senas, TOPE_DATAGRAMA},
};
use crate::{Falla, Puerto, Resultado, puerto::siempre_cerrado};
use std::{
    collections::{HashMap, HashSet},
    io,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket, tcp::OwnedReadHalf, tcp::OwnedWriteHalf},
    sync::{mpsc, oneshot},
    task::{AbortHandle, JoinSet},
    time::sleep,
};

const TOPE_CONEXIONES: usize = 64;
const TOPE_POR_PERSONA: usize = 8;
/// Bytes que esperan a que el otro lado lea. Más que esto: ya no está leyendo.
const TOPE_COLA: usize = 1 << 20;
/// Lo que se espera a que salga lo último antes de cortar.
const DESPEDIDA: Duration = Duration::from_secs(5);

pub enum Llegada {
    Udp {
        puerto: u16,
        de: Senas,
        datos: Vec<u8>,
    },
    Conecto {
        conexion: u32,
        puerto: u16,
        de: Senas,
    },
    Tcp {
        conexion: u32,
        datos: Vec<u8>,
    },
    Cerro {
        conexion: u32,
    },
}

/// Lo que cuentan las tareas de cada socket. Una conexión nueva llega entera para darla de alta aquí.
enum Interna {
    Lista(Llegada),
    Nueva {
        puerto: u16,
        de: Senas,
        tubo: TcpStream,
    },
}

struct Conexion {
    de: Ipv4Addr,
    escribir: mpsc::UnboundedSender<Vec<u8>>,
    en_cola: Arc<AtomicUsize>,
    lector: AbortHandle,
    /// Al soltarse le avisa al que escribe que solo le queda la despedida.
    _abierta: oneshot::Sender<()>,
}
impl Drop for Conexion {
    fn drop(&mut self) {
        self.lector.abort();
    }
}

pub struct Red {
    ip: Ipv4Addr,
    udp: HashMap<u16, Arc<UdpSocket>>,
    /// Los demás de la sala: a quiénes va un aviso «a todos».
    gente: Vec<Ipv4Addr>,
    /// Puertos UDP del juego que la cápsula declaró y la persona vio al instalarla. En esta PC, un aviso solo llega a esos.
    del_juego: HashSet<u16>,
    /// De esta misma PC, quién habló primero y a qué puerto: solo a esos se les contesta.
    vecinos: HashSet<(u16, u16)>,
    conexiones: HashMap<u32, Conexion>,
    cuenta: u32,
    avisa: mpsc::Sender<Interna>,
    llegan: mpsc::Receiver<Interna>,
    /// Al soltarse, corta todas las tareas y con ellas cierra los sockets.
    tareas: JoinSet<()>,
}

impl Red {
    pub async fn abrir(ip: Ipv4Addr, puertos: &[Puerto], del_juego: &[Puerto]) -> Resultado<Red> {
        let (avisa, llegan) = mpsc::channel(256);
        let mut red = Red {
            ip,
            udp: HashMap::new(),
            gente: Vec::new(),
            del_juego: del_juego
                .iter()
                .filter(|p| p.udp)
                .map(|p| p.numero)
                .collect(),
            vecinos: HashSet::new(),
            conexiones: HashMap::new(),
            cuenta: 0,
            avisa,
            llegan,
            tareas: JoinSet::new(),
        };
        for p in puertos {
            red.abrir_puerto(*p).await.map_err(|e| {
                let (es, en) = match e.kind() {
                    io::ErrorKind::AddrInUse => (
                        "ya lo usa otro programa".to_string(),
                        "is already used by another program".to_string(),
                    ),
                    io::ErrorKind::PermissionDenied => (
                        "el sistema no deja abrirlo".to_string(),
                        "the system does not allow opening it".to_string(),
                    ),
                    otro => (
                        format!("no se pudo abrir ({otro:?})"),
                        format!("could not be opened ({otro:?})"),
                    ),
                };
                Falla::nueva(p.to_string(), es, en)
            })?;
        }
        Ok(red)
    }

    async fn abrir_puerto(&mut self, p: Puerto) -> io::Result<()> {
        let aqui = SocketAddrV4::new(self.ip, p.numero);
        let (avisa, ip, puerto) = (self.avisa.clone(), self.ip, p.numero);
        if p.udp {
            let s = Arc::new(UdpSocket::bind(aqui).await?);
            self.udp.insert(puerto, s.clone());
            self.tareas.spawn(async move {
                let mut lugar = vec![0u8; TOPE_DATAGRAMA];
                loop {
                    match s.recv_from(&mut lugar).await {
                        Ok((n, SocketAddr::V4(de))) if de_la_sala(ip, *de.ip()) => {
                            // Si no hay lugar se pierde, como en cualquier red: mejor que llegue tarde.
                            let _ = avisa.try_send(Interna::Lista(Llegada::Udp {
                                puerto,
                                de: (*de.ip(), de.port()),
                                datos: lugar[..n].to_vec(),
                            }));
                        }
                        Ok(_) => {}
                        // Windows avisa aquí de que un envío anterior no encontró a nadie. No es un error del socket.
                        Err(_) => sleep(Duration::from_millis(1)).await,
                    }
                }
            });
        } else {
            let oye = TcpListener::bind(aqui).await?;
            self.tareas.spawn(async move {
                loop {
                    match oye.accept().await {
                        Ok((tubo, SocketAddr::V4(de))) if de_la_sala(ip, *de.ip()) => {
                            if avisa
                                .send(Interna::Nueva {
                                    puerto,
                                    de: (*de.ip(), de.port()),
                                    tubo,
                                })
                                .await
                                .is_err()
                            {
                                return;
                            }
                        }
                        Ok(_) => {}
                        Err(_) => sleep(Duration::from_millis(50)).await,
                    }
                }
            });
        }
        Ok(())
    }

    /// Lo siguiente que llegó. Se puede cancelar sin perder nada.
    pub async fn llegada(&mut self) -> Llegada {
        loop {
            // `avisa` vive aquí mismo, así que el canal nunca se cierra.
            let Some(m) = self.llegan.recv().await else {
                std::future::pending().await
            };
            match m {
                Interna::Lista(Llegada::Udp { puerto, de, datos }) => {
                    if de.0 == self.ip {
                        if self.vecinos.len() >= 1024 {
                            self.vecinos.clear();
                        }
                        self.vecinos.insert((puerto, de.1));
                    }
                    return Llegada::Udp { puerto, de, datos };
                }
                // Lo que quedaba en la fila de una conexión que ya se colgó no interesa.
                Interna::Lista(
                    l @ (Llegada::Tcp { conexion, .. }
                    | Llegada::Cerro { conexion }
                    | Llegada::Conecto { conexion, .. }),
                ) => {
                    if self.conexiones.contains_key(&conexion) {
                        return l;
                    }
                }
                Interna::Nueva { puerto, de, tubo } => {
                    if let Some(conexion) = self.dar_de_alta(de.0, tubo) {
                        return Llegada::Conecto {
                            conexion,
                            puerto,
                            de,
                        };
                    }
                }
            }
        }
    }

    fn dar_de_alta(&mut self, de: Ipv4Addr, tubo: TcpStream) -> Option<u32> {
        if self.conexiones.len() >= TOPE_CONEXIONES
            || self.conexiones.values().filter(|c| c.de == de).count() >= TOPE_POR_PERSONA
        {
            return None;
        }
        let _ = tubo.set_nodelay(true);
        self.cuenta = self.cuenta.wrapping_add(1);
        let conexion = self.cuenta;
        let (lee, escribe) = tubo.into_split();
        let (escribir, cola) = mpsc::unbounded_channel();
        let en_cola = Arc::new(AtomicUsize::new(0));
        while self.tareas.try_join_next().is_some() {} // recoge las que ya acabaron
        let (_abierta, colgada) = oneshot::channel();
        self.tareas
            .spawn(sacar(escribe, cola, en_cola.clone(), colgada));
        let lector = self.tareas.spawn(meter(lee, conexion, self.avisa.clone()));
        self.conexiones.insert(
            conexion,
            Conexion {
                de,
                escribir,
                en_cola,
                lector,
                _abierta,
            },
        );
        Some(conexion)
    }

    pub fn poner_gente(&mut self, gente: &[Persona]) {
        self.gente = gente
            .iter()
            .map(|p| p.ip)
            .filter(|ip| *ip != self.ip && de_la_sala(self.ip, *ip))
            .collect();
    }

    /// A quiénes hay que mandarle lo que va a esa dirección, o `None` si no le toca.
    ///
    /// Un aviso «a todos» se reparte aquí, uno por persona: el del sistema se lo entregaría también a cualquier programa
    /// de esta PC que oiga en ese puerto, y con que uno contestara ya sería un vecino al que hablarle.
    pub fn destinos(&self, puerto: u16, a: Senas) -> Option<Vec<SocketAddrV4>> {
        if !self.udp.contains_key(&puerto) || !self.puede_ir(puerto, a) {
            return None;
        }
        if !es_aviso(a.0) {
            return Some(vec![SocketAddrV4::new(a.0, a.1)]);
        }
        let aqui = self.del_juego.contains(&a.1) && !self.udp.contains_key(&a.1);
        Some(
            self.gente
                .iter()
                .chain(aqui.then_some(&self.ip))
                .map(|ip| SocketAddrV4::new(*ip, a.1))
                .collect(),
        )
    }

    /// Lo que no cabe en la cola del sistema se pierde, como en cualquier red.
    pub fn mandar_udp(&self, puerto: u16, destinos: &[SocketAddrV4], datos: &[u8]) {
        if let Some(s) = self.udp.get(&puerto) {
            for d in destinos {
                let _ = s.try_send_to(datos, SocketAddr::V4(*d));
            }
        }
    }

    /// Lo que va a otra PC pasa por su escudo. Lo que va a esta misma no pasa por ninguno, así que un servidor podría
    /// hablarles a los programas de la persona: solo se deja contestar a quien habló primero.
    fn puede_ir(&self, puerto: u16, a: Senas) -> bool {
        de_la_burbuja(self.ip, a.0)
            && a.1 != 0
            && !siempre_cerrado(a.1)
            && (a.0 != self.ip || self.vecinos.contains(&(puerto, a.1)))
    }

    pub fn mandar_tcp(&mut self, conexion: u32, datos: Vec<u8>) {
        let Some(c) = self.conexiones.get(&conexion) else {
            return;
        };
        let espera = c.en_cola.fetch_add(datos.len(), Relaxed) + datos.len();
        if espera > TOPE_COLA || c.escribir.send(datos).is_err() {
            self.conexiones.remove(&conexion);
        }
    }

    pub fn colgar(&mut self, conexion: u32) {
        self.conexiones.remove(&conexion);
    }
    /// Cuelga y espera a que los puertos queden libres.
    pub async fn cerrar(mut self) {
        self.colgar_todo();
        self.tareas.shutdown().await;
    }
    pub fn colgar_todo(&mut self) {
        self.conexiones.clear();
        self.vecinos.clear();
    }
}

/// Alguien de la burbuja de verdad, no un aviso a todos ni una PC de la casa que encontró el puerto.
fn de_la_sala(mia: Ipv4Addr, de: Ipv4Addr) -> bool {
    de_la_burbuja(mia, de) && !es_aviso(de)
}

async fn meter(mut lee: OwnedReadHalf, conexion: u32, avisa: mpsc::Sender<Interna>) {
    let mut lugar = vec![0u8; 16 << 10];
    loop {
        let l = match lee.read(&mut lugar).await {
            Ok(0) | Err(_) => Llegada::Cerro { conexion },
            Ok(n) => Llegada::Tcp {
                conexion,
                datos: lugar[..n].to_vec(),
            },
        };
        let ultimo = matches!(l, Llegada::Cerro { .. });
        if avisa.send(Interna::Lista(l)).await.is_err() || ultimo {
            return;
        }
    }
}

/// Mientras la conexión siga abierta puede tardar lo que quiera; ya colgada, solo lo de la despedida.
async fn sacar(
    mut escribe: OwnedWriteHalf,
    mut cola: mpsc::UnboundedReceiver<Vec<u8>>,
    en_cola: Arc<AtomicUsize>,
    colgada: oneshot::Receiver<()>,
) {
    let trabajo = async {
        while let Some(datos) = cola.recv().await {
            if escribe.write_all(&datos).await.is_err() {
                return;
            }
            en_cola.fetch_sub(datos.len(), Relaxed);
        }
        let _ = escribe.shutdown().await;
    };
    let corte = async {
        let _ = colgada.await;
        sleep(DESPEDIDA).await;
    };
    tokio::select! { () = trabajo => {} () = corte => {} }
}

#[cfg(test)]
#[path = "red_pruebas.rs"]
mod pruebas;
