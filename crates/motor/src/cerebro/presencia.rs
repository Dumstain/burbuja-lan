//! Quién está de verdad. La lista la escribe el anfitrión y una firma vieja sigue siendo buena: antes de creerle que alguien vino, a
//! esa persona se le manda un número nuevo y tiene que devolverlo firmado. Un enlace propio con su cable también lo demuestra.
use super::{Cerebro, gente::Persona, sala::SalaViva};
use crate::{
    cubeta::Cubeta,
    firma::{Firma, Lugar, Reto},
    mensajes::{ANFITRION, MsjSala},
    texto::{DICHO, limpiar},
};
use comun::{Id, api::Suceso};
use std::time::Instant;

/// Lo que se guarda de alguien mientras contesta.
const DICHOS: usize = 8;

/// Lo que me consta de alguien de la lista.
pub(super) struct Presencia {
    consta: bool,
    reto: Reto,
    /// Llegó estando yo dentro: se anuncia la primera vez que conste.
    anunciar: bool,
    /// Ya constó alguna vez: cuando se vaya, se dice.
    vista: bool,
    /// Lo que dijo mientras tanto, según el anfitrión: suena cuando conste.
    dichos: Vec<String>,
    /// Los retos suyos que contesto.
    retos: Cubeta,
}
impl Presencia {
    pub fn nueva(consta: bool, anunciar: bool) -> Self {
        Presencia {
            consta,
            reto: reto_nuevo(),
            anunciar,
            vista: consta,
            dichos: vec![],
            retos: Cubeta::nueva(1, 5),
        }
    }
    /// Tiene que volver a demostrar que está. Lo que ya se dijo de esa persona no se olvida.
    pub fn cambio_de_cable(&mut self, consta: bool) {
        (self.consta, self.reto) = (consta, reto_nuevo());
    }
    pub fn vista(&self) -> bool {
        self.vista
    }
    /// Lo devuelve si ya se puede oír.
    pub fn oir(&mut self, texto: String) -> Option<String> {
        if self.consta {
            return Some(texto);
        }
        if self.dichos.len() < DICHOS {
            self.dichos.push(limpiar(&texto, DICHO));
        }
        None
    }
}

fn reto_nuevo() -> Reto {
    let mut reto = Reto::default();
    reto.copy_from_slice(&super::azar()[..16]);
    reto
}

impl SalaViva {
    /// Los demás, sin aquellos de los que solo tengo la palabra del anfitrión.
    pub fn presentes(&self) -> impl Iterator<Item = &Persona> {
        self.gente.iter().filter(|p| p.presencia.consta)
    }
}

impl Cerebro {
    /// Le pregunta a alguien si de verdad está. Se repite cada segundo mientras no conteste.
    pub(super) fn retar(&mut self, id: Id) {
        let Some(s) = &self.sala else { return };
        let Some(p) = s.persona(id).filter(|p| !p.presencia.consta) else {
            return;
        };
        let (anfitrion, reto) = (
            s.anfitrion,
            MsjSala::Reto {
                de: s.lugar,
                para: p.lugar,
                reto: p.presencia.reto,
            },
        );
        self.decir_en_sala(anfitrion, reto);
    }
    pub(super) fn retar_a_los_que_faltan(&mut self) {
        let Some(s) = &self.sala else { return };
        let faltan = s.gente.iter().filter(|p| !p.presencia.consta);
        for id in faltan.map(|p| p.id).collect::<Vec<_>>() {
            self.retar(id);
        }
    }

    /// `por`: el lugar de quien me lo dice. El anfitrión lleva los de los demás; nadie más habla por otros.
    pub(super) fn me_retan(&mut self, por: u8, de: u8, para: u8, reto: Reto) {
        let Some(s) = &mut self.sala else { return };
        if s.soy_anfitrion {
            return self.llevar(por, de, para, MsjSala::Reto { de, para, reto });
        }
        let (Some(cable), true) = (
            s.senas.as_ref().map(|s| s.id()),
            por == ANFITRION && para == s.lugar,
        ) else {
            return;
        };
        let (anfitrion, sala, lugar) = (s.anfitrion, s.clave, s.lugar);
        let Some(quien) = s.gente.iter_mut().find(|p| p.lugar == de) else {
            return;
        };
        if !quien.presencia.retos.cabe(Instant::now()) {
            return;
        }
        let mio = Lugar {
            sala: &sala,
            anfitrion,
            cable,
        };
        let firma = Firma::sigo_aqui(&self.llave, mio, quien.id, &reto);
        let respuesta = MsjSala::SigoAqui {
            de: lugar,
            para: de,
            firma,
        };
        self.decir_en_sala(anfitrion, respuesta);
    }

    pub(super) fn contesto_el_reto(&mut self, por: u8, de: u8, para: u8, firma: Firma) {
        let Some(s) = &self.sala else { return };
        if s.soy_anfitrion {
            return self.llevar(por, de, para, MsjSala::SigoAqui { de, para, firma });
        }
        if por != ANFITRION || para != s.lugar {
            return;
        }
        let Some(p) = s.por_lugar(de).filter(|p| !p.presencia.consta) else {
            return;
        };
        let suyo = Lugar {
            sala: &s.clave,
            anfitrion: s.anfitrion,
            cable: p.senas.id(),
        };
        let id = p.id;
        if firma.contesta(id, suyo, self.yo, &p.presencia.reto) {
            self.consta(id);
            self.rehacer_rutas();
        } else {
            // Quien lo haga a propósito no debe poder llenar el registro.
            tracing::debug!("{} no contestó bien si está", id.corta());
        }
    }

    /// Anfitrión: lo pasa a quien va, si lo manda quien dice.
    fn llevar(&mut self, por: u8, de: u8, para: u8, m: MsjSala) {
        let a = self.sala.as_ref().and_then(|s| s.por_lugar(para));
        if let Some(id) = a.map(|p| p.id).filter(|_| por == de) {
            self.decir_en_sala(id, m);
        }
    }

    /// Ya no es solo palabra del anfitrión.
    pub(super) fn consta(&mut self, id: Id) {
        let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(id)) else {
            return;
        };
        p.presencia.consta = true;
        let nuevo = !std::mem::replace(&mut p.presencia.vista, true);
        let dichos = std::mem::take(&mut p.presencia.dichos);
        if nuevo && p.presencia.anunciar {
            self.suceder(Suceso::Entro(id));
        }
        for texto in dichos {
            self.suena_dicho(id, &texto);
        }
    }
}
