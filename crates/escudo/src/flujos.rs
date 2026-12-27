//! Memoria de lo que está en curso con cada persona de la sala.
//!
//! Cada una tiene sus propias tablas con tope, así que por mucho que mande solo puede estorbarse a sí misma. Y lo que
//! empieza ella se guarda aparte de lo que empieza esta PC, para que tampoco pueda sacar lo nuestro.
use comun::paquete::{ICMP, TCP, UDP, bandera};
use std::{
    collections::{HashMap, HashSet},
    net::Ipv4Addr,
};

/// Milisegundos desde que se creó el escudo.
pub type Ms = u64;

const TOPE_MIOS: usize = 1024;
const TOPE_SUYOS: usize = 256;
const TOPE_TROZOS: usize = 64;

const VIDA_UDP: Ms = 120_000;
const VIDA_ECO: Ms = 30_000;
const VIDA_ABRIENDO: Ms = 30_000;
const VIDA_CERRANDO: Ms = 120_000;
/// Una partida puede pasar mucho rato callada, por ejemplo en pausa.
const VIDA_TCP: Ms = 2 * 3_600_000;
/// Los trozos de un paquete salen uno detrás de otro.
const VIDA_TROZO: Ms = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Clave {
    pub proto: u8,
    /// Puerto de la otra persona. En los ecos, 0.
    pub suyo: u16,
    /// Puerto de esta PC. En los ecos, el identificador.
    pub mio: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fase {
    Abriendo,
    Viva,
    Cerrando,
}

#[derive(Clone, Copy, Debug)]
struct Flujo {
    fase: Fase,
    ultimo: Ms,
}
impl Flujo {
    fn vivo(&self, proto: u8, t: Ms) -> bool {
        let vida = match (proto, self.fase) {
            (UDP, _) => VIDA_UDP,
            (ICMP, _) => VIDA_ECO,
            (_, Fase::Abriendo) => VIDA_ABRIENDO,
            (_, Fase::Viva) => VIDA_TCP,
            (_, Fase::Cerrando) => VIDA_CERRANDO,
        };
        t.saturating_sub(self.ultimo) <= vida
    }
}

/// Tabla con tope. Cuando se llena sale lo caducado y, si no hay, primero lo que no terminó de abrirse o ya se estaba
/// cerrando, y de eso lo más viejo.
struct Tabla {
    tope: usize,
    flujos: HashMap<Clave, Flujo>,
}
impl Tabla {
    fn nueva(tope: usize) -> Self {
        Tabla {
            tope,
            flujos: HashMap::new(),
        }
    }

    fn poner(&mut self, c: Clave, fase: Fase, t: Ms) {
        if self.flujos.len() >= self.tope && !self.flujos.contains_key(&c) {
            self.flujos.retain(|c, f| f.vivo(c.proto, t));
            if self.flujos.len() >= self.tope {
                let peor = self
                    .flujos
                    .iter()
                    .min_by_key(|(_, f)| (f.fase == Fase::Viva, f.ultimo))
                    .map(|(c, _)| *c);
                peor.and_then(|c| self.flujos.remove(&c));
            }
        }
        self.flujos.insert(c, Flujo { fase, ultimo: t });
    }

    fn buscar(&mut self, c: Clave, t: Ms) -> Option<&mut Flujo> {
        self.flujos.get_mut(&c).filter(|f| f.vivo(c.proto, t))
    }
}

/// Quién empezó una conexión.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empezo {
    Yo,
    Ella,
}

/// Deja pasar tantas cosas por segundo, con una ráfaga de esas mismas.
struct Cubo {
    por_segundo: u64,
    /// En milésimas de ficha.
    fichas: u64,
    ultimo: Ms,
}
impl Cubo {
    fn nuevo(por_segundo: u64) -> Self {
        Cubo {
            por_segundo,
            fichas: por_segundo * 1000,
            ultimo: 0,
        }
    }
    fn gastar(&mut self, t: Ms) -> bool {
        let ganadas = t
            .saturating_sub(self.ultimo)
            .saturating_mul(self.por_segundo);
        self.fichas = self
            .fichas
            .saturating_add(ganadas)
            .min(self.por_segundo * 1000);
        self.ultimo = self.ultimo.max(t);
        let hay = self.fichas >= 1000;
        self.fichas -= if hay { 1000 } else { 0 };
        hay
    }
}

/// Paquetes partidos cuyo primer trozo se aceptó: los demás no traen puertos y solo se reconocen por esto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Partido {
    pub para: Ipv4Addr,
    pub proto: u8,
    pub id: u16,
}
#[derive(Default)]
pub struct Partidos {
    /// Rueda: al llegar al tope se pisa el más viejo.
    lista: Vec<(Partido, Ms)>,
    siguiente: usize,
}
impl Partidos {
    pub fn aceptar(&mut self, p: Partido, t: Ms) {
        if self.lista.len() < TOPE_TROZOS {
            self.lista.push((p, t));
        } else if let Some(sitio) = self.lista.get_mut(self.siguiente) {
            *sitio = (p, t);
            self.siguiente = (self.siguiente + 1) % TOPE_TROZOS;
        }
    }
    /// El primer trozo se detuvo: si antes hubo otro paquete con ese mismo número, ya no vale.
    pub fn olvidar(&mut self, p: Partido) {
        for (_, t) in self.lista.iter_mut().filter(|(q, _)| *q == p) {
            *t = 0;
        }
    }
    pub fn aceptado(&self, p: Partido, t: Ms) -> bool {
        self.lista
            .iter()
            .any(|(q, visto)| *q == p && *visto != 0 && t.saturating_sub(*visto) <= VIDA_TROZO)
    }
}

/// Lo que hay en curso con una persona.
pub struct Vecina {
    mios: Tabla,
    suyos: Tabla,
    /// Puertos UDP de esta PC a los que habló ella primero: lo que se le contesta desde ahí no lo empezó esta PC. Es
    /// por puerto y no por conversación para que no pueda sacarlo llenando una tabla: hay tantos como puertos abiertos.
    udp_suyos: HashSet<u16>,
    pub entran: Partidos,
    ecos: Cubo,
    errores: Cubo,
}
impl Vecina {
    fn nueva() -> Self {
        Vecina {
            mios: Tabla::nueva(TOPE_MIOS),
            suyos: Tabla::nueva(TOPE_SUYOS),
            udp_suyos: HashSet::new(),
            entran: Partidos::default(),
            ecos: Cubo::nuevo(10),
            errores: Cubo::nuevo(50),
        }
    }

    /// Esta PC mandó algo: lo que conteste vuelve, salvo que ya fuera respuesta a algo que empezó ella.
    pub fn abrir_mio(&mut self, c: Clave, t: Ms) {
        if c.proto == UDP && self.udp_suyos.contains(&c.mio) && self.mios.buscar(c, t).is_none() {
            return;
        }
        self.mios.poner(c, Fase::Abriendo, t);
    }

    /// Se aceptó una conexión suya. Si es la misma que ya había empezado esta PC, sigue siendo nuestra.
    pub fn abrir_suyo(&mut self, c: Clave, t: Ms) {
        if self.mios.buscar(c, t).is_none() {
            self.suyos.poner(c, Fase::Abriendo, t);
        }
    }

    /// Se aceptó un UDP suyo, directo o para toda la sala.
    pub fn oir_udp(&mut self, c: Clave, t: Ms) {
        if self.mios.buscar(c, t).is_none() {
            self.udp_suyos.insert(c.mio);
        }
    }

    /// Los puertos UDP `cerrados` dejaron de estar abiertos: por ellos ya no vuelve nada hasta que esta PC hable de
    /// nuevo. De los que nadie usa ya no hace falta acordarse.
    pub fn cambiaron(&mut self, cerrados: &[u16], en_uso: impl Fn(u16) -> bool) {
        if !cerrados.is_empty() {
            self.mios
                .flujos
                .retain(|c, _| c.proto != UDP || !cerrados.contains(&c.mio));
        }
        self.udp_suyos.retain(|p| en_uso(*p));
    }

    /// Un paquete de una conversación conocida que empezó esta PC, sin contarlo como actividad: si contara, la otra
    /// persona podría mantenerla abierta para siempre.
    pub fn espero(&mut self, c: Clave, t: Ms) -> bool {
        self.mios.buscar(c, t).is_some()
    }

    /// Un TCP que no abre conexión, en cualquiera de los dos sentidos: dice de quién es y anota si sigue o se cierra.
    pub fn seguir_tcp(&mut self, c: Clave, banderas: u8, t: Ms) -> Option<Empezo> {
        let (f, quien) = match (self.mios.buscar(c, t), self.suyos.buscar(c, t)) {
            (Some(f), _) => (f, Empezo::Yo),
            (None, Some(f)) => (f, Empezo::Ella),
            _ => return None,
        };
        if banderas & (bandera::FIN | bandera::RST) != 0 {
            f.fase = Fase::Cerrando;
        } else if f.fase == Fase::Abriendo && banderas & bandera::SYN == 0 {
            f.fase = Fase::Viva;
        }
        f.ultimo = t;
        Some(quien)
    }

    pub fn conocido(&mut self, c: Clave, t: Ms) -> bool {
        self.mios.buscar(c, t).is_some()
            || match c.proto {
                TCP => self.suyos.buscar(c, t).is_some(),
                UDP => self.udp_suyos.contains(&c.mio),
                _ => false,
            }
    }

    pub fn cabe_eco(&mut self, t: Ms) -> bool {
        self.ecos.gastar(t)
    }
    pub fn cabe_error(&mut self, t: Ms) -> bool {
        self.errores.gastar(t)
    }
}

/// Una casilla por cada último número de la red /24.
pub struct Vecinas([Option<Box<Vecina>>; 256]);
impl Vecinas {
    pub fn nuevas() -> Self {
        Vecinas([const { None }; 256])
    }
    pub fn de(&mut self, ip: Ipv4Addr) -> &mut Vecina {
        self.0[ip.octets()[3] as usize].get_or_insert_with(|| Box::new(Vecina::nueva()))
    }
    pub fn todas(&mut self) -> impl Iterator<Item = &mut Vecina> {
        self.0.iter_mut().flatten().map(Box::as_mut)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn tcp(suyo: u16) -> Clave {
        Clave {
            proto: TCP,
            suyo,
            mio: 7777,
        }
    }

    #[test]
    fn llenar_no_crece_ni_saca_lo_vivo() {
        let mut v = Vecina::nueva();
        v.abrir_suyo(tcp(1), 1);
        v.seguir_tcp(tcp(1), bandera::ACK, 2);
        v.abrir_mio(tcp(2), 2);
        for i in 10..20_000u16 {
            v.abrir_suyo(tcp(i), 3 + i as u64 / 100);
        }
        assert_eq!(v.suyos.flujos.len(), TOPE_SUYOS);
        assert_eq!(
            v.seguir_tcp(tcp(1), bandera::ACK, 300),
            Some(Empezo::Ella),
            "la conexión buena sobrevive"
        );
        assert_eq!(v.seguir_tcp(tcp(2), bandera::ACK, 300), Some(Empezo::Yo));
        for i in 10..20_000u16 {
            v.abrir_mio(
                Clave {
                    proto: UDP,
                    suyo: i,
                    mio: 1,
                },
                400,
            );
        }
        assert_eq!(v.mios.flujos.len(), TOPE_MIOS);
    }

    #[test]
    fn caducan() {
        let mut v = Vecina::nueva();
        v.abrir_suyo(tcp(1), 0);
        assert_eq!(
            v.seguir_tcp(tcp(1), bandera::ACK, VIDA_ABRIENDO + 1),
            None,
            "nunca terminó de abrirse"
        );
        v.abrir_suyo(tcp(2), 0);
        assert!(v.seguir_tcp(tcp(2), bandera::ACK, 10).is_some());
        assert!(v.seguir_tcp(tcp(2), bandera::ACK, VIDA_TCP).is_some());
        assert!(
            v.seguir_tcp(tcp(2), bandera::FIN | bandera::ACK, VIDA_TCP + 10)
                .is_some()
        );
        assert_eq!(
            v.seguir_tcp(tcp(2), bandera::ACK, VIDA_TCP + 11 + VIDA_CERRANDO),
            None
        );
    }

    #[test]
    fn partidos_con_tope() {
        let p = |id| Partido {
            para: Ipv4Addr::LOCALHOST,
            proto: UDP,
            id,
        };
        let mut x = Partidos::default();
        for id in 0..1000 {
            x.aceptar(p(id), 5);
        }
        assert_eq!(x.lista.len(), TOPE_TROZOS);
        assert!(x.aceptado(p(999), 6) && x.aceptado(p(936), 6) && !x.aceptado(p(935), 6));
        assert!(!x.aceptado(p(999), 6 + VIDA_TROZO));
        x.olvidar(p(998));
        assert!(!x.aceptado(p(998), 6));
    }

    #[test]
    fn el_cubo_se_vacia_y_se_llena() {
        let mut c = Cubo::nuevo(10);
        assert_eq!((0..100).filter(|_| c.gastar(5)).count(), 10);
        assert_eq!((0..100).filter(|_| c.gastar(505)).count(), 5);
        assert!(!c.gastar(0), "un reloj que va hacia atrás no regala nada");
        assert_eq!((0..100).filter(|_| c.gastar(u64::MAX)).count(), 10);
    }
}
