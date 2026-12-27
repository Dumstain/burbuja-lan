//! La tarjeta (una TUN) con su dirección, sus rutas y sus grupos. Todo cuelga de ella: al cerrarla, el núcleo lo quita.
use super::{
    caminos::Cuidador,
    puro::{Pedido, TARJETA, puede_entrar, respuesta},
    sistema,
};
use crate::{
    Fallo, MAX_PAQUETE,
    mensaje::{LOTE, poner_paquete},
    otras::Tramo,
};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    net::{Ipv4Addr, UdpSocket},
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
        unix::fs::OpenOptionsExt,
    },
    ptr::null_mut,
    thread::sleep,
    time::{Duration, Instant},
};

/// Crea la tarjeta, todavía apagada y sin dirección. Mientras exista nadie más puede crearla: también hace de cerrojo
/// entre ayudantes. `relevo`: lo que se espera a que uno anterior termine de limpiar.
pub fn crear(relevo: Duration) -> Result<File, Fallo> {
    let limite = Instant::now() + relevo;
    loop {
        let e = match intentar() {
            Ok(t) => return Ok(t),
            Err(e) => e,
        };
        match e.raw_os_error() {
            Some(libc::EBUSY) if Instant::now() < limite => sleep(Duration::from_millis(50)),
            Some(libc::EBUSY) => return Err(Fallo::YaHayOtra),
            Some(libc::ENOENT | libc::ENODEV | libc::ENXIO) => return Err(Fallo::NoCompatible),
            _ => return Err(sistema("crear la tarjeta", e)),
        }
    }
}
fn intentar() -> io::Result<File> {
    let t = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("/dev/net/tun")?;
    // SAFETY: todo ceros es un ifreq válido, y el nombre cabe con su cero final.
    let mut pedido: libc::ifreq = unsafe { std::mem::zeroed() };
    for (en, b) in pedido.ifr_name.iter_mut().zip(TARJETA.bytes()) {
        *en = b as libc::c_char;
    }
    // Capa 3, sin cabecera propia, y que falle si ya existe.
    pedido.ifr_ifru.ifru_flags =
        (libc::IFF_TUN | libc::IFF_NO_PI | libc::IFF_TUN_EXCL) as libc::c_short;
    // SAFETY: TUNSETIFF lee y escribe un ifreq, y este vive durante la llamada.
    if unsafe { libc::ioctl(t.as_raw_fd(), libc::TUNSETIFF as _, &raw mut pedido) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(t)
}

pub struct Red {
    tarjeta: File,
    nucleo: Nucleo,
    /// Solo sirve para pertenecer a los grupos: el núcleo tira lo que llega a uno en el que no está nadie.
    socio: UdpSocket,
    indice: u32,
    ip: Ipv4Addr,
    grupos: Vec<Ipv4Addr>,
    pub otras: Cuidador,
}
impl Red {
    /// Devuelve también lo que falló sin ser grave.
    pub fn nueva(tarjeta: File, ip: Ipv4Addr, mtu: u16) -> Result<(Self, Vec<String>), Fallo> {
        if ocupada(ip).map_err(|e| sistema("ver las direcciones de esta PC", e))? {
            return Err(Fallo::RedOcupada);
        }
        let indice = numero_de(TARJETA);
        if indice == 0 {
            return Err(sistema("encontrar la tarjeta", io::Error::last_os_error()));
        }
        let mut notas = vec![];
        // Antes de encenderla, para que no llegue a tener dirección. Si el archivo no existe, esta PC no tiene IPv6.
        match std::fs::write(
            format!("/proc/sys/net/ipv6/conf/{TARJETA}/disable_ipv6"),
            "1",
        ) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                notas.push(format!("no se pudo apagar IPv6 en la tarjeta: {e}"));
            }
            _ => {}
        }
        let mut nucleo = Nucleo::abrir(indice).map_err(|e| sistema("hablar con el núcleo", e))?;
        nucleo
            .pedir(&Pedido::Encender { mtu })
            .map_err(|e| sistema("encender la tarjeta", e))?;
        nucleo
            .pedir(&Pedido::Direccion(ip))
            .map_err(|e| sistema("poner la dirección", e))?;
        let para = Ipv4Addr::BROADCAST;
        if let Err(e) = nucleo.pedir(&Pedido::Ruta { para, yo: ip }) {
            notas.push(format!("los avisos a todos no saldrán por la tarjeta: {e}"));
        }
        let socio = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|e| sistema("preparar los grupos", e))?;
        let otras =
            Cuidador::nuevo(indice, ip).map_err(|e| sistema("cuidar las otras direcciones", e))?;
        Ok((
            Red {
                tarjeta,
                nucleo,
                socio,
                indice,
                ip,
                grupos: vec![],
                otras,
            },
            notas,
        ))
    }

    /// Agrega al lote, en tramas, lo que haya listo y sea de la burbuja. No espera.
    pub fn leer(&mut self, lote: &mut Vec<u8>) -> Result<(), Fallo> {
        let mut b = [0; MAX_PAQUETE];
        while lote.len() + MAX_PAQUETE + 3 <= LOTE {
            match self.tarjeta.read(&mut b) {
                // `poner_paquete` tira lo que no sea IPv4 bien formado.
                Ok(n) if b[12..16] == self.ip.octets() => _ = poner_paquete(lote, &b[..n]),
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(sistema("leer de la tarjeta", e)),
            }
        }
        Ok(())
    }
    /// Le entrega un paquete a esta PC. Si no cabe, se pierde.
    pub fn escribir(&mut self, paquete: &[u8]) {
        if puede_entrar(paquete, self.ip, |ip| self.otras.puestas.tiene(ip)) {
            let _ = self.tarjeta.write(paquete);
        }
    }
    /// Lo que se mande a estos grupos sale por la tarjeta, y lo que llegue de ellos entra. Devuelve lo que falló.
    pub fn poner_grupos(&mut self, mut nuevos: Vec<Ipv4Addr>) -> Vec<String> {
        nuevos.sort();
        nuevos.dedup();
        let mut notas = vec![];
        let viejos = std::mem::take(&mut self.grupos);
        for g in viejos.iter().filter(|g| !nuevos.contains(g)) {
            // Si alguno falla, desaparece de todos modos con la tarjeta.
            let _ = self.pertenecer(*g, libc::IP_DROP_MEMBERSHIP);
            let _ = self.nucleo.pedir(&Pedido::QuitarRuta { para: *g });
        }
        for g in nuevos.iter().filter(|g| !viejos.contains(g)) {
            let ruta = Pedido::Ruta {
                para: *g,
                yo: self.ip,
            };
            for r in [
                self.nucleo.pedir(&ruta),
                self.pertenecer(*g, libc::IP_ADD_MEMBERSHIP),
            ] {
                notas.extend(r.err().map(|e| format!("un grupo no quedó bien: {e}")));
            }
        }
        self.grupos = nuevos;
        notas
    }
    fn pertenecer(&self, grupo: Ipv4Addr, que: libc::c_int) -> io::Result<()> {
        let cual = libc::ip_mreqn {
            imr_multiaddr: en_red(grupo),
            imr_address: en_red(self.ip),
            imr_ifindex: self.indice as libc::c_int,
        };
        // SAFETY: se le pasa la estructura que pide esa opción, con su tamaño.
        let r = unsafe {
            libc::setsockopt(
                self.socio.as_raw_fd(),
                libc::IPPROTO_IP,
                que,
                (&raw const cual).cast(),
                size_of_val(&cual) as libc::socklen_t,
            )
        };
        if r == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}
impl AsFd for Red {
    /// Se puede leer cuando hay paquetes.
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.tarjeta.as_fd()
    }
}
/// El número de una tarjeta. 0 si no existe.
pub fn numero_de(nombre: &str) -> u32 {
    let nombre = std::ffi::CString::new(nombre).unwrap_or_default();
    // SAFETY: texto terminado en cero.
    unsafe { libc::if_nametoindex(nombre.as_ptr()) }
}
fn en_red(ip: Ipv4Addr) -> libc::in_addr {
    libc::in_addr {
        s_addr: u32::from_ne_bytes(ip.octets()),
    }
}

/// Si otra tarjeta de esta PC ya tiene una dirección en la misma /24.
fn ocupada(ip: Ipv4Addr) -> io::Result<bool> {
    let suyas = direcciones(false)?;
    Ok(suyas
        .iter()
        .any(|(_, a, _)| a.octets()[..3] == ip.octets()[..3]))
}
/// De cada tarjeta: su número, su dirección y el largo de su red.
pub fn direcciones(solo_encendidas: bool) -> io::Result<Vec<Tramo>> {
    let mut lista = null_mut();
    // SAFETY: `getifaddrs` arma una lista enlazada que se recorre antes de soltarla; se mira la familia antes de leer
    // una dirección como IPv4, y la máscara es de la misma familia. El nombre termina en cero.
    unsafe {
        if libc::getifaddrs(&mut lista) != 0 {
            return Err(io::Error::last_os_error());
        }
        let (mut v, mut p) = (vec![], lista);
        while let Some(i) = p.as_ref() {
            p = i.ifa_next;
            let de_ipv4 = i.ifa_addr.as_ref();
            if de_ipv4.is_some_and(|a| i32::from(a.sa_family) == libc::AF_INET)
                && (!solo_encendidas || i.ifa_flags & libc::IFF_UP as u32 != 0)
            {
                let leer = |a: *mut libc::sockaddr| {
                    let a = a.cast::<libc::sockaddr_in>().read_unaligned();
                    Ipv4Addr::from(a.sin_addr.s_addr.to_ne_bytes())
                };
                let mascara = if i.ifa_netmask.is_null() {
                    Ipv4Addr::BROADCAST
                } else {
                    leer(i.ifa_netmask)
                };
                let numero = u64::from(libc::if_nametoindex(i.ifa_name));
                v.push((
                    numero,
                    leer(i.ifa_addr),
                    mascara.to_bits().count_ones() as u8,
                ));
            }
        }
        libc::freeifaddrs(lista);
        Ok(v)
    }
}

/// Un socket netlink con el que se le piden al núcleo los cambios de una tarjeta.
pub struct Nucleo {
    socket: OwnedFd,
    tarjeta: u32,
    numero: u32,
}
impl Nucleo {
    pub fn abrir(tarjeta: u32) -> io::Result<Self> {
        // SAFETY: sin punteros; el resultado se comprueba antes de adueñarse de él.
        let socket = unsafe {
            let s = libc::socket(
                libc::AF_NETLINK,
                libc::SOCK_RAW | libc::SOCK_CLOEXEC,
                libc::NETLINK_ROUTE,
            );
            if s < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(s)
        };
        Ok(Nucleo {
            socket,
            tarjeta,
            numero: 0,
        })
    }
    pub fn pedir(&mut self, p: &Pedido) -> io::Result<()> {
        self.numero = self.numero.wrapping_add(1);
        let b = p.bytes(self.tarjeta, self.numero);
        let s = self.socket.as_raw_fd();
        // SAFETY: se le dice el tamaño real de `b`. Sin destino, va al núcleo.
        if unsafe { libc::send(s, b.as_ptr().cast(), b.len(), 0) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut b = [0u8; 4096];
        loop {
            // SAFETY: se le dice el tamaño real de `b`.
            let n = unsafe { libc::recv(s, b.as_mut_ptr().cast(), b.len(), 0) };
            let Ok(n) = usize::try_from(n) else {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            };
            match respuesta(b.get(..n).unwrap_or_default(), self.numero) {
                Some(0) => return Ok(()),
                Some(e) => return Err(io::Error::from_raw_os_error(e)),
                None => {}
            }
        }
    }
}
