//! Los enlaces y números que la gente se manda por mensaje.
//!
//! En la web los datos van después de `#`: el navegador no se los manda a ningún servidor. El nombre y la figura solo están para que
//! la página salude con ellos; aquí no se creen ni se devuelven, porque cualquiera puede escribir los que quiera.
use crate::{Id, api::Idioma, base32, de_base32, foto::Foto};

/// Dónde vive la página. Los enlaces de otra dirección también sirven: al leer no se mira el dominio.
pub const PAGINA: &str = "https://burbujalan.com";
/// Donde vivía cuando salió la primera versión: la página sigue contestando ahí y sus enlaces siguen dando vueltas.
const ANTES: &str = "burbuja-lan.pages.dev";

/// Permiso para entrar a una burbuja sin tocar. Se puede cambiar cuantas veces se quiera.
pub type Pase = [u8; 16];

#[derive(Clone, PartialEq, Eq)]
pub enum Enlace {
    /// 16 cifras seguidas, con la verificadora ya comprobada.
    Numero(String),
    Amistad(Id),
    Burbuja {
        de: Id,
        pase: Pase,
    },
}
impl std::fmt::Debug for Enlace {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Enlace::Numero(_) => f.write_str("Numero"),
            Enlace::Amistad(id) => write!(f, "Amistad({})", id.corta()),
            // El pase es secreto: no debe acabar en un registro.
            Enlace::Burbuja { de, .. } => write!(f, "Burbuja({})", de.corta()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnlaceMalo {
    /// Parece un número, pero le falta, le sobra o le baila una cifra.
    Numero,
    /// No es de Burbuja o está cortado.
    NoSirve,
}

impl Enlace {
    /// Lee lo que la persona pegó, aunque traiga texto alrededor («entra aquí: https://…»).
    pub fn leer(texto: &str) -> Result<Self, EnlaceMalo> {
        let mut enlaces = texto.split(separa).filter_map(partir).peekable();
        if enlaces.peek().is_some() {
            // Uno cortado no estorba al que sí llegó entero.
            return enlaces.flatten().next().ok_or(EnlaceMalo::NoSirve);
        }
        let cifras: String = texto
            .chars()
            .filter(|c| !separa(*c) && !"-.–—".contains(*c))
            .collect();
        if cifras.is_empty() || !cifras.bytes().all(|b| b.is_ascii_digit()) {
            return Err(EnlaceMalo::NoSirve);
        }
        if cifras.len() == 16 && luhn(&cifras) {
            Ok(Enlace::Numero(cifras))
        } else {
            Err(EnlaceMalo::Numero)
        }
    }
}

/// Lo que rodea a un enlace en un mensaje: espacios, comillas, las marcas de negritas y cursivas de los chats y los
/// caracteres que no se ven. Ninguno puede ir dentro de un enlace nuestro.
fn separa(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || "<>\"'()[]«»“”*_~`|".contains(c)
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// El enlace que haya en un trozo sin separadores. `None`: no hay; `Some(None)`: es de los nuestros, pero no se entiende.
fn partir(trozo: &str) -> Option<Option<Enlace>> {
    // Algunas aplicaciones cambian el «#» por su código.
    let bajo = trozo.to_ascii_lowercase().replace("%23", "#");
    let (clase, datos) = match bajo.strip_prefix("burbuja://") {
        Some(resto) => resto.split_once('/')?,
        // La dirección web puede venir pegada a lo que se escribió antes, o sin su «https://».
        None => {
            let sitio = PAGINA.trim_start_matches("https://");
            let desde = ["https://", "http://", sitio, ANTES].map(|w| bajo.find(w));
            let web = bajo.get(desde.into_iter().flatten().min()?..)?;
            let (ruta, datos) = web.split_once('#')?;
            (ruta.rsplit('/').next()?, datos)
        }
    };
    let mut partes = datos
        .trim_end_matches(['/', ',', ';', '!', '?', '.'])
        .split('.');
    let de = partes.next().and_then(|p| p.parse::<Id>().ok());
    match clase {
        "a" => Some(de.map(Enlace::Amistad)),
        "u" => {
            let pase = partes.next().and_then(de_base32);
            let pase = pase.and_then(|p| p.try_into().ok());
            Some(de.zip(pase).map(|(de, pase)| Enlace::Burbuja { de, pase }))
        }
        _ => None,
    }
}

/// Enlace para que me agreguen. El idioma es el de quien lo manda: decide la tarjeta que se ve en el mensaje.
pub fn de_amistad(yo: &Id, nombre: &str, foto: &Foto, idioma: Idioma) -> String {
    format!("{}/a#{yo}.{}", pagina(idioma), saludo(nombre, foto))
}
/// Enlace para entrar a mi burbuja sin tocar.
pub fn de_burbuja(yo: &Id, pase: &Pase, nombre: &str, foto: &Foto, idioma: Idioma) -> String {
    format!(
        "{}/u#{yo}.{}.{}",
        pagina(idioma),
        base32(pase),
        saludo(nombre, foto)
    )
}
/// Con lo que la página saluda: `<nombre>.<figura>`. De una foto propia no va nada, ni su huella: la página no la tiene.
fn saludo(nombre: &str, foto: &Foto) -> String {
    let nombre = escapar(nombre);
    match foto {
        Foto::Figura(f) => format!("{nombre}.{}", f.nombre()),
        Foto::Imagen(_) => nombre,
    }
}
/// `Auto` cuenta como español: quien sabe el idioma del sistema lo resuelve antes de llamar.
fn pagina(idioma: Idioma) -> String {
    match idioma {
        Idioma::En => format!("{PAGINA}/en"),
        Idioma::Es | Idioma::Auto => PAGINA.into(),
    }
}
/// Todo lo que no sea letra o cifra simple va como `%XX`, también el punto, que separa las partes.
fn escapar(nombre: &str) -> String {
    nombre.bytes().fold(String::new(), |s, b| {
        if b.is_ascii_alphanumeric() {
            s + (b as char).encode_utf8(&mut [0; 4])
        } else {
            s + &format!("%{b:02X}")
        }
    })
}

/// Cifra verificadora: descubre una cifra cambiada y casi todas las vecinas volteadas.
pub fn luhn(cifras: &str) -> bool {
    let suma: u32 = cifras
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| (b.wrapping_sub(b'0') as u32, i % 2))
        .map(|(n, doble)| {
            if doble == 1 {
                n * 2 / 10 + n * 2 % 10
            } else {
                n
            }
        })
        .sum();
    suma.is_multiple_of(10)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::foto::Figura;

    const PEZ: Foto = Foto::Figura(Figura::Pez);

    fn id() -> Id {
        Id(std::array::from_fn(|i| i as u8 * 7 + 3))
    }

    #[test]
    fn cada_idioma_tiene_su_pagina() {
        for (idioma, raiz) in [
            (Idioma::Es, PAGINA.to_string()),
            (Idioma::Auto, PAGINA.to_string()),
            (Idioma::En, format!("{PAGINA}/en")),
        ] {
            let (a, u) = (
                de_amistad(&id(), "Ana", &PEZ, idioma),
                de_burbuja(&id(), &[1; 16], "Ana", &PEZ, idioma),
            );
            assert!(a.starts_with(&format!("{raiz}/a#")), "{a}");
            assert!(u.starts_with(&format!("{raiz}/u#")), "{u}");
        }
    }

    #[test]
    fn va_y_vuelve() {
        ida_y_vuelta(Idioma::Es, PAGINA);
        ida_y_vuelta(Idioma::En, &format!("{PAGINA}/en"));
    }
    fn ida_y_vuelta(idioma: Idioma, raiz: &str) {
        let pase = [0xA5; 16];
        let (a, u) = (
            de_amistad(&id(), "Marisol Ñandú.", &PEZ, idioma),
            de_burbuja(&id(), &pase, "José 🎈", &PEZ, idioma),
        );
        assert!(a.is_ascii() && u.is_ascii());
        let app = |s: &str| {
            s.replace(&format!("{raiz}/"), "burbuja://")
                .replace('#', "/")
        };
        for a in [
            a.clone(),
            app(&a),
            format!("agrégame: {a}"),
            format!("<{a}>"),
            format!("{a}\n"),
            a.to_uppercase()
                .replace("HTTPS", "https")
                .replace("/EN/", "/en/")
                .replace("/A#", "/a#"),
        ] {
            assert_eq!(Enlace::leer(&a), Ok(Enlace::Amistad(id())), "{a}");
        }
        for u in [
            u.clone(),
            app(&u),
            format!("¿juegas? {u} te espero"),
            u.rsplit_once('.').unwrap().0.to_string(),
        ] {
            assert_eq!(
                Enlace::leer(&u),
                Ok(Enlace::Burbuja { de: id(), pase }),
                "{u}"
            );
        }
        // Un dominio distinto no importa: los datos se bastan solos.
        assert_eq!(
            Enlace::leer(&a.replace(PAGINA, "https://otra.example")),
            Ok(Enlace::Amistad(id()))
        );
        // El de la primera versión se entiende hasta sin su «https://».
        assert_eq!(
            Enlace::leer(&format!("entra aquí:{}", a.replace(PAGINA, ANTES))),
            Ok(Enlace::Amistad(id()))
        );
    }

    #[test]
    fn la_figura_solo_es_para_saludar() {
        let (yo, pase) = (id(), [0xA5; 16]);
        let (amistad, burbuja) = (Enlace::Amistad(yo), Enlace::Burbuja { de: yo, pase });
        let leen = |finales: &str| {
            for t in [
                format!("{PAGINA}/a#{yo}.Ana{finales}"),
                format!("burbuja://a/{yo}.Ana{finales}"),
            ] {
                assert_eq!(Enlace::leer(&t), Ok(amistad.clone()), "{t}");
            }
            for t in [
                format!("{PAGINA}/u#{yo}.{}.Ana{finales}", base32(&pase)),
                format!("burbuja://u/{yo}.{}.Ana{finales}", base32(&pase)),
            ] {
                assert_eq!(Enlace::leer(&t), Ok(burbuja.clone()), "{t}");
            }
        };
        for f in Figura::TODAS {
            let foto = Foto::Figura(f);
            let a = de_amistad(&yo, "Ana", &foto, Idioma::Es);
            let u = de_burbuja(&yo, &pase, "Ana", &foto, Idioma::En);
            assert_eq!(a, format!("{PAGINA}/a#{yo}.Ana.{}", f.nombre()));
            assert!(u.ends_with(&format!(".Ana.{}", f.nombre())), "{u}");
            assert_eq!(Enlace::leer(&a), Ok(amistad.clone()));
            assert_eq!(Enlace::leer(&u), Ok(burbuja.clone()));
        }
        // Sin figura, con una que no existe y con basura al final se lee lo mismo.
        for finales in [
            "",
            ".",
            ".dragon",
            ".pez.x.y",
            ".%00%ff",
            ".pez/",
            ".pez?fbclid=1",
        ] {
            leen(finales);
        }
        // Con foto propia no va la figura, ni el punto, ni la huella.
        let propia = Foto::Imagen([0xC7; 32]);
        let a = de_amistad(&yo, "Ana", &propia, Idioma::Es);
        assert_eq!(a, format!("{PAGINA}/a#{yo}.Ana"));
        let u = de_burbuja(&yo, &pase, "Ana", &propia, Idioma::Es);
        assert_eq!(u, format!("{PAGINA}/u#{yo}.{}.Ana", base32(&pase)));
    }

    #[test]
    fn se_encuentra_como_lo_deje_cada_chat() {
        let pase = [0xA5; 16];
        let u = de_burbuja(&id(), &pase, "Ana_1", &PEZ, Idioma::Es);
        let a = de_amistad(&id(), "Ana", &PEZ, Idioma::En);
        let roto = format!("{PAGINA}/a#cortado");
        for t in [
            format!("entra aquí:{u}"),
            format!("*{u}*"),
            format!("_{u}_"),
            format!("\u{200e}{u}\u{200e}"),
            format!("\u{feff}{u}"),
            format!("`{u}`"),
            u.to_uppercase(),
            u.replace("https", "Https"),
            u.replace("https://", ""),
            u.replace('#', "%23"),
            format!("{roto} ay, este no: {u}"),
            format!("https://ejemplo.com/a#algo\n{u}"),
        ] {
            let suyo = Enlace::Burbuja { de: id(), pase };
            assert_eq!(Enlace::leer(&t), Ok(suyo), "{t}");
        }
        // Sin nombre al final, lo que se le pegue estropearía los datos.
        for (izq, der) in [("*", "*"), ("_", "_"), ("~", "~"), ("", "\u{200b}")] {
            let t = format!("{izq}{PAGINA}/a#{}{der}", id());
            assert_eq!(Enlace::leer(&t), Ok(Enlace::Amistad(id())), "{t}");
        }
        assert_eq!(
            Enlace::leer(&format!("{roto} y {a}")),
            Ok(Enlace::Amistad(id()))
        );
        assert_eq!(
            Enlace::leer(&format!("{roto} y {roto}")),
            Err(EnlaceMalo::NoSirve)
        );
    }

    #[test]
    fn numeros() {
        for n in [
            "4539148803436467",
            "4539 1488 0343 6467",
            " 4539-1488-0343-6467\n",
            "\u{202a}4539 1488 0343 6467\u{202c}",
            "*4539 1488 0343 6467*",
        ] {
            assert_eq!(
                Enlace::leer(n),
                Ok(Enlace::Numero("4539148803436467".into())),
                "{n}"
            );
        }
        for n in [
            "4539148803436468",
            "5439148803436467",
            "453914880343646",
            "45391488034364670",
            "1",
        ] {
            assert_eq!(Enlace::leer(n), Err(EnlaceMalo::Numero), "{n}");
        }
    }

    #[test]
    fn lo_que_no_es() {
        let k = id().to_string();
        let malos = [
            String::new(),
            "hola".into(),
            "https://burbujalan.com/".into(),
            format!("https://burbujalan.com/a#{}", &k[..51]),
            format!("https://burbujalan.com/u#{k}"),
            format!("https://burbujalan.com/u#{k}.corto"),
            format!("https://burbujalan.com/en/a#{}", &k[..51]),
            format!("https://burbujalan.com/en/u#{k}"),
            format!("burbuja://x/{k}"),
            format!("file:///a#{k}"),
            format!("xburbuja://a/{k}"),
            "/a#".into(),
            "é".repeat(5000),
        ];
        for m in malos {
            assert_eq!(Enlace::leer(&m), Err(EnlaceMalo::NoSirve), "{m}");
        }
    }

    #[test]
    fn el_pase_no_sale_en_registros() {
        let e = Enlace::Burbuja {
            de: id(),
            pase: [7; 16],
        };
        assert!(!format!("{e:?}").contains(&base32(&[7; 16])));
    }
}
