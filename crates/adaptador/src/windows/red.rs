//! Direcciones y ajustes de las tarjetas, con IP Helper. Nada de esto sobrevive a la tarjeta.
use super::nucleo::{sin_error, sistema};
use crate::{Fallo, avisos::Fisica, otras::Tramo};
use std::{
    io,
    net::Ipv4Addr,
    ptr::null_mut,
    slice,
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NOT_FOUND, ERROR_OBJECT_ALREADY_EXISTS},
    NetworkManagement::{
        IpHelper::{
            ConvertInterfaceLuidToAlias, CreateUnicastIpAddressEntry, DeleteUnicastIpAddressEntry,
            FreeMibTable, GetIpForwardTable2, GetIpInterfaceEntry, GetUnicastIpAddressEntry,
            GetUnicastIpAddressTable, InitializeUnicastIpAddressEntry, MIB_IPFORWARD_ROW2,
            MIB_IPINTERFACE_ROW, MIB_UNICASTIPADDRESS_ROW, SetIpInterfaceEntry,
        },
        Ndis::{IF_MAX_STRING_SIZE, NET_LUID_LH},
    },
    Networking::WinSock::{
        ADDRESS_FAMILY, AF_INET, AF_INET6, IpDadStatePreferred, RouterDiscoveryDisabled,
        SOCKADDR_INET,
    },
};

/// Lo que se espera a que Windows termine de reconocer una tarjeta recién creada.
const PACIENCIA: Duration = Duration::from_secs(10);

/// Pone IP, tamaño y prioridad, y espera a que la dirección se pueda usar, mientras `sirve` no diga que ya no tiene caso. Devuelve lo que
/// falló sin ser grave.
pub fn configurar(
    luid: u64,
    ip: Ipv4Addr,
    mtu: u16,
    sirve: impl Fn() -> Result<(), Fallo>,
) -> Result<Option<String>, Fallo> {
    let limite = Instant::now() + PACIENCIA;
    // Windows tarda un instante en ponerle IPv4 a una tarjeta nueva.
    let insistir = |que: &str, f: &dyn Fn() -> io::Result<()>| loop {
        match f() {
            Ok(()) => return Ok(()),
            Err(e) if Instant::now() > limite => return Err(sistema(que, e)),
            Err(_) => sirve()?,
        }
        sleep(Duration::from_millis(20));
    };
    insistir("ajustar la tarjeta", &|| {
        ajustar(luid, AF_INET, |r| {
            r.NlMtu = mtu as u32;
            // Con la prioridad más alta, los avisos «para todos» de los juegos salen por aquí. Radmin VPN usa 1, y en un
            // empate puede ganar ella.
            r.UseAutomaticMetric = false;
            r.Metric = 0;
            r.RouterDiscoveryBehavior = RouterDiscoveryDisabled;
            r.DadTransmits = 0; // quién tiene cada dirección lo decide el anfitrión
        })
    })?;

    if ocupada(luid, ip).map_err(|e| sistema("ver las redes de esta PC", e))? {
        return Err(Fallo::RedOcupada);
    }
    let fila = fila(luid, ip);
    // SAFETY: fila completa, preparada por Windows.
    match unsafe { CreateUnicastIpAddressEntry(&fila) } {
        ERROR_OBJECT_ALREADY_EXISTS => {}
        n => sin_error(n).map_err(|e| sistema("poner la dirección", e))?,
    }
    insistir("activar la dirección", &|| {
        let mut r = fila;
        // SAFETY: lee y escribe solo `r`.
        sin_error(unsafe { GetUnicastIpAddressEntry(&mut r) })?;
        if r.DadState == IpDadStatePreferred {
            Ok(())
        } else {
            Err(io::Error::other("sigue sin estar lista"))
        }
    })?;
    Ok(apagar_ipv6(luid)
        .err()
        .map(|e| format!("no se pudo apagar IPv6 en la tarjeta: {e}")))
}

/// La burbuja es solo IPv4. Sin dirección ni anuncios, IPv6 no tiene con qué hablar. Windows no deja apagar la dirección que
/// IPv6 se pone solo (`LinkLocalAddressBehavior`: error 87), pero la pone una vez, al nacer la tarjeta: borrada, no vuelve.
fn apagar_ipv6(luid: u64) -> io::Result<()> {
    let r = ajustar(luid, AF_INET6, |r| {
        r.RouterDiscoveryBehavior = RouterDiscoveryDisabled;
        r.DadTransmits = 0;
    });
    if r.as_ref()
        .is_err_and(|e| e.raw_os_error() == Some(ERROR_NOT_FOUND as i32))
    {
        return Ok(()); // esta PC no tiene IPv6
    }
    for d in direcciones(AF_INET6)?.iter().filter(|d| luid_de(d) == luid) {
        // SAFETY: fila tal como la dio Windows.
        sin_error(unsafe { DeleteUnicastIpAddressEntry(d) })?;
    }
    r
}

fn ajustar(
    luid: u64,
    familia: ADDRESS_FAMILY,
    cambiar: impl Fn(&mut MIB_IPINTERFACE_ROW),
) -> io::Result<()> {
    let mut r = MIB_IPINTERFACE_ROW {
        Family: familia,
        InterfaceLuid: NET_LUID_LH { Value: luid },
        ..Default::default()
    };
    // SAFETY: `r` trae la familia y el LUID que hacen falta para buscarla, y es la única memoria que se toca.
    unsafe {
        sin_error(GetIpInterfaceEntry(&mut r))?;
        cambiar(&mut r);
        if familia == AF_INET {
            r.SitePrefixLength = 0; // Windows lo devuelve con un valor que luego él mismo rechaza
        }
        sin_error(SetIpInterfaceEntry(&mut r))
    }
}

fn fila(luid: u64, ip: Ipv4Addr) -> MIB_UNICASTIPADDRESS_ROW {
    let mut r = MIB_UNICASTIPADDRESS_ROW::default();
    // SAFETY: rellena `r` con los valores de costumbre.
    unsafe { InitializeUnicastIpAddressEntry(&mut r) };
    r.InterfaceLuid.Value = luid;
    r.Address.Ipv4.sin_family = AF_INET;
    r.Address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(ip.octets());
    r.OnLinkPrefixLength = 24;
    r.DadState = IpDadStatePreferred;
    r
}
fn ipv4(r: &MIB_UNICASTIPADDRESS_ROW) -> Ipv4Addr {
    // SAFETY: solo se usa con filas pedidas como AF_INET; cualquier patrón de bits es un u32 válido.
    unsafe { r.Address.Ipv4.sin_addr.S_un.S_addr }
        .to_ne_bytes()
        .into()
}
fn luid_de(r: &MIB_UNICASTIPADDRESS_ROW) -> u64 {
    // SAFETY: los dos miembros de la unión ocupan los mismos 8 bytes.
    unsafe { r.InterfaceLuid.Value }
}

/// ¿La /24 de la burbuja le quitaría a esta PC una parte de otra red? Cuentan las direcciones de sus tarjetas y las rutas,
/// que es donde una VPN pone las suyas.
fn ocupada(nuestra: u64, ip: Ipv4Addr) -> io::Result<bool> {
    let direcciones = direcciones(AF_INET)?;
    let propias = direcciones
        .iter()
        .filter(|r| luid_de(r) != nuestra)
        .any(|r| se_tapan(ip, ipv4(r), 32) || se_tapan(ip, ipv4(r), r.OnLinkPrefixLength));
    Ok(propias
        || rutas()?
            .iter()
            .any(|(luid, red, prefijo, _)| *luid != nuestra && se_tapan(ip, *red, *prefijo)))
}
/// ¿La /24 de `ip` y la otra red tienen algo en común? Una de /16 o más ancha (una empresa, una VPN con todo `192.168`) no
/// cuenta: chocaría con cualquier burbuja y no se podría jugar. El motor elige y comprueba con la misma regla.
fn se_tapan(ip: Ipv4Addr, otra: Ipv4Addr, prefijo: u8) -> bool {
    (17..=32).contains(&prefijo) && {
        let corte = 32 - u32::from(prefijo.min(24));
        ip.to_bits() >> corte == otra.to_bits() >> corte
    }
}
/// De todas las tarjetas: cuál es, a qué red lleva, su prefijo y por qué puerta (`0.0.0.0` si la red está ahí mismo).
pub fn rutas() -> io::Result<Vec<(u64, Ipv4Addr, u8, Ipv4Addr)>> {
    let mut t = null_mut();
    // SAFETY: igual que en `direcciones`. Se pidió solo IPv4, así que ese es el miembro bueno de la unión, y los dos del LUID
    // ocupan los mismos 8 bytes.
    unsafe {
        sin_error(GetIpForwardTable2(AF_INET, &mut t))?;
        let filas: &[MIB_IPFORWARD_ROW2] =
            slice::from_raw_parts((&raw const (*t).Table).cast(), (*t).NumEntries as usize);
        let v = filas
            .iter()
            .map(|f| {
                let ip =
                    |d: &SOCKADDR_INET| Ipv4Addr::from(d.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes());
                (
                    f.InterfaceLuid.Value,
                    ip(&f.DestinationPrefix.Prefix),
                    f.DestinationPrefix.PrefixLength,
                    ip(&f.NextHop),
                )
            })
            .collect();
        FreeMibTable(t.cast());
        Ok(v)
    }
}

fn direcciones(familia: ADDRESS_FAMILY) -> io::Result<Vec<MIB_UNICASTIPADDRESS_ROW>> {
    let mut t = null_mut();
    // SAFETY: Windows reserva la tabla con `NumEntries` filas; se copian y se libera.
    unsafe {
        sin_error(GetUnicastIpAddressTable(familia, &mut t))?;
        let v = slice::from_raw_parts((&raw const (*t).Table).cast(), (*t).NumEntries as usize)
            .to_vec();
        FreeMibTable(t.cast());
        Ok(v)
    }
}

/// Las direcciones IPv4 que ya funcionan en las demás tarjetas. Las virtuales ajenas también cuentan: un juego pudo
/// haberlas elegido.
pub fn fisicas(nuestra: u64) -> Vec<Fisica> {
    direcciones_encendidas()
        .unwrap_or_default()
        .into_iter()
        .filter(|(luid, ..)| *luid != nuestra)
        .map(|(_, ip, prefijo)| Fisica::nueva(ip, prefijo))
        .collect()
}
/// De todas las tarjetas: cuál es, su dirección y el largo de su red.
pub fn direcciones_encendidas() -> io::Result<Vec<Tramo>> {
    Ok(direcciones(AF_INET)?
        .iter()
        .filter(|r| r.DadState == IpDadStatePreferred && !ipv4(r).is_loopback())
        .map(|r| (luid_de(r), ipv4(r), r.OnLinkPrefixLength))
        .collect())
}

/// El nombre con el que Windows enseña una tarjeta.
pub fn nombre(luid: u64) -> io::Result<String> {
    let mut b = [0u16; IF_MAX_STRING_SIZE as usize + 1];
    // SAFETY: se le dice el tamaño real de `b`, y el texto que deja termina en cero.
    sin_error(unsafe {
        ConvertInterfaceLuidToAlias(&NET_LUID_LH { Value: luid }, b.as_mut_ptr(), b.len())
    })?;
    let largo = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf16(&b[..largo]).map_err(io::Error::other)
}

/// Para probar con una tarjeta que exista en cualquier PC.
#[cfg(test)]
pub fn nombre_de_alguna() -> io::Result<String> {
    let una = direcciones(AF_INET)?
        .into_iter()
        .find(|r| ipv4(r).is_loopback());
    nombre(una.map_or(0, |r| luid_de(&r)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_las_tarjetas_de_esta_pc() {
        let todas = direcciones(AF_INET).unwrap();
        assert!(
            todas
                .iter()
                .any(|r| ipv4(r) == Ipv4Addr::LOCALHOST && r.OnLinkPrefixLength == 8)
        );
        let f = fisicas(0);
        assert!(
            f.iter()
                .all(|f| !f.ip.is_loopback() && !f.ip.is_unspecified())
        );
        if let Some(r) = todas
            .iter()
            .find(|r| !ipv4(r).is_loopback() && r.DadState == IpDadStatePreferred)
        {
            assert!(
                fisicas(luid_de(r)).iter().all(|f| f.ip != ipv4(r)),
                "la nuestra no se incluye"
            );
        }
    }

    #[test]
    fn choca_con_redes_de_cualquier_tamano() {
        let yo = Ipv4Addr::new(192, 168, 213, 2);
        for (otra, prefijo, choca) in [
            ([192, 168, 213, 9], 24, true),
            ([192, 168, 213, 0], 24, true),
            ([192, 168, 213, 128], 25, true),
            ([192, 168, 213, 7], 32, true),
            ([192, 168, 208, 0], 20, true),
            ([192, 168, 200, 1], 17, true),
            ([192, 168, 212, 0], 24, false),
            ([192, 168, 224, 0], 20, false),
            ([192, 168, 0, 1], 16, false),
            ([10, 0, 0, 0], 8, false),
            ([0, 0, 0, 0], 0, false),
            ([192, 168, 213, 9], 255, false),
        ] {
            assert_eq!(
                se_tapan(yo, otra.into(), prefijo),
                choca,
                "{otra:?}/{prefijo}"
            );
        }
    }

    /// Con la única red que tienen todas las PC: la de sí mismas.
    #[test]
    fn mira_direcciones_y_rutas() {
        let mia = direcciones(AF_INET)
            .unwrap()
            .into_iter()
            .find(|r| ipv4(r) == Ipv4Addr::LOCALHOST)
            .map(|r| luid_de(&r))
            .unwrap();
        let vecina = Ipv4Addr::new(127, 0, 0, 9);
        assert!(ocupada(0, vecina).unwrap());
        assert!(!ocupada(mia, vecina).unwrap(), "la nuestra no cuenta");
        // Aquí no hay ninguna dirección, solo la ruta 127.255.255.255/32.
        assert!(ocupada(0, Ipv4Addr::new(127, 255, 255, 1)).unwrap());
        assert!(!ocupada(0, Ipv4Addr::new(127, 77, 0, 1)).unwrap());
    }

    #[test]
    fn sin_permisos_no_cambia_nada() {
        // Un LUID que no existe: falla al buscarla, no toca ninguna tarjeta.
        assert_eq!(
            ajustar(u64::MAX, AF_INET, |r| r.Metric = 1)
                .unwrap_err()
                .raw_os_error(),
            Some(ERROR_NOT_FOUND as i32)
        );
    }
}
