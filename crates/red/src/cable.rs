//! El cable: la conexión rápida de una sala. Directo entre computadoras, con respaldo por puente.
use crate::{
    Enlace, Limites, Llave, Puentes, Senas,
    cierre::{Error, Motivo},
    freno::Freno,
    llave::{a_iroh, id_de},
    prestada::{Pases, atender as atender_faro},
    puentes::{cuidar_la_casa, solo_por_puente},
    registro::Registro,
    senas::{Secreto, privada, protocolo},
};
use comun::Id;
use iroh::{
    Endpoint, EndpointAddr, TransportAddr,
    endpoint::{
        AfterHandshakeOutcome, Builder, Connection, EndpointHooks, Incoming, IncomingAddr,
        PortmapperConfig, QuicTransportConfig,
    },
};
#[cfg(any(test, feature = "pruebas"))]
use std::sync::atomic::Ordering::Relaxed;
use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{Mutex, OwnedSemaphorePermit, Semaphore, mpsc},
    task::JoinSet,
    time::{sleep, timeout},
};
use tracing::debug;

const PARA_CONECTAR: Duration = Duration::from_secs(15);
const PARA_HALLAR_PUENTE: Duration = Duration::from_secs(8);
/// En un juego un paquete viejo ya no sirve: con la red atascada se tira lo que pase de aquí.
const COLA_SALIDA: usize = 64 * 1024;
/// Más holgada: aquí solo se acumula si esta computadora se distrae un instante, no si la red va lenta.
const COLA_ENTRADA: usize = 256 * 1024;
/// Saludos sin terminar a la vez de una misma persona o de una misma IP, y de todas las IP juntas.
const SALUDOS_POR_QUIEN: usize = 8;
const SALUDOS_POR_IP: usize = 32;

#[derive(Clone, Debug, Default)]
pub struct OpcionesCable {
    pub puentes: Puentes,
    /// Todo por puente: nadie de la sala puede ver nuestra IP, a cambio de más retraso.
    pub ocultar_ip: bool,
    /// Puerto UDP fijo, para quien lo abrió a mano en su módem. Si está ocupado se usa otro.
    pub puerto: Option<u16>,
    /// Esperar solo en este puente público: el que dijo [`crate::mejor_para_los_dos`]. Si se apaga, se busca otro.
    pub solo_en: Option<String>,
}

/// El extremo de una sala: llave nueva cada vez, y se tira al salir.
pub struct Cable {
    ep: Endpoint,
    puentes: Puentes,
    ocultar_ip: bool,
    puerto_ocupado: bool,
    secreto: Secreto,
    registro: Arc<Registro>,
    llegan: Mutex<mpsc::Receiver<Enlace>>,
    /// Se cancelan al soltar el cable.
    tareas: JoinSet<()>,
}

/// Última palabra sobre quién pasa, ya con la llave comprobada por TLS.
#[derive(Clone)]
struct Portero(Arc<Registro>);
impl std::fmt::Debug for Portero {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Portero")
    }
}
impl EndpointHooks for Portero {
    async fn after_handshake(&self, conn: &Connection) -> AfterHandshakeOutcome {
        if self.0.conoce(&id_de(conn.remote_id())) {
            AfterHandshakeOutcome::Accept
        } else {
            AfterHandshakeOutcome::Reject {
                error_code: Motivo::NoPermitido.codigo(),
                reason: vec![],
            }
        }
    }
}

impl Cable {
    pub async fn abrir(o: OpcionesCable) -> Result<Cable, Error> {
        Self::abrir_en(o, Ipv4Addr::LOCALHOST.into()).await
    }

    /// `casa`: la única dirección que se usa en las pruebas.
    pub(crate) async fn abrir_en(o: OpcionesCable, casa: IpAddr) -> Result<Cable, Error> {
        let llave = Llave::nueva();
        // Media llave que no se usa para nada más: 16 bytes al azar.
        let mut secreto = Secreto::default();
        secreto.copy_from_slice(&Llave::nueva().secreto()[..16]);
        let registro = Registro::nuevo(false, Limites::default(), HashSet::new());
        let (mapa, tiene) = o.puentes.del_cable(o.solo_en.as_deref()).await;
        let armar = |puerto: Option<u16>| -> Result<Builder, Error> {
            let b = o
                .puentes
                .constructor(&llave, &protocolo(&secreto), transporte(), mapa.clone())
                .hooks(Portero(registro.clone()));
            if o.ocultar_ip {
                return Ok(solo_por_puente(b));
            }
            let puerto = puerto.unwrap_or(0);
            if o.puentes.es_prueba() {
                // En las pruebas, solo dentro de esta PC: sin tocar el módem ni despertar al firewall.
                return b
                    .clear_ip_transports()
                    .portmapper_config(PortmapperConfig::Disabled)
                    .bind_addr((casa, puerto))
                    .map_err(|_| Error::SinRed);
            }
            b.bind_addr((Ipv4Addr::UNSPECIFIED, puerto))
                .and_then(|b| b.bind_addr((Ipv6Addr::UNSPECIFIED, puerto)))
                .map_err(|_| Error::SinRed)
        };
        let fijo = o.puerto.filter(|p| *p != 0 && !o.ocultar_ip);
        let (mut ep, mut puerto_ocupado) = (armar(fijo)?.bind().await, false);
        if ep.is_err() && fijo.is_some() {
            puerto_ocupado = true;
            ep = armar(None)?.bind().await;
        }
        let ep = ep.map_err(|_| Error::SinRed)?;
        let (tx, llegan) = mpsc::channel(16);
        let mut tareas = JoinSet::new();
        tareas.spawn(atender(ep.clone(), registro.clone(), tx));
        tareas.spawn(cuidar_la_casa(ep.clone(), o.puentes.clone(), tiene));
        if o.solo_en.is_some() && !o.ocultar_ip && !o.puentes.es_prueba() {
            tareas.spawn(saber_mi_ip(ep.clone(), o.puentes.clone()));
        }
        Ok(Cable {
            ep,
            puentes: o.puentes,
            ocultar_ip: o.ocultar_ip,
            puerto_ocupado,
            secreto,
            registro,
            llegan: Mutex::new(llegan),
            tareas,
        })
    }

    /// Otro cable, que solo va por el puente donde espera esa persona. iroh usa un camino a la vez con cada llave, y este tiene la suya: con los dos se manda
    /// por donde convenga, sin que se corte ninguno. Vuelve ya conectado al puente: si no, la primera medida contaría también lo que tarda eso.
    pub async fn por_su_puente(puentes: Puentes, suyas: &Senas) -> Result<Cable, Error> {
        let o = OpcionesCable {
            puentes,
            ocultar_ip: true,
            puerto: None,
            solo_en: suyas.puente().map(|u| u.to_string()),
        };
        let c = Cable::abrir(o).await?;
        let listo = timeout(PARA_HALLAR_PUENTE, c.ep.online()).await;
        listo.map(|()| c).map_err(|_| Error::SinPuente)
    }

    /// Con quien no haya camino directo, probar el faro de Cloudflare antes que los lejanos. Le enseña a esta PC la IP de los demás,
    /// así que no se usa con la IP oculta; y quien puso su propio faro ya eligió.
    pub fn usar_faro(&mut self, pases: Pases) {
        if !self.ocultar_ip && !matches!(self.puentes, Puentes::Propio(_)) {
            let (ep, registro) = (self.ep.clone(), self.registro.clone());
            let prueba = self.puentes.es_prueba();
            self.tareas.spawn(atender_faro(ep, registro, pases, prueba));
        }
    }

    /// La llave de este cable: distinta en cada sala y sin relación con la de identidad.
    pub fn id(&self) -> Id {
        id_de(self.ep.id())
    }

    /// Nuestras señas, para entregarlas por la puerta a quien ya fue admitido. Espera al puente unos segundos; sin él
    /// solo sirven dentro de la misma casa, y si además hay que ocultar la IP no sirven de nada.
    pub async fn senas(&self) -> Result<Senas, Error> {
        if self.ep.is_closed() {
            return Err(Error::Cerrada);
        }
        let _ = timeout(PARA_HALLAR_PUENTE, self.ep.online()).await;
        let s = Senas::de(&self.aqui(), self.secreto, self.puentes.es_prueba());
        #[cfg(any(test, feature = "pruebas"))]
        let s = match self.registro.tarda.load(Relaxed) {
            0 => s,
            _ => s.en(true, vec![(Ipv4Addr::LOCALHOST, 9).into()]),
        };
        if s.puente().is_none() && s.sin_ip() {
            Err(Error::SinPuente)
        } else {
            Ok(s)
        }
    }

    /// Las señas de ahora, si desde `antes` este cable cambió de puente, o sale a internet por otra IP: se encendió una VPN, se reinició el módem.
    pub fn senas_si_cambio(&self, antes: &Senas) -> Option<Senas> {
        let prueba = self.puentes.es_prueba();
        let ahora = Senas::de(&self.aqui(), self.secreto, prueba);
        let es_nueva = |a: SocketAddr| {
            let mut suyas = antes.directas(prueba);
            a.is_ipv4() && !privada(a.ip()) && !suyas.any(|b| b.ip() == a.ip())
        };
        let cambio = ahora.puente() != antes.puente() || ahora.directas(prueba).any(es_nueva);
        (cambio && ahora.puente().is_some()).then_some(ahora)
    }

    /// Dónde está este cable, sin la dirección prestada: esa la avisa iroh, y solo a quien ya está conectado.
    fn aqui(&self) -> EndpointAddr {
        let mut a = self.ep.addr();
        a.addrs
            .retain(|a| !matches!(a, TransportAddr::Ip(a) if self.registro.es_puerta(*a)));
        a
    }

    /// Deja entrar a ese cable (y solo a su llave). Si ya estaba, actualiza sus direcciones.
    pub fn permitir(&self, s: &Senas) {
        self.registro.agregar(s.id());
        let ajeno = s.puente().is_some_and(|u| !self.puentes.de_confianza(&u));
        self.registro.trae_faro(&s.id(), ajeno);
        s.ips_creibles(&self.aqui(), self.puentes.es_prueba())
            .for_each(|ip| self.registro.recordar_ip(&s.id(), ip));
    }
    /// Alguien a quien ya se deja entrar llamará también con esa llave: la de su [`Cable::por_su_puente`].
    pub fn permitir_otra(&self, llave: Id) {
        self.registro.agregar(llave);
    }
    /// Deja de permitirlo y corta en el acto su enlace, si lo hay.
    pub fn quitar(&self, id: Id) {
        self.registro.quitar(&id);
    }
    /// Quita a todos los que no estén en la lista.
    pub fn dejar_solo(&self, quienes: &HashSet<Id>) {
        let quedan = self
            .registro
            .conocidos()
            .into_iter()
            .filter(|i| quienes.contains(i))
            .collect();
        self.registro.poner(quedan);
    }

    /// Llama a otro cable ya permitido. Para no cruzarse, llama solo un lado: ver [`Cable::me_toca_llamar`].
    pub async fn llamar(&self, s: &Senas) -> Result<Enlace, Error> {
        let quien = a_iroh(&s.id())
            .filter(|q| *q != self.ep.id())
            .ok_or(Error::LlaveMala)?;
        if self.ep.is_closed() {
            return Err(Error::Cerrada);
        }
        let mut addr = EndpointAddr::new(quien);
        let mut ajeno = false;
        if let Some(u) = s.puente() {
            // Un puente desconocido vería nuestra IP: con ella oculta, solo se usan los de confianza.
            if !self.ocultar_ip || self.puentes.de_confianza(&u) {
                addr = addr.with_relay_url(u);
            } else {
                ajeno = true;
            }
        }
        if !self.ocultar_ip {
            addr = addr.with_addrs(s.directas(self.puentes.es_prueba()).map(TransportAddr::Ip));
        }
        if addr.is_empty() {
            return Err(if ajeno {
                Error::PuenteAjeno
            } else {
                Error::NoEsta
            });
        }
        let turno = self
            .registro
            .turno(s.id(), false)
            .ok_or(Error::NoPermitido)?;
        let conn = match timeout(PARA_CONECTAR, self.ep.connect(addr, &s.protocolo())).await {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => return Err(Error::al_llamar(&e)),
            Err(_) => return Err(Error::NoContesta),
        };
        let ficha = turno.confirmar(&conn).ok_or(Error::NoPermitido)?;
        Enlace::abrir(conn, ficha, self.registro.clone(), true).await
    }

    /// Espera el enlace de alguien permitido. `None` cuando el cable se cierra. Si llega otro de la misma persona, es
    /// que se reconectó: el nuevo es el bueno.
    pub async fn contestar(&self) -> Option<Enlace> {
        self.llegan.lock().await.recv().await
    }

    /// Finge una PC detrás de un módem (a su dirección no se llega de entrada) y tan ocupada que atiende a quien llama cuando el camino directo ya se
    /// abrió.
    #[cfg(any(test, feature = "pruebas"))]
    pub fn atender_tarde(&self, cuanto: Duration) {
        self.registro
            .tarda
            .store(cuanto.as_millis() as u64, Relaxed);
    }

    /// Entre dos cables llama el de llave menor y el otro espera. Excepción: si `llamar` da
    /// [`Error::PuenteAjeno`], tiene que llamar el otro.
    pub fn me_toca_llamar(&self, otro: Id) -> bool {
        self.id() < otro
    }

    /// Puertos UDP de esta PC por los que sale el cable. Lo que se lea de la tarjeta virtual con estos puertos de
    /// origen es el propio cable dando la vuelta: hay que tirarlo.
    pub fn puertos(&self) -> Vec<u16> {
        let mut v: Vec<u16> = self.ep.bound_sockets().iter().map(|s| s.port()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    /// Se pidió un puerto fijo y otro programa lo tenía: se está usando uno al azar.
    pub fn puerto_ocupado(&self) -> bool {
        self.puerto_ocupado
    }

    /// Corta todos los enlaces y cierra. Tarda como mucho unos 3 segundos.
    pub async fn cerrar(&self) {
        self.ep.close().await;
    }

    #[cfg(test)]
    pub(crate) fn pide_faro(&self, por: Id) {
        self.registro.lejos(&por, true);
    }
    #[cfg(test)]
    pub(crate) fn extremo(&self) -> &Endpoint {
        &self.ep
    }
}

impl Drop for Cable {
    fn drop(&mut self) {
        crate::cerrar_al_soltar(&self.ep);
    }
}

fn transporte() -> QuicTransportConfig {
    // Un camino que muere sin avisar deja muda la partida hasta que se agota su aguante, y hay juegos que echan a la
    // gente a los 5 s. Si el Wi-Fi solo tropezó, se paga con hasta un minuto por el puente, que es cada cuánto vuelve
    // iroh a probar el directo. Si no hay otro camino, el que queda no se suelta hasta los 20 s de la conexión.
    QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(1u32.into())
        .max_concurrent_uni_streams(0u32.into())
        .stream_receive_window((512u32 * 1024).into())
        .congestion_controller_factory(Arc::new(Freno))
        .datagram_send_buffer_size(COLA_SALIDA)
        .datagram_receive_buffer_size(Some(COLA_ENTRADA))
        // Cada camino pregunta cada segundo si el otro lado sigue ahí, pero lo deja para después si por él pasó algo, aunque sea un acuse; y los acuses de lo que
        // llega por el puente salen por el directo. Con los dos lados callados podían aplazarle la pregunta cada vez, y a los 3 s se daba por muerto. Esta otra va
        // por todos los caminos a la vez, y tiene que tocar antes.
        .keep_alive_interval(Duration::from_millis(700))
        .default_path_keep_alive_interval(Duration::from_secs(1))
        .default_path_max_idle_timeout(Duration::from_secs(3))
        .max_idle_timeout(Some(
            Duration::from_secs(20)
                .try_into()
                .expect("20 s caben de sobra"),
        ))
        .build()
}

/// Si el puente escogido no dice por cuál IP sale esta PC, que lo digan los demás: sin saberla nadie le llega directo.
async fn saber_mi_ip(ep: Endpoint, puentes: Puentes) {
    ep.online().await;
    // Lo que tarde de más en apuntarla.
    sleep(Duration::from_secs(1)).await;
    let publica = |a: &SocketAddr| a.is_ipv4() && !privada(a.ip()) && !a.ip().is_loopback();
    if !ep.addr().ip_addrs().any(publica) {
        for p in puentes.todos().relays::<Vec<_>>() {
            ep.insert_relay(p.url.clone(), p).await;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum De {
    /// Lo dice el puente, que ya comprobó su llave.
    Persona(Id),
    /// Lo dice el paquete, y puede ser mentira.
    Ip(IpAddr),
}

/// Un saludo que nunca termina ocupa su sitio 15 s, y empezarlo es gratis: por eso cada quien gasta solo de lo suyo, y
/// lo que llega por IP nunca le quita sitio a quien llega por el puente. El `retry` de QUIC solo pararía a quien finge su
/// IP, no a quien comparte la de alguien permitido; y como iroh llama por todos los caminos a la vez, cada llamada buena
/// dejaría otro saludo a medias en el puente.
struct Sitios {
    de: HashMap<De, Arc<Semaphore>>,
    ip: Arc<Semaphore>,
}
type Sitio = (OwnedSemaphorePermit, Option<OwnedSemaphorePermit>);

impl Sitios {
    fn tomar(&mut self, de: De) -> Option<Sitio> {
        self.de
            .retain(|_, s| s.available_permits() < SALUDOS_POR_QUIEN);
        let suyos = self
            .de
            .entry(de)
            .or_insert_with(|| Arc::new(Semaphore::new(SALUDOS_POR_QUIEN)));
        let suyo = suyos.clone().try_acquire_owned().ok()?;
        let comun = match de {
            De::Persona(_) => None,
            De::Ip(_) => Some(self.ip.clone().try_acquire_owned().ok()?),
        };
        Some((suyo, comun))
    }
}

async fn atender(ep: Endpoint, registro: Arc<Registro>, llegan: mpsc::Sender<Enlace>) {
    let mut sitios = Sitios {
        de: HashMap::new(),
        ip: Arc::new(Semaphore::new(SALUDOS_POR_IP)),
    };
    let mut saludos = JoinSet::new();
    while let Some(toca) = ep.accept().await {
        while saludos.try_join_next().is_some() {}
        let de = match toca.remote_addr() {
            IncomingAddr::Relay { endpoint_id, .. } if registro.conoce(&id_de(endpoint_id)) => {
                De::Persona(id_de(endpoint_id))
            }
            IncomingAddr::Relay { endpoint_id, .. } => {
                debug!(de = id_de(endpoint_id).corta(), "toca el cable sin permiso");
                toca.refuse();
                continue;
            }
            // Por IP no se sabe quién es hasta terminar el saludo. A una IP que no es de nadie permitido ni se le
            // contesta: si es alguien de la sala desde una dirección nueva, entra por el puente y pasa a directo
            // después. Por el faro cercano solo llega gente de la sala.
            IncomingAddr::Ip(a) if registro.conoce_ip(a.ip()) || registro.es_puerta(a) => {
                De::Ip(a.ip().to_canonical())
            }
            _ => {
                toca.ignore();
                continue;
            }
        };
        let Some(sitio) = sitios.tomar(de) else {
            toca.ignore();
            continue;
        };
        let (registro, llegan) = (registro.clone(), llegan.clone());
        saludos.spawn(async move {
            let _sitio = sitio;
            if let Some(e) = recibir_a(toca, registro).await {
                let _ = llegan.try_send(e);
            }
        });
    }
}

async fn recibir_a(toca: Incoming, registro: Arc<Registro>) -> Option<Enlace> {
    let toca = toca.accept().ok()?;
    #[cfg(any(test, feature = "pruebas"))]
    tokio::time::sleep(Duration::from_millis(registro.tarda.load(Relaxed))).await;
    let conn = timeout(PARA_CONECTAR, toca).await.ok()?.ok()?;
    let turno = registro.turno(id_de(conn.remote_id()), true)?;
    let ficha = turno.confirmar(&conn)?;
    Enlace::abrir(conn, ficha, registro, false).await.ok()
}
