//! Qué redes usa ya esta PC, para que la burbuja no use la misma.
use adaptador::es_de_casa;
use std::net::Ipv4Addr;

/// Una red a la que esta PC sabe llegar: dirección y largo del prefijo.
pub type Red = (Ipv4Addr, u8);

/// Las que usan de fábrica los routers y las máquinas virtuales más comunes. Aunque hoy no estén aquí, podrían ser las del
/// siguiente en entrar.
const COMUNES: [u8; 40] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 16, 18, 20, 30, 31, 33, 40, 43, 49, 50, 56, 64,
    68, 70, 77, 86, 88, 99, 100, 101, 110, 122, 123, 137, 178, 200,
];

/// El tercer número de la red de la burbuja, `192.168.X.0/24`. `azar` decide entre los libres.
pub(crate) fn elegir(ocupadas: &[Red], descartadas: &[u8], azar: u64) -> u8 {
    let libres = |estricto: bool| -> Vec<u8> {
        (13..=254u8)
            .filter(|x| !COMUNES.contains(x) && !descartadas.contains(x))
            .filter(|x| {
                if estricto {
                    !ocupadas.iter().any(|r| se_tocan(*r, *x))
                } else {
                    !choca(ocupadas, *x)
                }
            })
            .collect()
    };
    let mut v = libres(true);
    if v.is_empty() {
        v = libres(false);
    }
    v.get((azar % v.len().max(1) as u64) as usize)
        .copied()
        .unwrap_or(213)
}

/// Si entrar a esa burbuja taparía una red de esta PC. Una red muy ancha (una VPN con todo `192.168`) no cuenta: el sistema
/// prefiere la ruta más precisa, que es la nuestra.
pub(crate) fn choca(ocupadas: &[Red], x: u8) -> bool {
    ocupadas.iter().any(|r| r.1 > 16 && se_tocan(*r, x))
}

fn se_tocan((ip, prefijo): Red, x: u8) -> bool {
    // El camino a internet (`/0`) toca todo y no es una red de la casa.
    if prefijo == 0 || prefijo > 32 {
        return false;
    }
    let corte = 32 - u32::from(prefijo.min(24));
    u32::from(ip) >> corte == u32::from(Ipv4Addr::new(192, 168, x, 0)) >> corte
}

/// De las direcciones de mis tarjetas, las que un juego de aquí les puede mandar a los demás por error. Las de internet nunca se cuentan;
/// 25 y 26 son de Hamachi y Radmin VPN solo si su red es la de ellos. Van primero, porque son las que más se equivocan.
pub(crate) fn para_contar(todas: &[Red], en_la_burbuja: Ipv4Addr) -> Vec<Ipv4Addr> {
    let de_vpn = |ip: &Ipv4Addr| matches!(ip.octets()[0], 25 | 26);
    let mut v: Vec<_> = todas
        .iter()
        .filter(|(ip, prefijo)| es_de_casa(*ip) && (!de_vpn(ip) || *prefijo == 8))
        .map(|(ip, _)| *ip)
        .filter(|ip| ip.octets()[..3] != en_la_burbuja.octets()[..3])
        .collect();
    v.sort_by_key(|ip| (!de_vpn(ip), *ip));
    v.dedup();
    v
}

#[cfg(windows)]
pub(crate) fn de_esta_pc() -> Vec<Red> {
    use windows_sys::Win32::{
        NetworkManagement::IpHelper::{FreeMibTable, GetIpForwardTable2, MIB_IPFORWARD_TABLE2},
        Networking::WinSock::AF_INET,
    };
    let mut tabla: *mut MIB_IPFORWARD_TABLE2 = std::ptr::null_mut();
    // SAFETY: Windows deja en `tabla` un bloque suyo con `NumEntries` filas seguidas, que se lee entero antes de soltarlo. Como
    // se pide solo IPv4, el campo `Ipv4` de la unión es el válido.
    unsafe {
        if GetIpForwardTable2(AF_INET, &mut tabla) != 0 || tabla.is_null() {
            return vec![];
        }
        let filas = std::slice::from_raw_parts(
            (&raw const (*tabla).Table).cast(),
            (*tabla).NumEntries as usize,
        );
        let v = filas
            .iter()
            .map(
                |f: &windows_sys::Win32::NetworkManagement::IpHelper::MIB_IPFORWARD_ROW2| {
                    let ip = f.DestinationPrefix.Prefix.Ipv4.sin_addr.S_un.S_addr;
                    (
                        Ipv4Addr::from(u32::from_be(ip)),
                        f.DestinationPrefix.PrefixLength,
                    )
                },
            )
            .collect();
        FreeMibTable(tabla.cast());
        v
    }
}

#[cfg(not(windows))]
pub(crate) fn de_esta_pc() -> Vec<Red> {
    std::fs::read_to_string("/proc/net/route")
        .map(|t| de_proc(&t))
        .unwrap_or_default()
}

/// `/proc/net/route`: destino y máscara en hexadecimal, con los bytes al revés.
#[cfg(any(test, not(windows)))]
fn de_proc(texto: &str) -> Vec<Red> {
    texto
        .lines()
        .skip(1)
        .filter_map(|l| {
            let campos: Vec<&str> = l.split_whitespace().collect();
            let n = |i: usize| {
                u32::from_str_radix(campos.get(i)?, 16)
                    .ok()
                    .map(u32::from_be)
            };
            Some((Ipv4Addr::from(n(1)?), n(7)?.count_ones() as u8))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const fn r(a: u8, b: u8, c: u8, d: u8, p: u8) -> Red {
        (Ipv4Addr::new(a, b, c, d), p)
    }

    #[test]
    fn no_choca_con_las_de_la_casa() {
        let casa = [
            r(0, 0, 0, 0, 0),
            r(192, 168, 0, 0, 24),
            r(192, 168, 213, 7, 32),
            r(192, 168, 128, 0, 18),
            r(10, 0, 0, 0, 8),
        ];
        for azar in 0..2000 {
            let x = elegir(&casa, &[14], azar);
            assert!(
                !COMUNES.contains(&x) && x != 213 && x != 14 && !(128..192).contains(&x),
                "{x}"
            );
            assert!(!choca(&casa, x));
        }
        assert!(choca(&casa, 0) && choca(&casa, 213) && choca(&casa, 150));
        assert!(!choca(&casa, 60));
        assert!(!choca(&[r(224, 0, 0, 0, 4), r(255, 255, 255, 255, 32)], 60));
    }

    #[test]
    fn una_vpn_con_todo_no_deja_sin_burbuja() {
        let vpn = [r(192, 168, 0, 0, 16), r(192, 168, 44, 0, 24)];
        assert!(!choca(&vpn, 60) && choca(&vpn, 44));
        assert!((0..500).all(|a| elegir(&vpn, &[], a) != 44));
    }

    #[test]
    fn solo_se_cuentan_las_privadas() {
        let v = [
            r(127, 0, 0, 1, 8),
            r(192, 168, 1, 40, 24),
            r(192, 168, 213, 2, 24),
            r(26, 224, 160, 59, 8),
            r(25, 1, 2, 3, 24),
            r(172, 29, 240, 1, 20),
            r(169, 254, 7, 7, 16),
            r(189, 200, 1, 2, 24),
            r(192, 168, 1, 40, 24),
        ];
        let mias = para_contar(&v, Ipv4Addr::new(192, 168, 213, 2));
        let esperadas = ["26.224.160.59", "172.29.240.1", "192.168.1.40"];
        assert_eq!(mias, esperadas.map(|ip| ip.parse::<Ipv4Addr>().unwrap()));
    }

    #[test]
    fn se_lee_la_de_linux() {
        let t = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\nwlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\n\
                 wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\nroto\tzz\n";
        assert_eq!(de_proc(t), [r(0, 0, 0, 0, 0), r(192, 168, 1, 0, 24)]);
    }

    #[test]
    fn esta_pc_tiene_redes() {
        let v = de_esta_pc();
        assert!(
            v.iter().any(|(ip, p)| ip.octets()[0] == 127 && *p >= 8) || cfg!(not(windows)),
            "ni siquiera el camino a sí misma"
        );
    }
}
