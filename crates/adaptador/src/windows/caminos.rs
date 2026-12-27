//! Por dónde llega esta PC a cada dirección, y las rutas que Burbuja pone para las de los demás. No son permanentes: se van con la
//! tarjeta aunque nadie las quite.
use super::{nucleo::sin_error, red};
use crate::otras::{Caminos, Pregunta, Redes, es_de_vpn};
use std::{
    io,
    net::Ipv4Addr,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{ERROR_OBJECT_ALREADY_EXISTS, INVALID_HANDLE_VALUE},
    NetworkManagement::{
        IpHelper::{
            CreateIpForwardEntry2, DeleteIpForwardEntry2, GAA_FLAG_SKIP_ANYCAST,
            GAA_FLAG_SKIP_FRIENDLY_NAME, GAA_FLAG_SKIP_MULTICAST, GAA_FLAG_SKIP_UNICAST,
            GetAdaptersAddresses, GetIfEntry2, ICMP_ECHO_REPLY, IP_ADAPTER_ADDRESSES_LH,
            IP_SUCCESS, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, InitializeIpForwardEntry,
            MIB_IF_ROW2, MIB_IPFORWARD_ROW2, MIB_IPNET_ROW2, ResolveIpNetEntry2,
        },
        Ndis::NET_LUID_LH,
    },
    Networking::WinSock::{AF_INET, MIB_IPPROTO_NETMGMT, SOCKADDR_IN, SOCKADDR_INET},
};

/// Lo que se espera un eco.
const ECO_MS: u32 = 1000;

/// Los de esta PC, vistos desde la tarjeta de Burbuja.
pub struct DeLaPc {
    pub luid: u64,
}
impl Caminos for DeLaPc {
    fn redes(&self) -> io::Result<Redes> {
        let rutas = red::rutas()?;
        let saltos = rutas.iter().map(|r| r.3).filter(|s| !s.is_unspecified());
        let mut delicadas: Vec<_> = saltos.collect();
        delicadas.extend(servidores_dns()?);
        let ajenas = rutas.iter().filter(|r| r.0 != self.luid);
        Ok(Redes {
            mias: red::direcciones_encendidas()?
                .into_iter()
                .filter(|d| d.0 != self.luid)
                .collect(),
            rutas: ajenas.map(|r| (r.0, r.1, r.2)).collect(),
            delicadas,
        })
    }
    fn pregunta(&self, ip: Ipv4Addr, en: Option<u64>) -> Pregunta {
        match en {
            Some(luid) => Box::new(move || hay_vecina(luid, ip)),
            None => Box::new(move || contesta_eco(ip)),
        }
    }
    fn poner(&mut self, ip: Ipv4Addr) -> io::Result<()> {
        // SAFETY: fila completa, preparada por Windows.
        match unsafe { CreateIpForwardEntry2(&ruta(self.luid, ip)) } {
            ERROR_OBJECT_ALREADY_EXISTS => Ok(()),
            n => sin_error(n),
        }
    }
    fn quitar(&mut self, ip: Ipv4Addr) {
        // SAFETY: igual. Si ya no está, no hay nada que hacer.
        unsafe { DeleteIpForwardEntry2(&ruta(self.luid, ip)) };
    }
}

fn direccion(ip: Ipv4Addr) -> SOCKADDR_INET {
    let mut d = SOCKADDR_IN {
        sin_family: AF_INET,
        ..Default::default()
    };
    d.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
    SOCKADDR_INET { Ipv4: d }
}

fn ruta(luid: u64, ip: Ipv4Addr) -> MIB_IPFORWARD_ROW2 {
    let mut r = MIB_IPFORWARD_ROW2::default();
    // SAFETY: rellena `r` con los valores de costumbre.
    unsafe { InitializeIpForwardEntry(&mut r) };
    r.InterfaceLuid.Value = luid;
    r.DestinationPrefix.Prefix = direccion(ip);
    r.DestinationPrefix.PrefixLength = 32;
    // Sin siguiente salto: está del otro lado de la tarjeta.
    r.NextHop = direccion(Ipv4Addr::UNSPECIFIED);
    r.Metric = 0;
    r.Protocol = MIB_IPPROTO_NETMGMT;
    r
}

/// ¿Hay alguien con esa dirección en la red de esa tarjeta? Pregunta por ARP, que contestan también quienes no contestan nada más.
/// Si no hay nadie tarda unos 3 s.
fn hay_vecina(luid: u64, ip: Ipv4Addr) -> bool {
    let tarjeta = NET_LUID_LH { Value: luid };
    let mut t = MIB_IF_ROW2 {
        InterfaceLuid: tarjeta,
        ..Default::default()
    };
    let mut fila = MIB_IPNET_ROW2 {
        Address: direccion(ip),
        InterfaceLuid: tarjeta,
        ..Default::default()
    };
    // SAFETY: las dos filas son nuestras y traen con qué buscar; no se da dirección de origen.
    unsafe {
        // En una VPN sin vecinas no hay a quién preguntarle: se supone que sí hay alguien, salvo en las de jugar.
        if GetIfEntry2(&mut t) != 0 || t.PhysicalAddressLength == 0 {
            return !es_de_vpn(ip);
        }
        ResolveIpNetEntry2(&mut fila, null()) == 0 && fila.PhysicalAddressLength > 0
    }
}

/// ¿Contesta un eco por el camino de siempre? Así se sabe del módem que está detrás del router, o de otra PC de la universidad.
fn contesta_eco(ip: Ipv4Addr) -> bool {
    const DATOS: &[u8; 8] = b"burbuja?";
    // Cabe una respuesta con sus datos y un error, como pide Windows. En u64 para que quede alineada.
    let mut b = [0u64; 32];
    // SAFETY: el asa se comprueba y se cierra; los largos son los reales, y la respuesta solo se lee si Windows dice que la escribió.
    unsafe {
        let h = IcmpCreateFile();
        if h == INVALID_HANDLE_VALUE {
            return true; // sin poder preguntar, se supone que sí
        }
        let n = IcmpSendEcho(
            h,
            u32::from_ne_bytes(ip.octets()),
            DATOS.as_ptr().cast(),
            DATOS.len() as u16,
            null(),
            b.as_mut_ptr().cast(),
            size_of_val(&b) as u32,
            ECO_MS,
        );
        let r: ICMP_ECHO_REPLY = b.as_ptr().cast::<ICMP_ECHO_REPLY>().read();
        IcmpCloseHandle(h);
        n > 0 && r.Status == IP_SUCCESS
    }
}

fn servidores_dns() -> io::Result<Vec<Ipv4Addr>> {
    const SIN: u32 = GAA_FLAG_SKIP_UNICAST
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_FRIENDLY_NAME;
    let mut b = vec![0u64; 16 * 1024];
    let mut n = size_of_val(&b[..]) as u32;
    let mut v = vec![];
    // SAFETY: Windows arma en `b`, que está alineado y mide lo que se le dice, una lista enlazada que solo se recorre mientras `b`
    // existe. Se pidió solo IPv4, y aun así se mira la familia.
    unsafe {
        let donde: *mut IP_ADAPTER_ADDRESSES_LH = b.as_mut_ptr().cast();
        sin_error(GetAdaptersAddresses(
            AF_INET.into(),
            SIN,
            null_mut(),
            donde,
            &mut n,
        ))?;
        let mut t = donde.cast_const();
        while let Some(a) = t.as_ref() {
            let mut d = a.FirstDnsServerAddress.cast_const();
            while let Some(x) = d.as_ref() {
                let s = x.Address.lpSockaddr;
                if s.as_ref().is_some_and(|s| s.sa_family == AF_INET) {
                    let ip = s.cast::<SOCKADDR_IN>().read_unaligned().sin_addr;
                    v.push(ip.S_un.S_addr.to_ne_bytes().into());
                }
                d = x.Next;
            }
            t = a.Next;
        }
    }
    Ok(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Solo mira: no pone nada ni le pregunta a nadie de la red.
    #[test]
    fn lee_por_donde_sale_esta_pc() {
        let r = DeLaPc { luid: 0 }.redes().unwrap();
        assert!(r.rutas.iter().any(|(_, ip, p)| ip.is_loopback() && *p == 8));
        assert!(r.mias.iter().all(|(_, ip, _)| !ip.is_loopback()));
        // Quien tiene salida a internet la tiene por alguna puerta.
        if r.rutas.iter().any(|(_, _, p)| *p == 0) {
            assert!(!r.delicadas.is_empty());
        }
    }

    #[test]
    fn sin_permisos_no_se_ponen_rutas() {
        // Un LUID que no existe: falla al buscarla, no toca ninguna tarjeta.
        let mut yo = DeLaPc { luid: u64::MAX };
        assert!(yo.poner(Ipv4Addr::new(172, 29, 240, 1)).is_err());
    }

    #[test]
    fn se_sabe_si_alguien_contesta() {
        assert!(contesta_eco(Ipv4Addr::LOCALHOST));
        assert!(!contesta_eco(Ipv4Addr::new(240, 0, 0, 1)), "no es de nadie");
    }
}
