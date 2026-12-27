pub use comun::paquete::siempre_cerrado;
use std::{fmt, str::FromStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Puerto {
    pub udp: bool,
    pub numero: u16,
}

impl fmt::Display for Puerto {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{}/{}",
            if self.udp { "udp" } else { "tcp" },
            self.numero
        )
    }
}

impl FromStr for Puerto {
    type Err = ();
    /// `udp/50001`. Sin espacios, signos ni ceros de adorno: un puerto se escribe de una sola forma.
    fn from_str(s: &str) -> Result<Self, ()> {
        let (tipo, n) = s.split_once('/').ok_or(())?;
        let udp = match tipo {
            "udp" => true,
            "tcp" => false,
            _ => return Err(()),
        };
        let numero: u16 = n.parse().map_err(|_| ())?;
        if numero == 0 || numero.to_string() != n {
            Err(())
        } else {
            Ok(Puerto { udp, numero })
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_escribe_de_una_sola_forma() {
        assert_eq!(
            "udp/50001".parse(),
            Ok(Puerto {
                udp: true,
                numero: 50001
            })
        );
        assert_eq!(
            "tcp/65535".parse::<Puerto>().unwrap().to_string(),
            "tcp/65535"
        );
        for malo in [
            "",
            "udp",
            "udp/",
            "udp/0",
            "udp/65536",
            "udp/+5",
            "udp/05",
            "udp/ 5",
            "UDP/5",
            "sctp/5",
            "udp/5/6",
            "udp/-1",
        ] {
            assert!(malo.parse::<Puerto>().is_err(), "{malo}");
        }
    }
}
