//! Un internet de mentira dentro de esta PC, para probar sin salir a la red. Solo con la característica `pruebas`.
use crate::{Puentes, puentes::Nuestro};
use iroh::{
    RelayConfig, RelayMap, RelayUrl,
    dns::{BoxIter, DnsError, DnsResolver, Resolver, TxtRecordData},
    test_utils::{DnsPkarrServer, run_relay_server},
};
use std::{
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::{TcpListener, TcpStream},
    runtime::Handle,
};

const DOMINIO: &str = "dns.burbuja.test";

/// Puente y directorio locales. Mientras viva, `puentes()` sirve para abrir puertas y cables que se encuentran entre
/// sí. En este modo los cables solo usan 127.0.0.1 y se acepta cualquier certificado.
pub struct Escenario {
    pub(crate) local: Local,
    apagar_puente: Apagar,
    apagar_el_otro: Mutex<Option<Apagar>>,
    _directorio: DnsPkarrServer,
}
/// Apaga un puente: corta a todos y deja de contestar.
pub(crate) type Apagar =
    Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

#[derive(Clone)]
pub struct Local {
    pub(crate) mapa: RelayMap,
    pub(crate) pkarr: String,
    pub(crate) dns: DnsResolver,
    pub(crate) dominio: String,
    /// Lo de Burbuja, que además de esto puede estar, faltar o estar mudo.
    pub(crate) nuestro: Option<Nuestro>,
}
impl fmt::Debug for Local {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Local")
    }
}

impl Escenario {
    pub async fn nuevo() -> Escenario {
        let (mapa, apagar_puente) = puente().await;
        let directorio = DnsPkarrServer::run_with_origin(DOMINIO.into())
            .await
            .expect("directorio local");
        let local = Local {
            mapa,
            pkarr: directorio.pkarr_url().to_string(),
            dns: DnsResolver::custom(Paciente {
                dns: directorio.dns_resolver(),
                mundo: Handle::current(),
            }),
            dominio: DOMINIO.into(),
            nuestro: None,
        };
        Escenario {
            local,
            apagar_puente,
            apagar_el_otro: Mutex::default(),
            _directorio: directorio,
        }
    }

    /// Con otro puente más, el de Burbuja, que queda lejos. Dice dónde están los dos; el primero es el de siempre, y ahí espera un cable que no escoge.
    pub async fn con_uno_lejos() -> (Escenario, [String; 2]) {
        let mut e = Escenario::nuevo().await;
        let (mapa, apagar) = puente().await;
        let [cerca, otro] = [&e.local.mapa, &mapa].map(|m| m.urls::<Vec<_>>().remove(0));
        let lejos = lejos(&otro).await;
        e.local.nuestro = Some(Nuestro {
            puente: Arc::new(RelayConfig::new(lejos.clone(), None)),
            pkarr: e.local.pkarr.clone(),
        });
        e.apagar_el_otro = Mutex::new(Some(apagar));
        (e, [cerca, lejos].map(|u| u.to_string()))
    }

    pub fn puentes(&self) -> Puentes {
        Puentes::Prueba(self.local.clone())
    }

    /// Se cae el de Burbuja, y todo lo demás sigue.
    pub async fn apagar_el_de_lejos(&self) {
        let apagar = self.apagar_el_otro.lock().unwrap().take();
        apagar.expect("no lo hay, o ya se apagó")().await
    }

    /// Se va el internet: el puente corta a todos y deja de contestar.
    pub async fn apagar(self) {
        (self.apagar_puente)().await
    }
}

pub(crate) async fn puente() -> (RelayMap, Apagar) {
    let (mapa, _, rele) = run_relay_server().await.expect("puente local");
    let apagar: Apagar = Box::new(move || {
        Box::pin(async move {
            let servicio = rele.relay_service().cloned();
            drop(rele.shutdown().await);
            // iroh-relay apaga a la vez su parte QUIC y la de los clientes, y cuando una termina suelta la otra: si gana
            // QUIC (en Linux, casi siempre), los que ya estaban conectados siguen atendidos como si nada.
            if let Some(s) = servicio {
                s.shutdown().await;
            }
        }) as _
    });
    (mapa, apagar)
}

/// Otra dirección para ese puente, donde a cada quien se le hace esperar.
async fn lejos(u: &RelayUrl) -> RelayUrl {
    let puerto = u.port().expect("los de prueba llevan puerto");
    let oye = TcpListener::bind("127.0.0.1:0").await.expect("un puerto");
    let aqui = oye.local_addr().expect("su dirección");
    tokio::spawn(async move {
        while let Ok((mut de, _)) = oye.accept().await {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                let mut a = TcpStream::connect((Ipv4Addr::LOCALHOST, puerto)).await?;
                tokio::io::copy_bidirectional(&mut de, &mut a).await
            });
        }
    });
    format!("https://{aqui}/").parse().expect("una dirección")
}

pub(crate) type Futuro<T> = Pin<Box<dyn Future<Output = Result<BoxIter<T>, DnsError>> + Send>>;

/// Termina cada consulta al directorio aunque a quien preguntó ya no le interese, o ya no esté. En Windows, contestarle a alguien que ya cerró
/// le da un error a quien contesta, y el directorio de prueba de iroh se apaga con el primero: desde ahí nadie encuentra a
/// nadie.
#[derive(Clone, Debug)]
struct Paciente {
    dns: DnsResolver,
    /// Donde corren: es lo último que se apaga.
    mundo: Handle,
}

const PLAZO: Duration = Duration::from_secs(10);

impl Paciente {
    /// Aparte: si nadie espera ya la respuesta, sigue igual.
    fn hasta_el_final<T: Send + 'static>(
        &self,
        f: impl Future<Output = Result<Vec<T>, DnsError>> + Send + 'static,
    ) -> Futuro<T> {
        let tarea = self.mundo.spawn(f);
        Box::pin(async move {
            let v = tarea.await.expect("la consulta no entra en pánico")?;
            Ok(Box::new(v.into_iter()) as BoxIter<T>)
        })
    }
}

impl Resolver for Paciente {
    fn lookup_ipv4(&self, host: String) -> Futuro<Ipv4Addr> {
        let r = self.dns.clone();
        self.hasta_el_final(async move {
            let v = r.lookup_ipv4(host, PLAZO).await?;
            Ok(v.filter_map(|ip| match ip {
                IpAddr::V4(ip) => Some(ip),
                IpAddr::V6(_) => None,
            })
            .collect())
        })
    }
    fn lookup_ipv6(&self, host: String) -> Futuro<Ipv6Addr> {
        let r = self.dns.clone();
        self.hasta_el_final(async move {
            let v = r.lookup_ipv6(host, PLAZO).await?;
            Ok(v.filter_map(|ip| match ip {
                IpAddr::V6(ip) => Some(ip),
                IpAddr::V4(_) => None,
            })
            .collect())
        })
    }
    fn lookup_txt(&self, host: String) -> Futuro<TxtRecordData> {
        let r = self.dns.clone();
        self.hasta_el_final(async move { Ok(r.lookup_txt(host, PLAZO).await?.collect()) })
    }
    fn clear_cache(&self) {
        self.dns.clear_cache();
    }
    fn reset(&self) -> Box<dyn Resolver> {
        Box::new(self.clone())
    }
}
