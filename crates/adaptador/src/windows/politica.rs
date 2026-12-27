//! Las reglas del Firewall de Windows: ponerlas, mirarlas y quitarlas con su interfaz COM (`netfw.h`), sin abrir otro
//! programa: al apagar la PC, Windows ya no deja abrir ninguno. Mirar no necesita permisos.
use super::nucleo::com_para_siempre;
use std::{io, os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, VARIANT_TRUE},
        NetworkManagement::WindowsFirewall::{
            INetFwPolicy2, INetFwRule, INetFwRules, NET_FW_ACTION_ALLOW, NET_FW_IP_PROTOCOL_ANY,
            NET_FW_IP_PROTOCOL_UDP, NET_FW_PROFILE2_ALL, NET_FW_RULE_DIR_IN, NetFwPolicy2,
            NetFwRule,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Ole::{SafeArrayCreateVector, SafeArrayPutElement},
            Variant::{VARENUM, VARIANT, VT_ARRAY, VT_VARIANT},
        },
    },
    core::BSTR,
};

/// A qué le abre la puerta una regla. Siempre hay un límite: una sin ninguno le abriría la PC entera a cualquiera.
pub enum Permiso<'a> {
    /// Lo que entra por esta tarjeta desde esta red, para cualquier programa. La tarjeta va por su nombre visible y tiene que
    /// existir: Windows guarda cuál es, no cómo se llama.
    Tarjeta { nombre: &'a str, red: &'a str },
    /// Lo que le llega por UDP a este programa.
    Programa(&'a Path),
}

/// Las reglas del firewall de esta PC.
pub struct Politica(INetFwRules);
impl Politica {
    pub fn abrir() -> io::Result<Self> {
        com_para_siempre();
        // SAFETY: COM ya está abierto, y se pide la interfaz de la clase que la tiene.
        unsafe {
            let p: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
            Ok(Politica(p.Rules()?))
        }
    }

    pub fn hay(&self, nombre: &str) -> io::Result<bool> {
        // SAFETY: el texto vive durante la llamada.
        match unsafe { self.0.Item(&nombre.into()) } {
            Ok(_) => Ok(true),
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// Quita una con ese nombre. Puede haber más.
    pub fn quitar(&self, nombre: &str) -> io::Result<()> {
        // SAFETY: igual que en `hay`.
        match unsafe { self.0.Remove(&nombre.into()) } {
            Err(e) if e.code() != ERROR_FILE_NOT_FOUND.to_hresult() => Err(e.into()),
            _ => Ok(()),
        }
    }

    pub fn poner(&self, nombre: &str, permiso: &Permiso) -> io::Result<()> {
        let regla = armar(nombre, permiso)?;
        // SAFETY: la regla está completa y viva.
        Ok(unsafe { self.0.Add(&regla) }?)
    }
}

/// La regla, todavía sin poner. Si Windows no acepta alguno de sus límites no hay regla.
fn armar(nombre: &str, permiso: &Permiso) -> io::Result<INetFwRule> {
    // SAFETY: COM está abierto; los textos y la lista viven durante cada llamada, y Windows se queda con copias.
    unsafe {
        let r: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
        r.SetName(&nombre.into())?;
        r.SetDirection(NET_FW_RULE_DIR_IN)?;
        r.SetProfiles(NET_FW_PROFILE2_ALL.0)?;
        match permiso {
            Permiso::Tarjeta { nombre, red } => {
                r.SetProtocol(NET_FW_IP_PROTOCOL_ANY.0)?;
                r.SetInterfaces(&lista_de_uno(nombre)?)?;
                r.SetRemoteAddresses(&(*red).into())?;
            }
            Permiso::Programa(ruta) => {
                let ruta: Vec<u16> = ruta.as_os_str().encode_wide().collect();
                // El firewall cambia lo que va entre «%» por una variable del sistema: acabaría siendo otro programa.
                if ruta.contains(&u16::from(b'%')) {
                    return Err(io::Error::other("la ruta del programa lleva «%»"));
                }
                r.SetProtocol(NET_FW_IP_PROTOCOL_UDP.0)?;
                r.SetApplicationName(&BSTR::from_wide(&ruta))?;
            }
        }
        r.SetAction(NET_FW_ACTION_ALLOW)?;
        r.SetEnabled(VARIANT_TRUE)?;
        Ok(r)
    }
}

/// La forma en que el firewall pide sus listas de tarjetas: un SAFEARRAY de VARIANT, cada uno con un texto.
fn lista_de_uno(texto: &str) -> io::Result<VARIANT> {
    let uno = VARIANT::from(texto);
    let mut lista = VARIANT::default();
    // SAFETY: `lista` se queda con el arreglo recién creado y lo libera al soltarse; el elemento se copia en su único lugar.
    unsafe {
        let arreglo = SafeArrayCreateVector(VT_VARIANT, 0, 1);
        if arreglo.is_null() {
            return Err(io::ErrorKind::OutOfMemory.into());
        }
        let dentro = &mut *lista.Anonymous.Anonymous;
        dentro.vt = VARENUM(VT_ARRAY.0 | VT_VARIANT.0);
        dentro.Anonymous.parray = arreglo;
        SafeArrayPutElement(arreglo, &0, (&raw const uno).cast())?;
    }
    Ok(lista)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sistema::red;
    use std::{process::Command, thread};

    /// Solo mira: no cambia nada.
    #[test]
    fn encuentra_las_que_hay() {
        let p = Politica::abrir().unwrap();
        assert!(!p.hay("Burbuja-esta-regla-no-existe").unwrap());
        assert!(p.quitar("Burbuja-esta-regla-no-existe").is_ok());
        // Un nombre de verdad, preguntado a netsh. Los que llevan acentos salen en otra codificación.
        let dicho = Command::new("netsh")
            .args(["advfirewall", "firewall", "show", "rule", "name=all"])
            .output()
            .unwrap();
        let dicho = String::from_utf8_lossy(&dicho.stdout).into_owned();
        let nombre = dicho
            .split("\r\n\r\n")
            .filter_map(|regla| regla.trim().lines().next()?.split_once(':'))
            .map(|(_, nombre)| nombre.trim())
            .find(|n| n.len() > 3 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == ' '))
            .expect("Windows siempre trae reglas");
        assert!(p.hay(nombre).unwrap());
    }

    /// Las arma en memoria y no las pone: no cambia nada.
    #[test]
    fn las_reglas_no_abren_de_mas() {
        com_para_siempre();
        let nombre = red::nombre_de_alguna().unwrap();
        let sala = Permiso::Tarjeta {
            nombre: &nombre,
            red: "192.168.213.0/24",
        };
        let cable = Permiso::Programa(Path::new(r"C:\Mis cosas\Burbuja-LAN.exe"));
        // SAFETY: solo lee reglas que nadie más tiene; la lista de tarjetas que devuelve Windows tiene un elemento.
        unsafe {
            for (permiso, protocolo, red, programa) in [
                (&sala, 256, "192.168.213.0/255.255.255.0", ""),
                (&cable, 17, "*", r"C:\Mis cosas\Burbuja-LAN.exe"),
            ] {
                let r = armar("x", permiso).unwrap();
                assert_eq!(
                    (r.Direction().unwrap(), r.Name().unwrap()),
                    (NET_FW_RULE_DIR_IN, "x".into())
                );
                assert_eq!(r.Protocol().unwrap(), protocolo);
                assert_eq!(r.RemoteAddresses().unwrap(), red);
                assert_eq!(r.ApplicationName().unwrap(), programa);
                assert!(!r.EdgeTraversal().unwrap().as_bool());
                let tarjetas = r.Interfaces().unwrap();
                if programa.is_empty() {
                    let dentro = &tarjetas.Anonymous.Anonymous;
                    assert_eq!(dentro.vt.0, VT_ARRAY.0 | VT_VARIANT.0);
                    let lista = &*dentro.Anonymous.parray;
                    assert_eq!(lista.rgsabound[0].cElements, 1);
                    let una = &*lista.pvData.cast::<VARIANT>();
                    assert_eq!(*una.Anonymous.Anonymous.Anonymous.bstrVal, *nombre);
                } else {
                    assert!(tarjetas.is_empty());
                }
            }
        }
    }

    /// Otros hilos usan el COM que haya abierto sin abrir el suyo.
    #[test]
    fn com_sigue_abierto_despues_de_usarlo() {
        use windows::Win32::System::Com::{APTTYPE, APTTYPEQUALIFIER, CoGetApartmentType};
        thread::spawn(|| assert!(Politica::abrir().is_ok()))
            .join()
            .unwrap();
        let (mut tipo, mut detalle) = (APTTYPE::default(), APTTYPEQUALIFIER::default());
        // SAFETY: salidas válidas.
        let mira = move || unsafe { CoGetApartmentType(&mut tipo, &mut detalle) }.is_ok();
        assert!(thread::spawn(mira).join().unwrap());
    }

    #[test]
    fn sin_limite_no_hay_regla() {
        com_para_siempre();
        let no = |p: Permiso| armar("x", &p).is_err();
        let red = "192.168.213.0/24";
        assert!(no(Permiso::Tarjeta {
            nombre: "esta tarjeta no existe",
            red
        }));
        assert!(no(Permiso::Tarjeta { nombre: "", red }));
        assert!(no(Permiso::Programa(Path::new(
            r"C:\%windir%\Burbuja-LAN.exe"
        ))));
    }
}
