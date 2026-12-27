//! Limpieza de lo que escriben otras personas, y comparar nombres de juegos.
use comun::api::Idioma;

pub(crate) const NOMBRE: usize = 24;
pub(crate) const NOMBRE_JUEGO: usize = 60;
pub(crate) const DICHO: usize = 200;

/// Controles, marcas de dirección y caracteres que ocupan un lugar sin verse. Se quedan los que unen emojis.
fn invisible(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Presentable y con tope. Vacío si no queda nada que se vea.
pub(crate) fn limpiar(texto: &str, tope: usize) -> String {
    let corto: String = texto
        .chars()
        .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
        .filter(|c| !invisible(*c))
        .skip_while(|c| c.is_whitespace())
        .take(tope)
        .collect();
    let se_ve = |c: char| {
        !c.is_whitespace() && !matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}')
    };
    if corto.chars().any(se_ve) {
        corto.trim_end().into()
    } else {
        String::new()
    }
}

/// Solo letras y cifras, en minúsculas y sin los acentos comunes: «Cometa™: Deluxe» y «cometa deluxe» quedan iguales.
pub(crate) fn esencia(nombre: &str) -> String {
    nombre
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// El mismo juego con adornos distintos («… Definitive Edition»), pero no la segunda parte.
pub(crate) fn se_parecen(a: &str, b: &str) -> bool {
    let (a, b) = (esencia(a), esencia(b));
    let (corto, largo) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if corto.is_empty() {
        return false;
    }
    let Some(resto) = largo.strip_prefix(&corto) else {
        return false;
    };
    let adorno = [
        "edition",
        "deluxe",
        "remastered",
        "goty",
        "gameoftheyear",
        "definitive",
        "multiplayer",
        "singleplayer",
    ];
    resto.is_empty() || (corto.chars().count() >= 4 && adorno.iter().any(|x| resto.starts_with(x)))
}

/// `Auto` es el idioma del sistema: español si lo es, y si no, inglés.
pub(crate) fn idioma(ajuste: Idioma) -> Idioma {
    match ajuste {
        Idioma::Auto if sistema_en_espanol() => Idioma::Es,
        Idioma::Auto => Idioma::En,
        fijo => fijo,
    }
}

#[cfg(windows)]
fn sistema_en_espanol() -> bool {
    // SAFETY: no recibe nada y no falla. Los 10 bits bajos son el idioma, sin el país.
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == 0x0a }
}
#[cfg(not(windows))]
fn sistema_en_espanol() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|v| !v.is_empty()))
        .is_some_and(|v| v.starts_with("es"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_presentables() {
        assert_eq!(limpiar("  Ana\u{202e}\u{200b}\n", NOMBRE), "Ana");
        assert_eq!(limpiar("👨‍👩‍👧 fiesta", NOMBRE), "👨‍👩‍👧 fiesta");
        assert_eq!(limpiar(&"é".repeat(90), NOMBRE).chars().count(), 24);
        assert_eq!(limpiar("a\u{0}\u{1b}[31mb", NOMBRE), "a[31mb");
        for nada in ["", " \u{200d}\u{fe0f} ", "\u{3164}\u{2800}", "\u{e0041}"] {
            assert_eq!(limpiar(nada, NOMBRE), "", "{nada:?}");
        }
    }

    #[test]
    fn el_mismo_juego() {
        for (a, b) in [
            ("Cometa™", "cometa"),
            (
                "Reinos de Arena II: Definitive Edition",
                "Reinos de Arena II",
            ),
            (
                "Frente Polar® 4 - Última Guardia",
                "Frente Polar 4: Última Guardia",
            ),
        ] {
            assert!(se_parecen(a, b) && se_parecen(b, a), "{a} / {b}");
        }
        for (a, b) in [
            ("Umbral", "Umbral 2"),
            ("Los 4 de Abajo", "Los 4 de Abajo 2"),
            ("", "Cometa"),
            ("™", "®"),
            ("Go", "Go Edition"),
        ] {
            assert!(!se_parecen(a, b), "{a} / {b}");
        }
    }
}
