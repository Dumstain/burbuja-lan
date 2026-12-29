//! La puerta: por aquí tocan los amigos y los desconocidos. Solo por puente, así que no tiene ninguna IP que enseñar.
use crate::{
    Hilo, Limites, Llave, Numero, Puentes,
    cierre::{Error, ErrorNumero},
    directorio::{Directorio, Directorios},
    llave::{a_iroh, id_de},
    puentes::{cuidar_la_casa, solo_por_puente},
    registro::{Registro, Turno, candado},
};
use comun::{Id, api::Conexion};
use iroh::{
    Endpoint, EndpointAddr, RelayUrl, TransportAddr, Watcher,
    endpoint::{Incoming, IncomingAddr, QuicTransportConfig, RelayStatus},
};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    sync::{Mutex as MutexAsync, mpsc, watch},
    task::JoinSet,
    time::{sleep, timeout},
};
use tracing::debug;

const PROTOCOLO: &[u8] = b"burbuja/puerta/1";
const PARA_CONECTAR: Duration = Duration::from_secs(15);
/// Sin puente durante este rato: ya no es "buscando", es que no hay internet.
const PARA_RENDIRSE: Duration = Duration::from_secs(10);
const CADA_PUBLICACION: Duration = Duration::from_secs(6 * 3600);
const REINTENTOS: [u64; 4] = [15, 60, 120, 300];
/// Bytes de una conversación que pueden esperar sin que nadie los lea.
const VENTANA: u32 = 64 * 1024;
const PUENTES_RECORDADOS: usize = 256;

pub struct OpcionesPuerta {
    /// La llave de identidad.
    pub llave: Llave,
    pub puentes: Puentes,
    pub amigos: HashSet<Id>,
    /// Anunciar el número al conectar y cada 6 horas, reintentando si falla.
    pub anunciar_numero: bool,
    pub limites: Limites,
}

impl OpcionesPuerta {
    /// Lo normal: anuncia el número y usa los límites de la especificación.
    pub fn nuevas(llave: Llave, puentes: Puentes, amigos: HashSet<Id>) -> Self {
        OpcionesPuerta {
            llave,
            puentes,
            amigos,
            anunciar_numero: true,
            limites: Limites::default(),
        }
    }
}

/// El extremo que siempre está encendido, con la llave de identidad.
pub struct Puerta {
    ep: Endpoint,
    puentes: Puentes,
    registro: Arc<Registro>,
    directorio: Directorios,
    /// El último puente donde se vio a cada persona, por si el directorio falla.
    vistos: Mutex<HashMap<Id, RelayUrl>>,
    llegan: MutexAsync<mpsc::Receiver<Hilo>>,
    conexion: watch::Receiver<Conexion>,
    /// Se cancelan todas al soltar la puerta.
    _tareas: JoinSet<()>,
}

impl Puerta {
    pub async fn abrir(o: OpcionesPuerta) -> Result<Puerta, Error> {
        let q = QuicTransportConfig::builder()
            .max_concurrent_bidi_streams(1u32.into())
            .max_concurrent_uni_streams(0u32.into())
            .stream_receive_window(VENTANA.into())
            .datagram_receive_buffer_size(None)
            .build();
        // La puerta espera en un puente de n0 mientras haya alguno: la 0.1.1 y la 0.1.2 no llaman a quien espere en el nuestro. Es su repuesto: ver
        // `cuidar_la_casa`.
        let mapa = o.puentes.mapa(None);
        let b = o.puentes.constructor(&o.llave, PROTOCOLO, q, mapa);
        let ep = o.puentes.anunciarse(solo_por_puente(b)).bind().await;
        let ep = ep.map_err(|_| Error::SinRed)?;
        let directorio = o.puentes.directorios(&ep).ok_or(Error::SinRed)?;
        let registro = Registro::nuevo(true, o.limites, o.amigos);
        let (tx_llegan, llegan) = mpsc::channel(16);
        let (tx_conexion, conexion) = watch::channel(Conexion::Buscando);

        let mut tareas = JoinSet::new();
        tareas.spawn(atender(ep.clone(), registro.clone(), tx_llegan));
        tareas.spawn(vigilar_conexion(ep.home_relay_status(), tx_conexion));
        tareas.spawn(cuidar_la_casa(ep.clone(), o.puentes.clone(), false));
        let (r, cada) = (
            registro.clone(),
            (o.limites.callado / 4).min(Duration::from_secs(2)),
        );
        tareas.spawn(async move {
            loop {
                sleep(cada).await;
                r.despedir_callados();
            }
        });
        if o.anunciar_numero {
            for d in directorio.cada_uno() {
                tareas.spawn(anunciar(d.clone(), id_de(ep.id()), conexion.clone()));
            }
        }
        Ok(Puerta {
            ep,
            puentes: o.puentes,
            registro,
            directorio,
            vistos: Mutex::default(),
            llegan: MutexAsync::new(llegan),
            conexion,
            _tareas: tareas,
        })
    }

    pub fn id(&self) -> Id {
        id_de(self.ep.id())
    }

    /// Llama a alguien por su llave. Tarda hasta unos 25 segundos en rendirse si no contesta.
    pub async fn llamar(&self, id: Id) -> Result<Hilo, Error> {
        let quien = a_iroh(&id)
            .filter(|q| *q != self.ep.id())
            .ok_or(Error::LlaveMala)?;
        if self.ep.is_closed() {
            return Err(Error::Cerrada);
        }
        let puente = match self.directorio.puentes_de(quien).await {
            // El registro lo escribe la otra persona: sin este filtro podría mandarnos a un "puente" suyo que solo
            // apunta nuestra IP.
            Some(v) if !v.is_empty() => v
                .into_iter()
                .find(|u| self.puentes.de_confianza(u))
                .ok_or(Error::PuenteAjeno)?,
            _ => candado(&self.vistos)
                .get(&id)
                .cloned()
                .ok_or(Error::NoEsta)?,
        };
        let turno = self.registro.turno(id, false).ok_or(Error::NoPermitido)?;
        let addr = EndpointAddr::from_parts(quien, [TransportAddr::Relay(puente.clone())]);
        let conn = match timeout(PARA_CONECTAR, self.ep.connect(addr, PROTOCOLO)).await {
            Ok(Ok(c)) => c,
            Ok(Err(e)) => return Err(Error::al_llamar(&e)),
            Err(_) => return Err(Error::NoContesta),
        };
        let ficha = turno.confirmar(&conn).ok_or(Error::NoPermitido)?;
        let hilo = Hilo::abrir(conn, ficha, true).await?;
        let mut vistos = candado(&self.vistos);
        if vistos.len() >= PUENTES_RECORDADOS {
            vistos.clear();
        }
        vistos.insert(id, puente);
        Ok(hilo)
    }

    /// Espera a que alguien toque. Quien sea ya está identificado y dentro de los límites; si no es amigo, solo puede
    /// mandar mensajes de 4 KB. `None` cuando la puerta se cierra.
    pub async fn contestar(&self) -> Option<Hilo> {
        self.llegan.lock().await.recv().await
    }

    /// Cambia quiénes son amigos. Vale enseguida, también para las conexiones que ya están abiertas.
    pub fn poner_amigos(&self, amigos: HashSet<Id>) {
        self.registro.poner(amigos);
    }

    /// Si los amigos pueden encontrarnos. Avisa con cada cambio.
    pub fn conexion(&self) -> watch::Receiver<Conexion> {
        self.conexion.clone()
    }

    pub async fn mi_numero(&self) -> Numero {
        Numero::de(&self.id()).await
    }

    /// Anuncia nuestro número en los directorios. Solo hace falta a mano si no se pidió `anunciar_numero`.
    pub async fn publicar_numero(&self) -> Result<(), ErrorNumero> {
        self.directorio
            .publicar(self.mi_numero().await, &self.id())
            .await
    }

    /// La llave de quien tiene ese número, ya comprobada: si alguien pisó el registro, es un error y no otra persona.
    pub async fn buscar_numero(&self, n: Numero) -> Result<Id, ErrorNumero> {
        self.directorio.buscar(n).await
    }

    /// Se despide de todos y cierra. Tarda como mucho unos 3 segundos.
    pub async fn cerrar(&self) {
        self.ep.close().await;
    }

    #[cfg(test)]
    pub(crate) fn extremo(&self) -> &Endpoint {
        &self.ep
    }
    #[cfg(test)]
    pub(crate) fn directorio(&self) -> &Directorios {
        &self.directorio
    }
    #[cfg(test)]
    pub(crate) fn puentes_de_prueba(&self) -> &Puentes {
        &self.puentes
    }
}

impl Drop for Puerta {
    fn drop(&mut self) {
        crate::cerrar_al_soltar(&self.ep);
    }
}

async fn atender(ep: Endpoint, registro: Arc<Registro>, llegan: mpsc::Sender<Hilo>) {
    // Las que se están saludando: se cancelan con esta tarea.
    let mut saludos = JoinSet::new();
    while let Some(toca) = ep.accept().await {
        while saludos.try_join_next().is_some() {}
        // El puente ya acreditó quién es: se decide antes de gastar nada en cifrado.
        let id = match toca.remote_addr() {
            IncomingAddr::Relay { endpoint_id, .. } => id_de(endpoint_id),
            _ => {
                toca.ignore();
                continue;
            }
        };
        let Some(turno) = registro.turno(id, true) else {
            debug!(de = id.corta(), "no cabe en la puerta");
            toca.refuse();
            continue;
        };
        let llegan = llegan.clone();
        saludos.spawn(async move {
            let ficha = turno.ficha.clone();
            let entro = tokio::select! {
                h = recibir_a(toca, id, turno) => h,
                () = ficha.echada() => None,
            };
            if let Some(h) = entro {
                // Si nadie contesta la puerta, no se amontonan.
                let _ = llegan.try_send(h);
            }
        });
    }
}

async fn recibir_a(toca: Incoming, id: Id, turno: Turno) -> Option<Hilo> {
    let conn = timeout(PARA_CONECTAR, toca.into_future())
        .await
        .ok()?
        .ok()?;
    if id_de(conn.remote_id()) != id {
        return None; // el puente dijo que era otra persona
    }
    let ficha = turno.confirmar(&conn)?;
    Hilo::abrir(conn, ficha, false).await.ok()
}

async fn vigilar_conexion(
    mut puentes: impl Watcher<Value = Vec<RelayStatus>>,
    tx: watch::Sender<Conexion>,
) {
    let mut perdida = Instant::now();
    loop {
        let lista = puentes.get().iter().any(|p| p.is_connected());
        let falta = PARA_RENDIRSE.saturating_sub(perdida.elapsed());
        let ahora = match (lista, falta.is_zero()) {
            (true, _) => Conexion::Lista,
            (false, true) => Conexion::SinInternet,
            (false, false) => Conexion::Buscando,
        };
        tx.send_if_modified(|c| std::mem::replace(c, ahora) != ahora);
        let seguir = match ahora {
            Conexion::Buscando => timeout(falta, puentes.updated())
                .await
                .unwrap_or(Ok(vec![]))
                .is_ok(),
            _ => puentes.updated().await.is_ok(),
        };
        if lista {
            perdida = Instant::now();
        }
        if !seguir {
            return;
        }
    }
}

async fn anunciar(directorio: Directorio, id: Id, mut conexion: watch::Receiver<Conexion>) {
    let numero = Numero::de(&id).await;
    let mut fallos = 0;
    loop {
        if conexion.wait_for(|c| *c == Conexion::Lista).await.is_err() {
            return;
        }
        let espera = match directorio.publicar(numero, &id).await {
            Ok(()) => {
                fallos = 0;
                CADA_PUBLICACION
            }
            Err(_) => {
                fallos += 1;
                Duration::from_secs(REINTENTOS[(fallos - 1).min(REINTENTOS.len() - 1)])
            }
        };
        sleep(espera).await;
    }
}
