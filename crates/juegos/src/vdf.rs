//! El formato de texto de Valve: pares `"clave" "valor"` y bloques `"clave" { … }`.
//! Es tolerante: ante algo roto devuelve lo que ya había entendido.

#[derive(Debug, PartialEq)]
pub enum Valor {
    Texto(String),
    Bloque(Vec<(String, Valor)>),
}

impl Valor {
    /// Las claves no distinguen mayúsculas: Steam ha cambiado cómo las escribe.
    pub fn de(&self, clave: &str) -> Option<&Valor> {
        self.pares()
            .find(|(c, _)| c.eq_ignore_ascii_case(clave))
            .map(|(_, v)| v)
    }
    pub fn texto(&self, clave: &str) -> Option<&str> {
        match self.de(clave)? {
            Valor::Texto(t) => Some(t),
            Valor::Bloque(_) => None,
        }
    }
    pub fn pares(&self) -> impl Iterator<Item = &(String, Valor)> {
        match self {
            Valor::Bloque(v) => v.as_slice(),
            Valor::Texto(_) => &[],
        }
        .iter()
    }
}

/// Más hondo que esto no llega ningún archivo de Steam; sirve de freno ante basura.
const HONDURA: usize = 32;

enum Pieza {
    Palabra(String),
    Abre,
    Cierra,
}

pub fn leer(texto: &str) -> Valor {
    let mut resto = texto.trim_start_matches('\u{feff}').chars().peekable();
    bloque(&mut resto, 0)
}

type Letras<'a> = std::iter::Peekable<std::str::Chars<'a>>;

fn bloque(letras: &mut Letras, hondura: usize) -> Valor {
    let mut pares = Vec::new();
    let mut clave: Option<String> = None;
    while let Some(pieza) = pieza(letras) {
        match pieza {
            Pieza::Palabra(p) => match clave.take() {
                Some(c) => pares.push((c, Valor::Texto(p))),
                None => clave = Some(p),
            },
            Pieza::Abre if hondura < HONDURA => {
                let dentro = bloque(letras, hondura + 1);
                pares.push((clave.take().unwrap_or_default(), dentro));
            }
            // Demasiado hondo: se deja de leer.
            Pieza::Abre => while letras.next().is_some() {},
            Pieza::Cierra if hondura > 0 => break,
            Pieza::Cierra => clave = None,
        }
    }
    Valor::Bloque(pares)
}

fn pieza(letras: &mut Letras) -> Option<Pieza> {
    loop {
        let c = letras.next()?;
        match c {
            '{' => return Some(Pieza::Abre),
            '}' => return Some(Pieza::Cierra),
            '"' => {
                let mut palabra = String::new();
                while let Some(c) = letras.next() {
                    match c {
                        '"' => return Some(Pieza::Palabra(palabra)),
                        '\\' => match letras.next()? {
                            'n' => palabra.push('\n'),
                            't' => palabra.push('\t'),
                            o @ ('\\' | '"') => palabra.push(o),
                            o => palabra.extend(['\\', o]),
                        },
                        c => palabra.push(c),
                    }
                }
                return None;
            }
            '/' if letras.peek() == Some(&'/') => while letras.next_if(|&c| c != '\n').is_some() {},
            // Condiciones de plataforma como [$WIN32]: no cambian nada de lo que se busca.
            '[' => while letras.next().is_some_and(|c| c != ']' && c != '\n') {},
            c if c.is_whitespace() => {}
            c => {
                let mut palabra = String::from(c);
                while let Some(c) =
                    letras.next_if(|&c| !c.is_whitespace() && !matches!(c, '{' | '}' | '"'))
                {
                    palabra.push(c);
                }
                return Some(Pieza::Palabra(palabra));
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_bloques_escapes_y_comentarios() {
        let v = leer(
            "\u{feff}// hola\n\"AppState\"\n{\n \"appid\" \"10\" [$WIN32]\n name \"Un \\\"juego\\\"\"\n \"Ruta\" \"D:\\\\Juegos\"\n \"Dentro\" { \"a\" \"b\" }\n}",
        );
        let app = v.de("appstate").unwrap();
        assert_eq!(app.texto("appid"), Some("10"));
        assert_eq!(app.texto("name"), Some("Un \"juego\""));
        assert_eq!(app.texto("ruta"), Some("D:\\Juegos"));
        assert_eq!(app.de("dentro").and_then(|d| d.texto("a")), Some("b"));
        assert_eq!(app.texto("dentro"), None);
    }

    #[test]
    fn lo_roto_no_rompe() {
        for malo in [
            "",
            "{",
            "}}}}",
            "\"sin cerrar",
            "\"a\" {",
            "\"a\" \"b\\",
            "[",
            "/",
            "{{{{}}}}} \"a\" \"b\"",
        ] {
            leer(malo);
        }
        assert_eq!(
            leer("\"a\" { \"b\" \"c\" ")
                .de("a")
                .and_then(|a| a.texto("b")),
            Some("c")
        );
        // Un millón de llaves no agota la pila.
        leer(&"a {".repeat(1_000_000));
        for semilla in 0..300 {
            leer(&String::from_utf8_lossy(&crate::apoyo::basura(
                semilla, 400,
            )));
        }
    }
}
