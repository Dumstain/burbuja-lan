//! Lee y arma paquetes IPv4 sin copiar de más. Todo lo que llega de fuera pasa por [`Vista::leer`],
//! que rechaza lo mal formado: quien la usa puede confiar en los campos.
use std::net::{Ipv4Addr, SocketAddrV4};

pub const ICMP: u8 = 1;
pub const TCP: u8 = 6;
pub const UDP: u8 = 17;

/// Banderas de TCP.
pub mod bandera {
    pub const FIN: u8 = 1;
    pub const SYN: u8 = 2;
    pub const RST: u8 = 4;
    pub const PSH: u8 = 8;
    pub const ACK: u8 = 16;
}

/// Un paquete ya comprobado.
#[derive(Clone, Copy, Debug)]
pub struct Vista<'a> {
    pub de: Ipv4Addr,
    pub para: Ipv4Addr,
    pub proto: u8,
    /// 0 si el protocolo no tiene puertos o si es un trozo que no es el primero.
    pub puerto_de: u16,
    pub puerto_para: u16,
    pub id: u16,
    /// Es parte de un paquete partido por el sistema.
    pub trozo: bool,
    pub primer_trozo: bool,
    /// De TCP; 0 en lo demás.
    pub banderas: u8,
    /// Largo de la cabecera IP.
    pub cabeza: usize,
    /// Todo lo que sigue a la cabecera IP.
    pub cuerpo: &'a [u8],
}

fn u16a(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}

impl<'a> Vista<'a> {
    /// `None` si no es IPv4 o si algún largo no cuadra con el tamaño real.
    pub fn leer(p: &'a [u8]) -> Option<Vista<'a>> {
        if p.len() < 20 || p[0] >> 4 != 4 {
            return None;
        }
        let cabeza = (p[0] & 15) as usize * 4;
        if cabeza < 20 || p.len() < cabeza || u16a(p, 2) as usize != p.len() {
            return None;
        }
        let f = u16a(p, 6);
        let (trozo, posicion) = (f & 0x3fff != 0, f & 0x1fff);
        let mut v = Vista {
            de: Ipv4Addr::new(p[12], p[13], p[14], p[15]),
            para: Ipv4Addr::new(p[16], p[17], p[18], p[19]),
            proto: p[9],
            puerto_de: 0,
            puerto_para: 0,
            id: u16a(p, 4),
            trozo,
            primer_trozo: trozo && posicion == 0,
            banderas: 0,
            cabeza,
            cuerpo: &p[cabeza..],
        };
        if posicion != 0 {
            return Some(v); // los puertos solo vienen en el primer trozo
        }
        let c = v.cuerpo;
        match v.proto {
            UDP if c.len() >= 8 && (trozo || u16a(c, 4) as usize == c.len()) => {}
            TCP if c.len() >= 20 && (20..=c.len()).contains(&((c[12] >> 4) as usize * 4)) => {
                v.banderas = c[13] & 0x3f
            }
            UDP | TCP => return None,
            ICMP if c.len() < 8 => return None,
            _ => return Some(v),
        }
        (v.puerto_de, v.puerto_para) = (u16a(c, 0), u16a(c, 2));
        Some(v)
    }

    /// Los datos de un UDP entero, sin su cabecera.
    pub fn datos_udp(&self) -> Option<&'a [u8]> {
        (self.proto == UDP && !self.trozo).then(|| &self.cuerpo[8..])
    }
}

/// Va para todos: 255.255.255.255, el final de una red /24 o multidifusión.
pub fn es_difusion(a: Ipv4Addr) -> bool {
    a.is_broadcast() || a.is_multicast() || a.octets()[3] == 255
}

/// Puertos que ninguna burbuja abre, ni a mano ni por una cápsula: archivos, escritorio y administración remota, los
/// avisos con los que Windows cuenta qué hay en la red, y DHCP (67 y 68), con el que se le cambia la red a una PC.
pub fn siempre_cerrado(puerto: u16) -> bool {
    matches!(
        puerto,
        22 | 23 | 67 | 68 | 135 | 137..=139 | 445 | 593 | 1900 | 2869 | 3389 | 3702 | 5353 | 5355 | 5357 | 5358 | 5900..=5909 | 5985 | 5986 | 7680
    )
}

/// UDP. Donde Burbuja misma escucha el saludo de «Probar la red»: ninguna cápsula lo puede pedir.
pub const PUERTO_SALUDO: u16 = 28790;

fn suma(b: &[u8], mut s: u32) -> u32 {
    let (pares, resto) = b.as_chunks::<2>();
    for p in pares {
        s += u16::from_be_bytes(*p) as u32;
    }
    if let [ultimo] = resto {
        s += (*ultimo as u32) << 8;
    }
    s
}
fn cierra(mut s: u32) -> u16 {
    while s >> 16 != 0 {
        s = (s & 0xffff) + (s >> 16);
    }
    !(s as u16)
}

/// Recalcula las sumas de la cabecera IP y, si el paquete viene entero, las de UDP y TCP.
/// `p` debe haber pasado por [`Vista::leer`].
pub fn arreglar_sumas(p: &mut [u8]) {
    let h = (p[0] & 15) as usize * 4;
    p[10..12].fill(0);
    let s = cierra(suma(&p[..h], 0));
    p[10..12].copy_from_slice(&s.to_be_bytes());
    if u16a(p, 6) & 0x3fff != 0 {
        return;
    }
    let sitio = match p[9] {
        UDP => 6,
        TCP => 16,
        _ => return,
    };
    let falsa = suma(&p[12..20], p[9] as u32 + (p.len() - h) as u32);
    let c = &mut p[h..];
    c[sitio..sitio + 2].fill(0);
    let mut s = cierra(suma(c, falsa));
    if s == 0 && sitio == 6 {
        s = 0xffff; // en UDP un cero significa "sin suma"
    }
    c[sitio..sitio + 2].copy_from_slice(&s.to_be_bytes());
}

/// Pone otro origen y destino, y deja las sumas correctas. Solo para paquetes enteros ya comprobados.
pub fn cambiar(p: &mut [u8], de: Ipv4Addr, para: Ipv4Addr) {
    p[12..16].copy_from_slice(&de.octets());
    p[16..20].copy_from_slice(&para.octets());
    arreglar_sumas(p);
}

/// Lo mismo, corrigiendo las sumas con la diferencia en vez de hacerlas de nuevo: sirve también con un paquete partido, donde la de UDP
/// viene en el primer trozo y cuenta los datos de todos. Una suma que ya venía mal sigue mal.
pub fn traducir(p: &mut [u8], de: Ipv4Addr, para: Ipv4Addr) {
    let direcciones = |p: &[u8]| suma(&p[12..20], 0);
    let antes = direcciones(p);
    p[12..16].copy_from_slice(&de.octets());
    p[16..20].copy_from_slice(&para.octets());
    // Restar en complemento a uno es sumar el contrario: son cuatro pares de bytes.
    let cambio = 4 * 0xffff - antes + direcciones(p);
    let corregir = |p: &mut [u8], i: usize| {
        let s = cierra(cambio + u32::from(!u16a(p, i)));
        p[i..i + 2].copy_from_slice(&s.to_be_bytes());
        s
    };
    corregir(p, 10);
    if u16a(p, 6) & 0x1fff != 0 {
        return;
    }
    let h = (p[0] & 15) as usize * 4;
    match p[9] {
        TCP => _ = corregir(p, h + 16),
        // En UDP un cero significa «sin suma».
        UDP if u16a(p, h + 6) != 0 => {
            if corregir(p, h + 6) == 0 {
                p[h + 6..h + 8].fill(0xff);
            }
        }
        _ => {}
    }
}

/// Arma un paquete UDP completo. `datos` no puede pasar de 65 507 bytes.
pub fn nuevo_udp(de: SocketAddrV4, para: SocketAddrV4, datos: &[u8]) -> Vec<u8> {
    let largo = 28 + datos.len();
    assert!(largo <= u16::MAX as usize, "datagrama demasiado grande");
    let mut p = vec![0u8; largo];
    p[0] = 0x45;
    p[2..4].copy_from_slice(&(largo as u16).to_be_bytes());
    p[8] = 64;
    p[9] = UDP;
    p[20..22].copy_from_slice(&de.port().to_be_bytes());
    p[22..24].copy_from_slice(&para.port().to_be_bytes());
    p[24..26].copy_from_slice(&((largo - 20) as u16).to_be_bytes());
    p[28..].copy_from_slice(datos);
    cambiar(&mut p, *de.ip(), *para.ip());
    p
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn udp_va_y_vuelve() {
        for n in [0, 1, 2, 7, 1332, 65507] {
            let datos: Vec<u8> = (0..n).map(|i| i as u8).collect();
            let mut p = nuevo_udp(
                "192.168.213.2:50001".parse().unwrap(),
                "255.255.255.255:50001".parse().unwrap(),
                &datos,
            );
            let v = Vista::leer(&p).unwrap();
            assert_eq!(
                (v.puerto_de, v.puerto_para, v.datos_udp()),
                (50001, 50001, Some(&datos[..]))
            );
            assert!(es_difusion(v.para));
            assert_eq!(cierra(suma(&p[..20], 0)), 0);
            assert_eq!(
                cierra(suma(
                    &p[20..],
                    suma(&p[12..20], UDP as u32 + p.len() as u32 - 20)
                )),
                0
            );
            cambiar(
                &mut p,
                Ipv4Addr::new(10, 1, 2, 3),
                Ipv4Addr::new(192, 168, 213, 9),
            );
            assert_eq!(
                cierra(suma(
                    &p[20..],
                    suma(&p[12..20], UDP as u32 + p.len() as u32 - 20)
                )),
                0
            );
            assert_eq!(Vista::leer(&p).unwrap().de, Ipv4Addr::new(10, 1, 2, 3));
        }
    }

    #[test]
    fn traducir_deja_las_mismas_sumas_que_hacerlas_de_nuevo() {
        let mut s = 7u64;
        let mut azar = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        for i in 0..100_000u32 {
            let largo = (azar() % 40) as usize + 20;
            let datos: Vec<u8> = (0..largo).map(|_| azar() as u8).collect();
            let ip = |n: u64| Ipv4Addr::from(n as u32);
            let mut p = nuevo_udp(
                SocketAddrV4::new(ip(azar()), 7),
                SocketAddrV4::new(ip(azar()), 9),
                &datos,
            );
            if i % 2 == 0 {
                (p[9], p[32]) = (TCP, 0x50);
                arreglar_sumas(&mut p);
            }
            let (de, para) = (ip(azar()), ip(azar()));
            let mut otra = p.clone();
            cambiar(&mut otra, de, para);
            traducir(&mut p, de, para);
            assert_eq!(p, otra);
        }
        // Sin suma, sigue sin ella.
        let (a, b) = ("10.0.0.1:1".parse().unwrap(), "10.0.0.2:2".parse().unwrap());
        let mut p = nuevo_udp(a, b, b"x");
        p[26..28].fill(0);
        traducir(&mut p, *b.ip(), *a.ip());
        assert_eq!(p[26..28], [0, 0]);
    }

    #[test]
    fn la_basura_no_tumba() {
        let mut s = 1u64;
        let mut azar = move || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        for i in 0..200_000u32 {
            let mut p: Vec<u8> = (0..azar() % 80).map(|_| azar() as u8).collect();
            if i % 2 == 0 && p.len() > 9 {
                (p[0], p[2], p[3]) = (0x45 + (i % 7) as u8, 0, p.len() as u8);
                p[9] = [ICMP, TCP, UDP][i as usize % 3];
            }
            if let Some(v) = Vista::leer(&p) {
                let _ = v.datos_udp();
                arreglar_sumas(&mut p);
            }
        }
    }
}
