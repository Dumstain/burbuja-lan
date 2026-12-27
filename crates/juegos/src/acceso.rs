//! Leer accesos directos: `.lnk` y `.url` de Windows y `.desktop` de Linux. Solo se leen; nada se ejecuta aquí.
use crate::{
    leer_acotado,
    recursos::{u16_en, u32_en},
};
use std::path::{Path, PathBuf};

const TOPE: u64 = 1 << 20;

/// Lo que dice un `.lnk`.
#[derive(Debug, Default, PartialEq)]
pub struct Lnk {
    /// Posibles destinos, del más fiable al menos.
    pub destinos: Vec<String>,
    /// Destino contado desde la carpeta del acceso directo.
    pub relativo: Option<String>,
    pub trabajo: Option<String>,
    pub argumentos: String,
    pub icono: Option<String>,
}

/// Texto terminado en cero, de 8 o de 16 bits.
fn texto_en(datos: &[u8], desde: usize, ancho: bool) -> Option<String> {
    let resto = datos.get(desde..)?;
    Some(if ancho {
        let letras: Vec<u16> = resto
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_le_bytes(*p))
            .take_while(|&c| c != 0)
            .collect();
        String::from_utf16_lossy(&letras)
    } else {
        ansi(&resto[..resto.iter().position(|&b| b == 0).unwrap_or(resto.len())])
    })
}

/// La página de códigos de la PC no se conoce: si no es UTF-8 se lee como Latin-1.
fn ansi(datos: &[u8]) -> String {
    String::from_utf8(datos.to_vec())
        .unwrap_or_else(|_| datos.iter().map(|&b| char::from(b)).collect())
}

/// Formato MS-SHLLINK. `None` si no es un acceso directo o está cortado.
pub fn lnk(datos: &[u8]) -> Option<Lnk> {
    const CLASE: [u8; 16] = [1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];
    if u32_en(datos, 0)? != 0x4c || datos.get(4..20)? != CLASE {
        return None;
    }
    let marcas = u32_en(datos, 20)?;
    let mut en = 0x4c;
    let mut leido = Lnk::default();
    // Lista de identificadores del Explorador: se salta.
    if marcas & 0x01 != 0 {
        en += 2 + usize::from(u16_en(datos, en)?);
    }
    if marcas & 0x02 != 0 {
        let largo = u32_en(datos, en)? as usize;
        let info = datos.get(en..en.checked_add(largo)?)?;
        // Bit 0: hay una ruta local (la otra posibilidad es una de red, que no se sigue).
        if u32_en(info, 8)? & 1 != 0 {
            let completo = u32_en(info, 4)? >= 0x24;
            let ruta = |normal: usize, ancho: usize| -> Option<String> {
                if completo {
                    texto_en(info, u32_en(info, ancho)? as usize, true)
                } else {
                    texto_en(info, u32_en(info, normal)? as usize, false)
                }
            };
            let destino = ruta(16, 28)? + &ruta(24, 32).unwrap_or_default();
            leido.destinos.push(destino);
        }
        en += largo;
    }
    let ancho = marcas & 0x80 != 0;
    let mut textos: [String; 5] = Default::default();
    for (i, texto) in textos.iter_mut().enumerate() {
        // Nombre, ruta relativa, carpeta de trabajo, argumentos e icono, cada uno si su marca está.
        if marcas & (0x04 << i) != 0 {
            let letras = usize::from(u16_en(datos, en)?);
            let largo = if ancho { letras * 2 } else { letras };
            let trozo = datos.get(en + 2..en + 2 + largo)?;
            *texto = if ancho {
                texto_en(trozo, 0, true)?
            } else {
                ansi(trozo)
            };
            en += 2 + largo;
        }
    }
    let [_, relativo, trabajo, argumentos, icono] = textos;
    let si_hay = |t: String| Some(t).filter(|t| !t.is_empty());
    (leido.relativo, leido.trabajo, leido.argumentos, leido.icono) =
        (si_hay(relativo), si_hay(trabajo), argumentos, si_hay(icono));
    // Bloques extra: el de variables de entorno guarda el destino como «%ProgramFiles%\…».
    while let (Some(largo), Some(firma)) = (u32_en(datos, en), u32_en(datos, en + 4)) {
        let largo = largo as usize;
        let Some(bloque) = datos
            .get(en..en.saturating_add(largo))
            .filter(|_| largo >= 8)
        else {
            break;
        };
        if firma == 0xa000_0001 && largo >= 0x314 {
            let ancho = texto_en(bloque, 268, true).filter(|t| !t.is_empty());
            leido.destinos.extend(
                ancho
                    .or_else(|| texto_en(bloque, 8, false))
                    .map(|t| expandir(&t, |v| std::env::var(v).ok())),
            );
        }
        en += largo;
    }
    Some(leido)
}

/// Cambia cada `%NOMBRE%` por su valor; lo que no se conozca se queda como está.
fn expandir(texto: &str, valor: impl Fn(&str) -> Option<String>) -> String {
    let mut salida = String::new();
    let mut resto = texto;
    while let Some((antes, despues)) = resto.split_once('%') {
        salida.push_str(antes);
        match despues
            .split_once('%')
            .and_then(|(nombre, sigue)| Some((valor(nombre)?, sigue)))
        {
            Some((v, sigue)) => {
                salida.push_str(&v);
                resto = sigue;
            }
            None => {
                salida.push('%');
                resto = despues;
            }
        }
    }
    salida + resto
}

/// Los `clave=valor` de una sección de un archivo tipo INI.
fn seccion(texto: &str, nombre: &str) -> impl Iterator<Item = (String, String)> {
    let mut dentro = false;
    texto.lines().filter_map(move |linea| {
        let linea = linea.trim();
        if let Some(titulo) = linea.strip_prefix('[') {
            dentro = titulo
                .strip_suffix(']')
                .is_some_and(|t| t.eq_ignore_ascii_case(nombre));
            return None;
        }
        let (clave, valor) = linea.split_once('=').filter(|_| dentro)?;
        Some((clave.trim().to_string(), valor.trim().to_string()))
    })
}

/// Texto UTF-8 o, si empieza con su marca, UTF-16.
fn archivo_de_texto(ruta: &Path) -> Option<String> {
    let datos = leer_acotado(ruta, TOPE)?;
    Some(match datos.strip_prefix(&[0xff, 0xfe]) {
        Some(ancho) => texto_en(ancho, 0, true)?,
        None => ansi(&datos).trim_start_matches('\u{feff}').to_string(),
    })
}

/// El enlace de un `.url` y el icono que nombra.
pub fn url(ruta: &Path) -> Option<(String, Option<PathBuf>)> {
    let (mut enlace, mut icono) = (None, None);
    for (clave, valor) in seccion(&archivo_de_texto(ruta)?, "InternetShortcut") {
        if clave.eq_ignore_ascii_case("URL") {
            enlace = Some(valor);
        } else if clave.eq_ignore_ascii_case("IconFile") {
            icono = Some(PathBuf::from(valor));
        }
    }
    Some((enlace?, icono))
}

#[derive(Debug, Default)]
pub struct Desktop {
    pub nombre: Option<String>,
    pub orden: Option<String>,
    pub icono: Option<String>,
    pub trabajo: Option<String>,
}

pub fn desktop(ruta: &Path) -> Option<Desktop> {
    let mut d = Desktop::default();
    for (clave, valor) in seccion(&archivo_de_texto(ruta)?, "Desktop Entry") {
        let campo = match clave.as_str() {
            "Name" => &mut d.nombre,
            "Exec" => &mut d.orden,
            "Icon" => &mut d.icono,
            "Path" => &mut d.trabajo,
            _ => continue,
        };
        *campo = Some(valor).filter(|v| !v.is_empty());
    }
    Some(d)
}

/// Parte una línea de órdenes de `.desktop` en palabras: comillas dobles y `\` dentro de ellas. Los códigos `%f`, `%u`…
/// (archivos que se abrirían con el programa) desaparecen.
pub fn partir(linea: &str) -> Vec<String> {
    let mut palabras = Vec::new();
    let mut palabra: Option<String> = None;
    let mut entre_comillas = false;
    let mut letras = linea.chars();
    while let Some(c) = letras.next() {
        match c {
            '"' => {
                entre_comillas = !entre_comillas;
                palabra.get_or_insert_default();
            }
            '\\' if entre_comillas => palabra.get_or_insert_default().extend(letras.next()),
            // `%%` es un signo de porcentaje; cualquier otra letra detrás es un código y se va entero.
            '%' => {
                if letras.next() == Some('%') {
                    palabra.get_or_insert_default().push('%');
                }
            }
            c if c.is_whitespace() && !entre_comillas => palabras.extend(palabra.take()),
            c => palabra.get_or_insert_default().push(c),
        }
    }
    palabras.extend(palabra);
    palabras
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::{self, Carpeta};

    #[test]
    fn lee_un_lnk_completo() {
        let d = apoyo::lnk(
            r"C:\Juegos\Ñu\juego.exe",
            "-consola \"mi mapa\"",
            r"C:\Juegos\Ñu",
        );
        let leido = lnk(&d).unwrap();
        assert_eq!(leido.destinos, [r"C:\Juegos\Ñu\juego.exe"]);
        assert_eq!(leido.argumentos, "-consola \"mi mapa\"");
        assert_eq!(leido.trabajo.as_deref(), Some(r"C:\Juegos\Ñu"));
        assert_eq!(leido.relativo.as_deref(), Some(r".\juego.exe"));
        assert_eq!(leido.icono, None);
    }

    #[test]
    fn un_lnk_cortado_o_falso_no_rompe() {
        let d = apoyo::lnk(r"C:\a.exe", "x", r"C:\");
        for corte in 0..d.len() {
            lnk(&d[..corte]);
        }
        for i in 0..d.len() {
            let mut malo = d.clone();
            let fin = (i + 4).min(malo.len());
            malo[i..fin].fill(0xff);
            lnk(&malo);
        }
        for semilla in 0..200 {
            let mut malo = d[..24].to_vec();
            malo[20..24].copy_from_slice(&[0xff; 4]);
            malo.extend(apoyo::basura(semilla, 900));
            lnk(&malo);
        }
        assert_eq!(lnk(b"MZ no es un acceso"), None);
    }

    #[test]
    fn expande_variables() {
        let valor = |n: &str| (n == "A").then(|| "uno".to_string());
        assert_eq!(expandir(r"%A%\x\%B%\100%", valor), r"uno\x\%B%\100%");
        assert_eq!(expandir("%%A%", valor), "%uno");
    }

    #[test]
    fn lee_url_y_desktop() {
        let c = Carpeta::nueva("accesos");
        let texto = "[Otra]\nURL=http://mala\n[InternetShortcut]\r\nURL=steam://rungameid/10\r\nIconFile=C:\\i.ico\r\n";
        let esperado = Some((
            "steam://rungameid/10".to_string(),
            Some(PathBuf::from(r"C:\i.ico")),
        ));
        assert_eq!(url(&c.escribir("a.url", texto.as_bytes())), esperado);
        let ancho: Vec<u8> = [0xff, 0xfe]
            .into_iter()
            .chain(texto.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        assert_eq!(url(&c.escribir("b.url", &ancho)), esperado);
        assert_eq!(url(&c.escribir("c.url", &apoyo::basura(3, 300))), None);

        let d = desktop(&c.escribir(
            "a.desktop",
            b"[Desktop Entry]\nName=Mi juego\nName[de]=Spiel\nExec=juego -x %U\n",
        ))
        .unwrap();
        assert_eq!(
            (d.nombre.as_deref(), d.orden.as_deref()),
            (Some("Mi juego"), Some("juego -x %U"))
        );
    }

    #[test]
    fn parte_ordenes() {
        assert_eq!(
            partir("\"/opt/mi juego/bin\"  -a \"b \\\"c\\\"\" %f 100%% \"\""),
            ["/opt/mi juego/bin", "-a", "b \"c\"", "100%", ""]
        );
        assert!(partir("  %u ").is_empty());
        assert_eq!(partir("\"sin cerrar"), ["sin cerrar"]);
    }
}
