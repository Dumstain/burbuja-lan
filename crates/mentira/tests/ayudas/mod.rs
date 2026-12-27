//! Lo que usan todas las tandas de pruebas.
// Cada archivo de pruebas usa solo parte de esto.
#![allow(dead_code)]
use comun::{
    Id,
    api::{Camino, Codigo, Estado, Fase, Motor, Orden, Respuesta, Resultado},
};
use mentira::Mentira;
use std::{collections::HashSet, net::Ipv4Addr, time::Duration};

pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

pub fn escena(nombre: &str) -> Mentira {
    Mentira::escena(nombre).unwrap_or_else(|| panic!("falta la escena {nombre}"))
}

pub fn amigo(m: &Mentira, nombre: &str) -> Id {
    m.estado()
        .amigos
        .iter()
        .find(|a| a.nombre == nombre)
        .unwrap()
        .id
}

/// Manda una orden que se contesta en el acto.
pub fn pedir(m: &Mentira, orden: Orden) -> Resultado {
    m.mandar(orden)
        .try_recv()
        .expect("la orden no contestó enseguida")
}

pub fn hacer(m: &Mentira, orden: Orden) {
    assert_eq!(pedir(m, orden.clone()), Ok(Respuesta::Hecho), "{orden:?}");
}

pub fn codigo(m: &Mentira, orden: Orden) -> Codigo {
    pedir(m, orden).unwrap_err().codigo
}

pub fn fase(m: &Mentira) -> Option<Fase> {
    m.estado().sala.as_ref().map(|s| s.fase)
}

/// Lo que nunca puede pasar, sea cual sea la escena o el momento.
pub fn coherente(e: &Estado) {
    let amigos: HashSet<Id> = e.amigos.iter().map(|a| a.id).collect();
    assert_eq!(amigos.len(), e.amigos.len());
    assert!(!amigos.contains(&e.yo.id));
    let juegos: HashSet<&str> = e.juegos.iter().map(|j| j.id.as_str()).collect();
    assert_eq!(juegos.len(), e.juegos.len());
    let Some(s) = &e.sala else { return };
    let ips: HashSet<Ipv4Addr> = s.gente.iter().map(|g| g.ip).chain(s.mi_ip).collect();
    assert_eq!(
        ips.len(),
        s.gente.len() + usize::from(s.mi_ip.is_some()),
        "dos personas con la misma dirección"
    );
    assert!(
        ips.iter()
            .all(|ip| matches!(ip.octets(), [192, 168, 77, 1..=254]))
    );
    assert_eq!(s.soy_anfitrion, s.anfitrion == e.yo.id);
    assert!(s.enlace.is_none() || s.soy_anfitrion);
    assert!(s.tocando.is_empty() || s.soy_anfitrion);
    assert!(
        s.juego
            .as_ref()
            .is_none_or(|j| j.mio.as_deref().is_none_or(|id| juegos.contains(id)))
    );
    for g in &s.gente {
        assert_ne!(g.id, e.yo.id);
        assert_eq!(g.anfitrion, g.id == s.anfitrion);
        assert_eq!(
            g.ms.is_none(),
            matches!(g.camino, Camino::Buscando | Camino::Perdido),
            "{g:?}"
        );
        assert!((0.0..=1.0).contains(&g.trafico), "{g:?}");
    }
}
