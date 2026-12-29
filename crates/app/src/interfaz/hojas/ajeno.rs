//! Lo que escribió otra persona, para leerse sin engaños: ni voltea lo que sigue, ni lo empuja, ni esconde algo que no se ve.
use super::juegos::llano;
use comun::api::Capsula;
use std::path::Path;
use textos::Frases;

/// «tcp/28900» como lo escribiría una persona.
pub fn puerto(p: &str) -> String {
    match p.split_once('/') {
        Some((clase, n)) => format!("{n} ({})", clase.to_uppercase()),
        None => p.to_owned(),
    }
}

/// Una línea en pedazos: lo que va tal cual y, dicho con palabras (`true`), lo que Burbuja llena al abrir el juego.
pub fn pedazos<'a>(linea: &'a str, t: &'static Frases) -> Vec<(bool, &'a str)> {
    let huecos = [
        ("{host_ip}", t.hueco_ip_anfitrion),
        ("{host}", t.hueco_anfitrion),
        ("{my_ip}", t.hueco_mi_ip),
        ("{my_name}", t.hueco_mi_nombre),
        ("{network}", t.hueco_red),
    ];
    let (mut todos, mut falta) = (vec![], linea);
    loop {
        let donde = |(marca, dice)| Some((falta.find(marca)?, marca, dice));
        let Some((i, marca, dice)) = huecos.into_iter().filter_map(donde).min() else {
            break;
        };
        todos.extend([(false, &falta[..i]), (true, dice)]);
        falta = &falta[i + marca.len()..];
    }
    todos.push((false, falta));
    todos.retain(|(_, dice)| !dice.is_empty());
    todos
}

/// El programa de una orden y lo que recibe. Va entre comillas solo si lleva espacios; adentro, una comilla es `\"`.
pub fn partir(orden: &str) -> (&str, &str) {
    let Some(resto) = orden.strip_prefix('"') else {
        return orden.split_once(' ').unwrap_or((orden, ""));
    };
    let mut comillas = resto.match_indices('"').map(|(i, _)| i);
    match comillas.find(|i| !resto[..*i].ends_with('\\')) {
        Some(fin) => (&resto[..fin], resto[fin + 1..].trim_start()),
        None => (orden, ""),
    }
}

/// Algo que se ve en blanco sin ser un espacio, o que no se ve: un salto de renglón, un control, lo que voltea o esconde lo que sigue.
fn raro(c: char) -> bool {
    (c.is_whitespace() && c != ' ')
        || c.is_control()
        || matches!(c, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180e}'
            | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{2800}'
            | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}
/// Una orden se lee letra por letra: lo que no se vería sale como algo que no va ahí. También lo que en un nombre sí va, porque
/// junta dos letras o cambia un dibujo.
pub fn a_la_vista(orden: &str) -> String {
    let junta = |c| matches!(c, '\u{180b}'..='\u{180f}' | '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{1d173}'..='\u{1d17a}');
    orden.replace(|c| raro(c) || junta(c), "\u{fffd}")
}
/// Un texto de otra persona, de corrido: sin renglones ni huecos con que empujar lo que sigue.
pub fn seguido(texto: &str) -> String {
    let palabras = texto
        .split(|c| c == ' ' || raro(c))
        .filter(|p| !p.is_empty());
    palabras.collect::<Vec<_>>().join(" ")
}
/// El nombre de una cápsula. A una que no se deja ver ninguna letra se le dice por su identificador.
pub fn como_se_llama(c: &Capsula) -> String {
    Some(seguido(&c.nombre))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| c.id.clone())
}
/// Quién dice haberla hecha, y si hay que fijarse. Lo de `autor` lo escribe cualquiera: que venga con Burbuja solo lo dice el motor.
pub fn quien_la_hizo(t: &Frases, c: &Capsula) -> (String, bool) {
    let (autor, v) = (seguido(&c.autor), &c.version);
    let (dice, atencion) = if c.incluida {
        (t.viene_con(v), false)
    } else if autor.is_empty() {
        (t.sin_autor(v), false)
    } else if firma_como_nosotros(&autor) {
        (t.firma_ajena(&autor, v), true)
    } else {
        (t.hecha_por(&autor, v), se_disfraza(&autor))
    };
    // El número va al final, y no se queda solo en el renglón de abajo.
    let junto = dice.rsplit_once(' ');
    let junto = junto.map(|(dice, n)| format!("{dice}\u{a0}{n}"));
    (junto.unwrap_or(dice), atencion)
}
/// «Burbuja» en cualquier parte de la firma, así lleve acentos, espacios o letras que se ven igual.
fn firma_como_nosotros(autor: &str) -> bool {
    // La que toca, si el abecedario se repite cada tantas.
    let letra = |c, desde, cada| (b'a' + ((c as u32 - desde as u32) % cada) as u8) as char;
    let igual = |c| match c {
        'в' | 'ь' | 'β' | 'ʙ' | 'ƀ' | 'ɓ' | 'ḃ' | '8' | '6' => 'b',
        'υ' | 'ս' | 'ᴜ' => 'u',
        'г' | 'ʀ' => 'r',
        'ј' | 'ϳ' | 'ȷ' | 'ᴊ' => 'j',
        'а' | 'α' | 'ɑ' | 'ᴀ' => 'a',
        // Las anchas, que se escriben con un teclado japonés.
        'ａ'..='ｚ' => letra(c, 'ａ', 26),
        // Las que son un dibujo: ⓑ, 𝐁 y 🄱.
        'ⓐ'..='ⓩ' => letra(c, 'ⓐ', 26),
        '\u{1d400}'..='\u{1d6a3}' => letra(c, '\u{1d400}', 26),
        '\u{1f110}'..='\u{1f189}' => letra(c, '\u{1f110}', 32),
        c => c,
    };
    let letras = llano(autor);
    let letras = letras.chars().map(igual).filter(|c| c.is_alphanumeric());
    letras.collect::<String>().contains("burbuja")
}
/// Lleva letras que son un dibujo, o una palabra que mezcla alfabetos con letras que se confunden: quiere parecer otra.
fn se_disfraza(autor: &str) -> bool {
    // Latino, griego, cirílico, armenio y cheroqui.
    let alfabetos = [
        'A'..='\u{2af}',
        '\u{370}'..='\u{3ff}',
        '\u{400}'..='\u{52f}',
        '\u{530}'..='\u{58f}',
        '\u{13a0}'..='\u{13ff}',
    ];
    let mezcla = |palabra: &str| {
        let suyos = (alfabetos.iter()).filter(|a| palabra.contains(|c| a.contains(&c)));
        suyos.count() > 1
    };
    let dibujo = |c| matches!(c, '\u{24b6}'..='\u{24e9}' | '\u{1d400}'..='\u{1d7ff}' | '\u{1f110}'..='\u{1f189}');
    autor.contains(dibujo) || autor.split(|c: char| !c.is_alphabetic()).any(mezcla)
}
/// Cómo se llama un archivo. Uno larguísimo se corta en medio: en qué termina siempre se lee.
pub fn nombre_de_archivo(ruta: &Path) -> String {
    let nombre = seguido(&ruta.file_name().unwrap_or_default().to_string_lossy());
    let letras: Vec<char> = nombre.chars().collect();
    match letras.len() {
        ..=60 => nombre,
        n => letras[..36]
            .iter()
            .chain(['…'].iter())
            .chain(&letras[n - 23..])
            .collect(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::api::Idioma;

    #[test]
    fn los_puertos_se_leen() {
        assert_eq!(puerto("tcp/28900"), "28900 (TCP)");
        assert_eq!(puerto("udp/27000-27010"), "27000-27010 (UDP)");
        assert_eq!(puerto("raro"), "raro");
    }

    #[test]
    fn los_huecos_se_dicen_con_palabras_y_lo_demas_queda_igual() {
        let t = textos::para(Idioma::Es);
        let dice = |linea| -> String {
            let pedazos = pedazos(linea, t).into_iter();
            let pone = |(es_hueco, dice)| {
                if es_hueco {
                    format!("[{dice}]")
                } else {
                    String::from(dice)
                }
            };
            pedazos.map(pone).collect()
        };
        for (linea, espera) in [
            (
                "+connect {host_ip}:28900",
                "+connect [IP de quien aloja]:28900",
            ),
            ("{my_ip}{my_name}", "[tu IP][tu nombre]"),
            (
                "--de={host};{host_ip}",
                "--de=[nombre de quien aloja];[IP de quien aloja]",
            ),
            ("--red {network}", "--red [red de tu burbuja]"),
            // Lo que Burbuja no llena se deja como viene.
            (
                "{red} {HOST_IP} {host_ip {{host}}",
                "{red} {HOST_IP} {host_ip {[nombre de quien aloja]}",
            ),
            ("", ""),
        ] {
            assert_eq!(dice(linea), espera);
        }
    }

    #[test]
    fn una_orden_se_parte_en_su_programa_y_lo_que_recibe() {
        for (orden, programa, recibe) in [
            (
                r"D:\polar\servidor.exe --listen 1",
                r"D:\polar\servidor.exe",
                "--listen 1",
            ),
            (
                r#""D:\Mis juegos\s.exe" "a b" c"#,
                r"D:\Mis juegos\s.exe",
                r#""a b" c"#,
            ),
            (
                r#""/a/dice \"hola\" y ya" x"#,
                r#"/a/dice \"hola\" y ya"#,
                "x",
            ),
            ("solo.exe", "solo.exe", ""),
            // La que no se deja partir se enseña de corrido.
            (r#""sin cerrar x"#, r#""sin cerrar x"#, ""),
        ] {
            assert_eq!(partir(orden), (programa, recibe));
        }
    }

    /// El nombre de un archivo lo pone cualquiera: ni voltea lo que sigue, ni esconde en qué termina.
    #[test]
    fn de_un_archivo_siempre_se_lee_en_que_termina() {
        let dice = |nombre: &str| nombre_de_archivo(Path::new(nombre));
        assert_eq!(dice("D/Isla de Cubos.burbuja"), "Isla de Cubos.burbuja");
        assert_eq!(dice("Isla\u{202e}gpj.burbuja"), "Isla gpj.burbuja");
        assert_eq!(dice("Isla\n\n\t  de.burbuja"), "Isla de.burbuja");
        let largo = dice(&format!("foto.jpg{}.burbuja", "\u{3000}".repeat(200)));
        assert_eq!(largo, "foto.jpg .burbuja");
        let largo = dice(&format!("{}.burbuja", "ñ".repeat(240)));
        assert_eq!(largo.chars().count(), 60);
        assert!(largo.starts_with("ñññ") && largo.ends_with("ñ.burbuja"));
    }

    /// La firma la escribe cualquiera: llamarse como nosotros no la hace nuestra.
    #[test]
    fn la_que_firma_como_nosotros_y_no_viene_con_burbuja_se_nota() {
        for suya in [
            "Burbuja",
            "BURBUJA LAN",
            "Equipo de Burbuja",
            "B ú r\u{200b} b ü-j a\u{301}",
            "Вurbuја",
            "Ｂｕｒｂｕｊａ",
            "𝐁𝐮𝐫𝐛𝐮𝐣𝐚",
            "𝔅𝔲𝔯𝔟𝔲𝔧𝔞",
            "Ⓑⓤⓡⓑⓤⓙⓐ",
            "🄑🄤🄡🄑🄤🄙🄐 🄱🅄🅁🄱🅄🄹🄰",
            "🅑🅤🅡🅑🅤🅙🅐",
            "🅱🆄🆁🅱🆄🅹🅰",
            "ʙᴜʀʙᴜᴊᴀ",
            "Bᴜrbᴜja",
            "Burbuȷa",
            "Bսrbսja",
            "Ƀurbuja",
            "Ḃurbuja",
            "Ɓurbuja",
            "8urbuja",
            "Bur6uja",
        ] {
            assert!(firma_como_nosotros(&seguido(suya)), "{suya}");
        }
        for otra in ["Ana", "Burbujita", "Лео", "砂漠", "𝐀𝐧𝐚 88", ""] {
            assert!(!firma_como_nosotros(otra), "{otra}");
        }
    }

    /// La que se escribe con letras de dos alfabetos, o dibujadas, quiere parecer otra: se dice en color de atención.
    #[test]
    fn la_que_se_disfraza_se_nota() {
        for rara in ["Αna", "Equipo Маrio", "Mаrio", "𝐀𝐧𝐚", "Ⓐna", "🅰na", "Ꮇario"]
        {
            assert!(se_disfraza(rara), "{rara}");
        }
        for otra in [
            "Ana",
            "Ñandú López",
            "Nguyễn Əli",
            "Лео y Ana",
            "DJ_Лео",
            "Kenji太郎",
            "ゲームTeam",
            "砂漠",
            "Αθηνά 88",
            "",
        ] {
            assert!(!se_disfraza(otra), "{otra}");
        }
    }

    #[test]
    fn lo_que_no_se_veria_se_nota_en_una_orden() {
        assert_eq!(
            a_la_vista("a\u{202e}b\nc\u{2800}d e"),
            "a\u{fffd}b\u{fffd}c\u{fffd}d e"
        );
        assert_eq!(seguido(" a\n\n\u{202e} b\u{200b}c\u{2800}"), "a b c");
        // Las que juntan letras o cambian un dibujo son parte de un nombre, pero no de una orden.
        for junta in [
            '\u{180b}',
            '\u{180f}',
            '\u{200c}',
            '\u{200d}',
            '\u{fe00}',
            '\u{fe0f}',
            '\u{1d173}',
        ] {
            let nombre = format!("a{junta}b");
            assert_eq!(seguido(&nombre), nombre);
            assert_eq!(a_la_vista(&nombre), "a\u{fffd}b");
        }
    }
}
