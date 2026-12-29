use crate::{llave::a_iroh, puentes::leer_puente};
use comun::{Id, base32};
use iroh::{EndpointAddr, RelayUrl};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fmt,
    net::{IpAddr, SocketAddr},
};

pub(crate) const DIRECTAS: usize = 16;

/// Dónde está un cable y con qué se le llama: su llave, su puente, sus direcciones y su secreto. **Lleva la IP de la persona**: solo se entrega por la
/// puerta a quien ya fue admitido, y nunca se muestra ni se registra (`Debug` no la enseña).
///
/// Al leerla se comprueba entera: llave posible, puente `https` y no más de 16 direcciones. Ocupa menos de 1 KB.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Crudas")]
pub struct Senas {
    id: Id,
    puente: Option<String>,
    directas: Vec<SocketAddr>,
    secreto: Secreto,
}

/// Lo que hay que saber para que un cable conteste. iroh cuenta todas las direcciones de esta PC en cuanto termina el
/// saludo, antes de que se pueda mirar la llave de quien llama: sin este secreto, el saludo no termina.
///
/// Viaja en el primer paquete, así que lo ve quien esté en medio (un puente, o quien espíe la red), que ya veía la IP.
pub(crate) type Secreto = [u8; 16];

pub(crate) fn protocolo(s: &Secreto) -> Vec<u8> {
    format!("burbuja/cable/1/{}", base32(s)).into_bytes()
}

#[derive(Deserialize)]
struct Crudas {
    id: Id,
    puente: Option<String>,
    directas: Vec<SocketAddr>,
    secreto: Secreto,
}

impl TryFrom<Crudas> for Senas {
    type Error = &'static str;
    fn try_from(c: Crudas) -> Result<Senas, &'static str> {
        if a_iroh(&c.id).is_none() {
            return Err("llave imposible");
        }
        if c.puente
            .as_deref()
            .is_some_and(|p| leer_puente(p).is_none())
        {
            return Err("puente mal escrito");
        }
        if c.directas.len() > DIRECTAS {
            return Err("demasiadas direcciones");
        }
        Ok(Senas {
            id: c.id,
            puente: c.puente,
            directas: c.directas,
            secreto: c.secreto,
        })
    }
}

impl Senas {
    pub(crate) fn de(addr: &EndpointAddr, secreto: Secreto, prueba: bool) -> Senas {
        let mut directas: Vec<_> = addr
            .ip_addrs()
            .copied()
            .filter(|a| util(a, prueba))
            .collect();
        // Si no caben todas, primero las que sirven desde fuera.
        directas.sort_by_key(|a| (privada(a.ip()), a.is_ipv6()));
        directas.truncate(DIRECTAS);
        Senas {
            id: crate::llave::id_de(addr.id),
            puente: addr.relay_urls().next().map(|u| u.to_string()),
            directas,
            secreto,
        }
    }

    /// Señas de un cable que no existe, para probar lo que las guarda o las manda.
    #[cfg(any(test, feature = "pruebas"))]
    pub fn inventadas(id: Id, puente: Option<&str>, directas: Vec<SocketAddr>) -> Senas {
        Senas {
            id,
            puente: puente.map(Into::into),
            directas,
            secreto: Secreto::default(),
        }
    }
    /// Las mismas, pero diciendo estar en otro sitio.
    #[cfg(any(test, feature = "pruebas"))]
    pub(crate) fn en(&self, con_puente: bool, directas: Vec<SocketAddr>) -> Senas {
        Senas {
            puente: self.puente.clone().filter(|_| con_puente),
            directas,
            ..self.clone()
        }
    }

    /// La dirección de su puente.
    pub fn donde_espera(&self) -> Option<String> {
        self.puente.clone()
    }

    /// La llave de ese cable. No es la de identidad de la persona.
    pub fn id(&self) -> Id {
        self.id
    }
    pub(crate) fn puente(&self) -> Option<RelayUrl> {
        self.puente.as_deref().and_then(leer_puente)
    }
    pub(crate) fn directas(&self, prueba: bool) -> impl Iterator<Item = SocketAddr> + '_ {
        self.directas
            .iter()
            .copied()
            .filter(move |a| util(a, prueba))
    }
    pub(crate) fn protocolo(&self) -> Vec<u8> {
        protocolo(&self.secreto)
    }
    /// Las IP desde las que puede llamar. Una privada se repite en todas las casas, así que no cuenta si se sabe que las
    /// dos computadoras salen a internet por sitios distintos. Si de todos modos están en la misma red privada (una VPN),
    /// se encuentran por el puente.
    pub(crate) fn ips_creibles(
        &self,
        mias: &EndpointAddr,
        prueba: bool,
    ) -> impl Iterator<Item = IpAddr> {
        let publicas = |a: &mut dyn Iterator<Item = SocketAddr>| -> HashSet<IpAddr> {
            a.map(|a| a.ip().to_canonical())
                .filter(|ip| ip.is_ipv4() && !privada(*ip))
                .collect()
        };
        let mias = publicas(&mut mias.ip_addrs().copied());
        let suyas = publicas(&mut self.directas(prueba));
        let otra_casa = !mias.is_empty() && !suyas.is_empty() && mias.is_disjoint(&suyas);
        self.directas(prueba)
            .map(|a| a.ip())
            .filter(move |ip| !(otra_casa && privada(*ip)))
    }
    /// No lleva ninguna IP.
    pub fn sin_ip(&self) -> bool {
        self.directas.is_empty()
    }
}

/// Descarta lo que no puede ser la computadora de otra persona: mandar ahí solo molestaría a la propia o a la red.
fn util(a: &SocketAddr, prueba: bool) -> bool {
    let ip = a.ip().to_canonical();
    let mala =
        ip.is_unspecified() || ip.is_multicast() || matches!(ip, IpAddr::V4(v) if v.is_broadcast());
    a.port() != 0 && !mala && (prueba || !ip.is_loopback())
}

pub(crate) fn privada(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        // 100.64.0.0/10 es de operadores: tampoco se llega desde fuera.
        IpAddr::V4(v) => {
            v.is_private()
                || v.is_link_local()
                || (v.octets()[0] == 100 && v.octets()[1] & 0xc0 == 64)
        }
        IpAddr::V6(v) => v.is_unique_local() || v.is_unicast_link_local(),
    }
}

impl fmt::Debug for Senas {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "Senas({}, {} directas)",
            self.id.corta(),
            self.directas.len()
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Llave;
    use iroh::TransportAddr;

    fn crudas(id: Id, puente: Option<&str>, n: usize) -> Vec<u8> {
        let directas: Vec<SocketAddr> = (0..n)
            .map(|i| SocketAddr::from(([203, 0, 113, i as u8], 9)))
            .collect();
        postcard::to_allocvec(&(id, puente, directas, [77u8; 16])).unwrap()
    }

    #[test]
    fn se_leen_con_limites() {
        let id = Llave::nueva().id();
        let buenas: Senas = postcard::from_bytes(&crudas(id, Some("https://a.org/"), 16)).unwrap();
        assert_eq!(
            postcard::from_bytes::<Senas>(&postcard::to_allocvec(&buenas).unwrap()),
            Ok(buenas.clone())
        );
        assert!(postcard::to_allocvec(&buenas).unwrap().len() < 1024);
        assert!(
            !format!("{buenas:?}").contains("203"),
            "Debug no enseña direcciones"
        );
        let secreto = base32(&[77; 16]);
        assert!(buenas.protocolo().ends_with(secreto.as_bytes()));
        assert!(!format!("{buenas:?}").contains(&secreto));

        let largo = format!("https://{}.org", "a".repeat(5000));
        // Hay valores de 32 bytes que no son un punto de la curva.
        let imposible = (0..=255u8)
            .map(|b| Id([b; 32]))
            .find(|i| a_iroh(i).is_none())
            .unwrap();
        for malas in [
            crudas(id, Some("https://a.org/"), 17),
            crudas(id, Some("http://a.org/"), 1),
            crudas(id, Some(&largo), 1),
            crudas(imposible, None, 1),
        ] {
            assert!(postcard::from_bytes::<Senas>(&malas).is_err());
        }
    }

    #[test]
    fn una_ip_privada_solo_vale_en_la_misma_casa() {
        let addr =
            |v: &[&str]| -> Vec<SocketAddr> { v.iter().map(|s| s.parse().unwrap()).collect() };
        let creibles = |mias: &[&str], suyas: &[&str]| -> Vec<String> {
            let yo = Llave::nueva().iroh().public();
            let mias = EndpointAddr::from_parts(yo, addr(mias).into_iter().map(TransportAddr::Ip));
            Senas::inventadas(Llave::nueva().id(), None, addr(suyas))
                .ips_creibles(&mias, false)
                .map(|i| i.to_string())
                .collect()
        };
        let mias = ["203.0.113.9:1", "192.168.1.20:1"];
        let otra_casa = [
            "198.51.100.7:1",
            "192.168.1.5:1",
            "[2001:db8::7]:1",
            "[fd00::7]:1",
        ];
        assert_eq!(creibles(&mias, &otra_casa), ["198.51.100.7", "2001:db8::7"]);
        assert_eq!(
            creibles(&mias, &["203.0.113.9:2", "192.168.1.5:1"]).len(),
            2
        );
        // Sin internet nadie sabe su dirección pública: es la misma casa o no se verían.
        assert_eq!(creibles(&["192.168.1.20:1"], &["192.168.1.5:1"]).len(), 1);
        assert_eq!(creibles(&mias, &["192.168.1.5:1"]).len(), 1);
    }

    #[test]
    fn no_apunta_a_lugares_raros() {
        let addr = |s: &str| s.parse::<SocketAddr>().unwrap();
        for a in [
            "0.0.0.0:9",
            "[::]:9",
            "224.0.0.1:9",
            "255.255.255.255:9",
            "127.0.0.1:9",
            "[::ffff:127.0.0.1]:9",
            "203.0.113.4:0",
        ] {
            assert!(!util(&addr(a), false), "{a}");
        }
        for a in ["203.0.113.4:9", "192.168.1.5:9", "[2001:db8::1]:9"] {
            assert!(util(&addr(a), false), "{a}");
        }
    }
}
