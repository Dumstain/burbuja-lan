//! Lo de Linux que solo entiende bytes y textos: qué decirle al núcleo, qué contestan `nft` y `pkexec`, y a quién se le
//! hace caso. No toca el sistema, así que también se prueba en Windows.
use crate::Fallo;
use comun::paquete::Vista;
use std::net::Ipv4Addr;

/// La tarjeta. Las reglas del firewall la nombran, y así se encuentran las que hayan quedado de otra vez.
pub const TARJETA: &str = "burbuja0";
/// Con qué se marcan las reglas de nftables, que solo se pueden borrar por número.
pub const MARCA: &str = "burbuja-sala";

/// Con qué número sale el ayudante. Solo importa si murió antes de poder hablar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Codigo {
    Bien = 0,
    MalLlamado = 2,
    /// Quien lo llamó no es Burbuja, o ya no está.
    AppAjena = 3,
    YaHayOtra = 4,
    NoCompatible = 5,
    RedOcupada = 6,
    Sistema = 7,
}
impl Codigo {
    pub fn de(f: &Fallo) -> Self {
        match f {
            Fallo::YaHayOtra => Codigo::YaHayOtra,
            Fallo::NoCompatible => Codigo::NoCompatible,
            Fallo::RedOcupada => Codigo::RedOcupada,
            Fallo::PermisoNegado | Fallo::Sistema(_) => Codigo::Sistema,
        }
    }
}

/// Por qué no hay ayudante. 126 y 127 los pone `pkexec`; `queja` es lo que escribió. `None`: lo mató una señal.
pub fn por_que_salio(codigo: Option<i32>, queja: &str) -> Fallo {
    match codigo {
        Some(126) => Fallo::PermisoNegado,
        // Contraseña equivocada varias veces, o una cuenta que no puede administrar.
        Some(127) if queja.contains("Not authorized") => Fallo::PermisoNegado,
        Some(127) if queja.contains("No authentication agent") => Fallo::Sistema(
            "este escritorio no tiene con qué pedir la contraseña (falta un agente de polkit)"
                .into(),
        ),
        Some(127) => Fallo::Sistema(format!(
            "pkexec no pudo abrir el ayudante: {}",
            queja.lines().next().unwrap_or_default()
        )),
        Some(4) => Fallo::YaHayOtra,
        Some(5) => Fallo::NoCompatible,
        Some(6) => Fallo::RedOcupada,
        Some(n) => Fallo::Sistema(format!("el ayudante salió con el código {n}")),
        None => Fallo::Sistema("el sistema mató al ayudante".into()),
    }
}

/// Si solo `uid` (o el administrador) puede cambiar un archivo. Correr con permisos uno que otra cuenta puede cambiar
/// sería regalárselos. El grupo propio cuenta como uno mismo: hay distribuciones que dejan escribir en él. Si `uid` ya es
/// el administrador, el archivo ya corre con permisos y no queda nada que cuidar.
pub fn de_confianza(dueno: u32, grupo: u32, modo: u32, uid: u32, gid: u32) -> bool {
    let otros = modo & 0o002 != 0;
    let grupo_ajeno = modo & 0o020 != 0 && ![0, gid].contains(&grupo);
    uid == 0 || ([0, uid].contains(&dueno) && !otros && !grupo_ajeno)
}

/// Lo que se le permite entrar a esta PC. El escudo de la app decide lo fino; esto es lo mínimo que se exige aunque la
/// app esté tomada: que venga de otra persona de la burbuja y sea para mí o para todos. De sus otras direcciones, solo para mí.
pub fn puede_entrar(p: &[u8], yo: Ipv4Addr, de_otra: impl Fn(Ipv4Addr) -> bool) -> bool {
    let Some(v) = Vista::leer(p) else {
        return false;
    };
    let ([a, b, c, _], de) = (yo.octets(), v.de.octets());
    let para_todos =
        v.para.is_broadcast() || v.para.is_multicast() || v.para == Ipv4Addr::new(a, b, c, 255);
    if de[..3] != [a, b, c] {
        return v.para == yo && de_otra(v.de);
    }
    !matches!(de[3], 0 | 255) && v.de != yo && (v.para == yo || para_todos)
}

/// Una línea de `/proc/net/route`.
#[derive(Debug, PartialEq)]
pub struct RutaDeProc {
    pub tarjeta: String,
    pub red: Ipv4Addr,
    pub prefijo: u8,
    /// Por qué puerta. `0.0.0.0` si la red está ahí mismo.
    pub salto: Ipv4Addr,
}
/// Las direcciones van en hexadecimal, con los bytes en el orden de la memoria.
pub fn rutas_de(texto: &str) -> Vec<RutaDeProc> {
    let una = |renglon: &str| {
        let c: Vec<&str> = renglon.split_whitespace().collect();
        let ip = |i: usize| {
            let n = u32::from_str_radix(c.get(i)?, 16).ok()?;
            Some(Ipv4Addr::from(n.to_ne_bytes()))
        };
        Some(RutaDeProc {
            tarjeta: c.first()?.to_string(),
            red: ip(1)?,
            prefijo: ip(7)?.to_bits().count_ones() as u8,
            salto: ip(2)?,
        })
    };
    texto.lines().skip(1).filter_map(una).collect()
}
/// Los servidores de un `resolv.conf`.
pub fn dns_de(texto: &str) -> Vec<Ipv4Addr> {
    let uno = |renglon: &str| {
        let mut c = renglon.split_whitespace();
        (c.next()? == "nameserver").then(|| c.next()?.parse().ok())?
    };
    texto.lines().filter_map(uno).collect()
}

/// Lo que se le pide al núcleo sobre la tarjeta por netlink (`man 7 rtnetlink`). Los números son parte de su interfaz
/// con los programas y no cambian.
pub enum Pedido {
    /// Ponerle tamaño y encenderla.
    Encender {
        mtu: u16,
    },
    /// Su dirección, siempre /24.
    Direccion(Ipv4Addr),
    /// Que lo que va a `para` salga por ella con la dirección `yo`.
    Ruta {
        para: Ipv4Addr,
        yo: Ipv4Addr,
    },
    QuitarRuta {
        para: Ipv4Addr,
    },
}
impl Pedido {
    pub fn bytes(&self, tarjeta: u32, numero: u32) -> Vec<u8> {
        const INET: u8 = 2;
        const PIDE_Y_CONFIRMA: u16 = 0x1 | 0x4;
        const CREAR: u16 = 0x400;
        let cual = tarjeta.to_ne_bytes();
        let ruta = |tipo, banderas, para: &Ipv4Addr, yo: Option<&Ipv4Addr>| {
            const TABLA_PRINCIPAL: u8 = 254;
            const FIJA: u8 = 4;
            const AL_LADO: u8 = 253;
            const A_UNO: u8 = 1;
            let mut m = Mensaje::nuevo(tipo, banderas, numero);
            m.0.extend([
                INET,
                32,
                0,
                0,
                TABLA_PRINCIPAL,
                FIJA,
                AL_LADO,
                A_UNO,
                0,
                0,
                0,
                0,
            ]);
            m.dato(1, &para.octets());
            m.dato(4, &cual);
            if let Some(yo) = yo {
                m.dato(7, &yo.octets());
            }
            m
        };
        match self {
            Pedido::Encender { mtu } => {
                const ENCENDIDA: [u8; 4] = 1u32.to_ne_bytes();
                let mut m = Mensaje::nuevo(16, PIDE_Y_CONFIRMA, numero);
                m.0.extend([0; 4]);
                m.0.extend(cual);
                m.0.extend(ENCENDIDA); // cómo queda
                m.0.extend(ENCENDIDA); // qué se cambia
                m.dato(4, &u32::from(*mtu).to_ne_bytes());
                m
            }
            Pedido::Direccion(ip) => {
                const UNICA: u16 = 0x200;
                let [a, b, c, _] = ip.octets();
                let mut m = Mensaje::nuevo(20, PIDE_Y_CONFIRMA | CREAR | UNICA, numero);
                m.0.extend([INET, 24, 0, 0]);
                m.0.extend(cual);
                m.dato(1, &ip.octets());
                m.dato(2, &ip.octets());
                m.dato(4, &[a, b, c, 255]);
                m
            }
            // Sin pedir que sea la única: si otra ruta igual existía, esta se le adelanta y al irse la deja como estaba.
            Pedido::Ruta { para, yo } => ruta(24, PIDE_Y_CONFIRMA | CREAR, para, Some(yo)),
            Pedido::QuitarRuta { para } => ruta(25, PIDE_Y_CONFIRMA, para, None),
        }
        .cerrar()
    }
}
struct Mensaje(Vec<u8>);
impl Mensaje {
    fn nuevo(tipo: u16, banderas: u16, numero: u32) -> Self {
        let mut m = vec![0; 4]; // el largo se sabe al final
        m.extend(tipo.to_ne_bytes());
        m.extend(banderas.to_ne_bytes());
        m.extend(numero.to_ne_bytes());
        m.extend([0; 4]);
        Mensaje(m)
    }
    fn dato(&mut self, tipo: u16, valor: &[u8; 4]) {
        self.0.extend(8u16.to_ne_bytes());
        self.0.extend(tipo.to_ne_bytes());
        self.0.extend(valor);
    }
    fn cerrar(mut self) -> Vec<u8> {
        let largo = self.0.len() as u32;
        self.0[..4].copy_from_slice(&largo.to_ne_bytes());
        self.0
    }
}
/// Lo que contestó el núcleo al pedido `numero`: 0 si lo hizo, o el número del error. `None` si es otra cosa.
pub fn respuesta(b: &[u8], numero: u32) -> Option<i32> {
    const RESULTADO: u16 = 2;
    let cuatro = |i: usize| b.get(i..i + 4)?.try_into().ok();
    let tipo = u16::from_ne_bytes(b.get(4..6)?.try_into().ok()?);
    let suyo = u32::from_ne_bytes(cuatro(8)?);
    let error = i32::from_ne_bytes(cuatro(16)?);
    (tipo == RESULTADO && suyo == numero).then_some(error.saturating_neg())
}

/// Familia, tabla y nombre de una cadena de nftables.
pub type Cadena = [String; 3];
const MAX_CADENAS: usize = 16;
/// De lo que contesta `nft list chains`, las que deciden qué IPv4 entra a esta PC.
pub fn cadenas_de_entrada(texto: &str) -> Vec<Cadena> {
    // `nft` vuelve a leer lo que se le pasa como si fuera un guion: un nombre raro se deja fuera.
    let sencillo = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    };
    let (mut tabla, mut cadena, mut v) = (None, None, vec![]);
    for renglon in texto.lines() {
        match renglon.split_whitespace().collect::<Vec<_>>()[..] {
            ["table", familia, nombre, "{"] => (tabla, cadena) = (Some((familia, nombre)), None),
            ["chain", nombre, "{"] => cadena = Some(nombre),
            ["type", "filter", "hook", "input", ..] => {
                if let (Some((f @ ("ip" | "inet"), t)), Some(c)) = (tabla, cadena)
                    && sencillo(t)
                    && sencillo(c)
                    && v.len() < MAX_CADENAS
                {
                    v.push([f, t, c].map(String::from));
                }
            }
            _ => {}
        }
    }
    v
}
/// De lo que contesta `nft -a list chain …`, los números de las reglas de Burbuja.
pub fn reglas_nuestras(texto: &str) -> Vec<u64> {
    let marca = format!("comment \"{MARCA}\"");
    texto
        .lines()
        .filter(|r| r.contains(&marca))
        .filter_map(|r| r.rsplit_once("# handle ")?.1.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::nuevo_udp;
    use std::net::SocketAddrV4;

    const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);

    #[test]
    fn por_que_no_hay_ayudante() {
        let no_autorizado = "Error executing command as another user: Not authorized\n\nThis incident has been reported.\n";
        assert_eq!(por_que_salio(Some(126), ""), Fallo::PermisoNegado);
        assert_eq!(
            por_que_salio(Some(127), no_autorizado),
            Fallo::PermisoNegado
        );
        for (codigo, queja) in [
            (
                Some(127),
                "Error executing command as another user: No authentication agent found.",
            ),
            (
                Some(127),
                "Error getting information about /x: No such file",
            ),
            (Some(127), ""),
            (Some(3), "Not authorized"),
            (Some(1), ""),
            (None, ""),
        ] {
            assert!(
                matches!(por_que_salio(codigo, queja), Fallo::Sistema(_)),
                "{codigo:?} {queja}"
            );
        }
        for f in [Fallo::YaHayOtra, Fallo::NoCompatible, Fallo::RedOcupada] {
            assert_eq!(por_que_salio(Some(Codigo::de(&f) as i32), ""), f);
        }
        for c in [
            Codigo::Bien,
            Codigo::MalLlamado,
            Codigo::AppAjena,
            Codigo::de(&Fallo::PermisoNegado),
        ] {
            assert!(matches!(
                por_que_salio(Some(c as i32), ""),
                Fallo::Sistema(_)
            ));
        }
    }

    #[test]
    fn solo_un_programa_que_nadie_mas_pueda_cambiar() {
        let bien = |dueno, grupo, modo| de_confianza(dueno, grupo, modo, 1000, 1000);
        assert!(bien(0, 0, 0o100755) && bien(0, 0, 0o100775) && bien(1000, 1000, 0o100755));
        assert!(bien(1000, 1000, 0o100775), "con umask 002 sale así");
        assert!(!bien(1001, 1000, 0o100755), "de otra cuenta");
        assert!(!bien(1000, 1000, 0o100757) && !bien(0, 0, 0o100777));
        assert!(!bien(1000, 50, 0o100775) && bien(1000, 50, 0o100755));
        assert!(
            de_confianza(1001, 1001, 0o100777, 0, 0),
            "ya corre con permisos"
        );
    }

    #[test]
    fn solo_entra_lo_de_la_burbuja() {
        let entra = |de: [u8; 4], para: [u8; 4]| {
            let (de, para) = (
                SocketAddrV4::new(de.into(), 1),
                SocketAddrV4::new(para.into(), 2),
            );
            let radmin = |ip| ip == Ipv4Addr::new(26, 1, 2, 3);
            puede_entrar(&nuevo_udp(de, para, b"x"), YO, radmin)
        };
        let otro = [192, 168, 213, 3];
        for para in [YO.octets(), [192, 168, 213, 255], [255; 4], [224, 0, 2, 60]] {
            assert!(entra(otro, para), "{para:?}");
        }
        for (de, para) in [
            (otro, [192, 168, 213, 4]),
            (otro, [192, 168, 1, 1]),
            (otro, [172, 17, 0, 2]),
            (otro, [127, 0, 0, 1]),
            (YO.octets(), YO.octets()),
            ([192, 168, 1, 3], YO.octets()),
            ([192, 168, 213, 255], YO.octets()),
            ([192, 168, 213, 0], YO.octets()),
            ([127, 0, 0, 1], YO.octets()),
            ([8, 8, 8, 8], YO.octets()),
        ] {
            assert!(!entra(de, para), "{de:?} -> {para:?}");
        }
        let radmin = [26, 1, 2, 3];
        assert!(entra(radmin, YO.octets()) && !entra([26, 1, 2, 4], YO.octets()));
        assert!(!entra(radmin, [255; 4]) && !entra(radmin, [192, 168, 213, 255]));
        assert!(!puede_entrar(b"basura", YO, |_| true));
    }

    #[test]
    #[cfg(target_endian = "little")]
    fn rutas_y_dns() {
        let t = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n\
                 wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                 docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\nroto\tzz\n";
        let ruta = |tarjeta: &str, red: &str, prefijo, salto: &str| RutaDeProc {
            tarjeta: tarjeta.into(),
            red: red.parse().unwrap(),
            prefijo,
            salto: salto.parse().unwrap(),
        };
        let esperadas = [
            ruta("wlan0", "0.0.0.0", 0, "192.168.1.1"),
            ruta("docker0", "172.17.0.0", 16, "0.0.0.0"),
        ];
        assert_eq!(rutas_de(t), esperadas);
        let t = "# de prueba\nnameserver 192.168.1.1\nnameserver fe80::1\nsearch casa\nnameserver\n nameserver 10.0.0.53\n";
        assert_eq!(
            dns_de(t),
            ["192.168.1.1", "10.0.0.53"].map(|s| s.parse::<Ipv4Addr>().unwrap())
        );
    }

    /// Los mismos bytes que arma `ip` (visto en `include/uapi/linux/rtnetlink.h`), en una PC de orden chico.
    #[test]
    #[cfg(target_endian = "little")]
    fn pedidos_al_nucleo() {
        let grupo = Ipv4Addr::new(224, 0, 2, 60);
        let cabeza = |largo: u8, tipo: u8, banderas: [u8; 2]| {
            vec![
                largo,
                0,
                0,
                0,
                tipo,
                0,
                banderas[0],
                banderas[1],
                9,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
            ]
        };
        let casos = [
            (
                Pedido::Encender { mtu: 1400 },
                cabeza(40, 16, [5, 0]),
                vec![
                    0, 0, 0, 0, 7, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 8, 0, 4, 0, 0x78, 5, 0, 0,
                ],
            ),
            (
                Pedido::Direccion(YO),
                cabeza(48, 20, [5, 6]),
                vec![
                    2, 24, 0, 0, 7, 0, 0, 0, 8, 0, 1, 0, 192, 168, 213, 2, 8, 0, 2, 0, 192, 168,
                    213, 2, 8, 0, 4, 0, 192, 168, 213, 255,
                ],
            ),
            (
                Pedido::Ruta {
                    para: grupo,
                    yo: YO,
                },
                cabeza(52, 24, [5, 4]),
                vec![
                    2, 32, 0, 0, 254, 4, 253, 1, 0, 0, 0, 0, 8, 0, 1, 0, 224, 0, 2, 60, 8, 0, 4, 0,
                    7, 0, 0, 0, 8, 0, 7, 0, 192, 168, 213, 2,
                ],
            ),
            (
                Pedido::QuitarRuta { para: grupo },
                cabeza(44, 25, [5, 0]),
                vec![
                    2, 32, 0, 0, 254, 4, 253, 1, 0, 0, 0, 0, 8, 0, 1, 0, 224, 0, 2, 60, 8, 0, 4, 0,
                    7, 0, 0, 0,
                ],
            ),
        ];
        for (pedido, cabeza, cuerpo) in casos {
            let b = pedido.bytes(7, 9);
            assert_eq!((&b[..16], &b[16..]), (&cabeza[..], &cuerpo[..]));
            assert_eq!(b.len(), b[0] as usize);
        }
    }

    #[test]
    fn respuestas_del_nucleo() {
        let r = |tipo: u16, numero: u32, error: i32| {
            let mut b = vec![0; 4];
            b.extend(tipo.to_ne_bytes());
            b.extend([0; 2]);
            b.extend(numero.to_ne_bytes());
            b.extend([0; 4]);
            b.extend(error.to_ne_bytes());
            b
        };
        assert_eq!(respuesta(&r(2, 9, 0), 9), Some(0));
        assert_eq!(respuesta(&r(2, 9, -17), 9), Some(17));
        assert_eq!(respuesta(&r(2, 9, i32::MIN), 9), Some(i32::MAX));
        assert_eq!(respuesta(&r(2, 8, 0), 9), None);
        assert_eq!(respuesta(&r(24, 9, 0), 9), None);
        assert_eq!(respuesta(&r(2, 9, 0)[..19], 9), None);
        assert_eq!(respuesta(&[], 9), None);
    }

    #[test]
    fn cadenas_del_firewall() {
        let texto = "# Warning: table ip filter is managed by iptables-nft, do not touch!\n\
            table ip filter {\n\tchain INPUT {\n\t\ttype filter hook input priority filter; policy drop;\n\t}\n\
            \tchain DOCKER {\n\t}\n\tchain FORWARD {\n\t\ttype filter hook forward priority filter; policy drop;\n\t}\n}\n\
            table ip6 filter {\n\tchain INPUT {\n\t\ttype filter hook input priority filter; policy accept;\n\t}\n}\n\
            table inet mi-muro {\n\tchain entra {\n\t\ttype filter hook input priority -10; policy accept;\n\t}\n}\n\
            table inet raro {\n\tchain a;flush {\n\t\ttype filter hook input priority 0; policy accept;\n\t}\n}\n";
        let v = cadenas_de_entrada(texto);
        assert_eq!(v, [["ip", "filter", "INPUT"], ["inet", "mi-muro", "entra"]]);
        assert!(cadenas_de_entrada("type filter hook input priority 0;\nchain x {\n").is_empty());
        assert!(cadenas_de_entrada("").is_empty());
        let muchas = "table ip t {\nchain c {\ntype filter hook input priority 0;\n".repeat(500);
        assert_eq!(cadenas_de_entrada(&muchas).len(), MAX_CADENAS);
    }

    #[test]
    fn numeros_de_nuestras_reglas() {
        // Tal como la escribe `cortafuegos::Reglas::poner`.
        let nuestra = format!("\t\tiifname \"{TARJETA}\" accept comment \"{MARCA}\"");
        let texto = format!(
            "table inet filter {{\n\tchain input {{ # handle 1\n\t\ttype filter hook input priority filter; policy drop;\n\
             {nuestra} # handle 12\n\t\ttcp dport 22 accept comment \"casa\" # handle 4\n{nuestra} # handle x\n{nuestra}\n\t}}\n}}\n"
        );
        assert_eq!(reglas_nuestras(&texto), [12]);
    }
}
