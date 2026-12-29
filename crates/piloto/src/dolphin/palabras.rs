//! Lo que dice Dolphin en cada idioma. Sale de los archivos de idioma de ese mismo Dolphin: así no hay que cambiarle el idioma
//! a nadie ni cuidar una lista propia que se haga vieja.
use crate::Juego;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

// Lo que se busca en sus ventanas, tal como está en su código.
pub const HERRAMIENTAS: &str = "&Tools";
pub const COMENZAR: &str = "Start &NetPlay...";
/// Los títulos de sus dos ventanas, que hacen falta donde Qt no dice de qué clase es cada una.
pub const PREPARAR: &str = "NetPlay Setup";
pub const SALA: &str = "NetPlay";
pub const CONECTAR: &str = "Connect";
pub const ALOJAR: &str = "Host";
pub const EMPEZAR: &str = "Start";
/// Lo que escribe en el chat cuando ya no hay quien aloje.
pub const PERDIDA: &str = "Lost connection to NetPlay server...";
const BARRA: [&str; 6] = [
    "&File",
    "&Emulation",
    "&Options",
    HERRAMIENTAS,
    "&View",
    "&Help",
];
const JUEGOS: [(&str, Juego); 6] = [
    ("OK", Juego::Bien),
    ("Not found", Juego::Falta),
    ("Wrong region", Juego::OtraRegion),
    ("Wrong revision", Juego::OtraEdicion),
    ("Wrong disc number", Juego::OtroDisco),
    ("Wrong hash", Juego::Distinto),
];

/// Un archivo de idioma pesa medio mega.
const TOPE: u64 = 8 << 20;
/// Nada de lo que se busca ahí llega a esto. Un archivo hecho para molestar podría traer miles de veces lo mismo, y enorme.
const LARGO: usize = 300;

/// Las palabras de un idioma como se ven, sin el «&» que marca la letra de atajo. Vacío, nada se le parece.
#[derive(Clone, Debug, Default)]
pub struct Idioma {
    /// `es`, `pt_BR`… Vacío: sin traducir.
    pub codigo: String,
    dice: HashMap<&'static str, String>,
}

impl Idioma {
    fn sin_traducir() -> Self {
        let sueltas = [COMENZAR, PREPARAR, SALA, CONECTAR, ALOJAR, EMPEZAR, PERDIDA];
        let todas = BARRA.into_iter().chain(sueltas);
        let todas = todas.chain(JUEGOS.map(|(original, _)| original));
        Idioma {
            codigo: String::new(),
            dice: todas.map(|p| (p, limpia(p))).collect(),
        }
    }

    pub fn es(&self, original: &str, visto: &str) -> bool {
        self.dice.get(original).is_some_and(|d| *d == limpia(visto))
    }

    /// Lo que dice la columna «Estado del juego». `None` si no es nada de lo que se conoce.
    pub fn juego(&self, visto: &str) -> Option<Juego> {
        if visto == "?" {
            return Some(Juego::Comparando);
        }
        let conocido = JUEGOS.iter().find(|(original, _)| self.es(original, visto));
        conocido.map(|(_, juego)| *juego)
    }

    /// Pone lo que venga en un archivo `.mo` de gettext. Lo que no traiga se queda sin traducir, como hace Dolphin.
    fn traducir(&mut self, mo: &[u8]) -> Option<()> {
        let numero = |en: usize| {
            let cuatro = mo.get(en..)?.first_chunk()?;
            Some(u32::from_le_bytes(*cuatro) as usize)
        };
        if numero(0)? != 0x9504_12de {
            return None;
        }
        // Dos tablas de «largo, dónde»: la de los originales y la de sus traducciones, en el mismo orden.
        let texto = |tabla: usize, i: usize| {
            let (largo, donde) = (numero(tabla + i * 8)?, numero(tabla + i * 8 + 4)?);
            mo.get(donde..donde + largo)
        };
        let (cuantos, originales, traducidos) = (numero(8)?, numero(12)?, numero(16)?);
        for i in 0..cuantos {
            let original = texto(originales, i)?;
            let mut dice = self.dice.iter_mut();
            if let Some((_, dice)) = dice.find(|(o, _)| o.as_bytes() == original)
                && let Some(traducido) = texto(traducidos, i)
                && (1..LARGO).contains(&traducido.len())
                && let Ok(traducido) = str::from_utf8(traducido)
            {
                *dice = limpia(traducido);
            }
        }
        Some(())
    }
}

fn limpia(texto: &str) -> String {
    texto.replace('&', "").trim().to_string()
}

/// Todos los idiomas que hay en estas carpetas, y al principio lo que dice sin traducir.
pub fn leer(carpetas: &[PathBuf]) -> Vec<Idioma> {
    let mut hay = vec![Idioma::sin_traducir()];
    let dentro = carpetas.iter().filter_map(|c| fs::read_dir(c).ok());
    for ruta in dentro.flatten().flatten().map(|e| e.path()) {
        // En Windows, `es/dolphin-emu.mo`, y hasta la 2606a `es.mo`. En Linux, `es/LC_MESSAGES/dolphin-emu.mo`.
        let formas = ["dolphin-emu.mo", "LC_MESSAGES/dolphin-emu.mo"].map(|f| ruta.join(f));
        let mut formas = formas.iter().chain([&ruta]);
        let mut idioma = Idioma::sin_traducir();
        if let Some(mo) = formas.find_map(|f| leer_mo(f))
            && idioma.traducir(&mo).is_some()
        {
            idioma.codigo = ruta.file_stem().unwrap_or_default().display().to_string();
            hay.push(idioma);
        }
    }
    hay
}

fn leer_mo(ruta: &Path) -> Option<Vec<u8>> {
    if ruta.extension().is_none_or(|e| e != "mo") {
        return None;
    }
    let mut datos = Vec::new();
    let archivo = File::open(ruta).ok()?;
    archivo.take(TOPE).read_to_end(&mut datos).ok()?;
    Some(datos)
}

/// En cuál está, por los menús que se ven en su barra: el que más coincida, y nunca menos de cuatro de los seis.
pub fn reconocer<'a>(idiomas: &'a [Idioma], barra: &[String]) -> Option<&'a Idioma> {
    let tiene = |i: &Idioma, menu: &str| barra.iter().any(|b| i.es(menu, b));
    let van = |i: &Idioma| BARRA.iter().filter(|m| tiene(i, m)).count();
    let posibles = idiomas.iter().filter(|i| tiene(i, HERRAMIENTAS));
    // Si dos empatan, el primero.
    let mejor = posibles.rev().max_by_key(|i| van(i))?;
    (van(mejor) >= 4).then_some(mejor)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apoyo::{Carpeta, basura, mo};
    use std::time::{Duration, Instant};

    const ES: [(&str, &str); 13] = [
        ("&File", "&Archivo"),
        ("&Emulation", "&Emulación"),
        ("&Options", "&Opciones"),
        ("&Tools", "&Herramientas"),
        ("&View", "&Vista"),
        ("&Help", "&Ayuda"),
        ("Start &NetPlay...", "Comenzar &juego en red..."),
        ("NetPlay", "Juego en red"),
        ("Host", "Alojar partida"),
        ("OK", "Aceptar"),
        ("Not found", "No encontrado"),
        (PERDIDA, "Se perdió la conexión..."),
        ("algo que no se usa", "x"),
    ];

    fn barra(idioma: &Idioma) -> Vec<String> {
        BARRA.iter().map(|m| idioma.dice[m].clone()).collect()
    }

    #[test]
    fn lee_los_idiomas_donde_los_ponga_cada_version() {
        let c = Carpeta::nueva("idiomas");
        c.escribir("de.mo", &mo(&[("&Tools", "&Werkzeuge")]));
        c.escribir("es/dolphin-emu.mo", &mo(&ES));
        c.escribir(
            "ja/LC_MESSAGES/dolphin-emu.mo",
            &mo(&[("&Tools", "ツール(&T)")]),
        );
        c.escribir("fr/LC_MESSAGES/otro-programa.mo", &mo(&ES));
        c.escribir("it/dolphin-emu.mo", b"no es un archivo de idioma");
        c.escribir("qt_es.qm", b"x");
        let otra = c.ruta.join("no existe");
        let hay = leer(&[otra, c.ruta.clone()]);
        let mut codigos: Vec<&str> = hay.iter().map(|i| i.codigo.as_str()).collect();
        codigos.sort();
        assert_eq!(codigos, ["", "de", "es", "ja"]);
        let de = |codigo: &str| hay.iter().find(|i| i.codigo == codigo).unwrap();
        assert!(de("es").es(COMENZAR, "Comenzar juego en red..."));
        assert!(de("ja").es(HERRAMIENTAS, "ツール(T)"));
        // Lo que un idioma no traduce, Dolphin lo enseña en inglés.
        assert!(de("es").es(EMPEZAR, "Start"));
        assert_eq!(de("es").juego("No encontrado"), Some(Juego::Falta));
        assert_eq!(de("es").juego("Aceptar"), Some(Juego::Bien));
        assert_eq!(de("es").juego("?"), Some(Juego::Comparando));
        assert_eq!(de("es").juego("OK"), None);
        assert!(de("es").es(PERDIDA, "Se perdió la conexión..."));
    }

    #[test]
    fn reconoce_en_cual_esta() {
        let mut es = Idioma::sin_traducir();
        es.traducir(&mo(&ES)).unwrap();
        es.codigo = "es".into();
        let hay = [Idioma::sin_traducir(), es.clone(), Idioma::sin_traducir()];
        let en = |vistos: &[String]| reconocer(&hay, vistos).map(|i| i.codigo.as_str());
        assert_eq!(en(&barra(&es)), Some("es"));
        assert_eq!(en(&barra(&hay[0])), Some(""));
        assert!(std::ptr::eq(
            reconocer(&hay, &barra(&hay[0])).unwrap(),
            &hay[0]
        ));
        // Un menú de más, o uno que cambió de nombre, no estorba. Que falten tres sí, y sin «Herramientas» no hay nada que hacer.
        let mut vistos = barra(&es);
        vistos.push("Símbolos".into());
        vistos[0] = "Fichero".into();
        assert_eq!(en(&vistos), Some("es"));
        assert_eq!(en(&barra(&es)[2..5]), None);
        vistos[3] = "Utilidades".into();
        assert_eq!(en(&vistos), None);
        assert_eq!(en(&[]), None);
        assert!(!Idioma::default().es(HERRAMIENTAS, ""));
    }

    /// Los de un Dolphin de verdad: `DOLPHIN` es la carpeta donde está.
    #[test]
    #[ignore = "necesita un Dolphin"]
    fn en_ninguno_se_confunde() {
        let carpeta = PathBuf::from(std::env::var_os("DOLPHIN").unwrap());
        let hay = leer(&[carpeta.join("Languages")]);
        assert!(hay.len() > 25, "solo hay {}", hay.len());
        for este in &hay {
            let codigo = &este.codigo;
            // Si a dos se les ve la misma barra, da igual cuál se tome: tienen que decir lo mismo.
            let tomado = reconocer(&hay, &barra(este)).unwrap();
            assert_eq!(tomado.dice, este.dice, "«{codigo}» y «{}»", tomado.codigo);
            assert_ne!(este.dice[CONECTAR], este.dice[ALOJAR], "{codigo}");
            for (original, juego) in JUEGOS {
                assert_eq!(este.juego(&este.dice[original]), Some(juego), "{codigo}");
            }
        }
        // Si alguno lo traduce, en su código sigue escrito así.
        for (original, sin_traducir) in &hay[0].dice {
            let traducen = hay.iter().filter(|i| i.dice[original] != *sin_traducir);
            assert!(traducen.count() > 0, "nadie traduce «{original}»");
        }
    }

    /// Un archivo dañado, o hecho para molestar, no tira nada: solo traduce menos.
    #[test]
    fn un_archivo_de_idioma_malo_no_tira_nada() {
        let bueno = mo(&ES);
        for corte in 0..bueno.len() {
            Idioma::sin_traducir().traducir(&bueno[..corte]);
        }
        for i in 0..bueno.len() {
            for valor in [0, 0x7f, 0xff] {
                let mut malo = bueno.clone();
                malo[i] = valor;
                Idioma::sin_traducir().traducir(&malo);
            }
        }
        for semilla in 0..50 {
            let mut malo = basura(semilla, 4096);
            malo[..4].copy_from_slice(&0x9504_12de_u32.to_le_bytes());
            Idioma::sin_traducir().traducir(&malo);
        }
    }

    /// Cabe en lo que se lee: la misma traducción, de tres megas, trescientas mil veces.
    #[test]
    fn un_archivo_de_idioma_tramposo_no_entretiene() {
        let (cuantos, largo) = (300_000_u32, 3_u32 << 20);
        let textos = 28 + cuantos * 16;
        let mut malo = Vec::new();
        for n in [0x9504_12de, 0, cuantos, 28, 28 + cuantos * 8, 0, 0] {
            malo.extend(n.to_le_bytes());
        }
        for (largo, donde) in [(2, textos), (largo, textos + 2)] {
            let uno = [largo.to_le_bytes(), donde.to_le_bytes()].concat();
            malo.extend(uno.repeat(cuantos as usize));
        }
        malo.extend(b"OK");
        malo.resize(malo.len() + largo as usize, b'a');
        assert!((malo.len() as u64) < TOPE);
        let empezo = Instant::now();
        let mut idioma = Idioma::sin_traducir();
        assert!(idioma.traducir(&malo).is_some());
        assert!(empezo.elapsed() < Duration::from_secs(5));
        assert_eq!(idioma.juego("OK"), Some(Juego::Bien));
    }
}
