//! Textos de la cápsula: limpieza y marcadores como `{host}`.
use crate::{Falla, Resultado};
use comun::api::Idioma;
use serde::Serialize;
use std::{collections::BTreeMap, net::Ipv4Addr};

/// Un texto en varios idiomas. Siempre está en inglés o en español.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Texto(pub(crate) BTreeMap<String, String>);
impl Texto {
    /// Si falta ese idioma: inglés, luego español, luego el que haya. `Auto` cuenta como español.
    pub fn en(&self, idioma: Idioma) -> &str {
        let suyo = if idioma == Idioma::En { "en" } else { "es" };
        [suyo, "en", "es"]
            .iter()
            .find_map(|i| self.0.get(*i))
            .or_else(|| self.0.values().next())
            .map_or("", String::as_str)
    }
    pub(crate) fn todos(&self) -> impl Iterator<Item = (&String, &String)> {
        self.0.iter()
    }
}

/// Controles, saltos de línea, marcas de dirección y caracteres que no se ven: sirven para que un texto parezca otro.
pub(crate) fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Comprueba un texto que se va a enseñar o a usar tal cual.
pub(crate) fn limpio(campo: &str, s: &str, tope: usize) -> Resultado<()> {
    if s.trim().is_empty() {
        return Err(Falla::nueva(campo, "está vacío", "is empty"));
    }
    if s.chars().count() > tope {
        return Err(Falla::nueva(
            campo,
            format!("pasa de {tope} caracteres"),
            format!("is longer than {tope} characters"),
        ));
    }
    if let Some(c) = s.chars().find(|c| invisible(*c)) {
        return Err(Falla::nueva(
            campo,
            format!(
                "trae un carácter que no se ve (U+{:04X}): aquí no van saltos de línea, y una \\ va entre comillas simples",
                c as u32
            ),
            format!(
                "contains an invisible character (U+{:04X}): no line breaks here, and a \\ goes in single quotes",
                c as u32
            ),
        ));
    }
    Ok(())
}

/// Lo que se sabe de la sala al enseñar los pasos o abrir el juego.
#[derive(Clone, Debug)]
pub struct DatosSala {
    /// Yo alojo la partida: la PC donde corre es la mía.
    pub soy_anfitrion: bool,
    /// Nombre de quien la aloja.
    pub anfitrion: String,
    pub ip_anfitrion: Ipv4Addr,
    pub mi_nombre: String,
    pub mi_ip: Ipv4Addr,
}

const MARCADORES: [&str; 5] = ["host", "host_ip", "my_ip", "my_name", "network"];

impl DatosSala {
    fn dato(&self, marcador: &str) -> Option<String> {
        Some(match marcador {
            "host" => self.anfitrion.clone(),
            "host_ip" => self.ip_anfitrion.to_string(),
            "my_ip" => self.mi_ip.to_string(),
            "my_name" => self.mi_nombre.clone(),
            "network" => {
                let [a, b, c, _] = self.ip_anfitrion.octets();
                format!("{a}.{b}.{c}.0/24")
            }
            _ => return None,
        })
    }

    /// Para enseñarlo en la pantalla.
    pub(crate) fn llenar(&self, s: &str) -> String {
        llenar(s, |m| self.dato(m))
    }

    /// Para pasarlo a un programa. Los nombres los escribe otra persona: sin esto, alguien llamado `-x` o `a;quit`
    /// estaría dando órdenes al juego o al servidor de los demás.
    pub(crate) fn llenar_argumento(&self, s: &str) -> String {
        llenar(s, |m| {
            let dato = self.dato(m)?;
            Some(if m.contains("ip") || m == "network" {
                dato
            } else {
                nombre_manso(&dato)
            })
        })
    }
}

/// Cada palabra empieza y termina en letra o número: algunos juegos vuelven a partir la línea por los espacios, y ahí una
/// palabra como `-dev` ya sería una orden.
fn nombre_manso(s: &str) -> String {
    let s: String = s
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '\t' | '_' | '-' | '.'))
        .take(32)
        .collect();
    let palabras: Vec<&str> = s
        .split_whitespace()
        .map(|p| p.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|p| !p.is_empty())
        .collect();
    if palabras.is_empty() {
        "player".into()
    } else {
        palabras.join(" ")
    }
}

/// Solo se llama con textos que ya pasaron por [`marcadores_validos`].
fn llenar(s: &str, dato: impl Fn(&str) -> Option<String>) -> String {
    let mut salida = String::with_capacity(s.len() + 16);
    let mut resto = s;
    while let Some((antes, despues)) = resto.split_once('{') {
        salida.push_str(antes);
        match despues
            .split_once('}')
            .and_then(|(m, r)| Some((dato(m)?, r)))
        {
            Some((d, r)) => {
                salida.push_str(&d);
                resto = r;
            }
            None => {
                salida.push('{');
                resto = despues;
            }
        }
    }
    salida + resto
}

pub(crate) fn marcadores_validos(campo: &str, s: &str) -> Resultado<()> {
    let mala = |que: &str| {
        let lista = MARCADORES.map(|m| format!("{{{m}}}")).join(", ");
        Err(Falla::nueva(
            campo,
            format!("no se conoce «{que}»; se pueden usar {lista}"),
            format!("unknown \"{que}\"; you can use {lista}"),
        ))
    };
    let mut resto = s;
    while let Some(i) = resto.find(['{', '}']) {
        let desde = &resto[i..];
        let Some((m, r)) = desde.strip_prefix('{').and_then(|d| d.split_once('}')) else {
            return mala(&desde[..1]);
        };
        if !MARCADORES.contains(&m) {
            return mala(&format!("{{{}}}", m.chars().take(30).collect::<String>()));
        }
        resto = r;
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn sala(anfitrion: &str) -> DatosSala {
        DatosSala {
            soy_anfitrion: false,
            anfitrion: anfitrion.into(),
            ip_anfitrion: Ipv4Addr::new(192, 168, 213, 1),
            mi_nombre: "Beto".into(),
            mi_ip: Ipv4Addr::new(192, 168, 213, 4),
        }
    }

    #[test]
    fn marcadores() {
        assert_eq!(
            sala("Ana").llenar("{host} en {host_ip}, yo {my_name} {my_ip} {network}"),
            "Ana en 192.168.213.1, yo Beto 192.168.213.4 192.168.213.0/24"
        );
        for bueno in ["", "sin nada", "{host}{network}"] {
            assert!(marcadores_validos("x", bueno).is_ok(), "{bueno}");
        }
        for malo in [
            "{",
            "}",
            "{}",
            "{ host}",
            "{mi_ip}",
            "a } b",
            "{my_ip",
            "{{my_ip}}",
            "{my_ip}}",
        ] {
            assert!(marcadores_validos("x", malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn un_nombre_no_puede_inventar_marcadores_ni_ordenes() {
        // Lo que trae el nombre no se vuelve a leer como marcador.
        assert_eq!(sala("{my_ip}").llenar("{host}"), "{my_ip}");
        for (nombre, queda) in [
            ("-exec", "exec"),
            ("+set x;quit", "set xquit"),
            ("a\" & calc", "a calc"),
            ("%PATH%", "PATH"),
            ("///", "player"),
            ("Ñandú 7", "Ñandú 7"),
            ("a -insecure -dev", "a insecure dev"),
            ("a - --x\t+y _-z", "a x y z"),
            ("Ana-Li 2.0", "Ana-Li 2.0"),
        ] {
            assert_eq!(sala(nombre).llenar_argumento("{host}"), queda);
        }
    }

    #[test]
    fn textos_que_enganan() {
        assert!(limpio("x", "¡Fiesta! 👨‍👩‍👧 日本", 40).is_ok());
        for malo in [
            "",
            "   ",
            "a\nb",
            "a\u{202e}b",
            "a\u{200b}b",
            "a\u{0}b",
            "a\u{e0041}b",
            "a\u{1b}[31m",
        ] {
            assert!(limpio("x", malo, 40).is_err(), "{malo:?}");
        }
        assert!(limpio("x", &"é".repeat(40), 40).is_ok());
        assert!(limpio("x", &"é".repeat(41), 40).is_err());
    }
}
