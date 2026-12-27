//! Las otras direcciones de cada quien. Muchos juegos mandan «mi dirección» dentro de sus datos y eligen mal: la de Radmin VPN, la de
//! WSL o la de la casa. Cada persona cuenta las suyas, y lo que un juego mande a una de ellas va a esa persona por la burbuja.
use super::{Cerebro, gente::Persona, sala::SalaViva};
use crate::{
    avisos::{Aviso, DeSala},
    mensajes::{ANFITRION, MsjSala, TOPE_OTRAS},
    redes::{Red, para_contar},
};
use adaptador::{MAX_OTRAS, es_de_casa};
use comun::Id;
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
    time::Duration,
};

/// Cada cuántos segundos se mira si cambiaron las mías.
const PULSOS: u64 = 5;
/// Direcciones por las que el cable llegó a alguien: con 16 personas no se juntan tantas.
const TOPE_CAMINOS: usize = 64;

#[derive(Default)]
pub(super) struct Direcciones {
    /// Las que he contado de mí en esta sala. Una que se apaga no se quita: si es un parpadeo, a media partida se notaría.
    mias: Vec<Ipv4Addr>,
    /// Anfitrión: lo último que les conté a todos.
    contadas: Vec<(u8, Vec<Ipv4Addr>)>,
    /// Por estas va o fue el propio cable. Llevarlas a la burbuja lo cortaría, y si él llega, el juego también.
    del_cable: Vec<Ipv4Addr>,
    /// Las que se usan, y de qué lugar son.
    pub puestas: Arc<HashMap<Ipv4Addr, u8>>,
}

impl SalaViva {
    /// De quién es cada una. Si dos dicen la misma, gana el lugar menor, y el del anfitrión es el primero. De quien acaba de llegar se
    /// espera a que su cable encuentre camino.
    fn repartir_direcciones(&mut self, asentar: Duration) -> HashMap<Ipv4Addr, u8> {
        let d = &mut self.direcciones;
        for p in &mut self.gente {
            for ip in p.enlace.iter().flat_map(|e| e.enlace.ips_directas()) {
                if let IpAddr::V4(ip) = ip.to_canonical()
                    && es_de_casa(ip)
                    && !d.del_cable.contains(&ip)
                    && d.del_cable.len() < TOPE_CAMINOS
                {
                    d.del_cable.push(ip);
                }
            }
            let e = p.enlace.as_ref();
            p.asentado |= p.por_anfitrion || e.is_some_and(|e| e.lleva() >= asentar);
        }
        let Some(yo) = self.mi_ip() else {
            return HashMap::new();
        };
        let mut gente: Vec<&Persona> = self.presentes().collect();
        gente.sort_by_key(|p| p.lugar);
        let mut de = HashMap::new();
        for p in gente {
            for (i, ip) in p.otras.iter().enumerate() {
                de.entry(*ip).or_insert((i, p.lugar, p.asentado));
            }
        }
        let d = &self.direcciones;
        let sirve = |ip: &Ipv4Addr| {
            ip.octets()[..3] != yo.octets()[..3]
                && !d.mias.contains(ip)
                && !d.del_cable.contains(ip)
        };
        let mut v: Vec<_> = de.into_iter().filter(|(ip, x)| x.2 && sirve(ip)).collect();
        // Si no caben todas, primero la primera de cada quien.
        v.sort_by_key(|(_, (i, lugar, _))| (*i, *lugar));
        v.truncate(MAX_OTRAS);
        v.into_iter()
            .map(|(ip, (_, lugar, _))| (ip, lugar))
            .collect()
    }
}

impl Cerebro {
    /// Una vez por segundo.
    pub(super) fn pulso_de_direcciones(&mut self) {
        let asentar = self.o.tiempos.asentar;
        let Some(s) = &mut self.sala else { return };
        if s.pulsos % PULSOS == 1 {
            let (n, equipo) = (s.n, self.o.equipo.clone());
            self.lanzar_pesado(move || {
                Some(Aviso::Sala(n, DeSala::Direcciones(equipo.direcciones())))
            });
        }
        self.contar_direcciones(None);
        let Some(s) = &mut self.sala else { return };
        let nuevas = s.repartir_direcciones(asentar);
        if nuevas != *s.direcciones.puestas {
            s.direcciones.puestas = Arc::new(nuevas);
            self.poner_otras();
            self.rehacer_rutas();
        }
    }

    pub(super) fn mis_direcciones(&mut self, todas: &[Red]) {
        let Some(s) = &mut self.sala else { return };
        let Some(yo) = s.mi_ip() else { return };
        let mut v = para_contar(todas, yo);
        let viejas = std::mem::take(&mut s.direcciones.mias);
        v.extend(
            viejas
                .iter()
                .filter(|ip| !v.contains(ip))
                .copied()
                .collect::<Vec<_>>(),
        );
        v.truncate(TOPE_OTRAS);
        s.direcciones.mias = v;
        if s.direcciones.mias != viejas {
            self.decir_mis_direcciones();
        }
    }
    /// Invitado: se las dice al anfitrión.
    pub(super) fn decir_mis_direcciones(&mut self) {
        let Some(s) = self.sala.as_ref().filter(|s| !s.soy_anfitrion) else {
            return;
        };
        let (anfitrion, mias) = (s.anfitrion, s.direcciones.mias.clone());
        if !mias.is_empty() {
            self.decir_en_sala(anfitrion, MsjSala::TambienSoy(mias));
        }
    }

    /// Anfitrión: a todos si algo cambió, o a quien acaba de enlazar.
    pub(super) fn contar_direcciones(&mut self, a: Option<Id>) {
        let Some(s) = self.sala.as_mut().filter(|s| s.soy_anfitrion) else {
            return;
        };
        let d = &mut s.direcciones;
        if let Some(id) = a {
            if !d.contadas.is_empty() {
                let m = MsjSala::Tambien(d.contadas.clone());
                self.decir_en_sala(id, m);
            }
            return;
        }
        let todas = std::iter::once((ANFITRION, &d.mias))
            .chain(s.gente.iter().map(|p| (p.lugar, &p.otras)))
            .filter(|(_, v)| !v.is_empty())
            .map(|(lugar, v)| (lugar, v.clone()))
            .collect();
        if d.contadas != todas {
            d.contadas = todas;
            let m = MsjSala::Tambien(d.contadas.clone());
            self.a_todos(&m, None);
        }
    }

    /// Invitado: lo que contó el anfitrión, ya comprobado. De quien no nombra no queda ninguna.
    pub(super) fn cuentan_direcciones(&mut self, mut v: HashMap<u8, Vec<Ipv4Addr>>) {
        for p in self.sala.iter_mut().flat_map(|s| &mut s.gente) {
            p.otras = v.remove(&p.lugar).unwrap_or_default();
        }
    }

    pub(super) fn poner_otras(&self) {
        let Some(s) = &self.sala else { return };
        let v = s.direcciones.puestas.keys().copied().collect();
        if let Some(t) = s.tarjeta()
            && let Err(e) = t.poner_otras(v)
        {
            tracing::warn!("la tarjeta no aceptó las otras direcciones: {e}");
        }
    }
}
