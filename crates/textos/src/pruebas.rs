//! Las frases se comparan contra las tablas de `docs/interfaz.md`: si cambia el documento o el código, se nota aquí.
use crate::{Frases, Lengua, lengua_del_sistema, para, sistema};
use comun::api::{Codigo, Idioma, PasoEnviada, Problema};

const DOC: &str = include_str!("../../../docs/interfaz.md");

/// Huecos que son números: se llenan con uno que no aparece en ningún texto.
const NUMEROS: [(&str, u32); 4] = [("n", 9001), ("a", 9002), ("b", 9003), ("ms", 9004)];

pub(crate) trait Muestra {
    fn muestra(hueco: &str) -> Self;
}
impl Muestra for &str {
    fn muestra(hueco: &str) -> Self {
        Box::leak(format!("«{hueco}»").into_boxed_str())
    }
}
impl Muestra for u32 {
    fn muestra(hueco: &str) -> Self {
        NUMEROS
            .iter()
            .find(|(h, _)| *h == hueco)
            .map(|(_, n)| *n)
            .expect("hueco numérico sin valor de muestra")
    }
}
impl Muestra for u64 {
    fn muestra(hueco: &str) -> Self {
        u32::muestra(hueco).into()
    }
}

/// Devuelve los valores de muestra a su forma de hueco, `{nombre}`, para comparar con el documento.
fn con_huecos(frase: &str) -> String {
    let mut s = frase.replace('«', "{").replace('»', "}");
    for (hueco, n) in NUMEROS {
        s = s.replace(&n.to_string(), &format!("{{{hueco}}}"));
    }
    s
}

/// Las filas de la tabla que hay entre dos marcas, sin cabecera ni raya.
fn filas(desde: &str, hasta: &str) -> Vec<[&'static str; 3]> {
    let trozo = DOC
        .split_once(desde)
        .unwrap()
        .1
        .split_once(hasta)
        .unwrap()
        .0;
    trozo
        .lines()
        .filter(|l| l.starts_with('|') && !l.starts_with("|---"))
        .skip(1)
        .map(|l| {
            let celdas: Vec<&str> = l.trim_matches('|').split('|').map(str::trim).collect();
            <[&str; 3]>::try_from(celdas).unwrap()
        })
        .collect()
}

/// Las frases sueltas de una celda. Lo que va en negritas es un título aparte.
fn frases_de(celda: &str) -> Vec<&str> {
    celda
        .split(" · ")
        .flat_map(
            |f| match f.strip_prefix("**").and_then(|r| r.split_once("**")) {
                Some((titulo, resto)) => vec![titulo, resto.trim()],
                None => vec![f],
            },
        )
        .collect()
}

fn textos_del_documento(columna: usize) -> Vec<&'static str> {
    filas("## Textos", "Problemas, por código:")
        .iter()
        .flat_map(|f| frases_de(f[columna]))
        .collect()
}

fn idiomas() -> [(&'static Frases, usize); 2] {
    [(para(Idioma::Es), 1), (para(Idioma::En), 2)]
}

#[test]
fn estan_todas_las_del_documento() {
    for (t, columna) in idiomas() {
        let tengo: Vec<String> = t.todas().iter().map(|(_, f)| con_huecos(f)).collect();
        let pedidas = textos_del_documento(columna);
        assert!(
            pedidas.len() >= 130,
            "solo se leyeron {} frases: ¿cambió la forma de la tabla?",
            pedidas.len()
        );
        for frase in pedidas {
            assert!(
                tengo.iter().any(|f| f == frase),
                "{:?}: falta o está distinta «{frase}»",
                t.lengua
            );
        }
    }
}

#[test]
fn no_hay_frases_inventadas() {
    for (t, columna) in idiomas() {
        let pedidas = textos_del_documento(columna);
        for (nombre, frase) in t.todas() {
            let frase = con_huecos(&frase);
            assert!(
                pedidas.contains(&frase.as_str()),
                "{:?}: {nombre} dice «{frase}», que no está en el documento",
                t.lengua
            );
        }
    }
}

/// Lo que se le deja hacer con ese permiso se dice completo, antes de pedirlo.
#[test]
fn el_permiso_dice_la_tarjeta_el_firewall_y_que_se_van() {
    let dice = [
        ["tarjeta de red", "firewall", "se van al salir"],
        ["network adapter", "firewall", "go away when you leave"],
    ];
    for ((t, _), dice) in idiomas().into_iter().zip(dice) {
        for texto in [t.permiso_windows_texto, t.permiso_linux_texto] {
            for d in dice {
                assert!(texto.contains(d), "{texto}: falta {d}");
            }
        }
    }
}

#[test]
fn ninguna_queda_vacia_ni_con_huecos() {
    for (t, _) in idiomas() {
        for (nombre, frase) in t.todas() {
            assert!(
                !frase.trim().is_empty(),
                "{:?}: {nombre} está vacía",
                t.lengua
            );
            assert!(
                !frase.contains(['{', '}']),
                "{:?}: {nombre} tiene un hueco sin llenar: {frase}",
                t.lengua
            );
            assert!(
                !frase.contains('!') && !frase.contains('¡'),
                "{:?}: {nombre} grita: {frase}",
                t.lengua
            );
        }
    }
}

/// Lo que se ve dice «faro», siempre: con dos palabras para lo mismo nadie junta las dos cosas. Y «Ocultar mi IP» anunciaba el beneficio
/// sin el costo.
#[test]
fn la_gente_lee_faro_y_nunca_puente() {
    for (t, _) in idiomas() {
        let frases = t.todas().into_iter().map(|(_, f)| f);
        let problemas = CODIGOS.map(|c| t.problema(&Problema::nuevo(c)));
        frases
            .chain(problemas)
            .for_each(|f| dice_faro("la app", &f));
    }
    for (donde, texto) in [
        ("README.md", include_str!("../../../README.md")),
        ("README.en.md", include_str!("../../../README.en.md")),
        ("SECURITY.md", include_str!("../../../SECURITY.md")),
        (
            "LEEME.txt",
            include_str!("../../../paquete/linux/LEEME.txt"),
        ),
        ("privacidad.md", include_str!("../../../docs/privacidad.md")),
        ("es.js", include_str!("../../../pagina/src/textos/es.js")),
        ("en.js", include_str!("../../../pagina/src/textos/en.js")),
    ] {
        // La guía conserva el nombre de su archivo.
        let texto = texto.replace("puente-propio.md", "");
        texto.lines().for_each(|l| dice_faro(donde, l));
    }
}

#[track_caller]
fn dice_faro(donde: &str, texto: &str) {
    let texto = texto.to_lowercase();
    for mala in ["ocultar mi ip", "hide my ip", "puente", "relay"] {
        assert!(!texto.contains(mala), "{donde} dice «{mala}»: {texto}");
    }
}

/// En los títulos se nota: el inglés lleva su apóstrofo y sus comillas, no los de la máquina de escribir.
#[test]
fn el_ingles_lleva_su_apostrofo_y_sus_comillas() {
    let t = para(Idioma::En);
    let frases = t.todas().into_iter().map(|(_, f)| f);
    let problemas = CODIGOS.map(|c| t.problema(&Problema::nuevo(c)));
    for frase in frases.chain(problemas) {
        assert!(!frase.contains(['\'', '"']), "{frase}");
    }
}

#[test]
fn los_huecos_reciben_el_valor_en_su_sitio() {
    let es = para(Idioma::Es);
    let en = para(Idioma::En);
    assert_eq!(es.listos(2, 3), "2 de 3 listos");
    assert_eq!(en.listos(2, 3), "2 of 3 ready");
    assert_eq!(es.a_traves("Diego", 40), "A través de Diego, 40 ms");
    assert_eq!(
        en.hecha_por("Bruno", "1.0.0"),
        "Made by Bruno, version 1.0.0"
    );
    // Un nombre con llaves se enseña tal cual: no se vuelve a interpretar.
    assert_eq!(es.abrir_juego("{juego} {0}"), "Abrir {juego} {0}");
}

const CODIGOS: [Codigo; 35] = [
    Codigo::SinInternet,
    Codigo::NumeroMalEscrito,
    Codigo::EnlaceNoSirve,
    Codigo::EresTu,
    Codigo::YaSonAmigos,
    Codigo::AmigoDormido,
    Codigo::SalaCerrada,
    Codigo::SalaLlena,
    Codigo::NoTeDejaronPasar,
    Codigo::EsperaUnPoco,
    Codigo::TeSacaron,
    Codigo::VersionDistinta,
    Codigo::PermisoNegado,
    Codigo::RestosSeQuedan,
    Codigo::TarjetaFallo,
    Codigo::RedChoca,
    Codigo::NoHayCamino,
    Codigo::NombreVacio,
    Codigo::FotoNoSirve,
    Codigo::JuegoNoEsta,
    Codigo::JuegoNoAbrio,
    Codigo::JuegoSinPermiso,
    Codigo::YaAlojan,
    Codigo::JuegoTarda,
    Codigo::ArchivoNoSirve,
    Codigo::NoEmpezo,
    Codigo::CerroLaPartida,
    Codigo::SeCortoLaPartida,
    Codigo::OtroJuego,
    Codigo::CapsulaNoSirve,
    Codigo::CapsulaPesada,
    Codigo::CapsulaFallo,
    Codigo::PuenteNoSirve,
    Codigo::NoSeGuarda,
    Codigo::Interno,
];

#[test]
fn los_problemas_dicen_lo_del_documento() {
    let filas = filas("Problemas, por código:", "## Movimiento");
    assert_eq!(filas.len(), CODIGOS.len());
    for [nombre, es, en] in filas {
        let codigo = CODIGOS
            .into_iter()
            .find(|c| format!("{c:?}") == nombre)
            .unwrap_or_else(|| panic!("código desconocido: {nombre}"));
        let p = Problema::con(codigo, "{dato}");
        assert_eq!(para(Idioma::Es).problema(&p), es, "{nombre}");
        assert_eq!(para(Idioma::En).problema(&p), en, "{nombre}");
    }
}

#[test]
fn los_problemas_sin_dato_se_leen_completos() {
    for (t, _) in idiomas() {
        for codigo in CODIGOS {
            for p in [Problema::nuevo(codigo), Problema::con(codigo, "   ")] {
                let frase = t.problema(&p);
                assert!(
                    !frase.contains(['{', '}']) && !frase.contains("  "),
                    "{codigo:?}: «{frase}»"
                );
                assert!(
                    frase.starts_with(char::is_uppercase) && frase.ends_with('.'),
                    "{codigo:?}: «{frase}»"
                );
                assert!(!frase.contains(" ."), "{codigo:?}: «{frase}»");
            }
        }
    }
}

#[test]
fn el_detalle_tecnico_no_llega_a_la_pantalla() {
    let p = Problema::con(Codigo::Interno, "hilo caído en motor/sala.rs");
    assert!(!para(Idioma::Es).problema(&p).contains("motor"));
}

#[test]
fn cada_paso_de_una_solicitud_tiene_su_frase() {
    let t = para(Idioma::Es);
    let pasos = [
        PasoEnviada::Buscando,
        PasoEnviada::NoEncontrada,
        PasoEnviada::Esperando,
        PasoEnviada::Entregada,
    ]
    .map(|p| t.paso_enviada(p));
    assert_eq!(
        pasos,
        [
            "Buscando de quién es…",
            "Nadie ha usado ese número hace poco. Pídele que abra Burbuja.",
            "Se lo diremos cuando abra Burbuja.",
            "Ya lo tiene en su pantalla."
        ]
    );
}

#[test]
fn idioma_del_sistema() {
    assert_eq!(para(Idioma::Auto).lengua, lengua_del_sistema());
    // 0x040a España, 0x080a México, 0x2c0a Argentina; 0x0409 inglés de EE. UU., 0x0416 portugués, 0x0425 estonio.
    for id in [0x040a, 0x080a, 0x2c0a, 0x540a] {
        assert_eq!(sistema::de_windows(id), Lengua::Es, "{id:#06x}");
    }
    for id in [0x0409, 0x0416, 0x0425, 0x0c0c, 0] {
        assert_eq!(sistema::de_windows(id), Lengua::En, "{id:#06x}");
    }
    for l in ["es", "es_MX.UTF-8", "es_ES@euro", "ES_AR", "es-419"] {
        assert_eq!(sistema::de_locale(l), Lengua::Es, "{l}");
    }
    for l in [
        "",
        "C",
        "POSIX",
        "en_US.UTF-8",
        "est_EE",
        "eu_ES",
        "ñ",
        "_es",
    ] {
        assert_eq!(sistema::de_locale(l), Lengua::En, "{l}");
    }
}

/// Lo que se copia para mandarlo por mensaje, letra por letra, y que al pegarlo completo se entienda.
#[test]
fn el_mensaje_que_se_copia_se_lee_al_pegarlo() {
    use comun::{Id, enlace, enlace::Enlace};
    let (de, pase) = (Id([9; 32]), [7; 16]);
    let casos = [
        (
            Idioma::Es,
            "Entra a mi burbuja para jugar: ",
            "Agrégame en Burbuja: ",
        ),
        (
            Idioma::En,
            "Join my bubble to play: ",
            "Add me on Burbuja: ",
        ),
    ];
    for (idioma, ven, agregame) in casos {
        let t = para(idioma);
        let sala = enlace::de_burbuja(&de, &pase, "Ana", &Default::default(), idioma);
        let amistad = enlace::de_amistad(&de, "Ana", &Default::default(), idioma);
        let (m_sala, m_amistad) = (t.ven_a_mi_burbuja(&sala), t.agregame(&amistad));
        assert_eq!(m_sala, format!("{ven}{sala}"));
        assert_eq!(m_amistad, format!("{agregame}{amistad}"));
        for (mensaje, dice) in [
            (m_sala, Enlace::Burbuja { de, pase }),
            (m_amistad, Enlace::Amistad(de)),
        ] {
            for pegado in [
                mensaje.clone(),
                mensaje.replace(": ", ":\n"),
                format!("\r\n{mensaje}\r\n\r\n"),
                format!("[26/12/26, 18:40] Ana: {mensaje}"),
                format!(
                    "[26/12/26, 18:39] Ana: ¿Jugamos?\n[26/12/26, 18:40] Ana: {mensaje}\n[26/12/26, 18:41] Beto: Voy"
                ),
            ] {
                assert_eq!(Enlace::leer(&pegado), Ok(dice.clone()), "{pegado}");
            }
        }
    }
}
