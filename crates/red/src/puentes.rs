//! Qué puentes y qué directorio se usan: los públicos, uno propio o los de prueba.
use crate::{Llave, directorio::Directorio};
use iroh::{
    Endpoint, RelayMap, RelayMode, RelayUrl,
    address_lookup::{AddrFilter, N0_DNS_PKARR_RELAY_PROD},
    endpoint::{Builder, PortmapperConfig, QuicTransportConfig, presets},
};
use std::fmt;

const LARGO_DIRECCION: usize = 200;
/// Los puentes públicos cuelgan todos de aquí, también los que se añadan después de esta versión.
const PUBLICOS: &str = ".relay.n0.iroh.link";

/// Por dónde se encuentran y se conectan las personas cuando no pueden hacerlo directo.
#[derive(Clone, Debug, Default)]
pub enum Puentes {
    /// Los públicos y gratuitos de n0.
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
            && u.host_str()
                .is_some_and(|h| h.trim_end_matches('.').ends_with(PUBLICOS));
        match self {
            Puentes::Publicos => publico,
            Puentes::Propio(p) => publico || p.direccion == *u,
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => l.mapa.contains(u),
        }
    }

    /// Lo común a la puerta y al cable. Sin búsquedas automáticas: iroh solo llama a donde le digamos.
    pub(crate) fn constructor(
        &self,
        llave: &Llave,
        alpn: &[u8],
        q: QuicTransportConfig,
    ) -> Builder {
        let b = Endpoint::builder(presets::Minimal)
            .secret_key(llave.iroh().clone())
            .alpns(vec![alpn.to_vec()])
            .addr_filter(AddrFilter::relay_only())
            .transport_config(q);
        match self {
            Puentes::Publicos => b.relay_mode(RelayMode::Default),
            Puentes::Propio(p) => {
                let mapa = RelayMap::from(p.direccion.clone());
                b.relay_mode(RelayMode::Custom(match &p.clave {
                    Some(c) => mapa.with_auth_token(c.clone()),
                    None => mapa,
                }))
            }
            #[cfg(any(test, feature = "pruebas"))]
            Puentes::Prueba(l) => b
                .relay_mode(RelayMode::Custom(l.mapa.clone()))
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

    pub(crate) fn directorio(&self, ep: &Endpoint) -> Option<Directorio> {
        Directorio::nuevo(ep, self.pkarr(), self.dominio().to_owned())
    }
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
}
