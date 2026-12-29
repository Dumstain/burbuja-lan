//! Lo que usan todas las tandas de pruebas.
// Cada archivo de pruebas usa solo parte de esto.
#![allow(dead_code)]
use comun::{
    Id,
    api::{
        Camino, Codigo, ComoVa, Entrada, Estado, Fase, Motor, Orden, PasoPiloto, Piloto, Respuesta,
        Resultado, Ronda, Sala,
    },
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

pub fn sala(m: &Mentira) -> Sala {
    m.estado().sala.clone().expect("no hay burbuja")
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
    // Quien aloja, y quién podría.
    let dentro = |id: &Id| s.gente.iter().any(|g| g.id == *id);
    let juego = s.juego.as_ref();
    assert_eq!(s.aloja.is_some(), juego.is_some_and(|j| j.en_marcha));
    if let Some(a) = s.aloja {
        assert!(a.quien == e.yo.id || dentro(&a.quien));
    }
    let lo_tengo = juego.is_some_and(|j| j.mio.is_some());
    let podria = s.puedo_alojar || s.cierra_para_alojar;
    assert!(!podria || (s.aloja.is_none() && lo_tengo));
    assert!(!s.cierra_para_alojar || (!s.puedo_alojar && juego.unwrap().abierto));
    if let Some(p) = &s.piloto {
        piloto_coherente(p, s, e.yo.id);
    }
    // Lo que se comparte.
    assert!(s.oferta.is_none() || !s.soy_anfitrion);
    let Some(c) = &s.capsula else {
        return assert!(s.oferta.is_none());
    };
    if let Some(o) = &s.oferta {
        assert_eq!((o.de, &o.id), (s.anfitrion, &c.id));
    }
    let alojo = s.aloja.map_or(s.soy_anfitrion, |a| a.quien == e.yo.id);
    assert!(!c.pasos.is_empty() && !(alojo && c.entrada == Entrada::Directa));
    if let Some(r) = &c.reparto {
        assert!(s.soy_anfitrion && r.tienen.iter().chain(&r.no_pueden).all(dentro));
        assert!(!r.tienen.iter().any(|id| r.no_pueden.contains(id)));
    }
}

fn piloto_coherente(p: &Piloto, s: &Sala, yo: Id) {
    let alojo = s.aloja.is_some_and(|a| a.quien == yo);
    match p.paso {
        PasoPiloto::Quieto | PasoPiloto::Tropezo(_) => {}
        PasoPiloto::Abriendo => assert!(s.aloja.is_some_and(|a| alojo || a.lista)),
        PasoPiloto::EnSala => assert!(p.partida.is_some()),
        PasoPiloto::Empezando => assert!(alojo && p.partida.is_some()),
    }
    let Some(partida) = &p.partida else { return };
    let aloja = s.aloja.expect("una sala que no aloja nadie");
    let de = |id: Id| partida.gente.iter().filter(move |p| p.quien == Some(id));
    for id in s.gente.iter().map(|m| m.id).chain([yo]) {
        assert_eq!(de(id).count(), 1, "cada quien sale una vez");
    }
    let mia = de(yo).next().unwrap();
    assert_eq!(
        mia.dentro,
        matches!(p.paso, PasoPiloto::EnSala | PasoPiloto::Empezando)
    );
    for q in &partida.gente {
        assert_eq!(q.dentro, !q.nombre.is_empty(), "{q:?}");
        let otra = matches!(q.como, ComoVa::OtraVersion { .. });
        assert!(!(q.dentro && otra), "{q:?}");
        if q.quien == Some(aloja.quien) {
            assert!(q.dentro && q.como == ComoVa::Bien, "{q:?}");
        }
    }
    assert!(partida.ronda != Ronda::Jugando || !partida.se_puede_empezar());
}
