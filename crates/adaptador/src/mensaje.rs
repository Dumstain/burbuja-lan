//! Lo que se dicen la app y el ayudante por la tubería: tramas `[tipo: u8][largo: u16 LE][cuerpo]`.
//!
//! Los dos lados tratan al otro como a un extraño: cada tipo tiene un largo máximo que se mira antes de esperar el
//! cuerpo, y una trama mala corta la conexión, porque después de ella ya no se sabe dónde empieza la siguiente.
use crate::{Config, Fallo, comprobar_grupos};
use comun::paquete::Vista;
use std::net::Ipv4Addr;

/// Lo más grande que pasa por la tarjeta, aunque su MTU sea menor: un aviso capturado en otra tarjeta puede medir esto.
pub const MAX_PAQUETE: usize = 1500;
/// Cuánto se junta, como mucho, en una sola escritura. También es lo que cabe en la tubería.
pub const LOTE: usize = 64 * 1024;
const CABEZA: usize = 3;
const MAX_TEXTO: usize = 300;

const PAQUETE: u8 = 1;
// De la app al ayudante.
const CONFIGURAR: u8 = 2;
const GRUPOS: u8 = 3;
const CERRAR: u8 = 4;
const OTRAS: u8 = 5;
// Del ayudante a la app.
const LISTA: u8 = 16;
const FALLO: u8 = 17;
const NOTA: u8 = 18;
const CERRADA: u8 = 19;

/// El otro lado dijo algo que no existe.
#[derive(Debug, PartialEq, Eq)]
pub struct Basura;
impl From<Basura> for Fallo {
    fn from(_: Basura) -> Self {
        Fallo::Sistema("la tubería trajo algo que no se entiende".into())
    }
}

/// Lo que la app le pide al ayudante. No hay nada más.
#[derive(Debug, PartialEq, Eq)]
pub enum Orden<'a> {
    /// Solo vale una vez, y tiene que ser la primera.
    Configurar {
        ip: Ipv4Addr,
        mtu: u16,
    },
    Grupos(Vec<Ipv4Addr>),
    /// Todavía sin juzgar: cuáles se ponen lo decide el ayudante, una por una.
    Otras(Vec<Ipv4Addr>),
    Paquete(&'a [u8]),
    Cerrar,
}
/// Lo que el ayudante le cuenta a la app.
#[derive(Debug, PartialEq, Eq)]
pub enum Noticia<'a> {
    Lista,
    Paquete(&'a [u8]),
    /// No se pudo, o dejó de poderse. Después de esto cuelga.
    Fallo(Fallo),
    /// Algo salió mal, pero la tarjeta sirve. Solo para los registros.
    Nota(String),
    /// Ya limpió.
    Cerrada,
}

fn tope(tipo: u8) -> Option<usize> {
    Some(match tipo {
        PAQUETE => MAX_PAQUETE,
        CONFIGURAR => 6,
        GRUPOS => 4 * crate::MAX_GRUPOS,
        OTRAS => 4 * crate::MAX_OTRAS,
        CERRAR | LISTA | CERRADA => 0,
        FALLO | NOTA => 1 + MAX_TEXTO,
        _ => return None,
    })
}

fn trama(en: &mut Vec<u8>, tipo: u8, cuerpo: &[u8]) {
    debug_assert!(tope(tipo).is_some_and(|t| cuerpo.len() <= t));
    en.push(tipo);
    en.extend_from_slice(&(cuerpo.len() as u16).to_le_bytes());
    en.extend_from_slice(cuerpo);
}
fn bytes(v: &[Ipv4Addr]) -> Vec<u8> {
    v.iter().flat_map(|ip| ip.octets()).collect()
}
fn ips(b: &[u8]) -> Vec<Ipv4Addr> {
    b.as_chunks::<4>().0.iter().map(|&c| c.into()).collect()
}
/// Sin controles y sin pasar del tope: acaba en un registro.
fn texto_limpio(s: &str) -> String {
    let mut t = String::new();
    for c in s.chars().map(|c| if c.is_control() { ' ' } else { c }) {
        if t.len() + c.len_utf8() > MAX_TEXTO {
            break;
        }
        t.push(c);
    }
    t
}

/// Agrega un paquete a un lote. `false`, y no agrega nada, si no es un IPv4 bien formado que quepa.
pub fn poner_paquete(en: &mut Vec<u8>, p: &[u8]) -> bool {
    let bien = p.len() <= MAX_PAQUETE && Vista::leer(p).is_some();
    if bien {
        trama(en, PAQUETE, p);
    }
    bien
}

impl<'a> Orden<'a> {
    pub fn poner_en(&self, en: &mut Vec<u8>) {
        match self {
            Orden::Configurar { ip, mtu } => {
                let ([a, b, c, d], [x, y]) = (ip.octets(), mtu.to_le_bytes());
                trama(en, CONFIGURAR, &[a, b, c, d, x, y])
            }
            Orden::Grupos(g) => trama(en, GRUPOS, &bytes(g)),
            Orden::Otras(v) => trama(en, OTRAS, &bytes(v)),
            Orden::Paquete(p) => {
                poner_paquete(en, p);
            }
            Orden::Cerrar => trama(en, CERRAR, &[]),
        }
    }
    pub fn leer(tipo: u8, c: &'a [u8]) -> Result<Self, Basura> {
        Ok(match (tipo, c) {
            (CONFIGURAR, &[a, b, x, d, m, n]) => {
                let (ip, mtu) = (Ipv4Addr::new(a, b, x, d), u16::from_le_bytes([m, n]));
                Config {
                    ip,
                    mtu,
                    grupos: vec![],
                }
                .comprobar()
                .map_err(|_| Basura)?;
                Orden::Configurar { ip, mtu }
            }
            (GRUPOS, c) if c.len().is_multiple_of(4) => {
                let g = ips(c);
                comprobar_grupos(&g).map_err(|_| Basura)?;
                Orden::Grupos(g)
            }
            (OTRAS, c) if c.len().is_multiple_of(4) => Orden::Otras(ips(c)),
            (PAQUETE, c) if Vista::leer(c).is_some() => Orden::Paquete(c),
            (CERRAR, []) => Orden::Cerrar,
            _ => return Err(Basura),
        })
    }
}

impl<'a> Noticia<'a> {
    pub fn poner_en(&self, en: &mut Vec<u8>) {
        match self {
            Noticia::Lista => trama(en, LISTA, &[]),
            Noticia::Cerrada => trama(en, CERRADA, &[]),
            Noticia::Paquete(p) => {
                poner_paquete(en, p);
            }
            Noticia::Nota(s) => trama(en, NOTA, texto_limpio(s).as_bytes()),
            Noticia::Fallo(f) => {
                let (n, s) = match f {
                    Fallo::PermisoNegado => (1, ""),
                    Fallo::YaHayOtra => (2, ""),
                    Fallo::NoCompatible => (3, ""),
                    Fallo::RedOcupada => (4, ""),
                    Fallo::Sistema(s) => (0, s.as_str()),
                };
                let mut c = vec![n];
                c.extend_from_slice(texto_limpio(s).as_bytes());
                trama(en, FALLO, &c)
            }
        }
    }
    pub fn leer(tipo: u8, c: &'a [u8]) -> Result<Self, Basura> {
        let texto = |b: &[u8]| texto_limpio(&String::from_utf8_lossy(b));
        Ok(match (tipo, c) {
            (LISTA, []) => Noticia::Lista,
            (CERRADA, []) => Noticia::Cerrada,
            (PAQUETE, c) if Vista::leer(c).is_some() => Noticia::Paquete(c),
            (NOTA, c) => Noticia::Nota(texto(c)),
            (FALLO, [n, resto @ ..]) => Noticia::Fallo(match n {
                1 => Fallo::PermisoNegado,
                2 => Fallo::YaHayOtra,
                3 => Fallo::NoCompatible,
                4 => Fallo::RedOcupada,
                _ => Fallo::Sistema(texto(resto)),
            }),
            _ => return Err(Basura),
        })
    }
}

/// Corta en tramas lo que va llegando. Reserva una sola vez y no crece nunca.
pub struct Cortador {
    bolsa: Box<[u8]>,
    de: usize,
    a: usize,
}
impl Default for Cortador {
    fn default() -> Self {
        Cortador {
            bolsa: vec![0; LOTE].into(),
            de: 0,
            a: 0,
        }
    }
}
impl Cortador {
    /// Dónde poner lo que llegue. Nunca está vacío si antes se sacaron todas las tramas.
    pub fn hueco(&mut self) -> &mut [u8] {
        self.bolsa.copy_within(self.de..self.a, 0);
        (self.de, self.a) = (0, self.a - self.de);
        &mut self.bolsa[self.a..]
    }
    pub fn llegaron(&mut self, n: usize) {
        self.a = (self.a + n).min(self.bolsa.len());
    }
    /// La siguiente trama entera, si ya llegó.
    pub fn trama(&mut self) -> Result<Option<(u8, &[u8])>, Basura> {
        let hay = &self.bolsa[self.de..self.a];
        let &[tipo, x, y, ref resto @ ..] = hay else {
            return Ok(None);
        };
        let largo = u16::from_le_bytes([x, y]) as usize;
        if largo > tope(tipo).ok_or(Basura)? {
            return Err(Basura);
        }
        if resto.len() < largo {
            return Ok(None);
        }
        let inicio = self.de + CABEZA;
        self.de = inicio + largo;
        Ok(Some((tipo, &self.bolsa[inicio..inicio + largo])))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::nuevo_udp;

    fn udp(n: usize) -> Vec<u8> {
        nuevo_udp(
            "192.168.213.2:5000".parse().unwrap(),
            "192.168.213.3:6000".parse().unwrap(),
            &vec![7; n],
        )
    }

    #[test]
    fn van_y_vuelven_aunque_lleguen_en_pedazos() {
        let (chico, grande) = (udp(0), udp(MAX_PAQUETE - 28));
        let ordenes = || {
            [
                Orden::Configurar {
                    ip: Ipv4Addr::new(192, 168, 213, 2),
                    mtu: 1400,
                },
                Orden::Grupos(vec![
                    Ipv4Addr::new(224, 0, 2, 60),
                    Ipv4Addr::new(239, 1, 2, 3),
                ]),
                Orden::Grupos(vec![]),
                Orden::Otras(vec![Ipv4Addr::new(26, 1, 2, 3); crate::MAX_OTRAS]),
                Orden::Otras(vec![]),
                Orden::Paquete(&chico),
                Orden::Paquete(&grande),
                Orden::Cerrar,
            ]
        };
        let mut todo = vec![];
        ordenes().iter().for_each(|o| o.poner_en(&mut todo));
        for paso in [1, 2, 7, 1000, todo.len()] {
            let (mut c, mut vistas) = (Cortador::default(), 0);
            for t in todo.chunks(paso) {
                c.hueco()[..t.len()].copy_from_slice(t);
                c.llegaron(t.len());
                while let Some((tipo, cuerpo)) = c.trama().unwrap() {
                    assert_eq!(Orden::leer(tipo, cuerpo).unwrap(), ordenes()[vistas]);
                    vistas += 1;
                }
            }
            assert_eq!(vistas, ordenes().len(), "en pedazos de {paso}");
        }
    }

    #[test]
    fn noticias() {
        let fallos = [
            Fallo::PermisoNegado,
            Fallo::YaHayOtra,
            Fallo::NoCompatible,
            Fallo::RedOcupada,
            Fallo::Sistema("no se pudo".into()),
        ];
        for n in fallos.into_iter().map(Noticia::Fallo).chain([
            Noticia::Lista,
            Noticia::Cerrada,
            Noticia::Nota("ojo".into()),
        ]) {
            let mut b = vec![];
            n.poner_en(&mut b);
            assert_eq!(Noticia::leer(b[0], &b[3..]).unwrap(), n);
        }
        let mut b = vec![];
        Noticia::Nota(format!("a\n\x1b[31m{}", "ñ".repeat(500))).poner_en(&mut b);
        let Noticia::Nota(s) = Noticia::leer(b[0], &b[3..]).unwrap() else {
            panic!()
        };
        assert!(s.len() <= MAX_TEXTO && !s.contains(char::is_control) && s.ends_with('ñ'));
    }

    #[test]
    fn rechaza_largos_falsos_antes_de_esperar_el_cuerpo() {
        for (tipo, largo) in [
            (PAQUETE, 1501u16),
            (PAQUETE, u16::MAX),
            (CONFIGURAR, 7),
            (GRUPOS, 65),
            (CERRAR, 1),
            (NOTA, 302),
            (0, 0),
            (OTRAS, 257),
            (6, 0),
            (255, 9),
        ] {
            let mut c = Cortador::default();
            c.hueco()[..3].copy_from_slice(&[tipo, largo as u8, (largo >> 8) as u8]);
            c.llegaron(3);
            assert_eq!(c.trama(), Err(Basura), "{tipo} {largo}");
        }
    }

    #[test]
    fn rechaza_ordenes_malas() {
        let malas: [(u8, &[u8]); 13] = [
            (CONFIGURAR, &[10, 0, 0, 1, 0x78, 5]),
            (CONFIGURAR, &[192, 168, 1, 255, 0x78, 5]),
            (CONFIGURAR, &[192, 168, 1, 2, 0, 0]),
            (CONFIGURAR, &[192, 168, 1, 2, 0x78]),
            (CONFIGURAR, &[]),
            (GRUPOS, &[224, 0, 2]),
            (GRUPOS, &[8, 8, 8, 8]),
            (GRUPOS, &[224, 0, 0, 251]),
            (OTRAS, &[26, 1, 2]),
            (PAQUETE, &[]),
            (PAQUETE, &[0x60; 40]),
            (LISTA, &[]),
            (FALLO, &[0]),
        ];
        for (t, c) in malas {
            assert_eq!(Orden::leer(t, c), Err(Basura), "{t} {c:?}");
        }
        assert_eq!(
            Noticia::leer(CONFIGURAR, &[192, 168, 1, 2, 0x78, 5]),
            Err(Basura)
        );
        assert_eq!(Noticia::leer(FALLO, &[]), Err(Basura));
        let mut b = vec![];
        assert!(
            !poner_paquete(&mut b, &udp(MAX_PAQUETE))
                && !poner_paquete(&mut b, b"hola")
                && b.is_empty()
        );
    }

    #[test]
    fn la_basura_no_tumba() {
        let mut s = 7u64;
        let mut azar = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        for _ in 0..3000 {
            let mut c = Cortador::default();
            for _ in 0..20 {
                let n = (azar() % 400) as usize;
                for b in &mut c.hueco()[..n] {
                    *b = if azar() % 3 == 0 {
                        azar() as u8
                    } else {
                        (azar() % 20) as u8
                    };
                }
                c.llegaron(n);
                let roto = loop {
                    match c.trama() {
                        Ok(Some((t, x))) => _ = (Orden::leer(t, x), Noticia::leer(t, x)),
                        Ok(None) => break false,
                        Err(Basura) => break true,
                    }
                };
                if roto {
                    break;
                }
            }
        }
    }
}
