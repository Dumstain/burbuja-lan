//! Un internet de mentira dentro de esta PC, para probar sin salir a la red. Solo con la característica `pruebas`.
use crate::Puentes;
use iroh::{
    RelayMap,
    dns::{BoxIter, DnsError, DnsResolver, Resolver, TxtRecordData},
    test_utils::{DnsPkarrServer, run_relay_server},
};
use std::{
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    pin::Pin,
    time::Duration,
};

const DOMINIO: &str = "dns.burbuja.test";

/// Puente y directorio locales. Mientras viva, `puentes()` sirve para abrir puertas y cables que se encuentran entre
/// sí. En este modo los cables solo usan 127.0.0.1 y se acepta cualquier certificado.
pub struct Escenario {
    local: Local,
    apagar_puente: Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>,
    _directorio: DnsPkarrServer,
}

#[derive(Clone)]
pub struct Local {
    pub(crate) mapa: RelayMap,
    pub(crate) pkarr: String,
    pub(crate) dns: DnsResolver,
    pub(crate) dominio: String,
}
impl fmt::Debug for Local {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Local")
    }
}

impl Escenario {
    pub async fn nuevo() -> Escenario {
        let (mapa, _, rele) = run_relay_server().await.expect("puente local");
        let directorio = DnsPkarrServer::run_with_origin(DOMINIO.into())
            .await
            .expect("directorio local");
        let local = Local {
            mapa,
            pkarr: directorio.pkarr_url().to_string(),
            dns: DnsResolver::custom(Paciente(directorio.dns_resolver())),
            dominio: DOMINIO.into(),
        };
        let apagar_puente = Box::new(move || {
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
        Escenario {
            local,
            apagar_puente,
            _directorio: directorio,
        }
    }

    pub fn puentes(&self) -> Puentes {
        Puentes::Prueba(self.local.clone())
    }

    /// Se va el internet: el puente corta a todos y deja de contestar.
    pub async fn apagar(self) {
        (self.apagar_puente)().await
    }
}

type Futuro<T> = Pin<Box<dyn Future<Output = Result<BoxIter<T>, DnsError>> + Send>>;

/// Termina cada consulta al directorio aunque a quien preguntó ya no le interese. En Windows, contestarle a alguien que ya cerró
/// le da un error a quien contesta, y el directorio de prueba de iroh se apaga con el primero: desde ahí nadie encuentra a
/// nadie.
#[derive(Debug)]
struct Paciente(DnsResolver);

const PLAZO: Duration = Duration::from_secs(10);

/// Aparte: si nadie espera ya la respuesta, sigue igual.
fn hasta_el_final<T: Send + 'static>(
    f: impl Future<Output = Result<Vec<T>, DnsError>> + Send + 'static,
) -> Futuro<T> {
    let tarea = tokio::spawn(f);
    Box::pin(async move {
        let v = tarea.await.expect("la consulta no entra en pánico")?;
        Ok(Box::new(v.into_iter()) as BoxIter<T>)
    })
}

impl Resolver for Paciente {
    fn lookup_ipv4(&self, host: String) -> Futuro<Ipv4Addr> {
        let r = self.0.clone();
        hasta_el_final(async move {
            let v = r.lookup_ipv4(host, PLAZO).await?;
            Ok(v.filter_map(|ip| match ip {
                IpAddr::V4(ip) => Some(ip),
                IpAddr::V6(_) => None,
            })
            .collect())
        })
    }
    fn lookup_ipv6(&self, host: String) -> Futuro<Ipv6Addr> {
        let r = self.0.clone();
        hasta_el_final(async move {
            let v = r.lookup_ipv6(host, PLAZO).await?;
            Ok(v.filter_map(|ip| match ip {
                IpAddr::V6(ip) => Some(ip),
                IpAddr::V4(_) => None,
            })
            .collect())
        })
    }
    fn lookup_txt(&self, host: String) -> Futuro<TxtRecordData> {
        let r = self.0.clone();
        hasta_el_final(async move { Ok(r.lookup_txt(host, PLAZO).await?.collect()) })
    }
    fn clear_cache(&self) {
        self.0.clear_cache();
    }
    fn reset(&self) -> Box<dyn Resolver> {
        Box::new(Paciente(self.0.clone()))
    }
}
