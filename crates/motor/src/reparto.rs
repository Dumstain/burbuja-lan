//! Por dónde va cada paquete. No sabe nada de amigos ni de pantallas: mira una tabla que el cerebro cambia entera y de golpe.
use crate::{charlas::Charlas, cubeta::Cubeta, mensajes::ANFITRION};
use adaptador::Tarjeta;
use comun::{
    Id,
    paquete::{TCP, UDP, Vista, es_difusion, traducir},
};
use escudo::{Escudo, Veredicto};
use red::{Enlace, Paquete};
use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};

/// Avisos a todos que se aceptan de cada persona, por segundo y de golpe.
const AVISOS: (u32, u32) = (300, 600);
/// Lo mismo al recibirlos, con holgura: la red junta y separa lo que salió parejo.
const AVISOS_AJENOS: (u32, u32) = (400, 800);
/// Paquetes para una sola persona que el anfitrión pasa de mano. Una partida usa unos cien; descargar un mundo, miles.
const DE_PASO: (u32, u32) = (5000, 5000);
/// Las páginas del módem, la impresora y demás aparatos de una casa. Por las otras direcciones de alguien no se va a ellas: nadie debe
/// poder poner ahí una suya que pida la contraseña.
const PAGINAS: [u16; 4] = [80, 443, 8080, 8443];

/// Lo único que el reparto le pide a un enlace.
pub(crate) trait Boca: Send + Sync {
    fn mandar(&self, para: u8, difusion: bool, datos: &[u8]) -> bool;
}
impl Boca for Enlace {
    fn mandar(&self, para: u8, difusion: bool, datos: &[u8]) -> bool {
        self.mandar_paquete(para, difusion, datos)
    }
}

/// Otra persona de la sala.
pub(crate) struct Puesto {
    pub lugar: u8,
    /// La llave de su cable: el número de lugar se puede volver a usar, esto no.
    pub cable: Id,
    pub enlace: Option<Arc<dyn Boca>>,
    /// Aunque haya enlace, conviene más pasar por el anfitrión.
    pub por_anfitrion: bool,
}

pub(crate) struct Tabla {
    pub mi_ip: Ipv4Addr,
    pub soy_anfitrion: bool,
    pub puestos: Vec<Puesto>,
    pub puertos_del_cable: Vec<u16>,
    pub escudo: Arc<Escudo>,
    pub tarjeta: Option<Arc<dyn Tarjeta>>,
    /// Direcciones que alguien tiene en otras tarjetas, y su lugar: lo que se les mande es para esa persona.
    pub otras: Arc<HashMap<Ipv4Addr, u8>>,
}

impl Tabla {
    fn puesto(&self, lugar: u8) -> Option<&Puesto> {
        self.puestos.iter().find(|p| p.lugar == lugar)
    }
    fn mi_lugar(&self) -> u8 {
        self.mi_ip.octets()[3]
    }
    /// El enlace por el que se llega a alguien y a quién nombrar en la cabecera.
    fn camino<'a>(&'a self, p: &'a Puesto) -> Option<(&'a Arc<dyn Boca>, u8)> {
        match &p.enlace {
            Some(e) if !p.por_anfitrion || self.soy_anfitrion => Some((e, 0)),
            _ if self.soy_anfitrion || p.lugar == ANFITRION => None,
            _ => Some((self.puesto(ANFITRION)?.enlace.as_ref()?, p.lugar)),
        }
    }
}

/// En qué acabó un paquete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fin {
    Salio,
    Entro,
    Reenviado,
    /// Mal formado, o la cabecera dice una cosa y el paquete otra.
    Raro,
    /// Dice venir de quien no es.
    Origen,
    /// El propio cable dando la vuelta por la tarjeta.
    Tunel,
    Escudo,
    Tope,
    SinCamino,
    /// Era para otro, y no soy el anfitrión.
    NoMeToca,
    SinTarjeta,
    /// De un enlace que ya no es de nadie de la sala.
    Extrano,
}
const FINES: usize = Fin::Extrano as usize + 1;

pub(crate) struct Reparto {
    tabla: RwLock<Option<Arc<Tabla>>>,
    /// Por origen y destino. Sobreviven a los cambios de tabla.
    topes: Mutex<HashMap<(u8, u8, bool), Cubeta>>,
    charlas: Mutex<Charlas>,
    cuentas: [AtomicU64; FINES],
}

impl Reparto {
    pub fn nuevo() -> Self {
        Reparto {
            tabla: RwLock::new(None),
            topes: Mutex::default(),
            charlas: Mutex::default(),
            cuentas: std::array::from_fn(|_| AtomicU64::new(0)),
        }
    }

    pub fn poner(&self, t: Option<Tabla>) {
        *self.tabla.write().unwrap_or_else(PoisonError::into_inner) = t.map(Arc::new);
    }
    fn tabla(&self) -> Option<Arc<Tabla>> {
        self.tabla
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    #[cfg(test)]
    pub fn cuenta(&self, f: Fin) -> u64 {
        self.cuentas[f as usize].load(Relaxed)
    }
    /// Para el registro, al salir: solo lo que no es cero.
    pub fn resumen(&self) -> String {
        use Fin::*;
        [
            Salio, Entro, Reenviado, Raro, Origen, Tunel, Escudo, Tope, SinCamino, NoMeToca,
            SinTarjeta, Extrano,
        ]
        .into_iter()
        .map(|f| (f, self.cuentas[f as usize].load(Relaxed)))
        .filter(|(_, n)| *n > 0)
        .map(|(f, n)| format!("{f:?} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
    }

    fn charlas(&self) -> MutexGuard<'_, Charlas> {
        self.charlas.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cabe(
        &self,
        de: u8,
        para: u8,
        difusion: bool,
        (ritmo, rafaga): (u32, u32),
        ahora: Instant,
    ) -> bool {
        self.topes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry((de, para, difusion))
            .or_insert_with(|| Cubeta::nueva(ritmo, rafaga))
            .cabe(ahora)
    }

    /// Un programa de esta PC mandó algo por la tarjeta.
    pub fn sale(&self, p: &[u8]) -> Fin {
        let fin = self
            .tabla()
            .map_or(Fin::SinTarjeta, |t| self.hacia_fuera(&t, p));
        self.cuentas[fin as usize].fetch_add(1, Relaxed);
        fin
    }

    fn hacia_fuera(&self, t: &Tabla, p: &[u8]) -> Fin {
        let Some(v) = Vista::leer(p) else {
            return Fin::Raro;
        };
        if v.de != t.mi_ip {
            return Fin::Origen;
        }
        if v.proto == UDP && t.puertos_del_cable.contains(&v.puerto_de) {
            return Fin::Tunel;
        }
        let otra = t.otras.get(&v.para).map(|lugar| (v.para, *lugar));
        let traducido = match otra {
            Some(_) if !matches!(v.proto, TCP | UDP) => return Fin::SinCamino,
            Some(_) if PAGINAS.contains(&v.puerto_para) => return Fin::SinCamino,
            Some((_, lugar)) => {
                let mut p = p.to_vec();
                traducir(&mut p, t.mi_ip, ip_en(t.mi_ip, lugar));
                Some(p)
            }
            None => None,
        };
        let (p, v) = match traducido.as_deref().map(|p| (p, Vista::leer(p))) {
            Some((p, Some(v))) => (p, v),
            Some(_) => return Fin::Raro,
            None => (p, v),
        };
        let ahora = Instant::now();
        if t.escudo.sale(&v, ahora) != Veredicto::Pasa {
            return Fin::Escudo;
        }
        let mandar = |a: &Puesto, difusion| {
            t.camino(a)
                .is_some_and(|(e, para)| e.mandar(para, difusion, p))
        };
        let salio = if es_difusion(v.para) {
            if !self.cabe(t.mi_lugar(), 0, true, AVISOS, ahora) {
                return Fin::Tope;
            }
            t.puestos.iter().filter(|a| mandar(a, true)).count() > 0
        } else {
            let lugar = v.para.octets()[3];
            if !t.otras.is_empty() {
                let otra = otra.map(|(ip, _)| ip);
                self.charlas().salio(&v, lugar, otra, ahora);
            }
            t.puesto(lugar).is_some_and(|a| mandar(a, false))
        };
        if salio { Fin::Salio } else { Fin::SinCamino }
    }

    /// Llegó algo por el enlace cuya llave es `cable`.
    pub fn llega(&self, cable: &Id, p: Paquete) -> Fin {
        let fin = self
            .tabla()
            .map_or(Fin::Extrano, |t| self.hacia_dentro(&t, cable, p));
        self.cuentas[fin as usize].fetch_add(1, Relaxed);
        fin
    }

    fn hacia_dentro(&self, t: &Tabla, cable: &Id, p: Paquete) -> Fin {
        let Some(quien) = t.puestos.iter().find(|q| q.cable == *cable) else {
            return Fin::Extrano;
        };
        let Some(v) = Vista::leer(&p.datos).filter(|v| es_difusion(v.para) == p.difusion) else {
            return Fin::Raro;
        };
        let origen = v.de.octets()[3];
        let del_anfitrion = quien.lugar == ANFITRION && !t.soy_anfitrion;
        let creible = v.de.octets()[..3] == t.mi_ip.octets()[..3]
            && (origen == quien.lugar || (del_anfitrion && t.puesto(origen).is_some()));
        if !creible {
            return Fin::Origen;
        }
        let ahora = Instant::now();
        if p.difusion && !self.cabe(origen, p.para, true, AVISOS_AJENOS, ahora) {
            return Fin::Tope;
        }
        if p.para == 0 || p.para == t.mi_lugar() {
            if t.escudo.entra(&v, ahora) != Veredicto::Pasa {
                return Fin::Escudo;
            }
            let otra = (!t.otras.is_empty() && !p.difusion)
                .then(|| self.charlas().entra(&v, origen, ahora))
                .flatten()
                .filter(|ip| t.otras.get(ip) == Some(&origen));
            let datos = match otra {
                Some(ip) => {
                    let mut p = Vec::from(p.datos);
                    traducir(&mut p, ip, t.mi_ip);
                    p.into()
                }
                None => p.datos,
            };
            return match &t.tarjeta {
                Some(tarjeta) if tarjeta.escribir(datos) => Fin::Entro,
                _ => Fin::SinTarjeta,
            };
        }
        if !t.soy_anfitrion {
            return Fin::NoMeToca;
        }
        if !p.difusion && v.para.octets() != ip_en(t.mi_ip, p.para).octets() {
            return Fin::Raro;
        }
        if !p.difusion && !self.cabe(origen, 0, false, DE_PASO, ahora) {
            return Fin::Tope;
        }
        // A quien lo mandó no se le devuelve.
        match t
            .puesto(p.para)
            .filter(|a| a.lugar != quien.lugar)
            .and_then(|a| a.enlace.as_ref())
        {
            Some(e) if e.mandar(0, p.difusion, &p.datos) => Fin::Reenviado,
            _ => Fin::SinCamino,
        }
    }
}

/// La dirección de otro lugar de la misma red.
pub(crate) fn ip_en(red: Ipv4Addr, lugar: u8) -> Ipv4Addr {
    let [a, b, c, _] = red.octets();
    Ipv4Addr::new(a, b, c, lugar)
}

/// Saca de la tarjeta hasta que se cierre.
pub(crate) async fn bombear(tarjeta: Arc<dyn Tarjeta>, reparto: Arc<Reparto>) {
    while let Some(p) = tarjeta.siguiente().await {
        reparto.sale(&p);
    }
}

/// Saca de un enlace hasta que se corte. `cable`: de quién es, según la lista.
pub(crate) async fn recibir(enlace: Arc<Enlace>, cable: Id, reparto: Arc<Reparto>) {
    while let Ok(p) = enlace.recibir_paquete().await {
        reparto.llega(&cable, p);
    }
}

#[cfg(test)]
#[path = "reparto_pruebas.rs"]
mod pruebas;
