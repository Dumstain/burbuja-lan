//! Qué puentes y qué directorios se usan: los públicos y los de Burbuja a la vez, uno propio o los de prueba.
use crate::{Llave, directorio::Directorios};
use iroh::{
    Endpoint, RelayConfig, RelayMap, RelayMode, RelayUrl, Watcher,
    address_lookup::{AddrFilter, N0_DNS_PKARR_RELAY_PROD, PkarrPublisher},
    dns::DnsResolver,
    endpoint::{Builder, PortmapperConfig, QuicTransportConfig, RelayStatus, presets},
};
use n0_future::{BufferedStreamExt, FuturesUnordered, StreamExt};
use std::{fmt, mem, pin::pin, sync::Arc, time::Duration};
use tokio::{net::TcpStream, time::timeout};

/// La máquina de Burbuja: un puente, que también dice a cada quien su dirección (UDP 7842), y un directorio. Puede no existir o estar apagada, y
/// entonces todo va por los de n0: encenderla es poner su nombre en internet. Con el punto final no se prueba con el dominio de cada casa.
pub(crate) const PUENTE: &str = "https://mx1.faros.burbujalan.com./";
pub(crate) const DIRECTORIO: &str = "https://mx1.faros.burbujalan.com.:8443/pkarr";
/// Lo que se espera a que conteste nuestro puente antes de abrir un cable sin él. Cuando no hay nadie esperando, más.
const PARA_CONTESTAR: Duration = Duration::from_millis(600);
const SIN_PRISA: Duration = Duration::from_secs(2);
/// Sin puente de casa durante este rato: se busca otro. Uno que solo se reinicia vuelve antes, y por satélite el primero ya tarda tres.
const SIN_CASA: Duration = Duration::from_secs(5);
const LARGO_DIRECCION: usize = 200;
/// De aquí cuelgan los puentes públicos: los de n0 y los de Burbuja, también los que se añadan después de esta versión.
const PUBLICOS: [&str; 2] = [".relay.n0.iroh.link", ".faros.burbujalan.com"];

/// Por dónde se encuentran y se conectan las personas cuando no pueden hacerlo directo.
#[derive(Clone, Debug, Default)]
pub enum Puentes {
    /// Los públicos y gratuitos de n0, más el de Burbuja cuando está encendido.
    #[default]
    Publicos,
    /// Un `iroh-relay` propio. El directorio sigue siendo el público.
    Propio(PuentePropio),
    /// Puente y directorio locales; ver [`crate::Escenario`].
    #[cfg(any(test, feature = "pruebas"))]
    Prueba(crate::escenario::Local),
}

/// Un puente propio ya comprobado: su dirección y, si la pide, su clave.
#[derive(Clone, PartialEq, Eq)]
pub struct PuentePropio {
    direccion: RelayUrl,
    clave: Option<String>,
}
impl fmt::Debug for PuentePropio {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "PuentePropio({})", self.direccion)
    }
}

/// Lo de Burbuja, que se usa además de lo de n0.
#[derive(Clone)]
pub(crate) struct Nuestro {
    pub(crate) puente: Arc<RelayConfig>,
    pub(crate) pkarr: String,
}

/// La dirección del puente no sirve: tiene que ser `https://[clave@]nombre[:puerto]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PuenteMalo;
impl fmt::Display for PuenteMalo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("la dirección del puente debe empezar con https://")
    }
}
impl std::error::Error for PuenteMalo {}

/// Lee la dirección de un puente. Solo cifrada, con nombre y sin usuario ni adornos.
pub(crate) fn leer_puente(s: &str) -> Option<RelayUrl> {
    let s = s.trim();
    if s.len() > LARGO_DIRECCION {
        return None;
    }
    let u: RelayUrl = s.parse().ok()?;
    let limpia = u.username().is_empty()
        && u.password().is_none()
        && u.query().is_none()
        && u.fragment().is_none();
    (u.scheme() == "https" && u.host_str().is_some_and(|h| !h.is_empty()) && limpia).then_some(u)
}

/// `https://clave@puente.org`: separa la clave, que no debe acabar en las señas ni en un registro.
fn leer_propio(s: &str) -> Option<PuentePropio> {
    let resto = s.strip_prefix("https://")?;
    let (clave, lugar) = match resto.split_once('@') {
        Some((c, l)) => (Some(c), l),
        None => (None, resto),
    };
    let sirve = |c: &str| {
        (1..=128).contains(&c.len())
            && c.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
    };
    if !clave.is_none_or(sirve) {
        return None;
    }
    Some(PuentePropio {
        direccion: leer_puente(&format!("https://{lugar}"))?,
        clave: clave.map(Into::into),
    })
}

impl Puentes {
    /// Desde `Ajustes::puente`: vacío son los públicos.
    pub fn de_ajuste(puente: Option<&str>) -> Result<Puentes, PuenteMalo> {
        match puente.map(str::trim).filter(|s| !s.is_empty()) {
            None => Ok(Puentes::Publicos),
            Some(s) => leer_propio(s).map(Puentes::Propio).ok_or(PuenteMalo),
        }
    }

    pub(crate) fn es_prueba(&self) -> bool {
        !matches!(self, Puentes::Publicos | Puentes::Propio(_))
    }

    /// Conectarse a un puente le enseña nuestra IP a su dueño. Estos ya la conocen o los eligió la persona; uno
    /// que venga escrito en el registro o en las señas de otro podría ser una trampa para averiguarla.
    pub(crate) fn de_confianza(&self, u: &RelayUrl) -> bool {
        let publico = u.scheme() == "https"
            && u.host_str().is_some_and(|h| {
                let h = h.trim_end_matches('.');
                PUBLICOS.iter().any(|p| h.ends_with(p))
            });
        match self {
            Puentes::Publicos => publico,
            Puentes::Propio(p) => publico || p.direccion == *u,
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => {
                l.mapa.contains(u) || l.nuestro.as_ref().is_some_and(|n| n.puente.url == *u)
            }
        }
    }

    /// Lo de Burbuja, salvo que la persona haya puesto su propio puente: ya eligió.
    fn nuestro(&self) -> Option<Nuestro> {
        match self {
            Puentes::Publicos => Some(Nuestro {
                puente: Arc::new(PUENTE.parse::<RelayUrl>().ok()?.into()),
                pkarr: DIRECTORIO.into(),
            }),
            Puentes::Propio(_) => None,
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => l.nuestro.clone(),
        }
    }

    /// Nuestro puente, si contesta ahora mismo. Donde iroh solo mide por HTTPS (la puerta, la conexión oculta, una red sin UDP) no elige puente hasta saber de
    /// todos los que tiene: con uno que no existe o que está mudo, abrir tardaría dos segundos más.
    pub(crate) async fn nuestro_puente(&self) -> Option<Arc<RelayConfig>> {
        let puente = self.nuestro()?.puente;
        self.quien_contesta(&[puente], PARA_CONTESTAR).await
    }

    /// El primero de esos puentes que conteste.
    async fn quien_contesta(
        &self,
        cuales: &[Arc<RelayConfig>],
        plazo: Duration,
    ) -> Option<Arc<RelayConfig>> {
        let dns = &match self {
            Puentes::Publicos | Puentes::Propio(_) => DnsResolver::new(),
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => l.dns.clone(),
        };
        let saludos = cuales.iter().map(|p| async move {
            let puerto = p.url.port_or_known_default()?;
            // Todas sus direcciones a la vez: hay casas donde IPv6 no llega a ningún lado.
            let llamadas = dns
                .resolve_host_all(&p.url, plazo)
                .filter_map(Result::ok)
                .map(|ip| TcpStream::connect((ip, puerto)))
                .buffered_unordered(8);
            pin!(llamadas).find_map(Result::ok).await?;
            Some(p.clone())
        });
        let mut saludos: FuturesUnordered<_> = saludos.collect();
        timeout(plazo, saludos.find_map(|r| r)).await.ok()?
    }

    /// Los puentes que iroh mide para quedarse con el más cercano. `nuestro`: uno más.
    fn mapa(&self, nuestro: Option<&Arc<RelayConfig>>) -> RelayMap {
        let mapa = match self {
            // Con este mapa, `RelayMode::Custom` es exactamente lo mismo que `RelayMode::Default`.
            Puentes::Publicos => RelayMode::Default.relay_map(),
            Puentes::Propio(p) => {
                let mapa = RelayMap::from(p.direccion.clone());
                match &p.clave {
                    Some(c) => mapa.with_auth_token(c.clone()),
                    None => mapa,
                }
            }
            // Copiado, porque un mapa clonado es el mismo: lo que le cambiara uno les cambiaría a todos.
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => l.mapa.relays::<Vec<_>>().into_iter().collect(),
        };
        if let Some(n) = nuestro {
            mapa.insert(n.url.clone(), n.clone());
        }
        mapa
    }

    /// Lo común a la puerta y al cable. Sin búsquedas automáticas: iroh solo llama a donde le digamos.
    pub(crate) fn constructor(
        &self,
        llave: &Llave,
        alpn: &[u8],
        q: QuicTransportConfig,
        nuestro: Option<&Arc<RelayConfig>>,
    ) -> Builder {
        let b = Endpoint::builder(presets::Minimal)
            .secret_key(llave.iroh().clone())
            .alpns(vec![alpn.to_vec()])
            .addr_filter(AddrFilter::relay_only())
            .transport_config(q)
            .relay_mode(RelayMode::Custom(self.mapa(nuestro)));
        match self {
            Puentes::Publicos | Puentes::Propio(_) => b,
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => b
                .ca_tls_config(iroh_tls_de_prueba())
                .dns_resolver(l.dns.clone()),
        }
    }

    pub(crate) fn pkarr(&self) -> &str {
        match self {
            Puentes::Publicos | Puentes::Propio(_) => N0_DNS_PKARR_RELAY_PROD,
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => &l.pkarr,
        }
    }

    /// Dominio donde el mismo directorio contesta por DNS, por si HTTPS no pasa.
    fn dominio(&self) -> &str {
        match self {
            Puentes::Publicos | Puentes::Propio(_) => "dns.iroh.link",
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => &l.dominio,
        }
    }

    /// Que diga en los dos directorios en qué puente espera. Cada uno por su lado: iroh insiste con el que falle.
    pub(crate) fn anunciarse(&self, mut b: Builder) -> Builder {
        let nuestro = self.nuestro().map(|n| n.pkarr);
        for d in [Some(self.pkarr().to_owned()), nuestro] {
            if let Some(d) = d.and_then(|d| d.parse().ok()) {
                b = b.address_lookup(PkarrPublisher::builder(d));
            }
        }
        b
    }

    pub(crate) fn directorios(&self, ep: &Endpoint) -> Option<Directorios> {
        let nuestro = self.nuestro().map(|n| n.pkarr);
        Directorios::nuevos(ep, self.pkarr(), self.dominio(), nuestro.as_deref())
    }
}

/// Sin su puente de casa, iroh insiste con el mismo y tarda hasta un minuto en buscar otro. Cambiarle el mapa, aunque sea ponerle uno que ya tenía, hace que
/// los mida todos en el acto. Se le pone uno de los de n0, si alguno contesta: pudo ser un tropiezo de esta red. Si ninguno contesta, el nuestro. Y si la vez
/// pasada contestaban y no bastó, también, salvo que ya lo tenga: entonces es el nuestro el que no deja entrar, y se le quita, porque por cercano lo volvería
/// a elegir. `tiene`: si el nuestro ya está entre los suyos.
pub(crate) async fn cuidar_la_casa(ep: Endpoint, puentes: Puentes, mut tiene: bool) {
    let Some(Nuestro { puente, .. }) = puentes.nuestro() else {
        return;
    };
    let de_n0: Vec<_> = puentes.mapa(None).relays();
    let mut casa = ep.home_relay_status();
    let (mut espera, mut contestaban) = (SIN_CASA, false);
    loop {
        match timeout(espera, casa_en_pie(&mut casa, true)).await {
            Ok(true) => {
                (espera, contestaban) = (SIN_CASA, false);
                casa_en_pie(&mut casa, false).await;
            }
            Ok(false) => return,
            Err(_) => {
                let mut quien = puentes.quien_contesta(&de_n0, SIN_PRISA).await;
                let otra_vez = mem::replace(&mut contestaban, quien.is_some());
                if otra_vez && contestaban && tiene {
                    (quien, tiene) = (None, false);
                    ep.remove_relay(&puente.url).await;
                } else if otra_vez || !contestaban {
                    let nuestro = [puente.clone()];
                    quien = puentes.quien_contesta(&nuestro, SIN_PRISA).await.or(quien);
                    if !contestaban && quien.is_some() {
                        // Quizá entre una pregunta y la otra volvió el internet de esta casa, y los de n0 nunca fallaron.
                        let suyo = puentes.quien_contesta(&de_n0, SIN_PRISA).await;
                        contestaban = suyo.is_some();
                        quien = suyo.or(quien);
                    }
                }
                if let Some(p) = quien {
                    tiene |= p.url == puente.url;
                    ep.insert_relay(p.url.clone(), p).await;
                }
                // Quien se quedó sin internet no se pasa la tarde midiendo.
                espera = (espera * 2).min(Duration::from_secs(60));
            }
        }
    }
}

/// Espera a que haya puente de casa, o a que deje de haberlo. Falso si el extremo ya no existe.
async fn casa_en_pie(casa: &mut impl Watcher<Value = Vec<RelayStatus>>, si: bool) -> bool {
    while casa.get().iter().any(|p| p.is_connected()) != si {
        if casa.updated().await.is_err() {
            return false;
        }
    }
    true
}

#[cfg(any(test, feature = "pruebas"))]
fn iroh_tls_de_prueba() -> iroh::tls::CaTlsConfig {
    iroh::tls::CaTlsConfig::insecure_skip_verify()
}

/// Sin sockets propios ni avisos al módem: este extremo no tiene ninguna IP que enseñar.
pub(crate) fn solo_por_puente(b: Builder) -> Builder {
    b.clear_ip_transports()
        .portmapper_config(PortmapperConfig::Disabled)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn puente_propio() {
        assert!(matches!(Puentes::de_ajuste(None), Ok(Puentes::Publicos)));
        assert!(matches!(
            Puentes::de_ajuste(Some("  ")),
            Ok(Puentes::Publicos)
        ));
        for s in [
            "https://puente.ejemplo.org",
            " https://10.0.0.3:8443/ ",
            "https://una-clave.Larga_9@puente.ejemplo.org:444",
        ] {
            assert!(
                matches!(Puentes::de_ajuste(Some(s)), Ok(Puentes::Propio(_))),
                "{s}"
            );
        }
        let largo = format!("https://{}.org", "a".repeat(300));
        for s in [
            "http://a.org",
            "ftp://a.org",
            "a.org",
            "https://",
            "https://yo:clave@a.org",
            "https://@a.org",
            "https://a@b@c.org",
            "https://cla%20ve@a.org",
            "http://clave@a.org",
            "https://a.org/?x=1",
            &largo,
        ] {
            assert_eq!(Puentes::de_ajuste(Some(s)).err(), Some(PuenteMalo), "{s}");
        }
    }

    #[test]
    fn la_clave_va_al_puente_y_a_ningun_otro_lado() {
        let p = Puentes::de_ajuste(Some("https://secreta@puente.ejemplo.org")).unwrap();
        assert!(!format!("{p:?}").contains("secreta"));
        let Puentes::Propio(p) = p else { panic!() };
        assert_eq!(p.clave.as_deref(), Some("secreta"));
        assert_eq!(p.direccion.as_str(), "https://puente.ejemplo.org/");
    }

    #[test]
    fn solo_confia_en_los_suyos() {
        let u = |s: &str| s.parse::<RelayUrl>().unwrap();
        let propio = Puentes::de_ajuste(Some("https://puente.ejemplo.org")).unwrap();
        for p in [&Puentes::Publicos, &propio] {
            assert!(p.de_confianza(&u("https://use1-1.relay.n0.iroh.link./")));
            assert!(p.de_confianza(&u("https://nuevo-9.relay.n0.iroh.link")));
            for malo in [
                "https://malo.org",
                "https://relay.n0.iroh.link.malo.org",
                "https://xrelay.n0.iroh.link",
                "http://use1-1.relay.n0.iroh.link",
                "https://use1-1.relay.n0.iroh.link@malo.org",
            ] {
                assert!(!p.de_confianza(&u(malo)), "{malo}");
            }
        }
        assert!(propio.de_confianza(&u("https://puente.ejemplo.org/")));
        assert!(!Puentes::Publicos.de_confianza(&u("https://puente.ejemplo.org/")));
        // Los que trae iroh tienen que caer dentro de la regla.
        for r in RelayMode::Default.relay_map().urls::<Vec<_>>() {
            assert!(Puentes::Publicos.de_confianza(&r), "{r}");
        }
    }

    #[test]
    fn el_de_burbuja_se_suma_salvo_con_uno_propio() {
        let n = Puentes::Publicos.nuestro().unwrap();
        assert!(Puentes::Publicos.de_confianza(&n.puente.url));
        assert!(n.puente.quic.is_some(), "también dice a cada quien su IP");
        assert!(n.pkarr.parse::<RelayUrl>().is_ok());
        let propio = Puentes::de_ajuste(Some("https://puente.ejemplo.org")).unwrap();
        assert!(propio.nuestro().is_none());
    }

    /// Se encienden después: esta versión ya tiene que poder entrar con quien los use.
    #[test]
    fn confia_en_los_faros_de_burbuja() {
        let u = |s: &str| s.parse::<RelayUrl>().unwrap();
        assert!(Puentes::Publicos.de_confianza(&u("https://mx1.faros.burbujalan.com/")));
        for malo in [
            "https://burbujalan.com",
            "https://xfaros.burbujalan.com",
            "https://mx1.faros.burbujalan.com.malo.org",
            "http://mx1.faros.burbujalan.com",
        ] {
            assert!(!Puentes::Publicos.de_confianza(&u(malo)), "{malo}");
        }
    }
}
