//! Lo que solo hace quien abrió la burbuja: decidir quién entra, darle un lugar y sacar a quien haga falta.
use super::{Cerebro, HECHO, azar, falla, interno, sala::SalaViva};
use crate::{
    firma::Firma,
    mensajes::{
        ANFITRION, ClaveSala, Como, Ficha, Lista, MsjPuerta, MsjSala, Negativa, Pasa, TOPE_GENTE,
        Tarjeta,
    },
};
use comun::{
    Id,
    api::{Codigo, Conexion, Resultado, Suceso},
    enlace::Pase,
};
use red::Senas;
use std::time::Instant;

const TOPE_TOCANDO: usize = 32;

/// Compara sin que el tiempo que tarda diga cuánto se acertó.
fn mismo_pase(a: &Pase, b: &Pase) -> bool {
    a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// Qué se le dice a quien no se deja entrar. `None`: puede tocar. A quien no es mi amigo se le contesta lo mismo haya sala o no:
/// con un pase inventado no puede averiguar cuándo la tengo abierta.
fn negativa(amigo: bool, hay_sala: bool, con_pase: bool, vuelve: bool) -> Option<Negativa> {
    match (vuelve, amigo) {
        (true, _) => Some(Negativa::Cerrada),
        (_, true) => (!hay_sala).then_some(Negativa::Cerrada),
        _ if con_pase => Some(Negativa::PaseViejo),
        _ => Some(Negativa::Cerrada),
    }
}

impl SalaViva {
    /// Lugares ocupados o apartados, contando el mío.
    fn ocupados(&self) -> Vec<u8> {
        let apartados = self
            .lugares
            .iter()
            .filter(|(id, _)| self.persona(**id).is_none())
            .map(|(_, l)| l.0);
        std::iter::once(ANFITRION)
            .chain(self.gente.iter().map(|p| p.lugar))
            .chain(apartados)
            .collect()
    }
    /// El que tenía, o uno libre. `None`: no cabe nadie más.
    fn lugar_para(&self, id: Id) -> Option<u8> {
        if let Some(p) = self.persona(id) {
            return Some(p.lugar);
        }
        if let Some((lugar, _)) = self.lugares.get(&id) {
            return Some(*lugar);
        }
        let ocupados = self.ocupados();
        if ocupados.len() >= TOPE_GENTE {
            return None;
        }
        (2..=254).find(|l| !ocupados.contains(l))
    }
    pub(super) fn lista(&self, yo: Ficha) -> Lista {
        let gente = std::iter::once(yo)
            .chain(self.gente.iter().map(|p| p.ficha()))
            .collect();
        Lista {
            version: self.version,
            gente,
        }
    }
    /// Mis señas de ahora, si ya no salgo a internet por la IP de las últimas que di: el faro cercano no le abre a esta PC hasta que los demás
    /// la sepan.
    pub(super) fn me_mude(&self) -> Option<Senas> {
        self.cable.as_ref()?.senas_si_cambio(self.senas.as_ref()?)
    }
}

impl Cerebro {
    fn mi_sala(&mut self) -> Option<&mut SalaViva> {
        self.sala.as_mut().filter(|s| s.soy_anfitrion)
    }

    /// Yo, como aparezco en la lista. `None` mientras no tenga cable.
    fn mi_ficha(&self) -> Option<Ficha> {
        let s = self.sala.as_ref()?;
        let senas = s.senas.clone()?;
        Some(Ficha {
            id: self.yo,
            nombre: self.perfil.nombre.clone(),
            foto: self.perfil.foto.clone(),
            lugar: ANFITRION,
            turno: 0,
            firma: Firma::nueva(&self.llave, &s.clave, self.yo, senas.id()),
            senas,
            como: s.como,
        })
    }

    pub(super) fn quiere_entrar(&mut self, de: Id, pase: Option<Pase>, vuelvo: Option<ClaveSala>) {
        let amigo = self.es_amigo(de);
        let no = |hay_sala| negativa(amigo, hay_sala, pase.is_some(), vuelvo.is_some());
        let Some(s) = self.mi_sala() else {
            if let Some(n) = no(false) {
                self.decir(de, MsjPuerta::NoPasa(n));
            }
            return;
        };
        if s.vetados.contains(&de) {
            self.decir(de, MsjPuerta::NoPasa(Negativa::No));
            return;
        }
        let vuelve =
            vuelvo == Some(s.clave) && (s.persona(de).is_some() || s.lugares.contains_key(&de));
        let con_pase = pase.is_some_and(|p| mismo_pase(&p, &s.pase));
        if vuelve || con_pase || (amigo && s.invitados.contains(&de)) {
            return self.admitir(de);
        }
        if let Some(n) = no(true) {
            self.decir(de, MsjPuerta::NoPasa(n));
            return;
        }
        let quien = self.solicitud_de(de);
        let Some(s) = self.mi_sala() else { return };
        let nuevo = !s.tocando.iter().any(|t| t.de == de);
        if nuevo {
            if s.tocando.len() >= TOPE_TOCANDO {
                self.decir(de, MsjPuerta::NoPasa(Negativa::Llena));
                return;
            }
            s.tocando.push(quien);
        }
        self.decir(de, MsjPuerta::Espera);
        if nuevo {
            self.suceder(Suceso::Toco(de));
        }
    }

    /// Se arrepintió o se fue antes de que le contestaran.
    pub(super) fn dejo_de_tocar(&mut self, de: Id) {
        if let Some(s) = self.mi_sala() {
            s.tocando.retain(|t| t.de != de);
            s.por_pasar.retain(|p| *p != de);
        }
    }

    /// Dejó de ser mi amigo: ni la invitación ni el lugar apartado le sirven. Si ya está sentado, se queda.
    pub(super) fn ya_no_lo_invito(&mut self, id: Id) {
        if let Some(s) = self.mi_sala() {
            s.invitados.retain(|i| *i != id);
            s.lugares.remove(&id);
        }
    }

    pub(super) fn ya_no_quiere(&mut self, de: Id) {
        self.dejo_de_tocar(de);
        if let Some(s) = self.mi_sala() {
            s.lugares.remove(&de);
            self.quitar_de_la_sala(de, false);
        }
    }

    pub(super) fn contestar_toque(&mut self, de: Id, pasa: bool) -> Resultado {
        let Some(s) = self.mi_sala() else {
            return falla(Codigo::SalaCerrada);
        };
        if !s.tocando.iter().any(|t| t.de == de) {
            return interno("esa persona no está tocando");
        }
        if pasa {
            self.admitir(de);
        } else {
            s.tocando.retain(|t| t.de != de);
            self.decir(de, MsjPuerta::NoPasa(Negativa::No));
        }
        HECHO
    }

    /// Le da un lugar y le cuenta quién está. No entra en la lista hasta que traiga sus señas.
    fn admitir(&mut self, id: Id) {
        let yo = self.mi_ficha();
        let Some(s) = self.mi_sala() else { return };
        s.tocando.retain(|t| t.de != id);
        let (Some(yo), Some(red)) = (yo, s.red) else {
            // Todavía no hay cable: en cuanto lo haya. Que sepa que lo oí, o se cansa de esperar.
            if !s.por_pasar.contains(&id) {
                s.por_pasar.push(id);
            }
            self.decir(id, MsjPuerta::Espera);
            return;
        };
        let Some(lugar) = s.lugar_para(id) else {
            self.decir(id, MsjPuerta::NoPasa(Negativa::Llena));
            return;
        };
        s.lugares.insert(id, (lugar, Instant::now()));
        let pasa = Pasa {
            sala: s.clave,
            red,
            lugar,
            lista: s.lista(yo),
        };
        let distancias = s.distancias.clone();
        // Primero conocido: la lista no cabe en el mensaje de un extraño.
        self.poner_conocidos();
        if !distancias.is_empty() {
            self.decir(id, MsjPuerta::Distancias(distancias));
        }
        self.decir(id, MsjPuerta::Pasa(Box::new(pasa)));
    }

    pub(super) fn pasar_a_los_que_esperan(&mut self) {
        let esperan = self
            .mi_sala()
            .map(|s| std::mem::take(&mut s.por_pasar))
            .unwrap_or_default();
        for id in esperan {
            self.admitir(id);
        }
    }

    pub(super) fn trajo_senas(&mut self, de: Id, sala: ClaveSala, senas: Senas, firma: Firma) {
        let (t, yo) = (self.tarjeta_de(de), self.yo);
        let Some(s) = self.mi_sala() else { return };
        let Some((lugar, _)) = s.lugares.get(&de).copied().filter(|_| s.clave == sala) else {
            return;
        };
        let de_otro = s
            .gente
            .iter()
            .any(|p| p.id != de && p.senas.id() == senas.id());
        if de_otro || s.senas.as_ref().is_some_and(|m| m.id() == senas.id()) {
            tracing::warn!("{} trajo las señas de otra persona", de.corta());
            return;
        }
        // Con una firma mala, los demás no le harían caso a la lista entera.
        if !firma.vale(de, &sala, yo, senas.id()) {
            tracing::warn!("{} no firmó bien sus señas", de.corta());
            return;
        }
        let nuevo = s.persona(de).is_none();
        if nuevo {
            s.turnos += 1;
        }
        let ficha = Ficha {
            id: de,
            nombre: t.nombre,
            foto: t.foto,
            lugar,
            turno: s.turnos,
            senas,
            firma,
            como: Como::default(),
        };
        s.lugares.remove(&de);
        s.invitados.retain(|i| *i != de);
        self.sentar(ficha);
        self.repartir_lista();
        self.enlazar_ya(de);
        if nuevo {
            tracing::info!("entró {}", de.corta());
            self.suceder(Suceso::Entro(de));
        }
    }

    /// Alguien de mi sala cambió de nombre o de foto: la lista la escribo yo.
    pub(super) fn cambio_en_la_sala(&mut self, de: Id, t: &Tarjeta) {
        let Some(s) = self.mi_sala() else { return };
        for x in s.tocando.iter_mut().filter(|x| x.de == de) {
            (x.nombre, x.foto) = (t.nombre.clone(), t.foto.clone());
        }
        let Some(p) = s.persona_mut(de) else { return };
        if (&p.nombre, &p.foto) == (&t.nombre, &t.foto) {
            return;
        }
        (p.nombre, p.foto) = (t.nombre.clone(), t.foto.clone());
        self.repartir_lista();
        self.contar_capsula();
        self.pedir_foto_en_sala(de);
    }

    /// Le cuenta a todos quién está, con número nuevo.
    pub(super) fn repartir_lista(&mut self) {
        let Some(yo) = self.mi_ficha() else { return };
        let Some(s) = self.mi_sala() else { return };
        s.version += 1;
        let lista = MsjSala::Lista(s.lista(yo));
        self.a_todos(&lista, None);
        self.gente_al_servidor();
        self.poner_conocidos();
        self.rehacer_rutas();
    }

    /// Lo que cada quien cuenta de sí. Quien cambia sin parar no hace repartir la lista cada vez: al rato vale lo último que dijo.
    pub(super) fn contar_como_estan(&mut self) {
        let Some(s) = self.mi_sala() else { return };
        let mut cambio = false;
        for p in &mut s.gente {
            let Some(como) = p.quiere.filter(|c| *c != p.como) else {
                p.quiere = None;
                continue;
            };
            if p.cambios.cabe(Instant::now()) {
                (p.como, p.quiere, cambio) = (como, None, true);
            }
        }
        if cambio {
            self.repartir_lista();
        }
    }

    /// Ya no está. Si se cayó, se le guarda el lugar.
    pub(super) fn quitar_de_la_sala(&mut self, id: Id, guardar_lugar: bool) {
        let Some(s) = self.mi_sala() else { return };
        let Some(i) = s.gente.iter().position(|p| p.id == id) else {
            return;
        };
        let p = s.gente.remove(i);
        if guardar_lugar {
            s.lugares.insert(id, (p.lugar, Instant::now()));
        }
        self.soltar_enlace(p);
        self.repartir_lista();
        self.salio_quien_alojaba();
        tracing::info!("salió {}", id.corta());
        self.suceder(Suceso::Salio(id));
    }

    pub(super) fn sacar(&mut self, id: Id) -> Resultado {
        let Some(s) = self.mi_sala() else {
            return interno("solo quien abrió la burbuja puede sacar");
        };
        if s.persona(id).is_none() && !s.lugares.contains_key(&id) {
            return interno("esa persona no está en la sala");
        }
        s.vetar(id);
        s.lugares.remove(&id);
        if let Some(e) = s.persona(id).and_then(|p| p.enlace.as_ref()) {
            let _ = e.salida.try_send(MsjSala::Fuera);
        }
        self.quitar_de_la_sala(id, false);
        self.renovar_enlace()
    }

    pub(super) fn renovar_enlace(&mut self) -> Resultado {
        let Some(s) = self.mi_sala() else {
            return interno("no hay enlace que cambiar");
        };
        s.pase.copy_from_slice(&azar()[..16]);
        HECHO
    }

    pub(super) fn invitar(&mut self, id: Id) -> Resultado {
        if !self.es_amigo(id) {
            return interno("esa persona no es un amigo");
        }
        if self.contactos.get(&id).is_none_or(|c| c.conversa.is_none()) {
            self.llamar_ya(id);
            return Err(super::sobre_alguien(
                Codigo::AmigoDormido,
                self.nombre_de(id),
            ));
        }
        if self.sala.as_ref().is_some_and(|s| !s.soy_anfitrion) {
            return interno("solo quien abrió la burbuja puede invitar");
        }
        self.abrir_sala()?;
        let Some(s) = self.mi_sala() else {
            return HECHO;
        };
        // Invitarlo de nuevo es perdonarlo.
        s.vetados.retain(|x| *x != id);
        if s.tocando.iter().any(|t| t.de == id) {
            self.admitir(id);
        } else if s.persona(id).is_none() && !s.invitados.contains(&id) {
            s.invitados.push(id);
        }
        HECHO
    }

    /// Lo que vence con el tiempo.
    pub(super) fn pulso_de_anfitrion(&mut self) {
        let (guarda, con_red) = (self.o.tiempos.lugar, self.red == Conexion::Lista);
        let Some(s) = self.mi_sala() else { return };
        if !con_red && s.gente.iter().all(|p| p.enlace.is_none()) {
            // Sin internet y sin nadie a la vista, quien se cayó soy yo: los demás no pierden su lugar por eso.
            let ahora = Instant::now();
            s.lugares.values_mut().for_each(|l| l.1 = ahora);
            s.gente.iter_mut().for_each(|p| p.sin_enlace = ahora);
        }
        s.lugares.retain(|_, (_, desde)| desde.elapsed() < guarda);
        let perdidos: Vec<Id> = s
            .gente
            .iter()
            .filter(|p| p.enlace.is_none() && p.sin_enlace.elapsed() >= guarda)
            .map(|p| p.id)
            .collect();
        for id in perdidos {
            self.quitar_de_la_sala(id, false);
        }
        self.contar_si_me_mude();
        self.contar_como_estan();
    }

    fn contar_si_me_mude(&mut self) {
        let Some(s) = self.mi_sala() else { return };
        let Some(senas) = s.me_mude() else { return };
        tracing::info!("cambié de faro o de dirección de internet: la lista se reparte otra vez");
        s.senas = Some(senas);
        self.repartir_lista();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn a_un_desconocido_no_se_le_cuenta_si_hay_sala() {
        for (con_pase, vuelve) in [(false, false), (true, false), (false, true), (true, true)] {
            let dicho = |hay| negativa(false, hay, con_pase, vuelve);
            assert!(dicho(true).is_some() && dicho(true) == dicho(false));
        }
        assert_eq!(negativa(true, true, false, false), None, "un amigo toca");
        assert_eq!(negativa(true, false, true, false), Some(Negativa::Cerrada));
    }

    #[test]
    fn el_pase_se_compara_entero() {
        let a = [7u8; 16];
        assert!(mismo_pase(&a, &a));
        for i in 0..16 {
            let mut b = a;
            b[i] ^= 1;
            assert!(!mismo_pase(&a, &b));
        }
    }
}
