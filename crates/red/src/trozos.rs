//! Cabecera de los paquetes de la sala, y cómo se parten y se arman los que no caben en un datagrama.
//!
//! `[tipo:4 bits | versión:4 bits][para]` y, en los trozos, `[id:u16][parte:u8][total:u8]`.
use bytes::{BufMut, Bytes, BytesMut};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// Lo más grande que se manda o se acepta: un paquete IP de Ethernet.
pub const PAQUETE_MAXIMO: usize = 1500;
pub(crate) const CADUCIDAD: Duration = Duration::from_millis(500);
/// Paquetes a medio armar por enlace.
pub(crate) const A_MEDIAS: usize = 64;
const PARTES: usize = 4;
const CABEZA: usize = 2;
const CABEZA_TROZO: usize = 6;
const VERSION: u8 = 1;
/// Paquetes ya entregados que se recuerdan, para no armarlos dos veces si llegan trozos repetidos.
const ENTREGADOS: usize = 64;

const ENTERO: u8 = 1;
const TROZO: u8 = 2;
const DIFUSION: u8 = 3;
const TROZO_DIFUSION: u8 = 4;

/// Un paquete IP que cruza el enlace. Sin comprobar por dentro: eso le toca a quien lo recibe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paquete {
    /// Último octeto de a quién va; 0 es quien lo recibe. Solo el anfitrión reenvía.
    pub para: u8,
    /// Es una copia de algo dirigido a todos.
    pub difusion: bool,
    pub datos: Bytes,
}

/// Datagramas listos para salir. `None` si está vacío, si pasa de [`PAQUETE_MAXIMO`] o si no cabe en cuatro trozos.
pub(crate) fn partir(
    para: u8,
    difusion: bool,
    datos: &[u8],
    cabe: usize,
    id: u16,
) -> Option<([Bytes; PARTES], usize)> {
    if datos.is_empty() || datos.len() > PAQUETE_MAXIMO {
        return None;
    }
    let mut v: [Bytes; PARTES] = Default::default();
    if datos.len() + CABEZA <= cabe {
        let mut b = BytesMut::with_capacity(CABEZA + datos.len());
        b.put_u8((if difusion { DIFUSION } else { ENTERO }) << 4 | VERSION);
        b.put_u8(para);
        b.put_slice(datos);
        v[0] = b.freeze();
        return Some((v, 1));
    }
    let cada = cabe.checked_sub(CABEZA_TROZO).filter(|c| *c > 0)?;
    let total = datos.len().div_ceil(cada);
    if total > PARTES {
        return None;
    }
    for (i, (sitio, trozo)) in v.iter_mut().zip(datos.chunks(cada)).enumerate() {
        let mut b = BytesMut::with_capacity(CABEZA_TROZO + trozo.len());
        b.put_u8((if difusion { TROZO_DIFUSION } else { TROZO }) << 4 | VERSION);
        b.put_u8(para);
        b.put_u16(id);
        b.put_u8(i as u8);
        b.put_u8(total as u8);
        b.put_slice(trozo);
        *sitio = b.freeze();
    }
    Some((v, total))
}

struct AMedias {
    id: u16,
    para: u8,
    difusion: bool,
    partes: [Option<Bytes>; PARTES],
    total: usize,
    largo: usize,
    desde: Instant,
}

/// Junta los trozos que llegan, en cualquier orden. Nunca guarda más de [`A_MEDIAS`] paquetes de 1500 bytes.
#[derive(Default)]
pub(crate) struct Armador {
    /// Del más viejo al más nuevo.
    a_medias: VecDeque<AMedias>,
    /// Se olvidan a la vez que lo incompleto: el identificador da la vuelta y el mismo número vuelve a ser otro paquete.
    entregados: VecDeque<(u16, Instant)>,
}

impl Armador {
    /// Un datagrama recién llegado. Devuelve el paquete si ya está entero; lo que no se entiende se ignora.
    pub(crate) fn recibir(&mut self, d: Bytes, ahora: Instant) -> Option<Paquete> {
        let &[t, para, ..] = &d[..] else { return None };
        if t & 15 != VERSION {
            return None;
        }
        match t >> 4 {
            tipo @ (ENTERO | DIFUSION) if (1..=PAQUETE_MAXIMO).contains(&(d.len() - CABEZA)) => {
                Some(Paquete {
                    para,
                    difusion: tipo == DIFUSION,
                    datos: d.slice(CABEZA..),
                })
            }
            tipo @ (TROZO | TROZO_DIFUSION) => self.trozo(tipo == TROZO_DIFUSION, para, &d, ahora),
            _ => None,
        }
    }

    fn trozo(&mut self, difusion: bool, para: u8, d: &[u8], ahora: Instant) -> Option<Paquete> {
        let (&[_, _, i1, i0, parte, total], datos) = d.split_first_chunk::<CABEZA_TROZO>()?;
        let (id, parte, total) = (u16::from_be_bytes([i1, i0]), parte as usize, total as usize);
        if !(2..=PARTES).contains(&total)
            || parte >= total
            || datos.is_empty()
            || datos.len() > PAQUETE_MAXIMO
        {
            return None;
        }
        let viejo = |t: Instant| ahora.saturating_duration_since(t) > CADUCIDAD;
        while self.a_medias.front().is_some_and(|m| viejo(m.desde)) {
            self.a_medias.pop_front();
        }
        while self.entregados.front().is_some_and(|(_, t)| viejo(*t)) {
            self.entregados.pop_front();
        }
        if self.entregados.iter().any(|(e, _)| *e == id) {
            return None;
        }
        // Los trozos de un paquete llegan casi juntos: buscar desde el más nuevo acierta enseguida.
        let sitio = match self.a_medias.iter().rposition(|m| m.id == id) {
            Some(s) => s,
            None => {
                if self.a_medias.len() == A_MEDIAS {
                    self.a_medias.pop_front();
                }
                let partes = Default::default();
                self.a_medias.push_back(AMedias {
                    id,
                    para,
                    difusion,
                    partes,
                    total,
                    largo: 0,
                    desde: ahora,
                });
                self.a_medias.len() - 1
            }
        };
        let m = self.a_medias.get_mut(sitio)?;
        let hueco = m.partes.get_mut(parte)?;
        if hueco.is_some() && (m.total, m.para, m.difusion) == (total, para, difusion) {
            return None; // repetido
        }
        if (m.total, m.para, m.difusion) != (total, para, difusion)
            || m.largo + datos.len() > PAQUETE_MAXIMO
        {
            // Trozos que se contradicen: no hay forma de saber cuál es el bueno.
            self.a_medias.remove(sitio);
            return None;
        }
        // Copia propia: el datagrama puede ser un pedacito de un búfer de recepción mucho mayor.
        *hueco = Some(Bytes::copy_from_slice(datos));
        m.largo += datos.len();
        if m.partes.iter().flatten().count() < total {
            return None;
        }
        let m = self.a_medias.remove(sitio)?;
        if self.entregados.len() == ENTREGADOS {
            self.entregados.pop_front();
        }
        self.entregados.push_back((id, ahora));
        let mut b = BytesMut::with_capacity(m.largo);
        m.partes.iter().flatten().for_each(|p| b.put_slice(p));
        Some(Paquete {
            para,
            difusion,
            datos: b.freeze(),
        })
    }

    #[cfg(test)]
    fn guardado(&self) -> usize {
        self.a_medias
            .iter()
            .flat_map(|m| m.partes.iter().flatten())
            .map(Bytes::len)
            .sum()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Azar repetible (xorshift).
    struct Azar(u64);
    impl Azar {
        fn n(&mut self, tope: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % tope.max(1) as u64) as usize
        }
    }

    fn datos(n: usize, semilla: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 31 + semilla * 7) as u8).collect()
    }
    fn piezas(difusion: bool, d: &[u8], cabe: usize, id: u16) -> Vec<Bytes> {
        let (v, n) = partir(9, difusion, d, cabe, id).unwrap();
        v[..n].to_vec()
    }

    #[test]
    fn todos_los_tamanos_van_y_vuelven() {
        let ahora = Instant::now();
        // 1162 es lo que cabe con el MTU mínimo de QUIC; 382 obliga a cuatro trozos.
        for cabe in [382, 760, 1162, 1414] {
            let mut a = Armador::default();
            for n in 1..=PAQUETE_MAXIMO {
                let d = datos(n, n);
                let v = piezas(n % 2 == 0, &d, cabe, n as u16);
                assert!(v.iter().all(|p| p.len() <= cabe));
                assert_eq!(
                    v.len(),
                    if n + 2 <= cabe {
                        1
                    } else {
                        n.div_ceil(cabe - 6)
                    }
                );
                let mut salidas: Vec<_> = v
                    .into_iter()
                    .rev()
                    .filter_map(|p| a.recibir(p, ahora))
                    .collect();
                let p = salidas.pop().unwrap();
                assert!(salidas.is_empty());
                assert_eq!((p.para, p.difusion, &p.datos[..]), (9, n % 2 == 0, &d[..]));
            }
            assert_eq!(a.guardado(), 0);
        }
    }

    #[test]
    fn no_parte_lo_que_no_debe() {
        assert!(partir(0, false, &[], 1162, 0).is_none());
        assert!(partir(0, false, &datos(1501, 0), 9000, 0).is_none());
        assert!(
            partir(0, false, &datos(1500, 0), 380, 0).is_none(),
            "serían cinco trozos"
        );
        for cabe in 0..=6 {
            assert!(partir(0, false, &datos(100, 0), cabe, 0).is_none());
        }
    }

    #[test]
    fn aguanta_perdida_repeticion_y_desorden() {
        let (mut azar, mut a, base) = (
            Azar(0x1234_5678_9abc_def1),
            Armador::default(),
            Instant::now(),
        );
        let total = 20_000usize;
        let mut originales = Vec::new();
        let mut cable: Vec<Bytes> = Vec::new();
        let (mut perdidos, mut llegaron) = (vec![false; total], vec![0u8; total]);
        for (i, perdido) in perdidos.iter_mut().enumerate() {
            let mut d = datos(4 + azar.n(1497), i);
            d[..4].copy_from_slice(&(i as u32).to_le_bytes());
            for p in piezas(false, &d, 1162, i as u16) {
                if azar.n(100) < 5 {
                    *perdido = true;
                    continue;
                }
                if azar.n(100) < 5 && p[0] >> 4 == TROZO {
                    cable.push(p.clone());
                }
                cable.push(p);
            }
            originales.push(d);
        }
        // Cada datagrama se cruza con alguno de los 20 siguientes.
        for i in 0..cable.len() {
            let j = (i + azar.n(20)).min(cable.len() - 1);
            cable.swap(i, j);
        }
        for (i, p) in cable.into_iter().enumerate() {
            // Un datagrama cada 100 microsegundos.
            if let Some(p) = a.recibir(p, base + Duration::from_micros(i as u64 * 100)) {
                let n = u32::from_le_bytes(p.datos[..4].try_into().unwrap()) as usize;
                assert_eq!(p.datos, originales[n], "llegó distinto");
                llegaron[n] += 1;
            }
        }
        for n in 0..total {
            assert_eq!(
                llegaron[n],
                !perdidos[n] as u8,
                "paquete {n} de {} bytes",
                originales[n].len()
            );
        }
    }

    #[test]
    fn caducan() {
        let (mut a, t) = (Armador::default(), Instant::now());
        let d = datos(1400, 1);
        let v = piezas(false, &d, 1162, 5);
        assert!(a.recibir(v[0].clone(), t).is_none());
        assert!(
            a.recibir(v[1].clone(), t + CADUCIDAD + Duration::from_millis(1))
                .is_none()
        );
        assert_eq!(
            a.a_medias.len(),
            1,
            "el primero caducó y el segundo empieza de nuevo"
        );
        assert!(a.recibir(v[0].clone(), t + CADUCIDAD * 2).is_some());
    }

    /// El identificador da la vuelta cada 65536 paquetes. Con uno grande cada 1024, los 64 recordados son una vuelta justa.
    #[test]
    fn un_numero_repetido_mucho_despues_es_otro_paquete() {
        let (mut a, t) = (Armador::default(), Instant::now());
        let d = datos(1400, 3);
        let mut llegaron = 0;
        for i in 0..1000u32 {
            let ahora = t + Duration::from_millis(1024) * i;
            let v = piezas(false, &d, 1162, (i * 1024) as u16);
            llegaron += v.into_iter().filter_map(|p| a.recibir(p, ahora)).count();
        }
        assert_eq!(llegaron, 1000);
        // Repetidos enseguida, en cambio, no se arma dos veces.
        for p in piezas(false, &d, 1162, (999 * 1024) as u16) {
            assert!(
                a.recibir(p, t + Duration::from_millis(1024) * 999 + CADUCIDAD / 2)
                    .is_none()
            );
        }
        assert!(a.a_medias.is_empty());
    }

    #[test]
    fn la_memoria_tiene_tope() {
        let (mut a, t) = (Armador::default(), Instant::now());
        for id in 0..u16::MAX {
            let mut p = vec![TROZO << 4 | VERSION, 0, (id >> 8) as u8, id as u8, 0, 4];
            p.resize(6 + PAQUETE_MAXIMO, 7);
            assert!(a.recibir(p.into(), t).is_none());
        }
        assert_eq!(a.a_medias.len(), A_MEDIAS);
        assert!(a.guardado() <= A_MEDIAS * PAQUETE_MAXIMO);
    }

    #[test]
    fn trozos_que_se_contradicen() {
        let t = Instant::now();
        let trozo = |parte: u8, total: u8, n: usize| {
            let mut p = vec![TROZO << 4 | VERSION, 0, 0, 1, parte, total];
            p.resize(6 + n, 1);
            Bytes::from(p)
        };
        for malo in [trozo(1, 3, 10), trozo(1, 2, 1000)] {
            let mut a = Armador::default();
            assert!(a.recibir(trozo(0, 2, 1000), t).is_none());
            assert!(a.recibir(malo, t).is_none());
            assert_eq!(a.a_medias.len(), 0);
        }
        for malo in [
            trozo(0, 0, 9),
            trozo(0, 1, 9),
            trozo(2, 2, 9),
            trozo(0, 5, 9),
            trozo(255, 255, 9),
            trozo(0, 2, 0),
        ] {
            let mut a = Armador::default();
            assert!(a.recibir(malo, t).is_none());
            assert_eq!(a.a_medias.len(), 0);
        }
    }

    #[test]
    fn la_basura_no_tumba() {
        let (mut azar, mut a, t) = (Azar(99), Armador::default(), Instant::now());
        for i in 0..300_000u64 {
            let largo = azar.n(if i % 50 == 0 { 3000 } else { 12 });
            let mut p: Vec<u8> = (0..largo).map(|_| azar.n(256) as u8).collect();
            if i % 2 == 0 && p.len() > 5 {
                p[0] = (azar.n(5) as u8) << 4 | VERSION;
                (p[2], p[3], p[4], p[5]) = (0, azar.n(90) as u8, azar.n(5) as u8, azar.n(6) as u8);
            }
            if let Some(p) = a.recibir(p.into(), t + Duration::from_micros(i * 50)) {
                assert!((1..=PAQUETE_MAXIMO).contains(&p.datos.len()));
            }
            assert!(a.a_medias.len() <= A_MEDIAS);
        }
        // Un datagrama que no es de esta versión se ignora aunque traiga un tipo conocido.
        assert!(
            a.recibir(Bytes::from_static(&[ENTERO << 4 | 2, 0, 1, 2]), t)
                .is_none()
        );
    }
}
