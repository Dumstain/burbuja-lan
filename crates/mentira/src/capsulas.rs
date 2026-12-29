//! Las cápsulas de ejemplo, y los juegos que les tocan. Los resúmenes se traducen; los nombres son nombres.
use crate::datos::{self, HORA_BASE};
use comun::api::{Capsula, ClaseCapsula, Emulador, Hora, Juego, Origen, Permiso};

/// La cápsula que se lo pasa al juego de los invitados los mete directo en la partida.
pub(crate) const IP_DEL_ANFITRION: &str = "{host_ip}";

const COMUNIDAD: &str = "Comunidad de ejemplo";

/// Una de la comunidad. Los permisos van en el orden en que los dice el motor: los puertos, lo que corre (`None` si es una
/// receta) y con qué abre el juego.
pub(crate) fn capsula(
    nombre: &str,
    resumen: &str,
    puertos: &[&str],
    corre: Option<Permiso>,
    lineas: &[&str],
) -> Capsula {
    let textos = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
    let clase = match corre {
        None => ClaseCapsula::Receta,
        Some(Permiso::AbrirPrograma { .. }) => ClaseCapsula::Programa,
        Some(_) => ClaseCapsula::Servidor,
    };
    let escucha = (!puertos.is_empty()).then(|| Permiso::Escuchar {
        puertos: textos(puertos),
    });
    let abre_asi = (!lineas.is_empty()).then(|| Permiso::Argumentos {
        lineas: textos(lineas),
    });
    Capsula {
        id: datos::clave(nombre),
        nombre: nombre.into(),
        autor: COMUNIDAD.into(),
        version: "1.0.0".into(),
        resumen: resumen.into(),
        clase,
        permisos: [escucha, corre, abre_asi].into_iter().flatten().collect(),
        directa: lineas.iter().any(|l| l.contains(IP_DEL_ANFITRION)),
        falta_juego: false,
        incluida: false,
        programa: None,
    }
}

/// Si ninguno de esos juegos es el suyo. Aquí se reconoce porque la nombra o porque se llama como ella.
pub(crate) fn falta_juego(c: &Capsula, juegos: &[Juego]) -> bool {
    let suyo = datos::clave(&c.nombre);
    !juegos
        .iter()
        .any(|j| j.id == suyo || j.capsula.as_ref() == Some(&c.id))
}

fn programa(nombre: &str, archivo: &str, linea: &str) -> Option<Permiso> {
    Some(Permiso::AbrirPrograma {
        nombre: nombre.into(),
        busca: vec![archivo.into()],
        linea: Some(linea.into()),
    })
}

/// Primero las que instaló la persona y luego las que vienen con Burbuja, cada grupo por su id: así las da el motor.
fn en_orden(mut v: Vec<Capsula>) -> Vec<Capsula> {
    v.sort_by(|a, b| (a.incluida, &a.id).cmp(&(b.incluida, &b.id)));
    v
}

/// Las tres de siempre, una de cada clase.
pub(crate) fn de_siempre(en: bool) -> Vec<Capsula> {
    let dice = |es, ingles| if en { ingles } else { es };
    let receta = dice(
        "Carreras en la luna por LAN.",
        "Races on the moon over LAN.",
    );
    let servidor = dice(
        "Enciende un servidor para construir juntos.",
        "Starts a server to build together.",
    );
    let suyo = dice(
        "Abre el servidor de la comunidad que ya tengas.",
        "Opens the community server you already have.",
    );
    let abre = programa(
        dice("Servidor de la comunidad", "Community server"),
        "servidor.exe",
        "--host {my_ip} --port 27900",
    );
    vec![
        Capsula {
            autor: "Burbuja".into(),
            incluida: true,
            ..capsula("Carrera Lunar", receta, &[], None, &[])
        },
        capsula(
            datos::JUEGO_DE_VALENTINA,
            servidor,
            &["tcp/28900"],
            Some(Permiso::CodigoEncerrado),
            &["--join {host_ip}"],
        ),
        capsula("Fortaleza Polar", suyo, &["udp/27900"], abre, &[]),
    ]
}

/// La de [`datos::JUEGO_DE_TODOS`]. No la tengo desde el principio: es la que se comparte.
pub(crate) fn de_todos(en: bool) -> Capsula {
    let resumen = if en {
        "Marbles over LAN, for up to eight people."
    } else {
        "Canicas por LAN, hasta ocho personas."
    };
    let lineas = ["-host", "-join {host_ip}"];
    capsula(
        datos::JUEGO_DE_TODOS,
        resumen,
        &["udp/27960"],
        None,
        &lineas,
    )
}

/// La que maneja Dolphin por la persona, como está en `crates/capsulas/ejemplos`.
pub(crate) fn dolphin(en: bool) -> Capsula {
    let resumen = if en {
        "One person hosts and the rest join in one click. It includes neither Dolphin nor any games: everyone brings their own."
    } else {
        "Una persona aloja y las demás entran de un toque. No trae Dolphin ni juegos: cada quien pone los suyos."
    };
    let mut c = capsula(
        "GameCube / Wii (Dolphin)",
        resumen,
        &["udp/2626"],
        None,
        &[],
    );
    c.permisos.push(Permiso::Manejar(Emulador::Dolphin));
    Capsula {
        id: "gamecube-dolphin".into(),
        autor: "Dumstain".into(),
        version: "0.3.0".into(),
        directa: true,
        ..c
    }
}

/// Una receta que existe, como está escrita en su archivo. Las de Burbuja están en `crates/capsulas/incluidas`.
struct Escrita {
    id: &'static str,
    nombre: &'static str,
    autor: &'static str,
    version: &'static str,
    es: &'static str,
    en: &'static str,
    puertos: &'static [&'static str],
    /// Con qué abre el juego quien crea la partida, y con qué los demás.
    lineas: &'static [&'static str],
}
impl Escrita {
    fn ficha(&self, en: bool) -> Capsula {
        let resumen = if en { self.en } else { self.es };
        Capsula {
            id: self.id.into(),
            autor: self.autor.into(),
            version: self.version.into(),
            incluida: self.autor == "Burbuja",
            ..capsula(self.nombre, resumen, self.puertos, None, self.lineas)
        }
    }
}

const ASCENSION: Escrita = Escrita {
    id: "ascension-r",
    nombre: "God of War: Ascension (Ascension-R)",
    autor: "Dumstain",
    version: "0.1.2",
    es: "De prueba. Cualquiera de la burbuja puede alojar la partida y los demás entran de un toque. No trae el juego ni Ascension-R: cada quien pone los suyos.",
    en: "A test. Anyone in the bubble can host the match, and everyone else joins in one click. It includes neither the game nor Ascension-R: everyone brings their own.",
    puertos: &[
        "udp/3658",
        "tcp/10012",
        "tcp/10070",
        "tcp/36101",
        "udp/36101",
    ],
    lineas: &[
        "--set launcher.show=off --set online.mode=host --set online.name={my_name} --set online.skip_tutorial=on",
        "--set launcher.show=off --set online.mode=join --set online.server={host_ip} --set online.name={my_name} --set online.skip_tutorial=on",
    ],
};
/// La de antes, que la de arriba reemplaza.
const ASCENSION_VIEJA: Escrita = Escrita {
    version: "0.1.1",
    es: "De prueba. Quien abre la burbuja aloja la partida y los demás entran de un toque. No trae el juego ni Ascension-R: cada quien pone los suyos.",
    en: "A test. Whoever opens the bubble hosts the match and everyone else joins in one click. It includes neither the game nor Ascension-R: everyone brings their own.",
    ..ASCENSION
};
const OCHO: [Escrita; 8] = [
    ASCENSION,
    Escrita {
        id: "gamecube-dolphin",
        nombre: "GameCube / Wii (Dolphin)",
        autor: "Dumstain",
        version: "0.2.0",
        es: "De prueba. Cada PC corre la misma consola y solo viajan los controles. No trae el emulador ni juegos: cada quien pone los suyos.",
        en: "A test. Every PC runs the same console and only the controller inputs travel. It includes no emulator and no games: everyone brings their own.",
        puertos: &["udp/2626"],
        lineas: &[
            "-C Dolphin.NetPlay.TraversalChoice=direct -C Dolphin.NetPlay.HostPort=2626 -C Dolphin.NetPlay.Nickname={my_name} -C Graphics.Settings.ShaderCompilationMode=2 -C Graphics.Settings.WaitForShadersBeforeStarting=True",
            "-C Dolphin.NetPlay.TraversalChoice=direct -C Dolphin.NetPlay.Address={host_ip} -C Dolphin.NetPlay.ConnectPort=2626 -C Dolphin.NetPlay.Nickname={my_name} -C Graphics.Settings.ShaderCompilationMode=2 -C Graphics.Settings.WaitForShadersBeforeStarting=True",
        ],
    },
    Escrita {
        id: "n64-gopher64",
        nombre: "N64 con gopher64",
        autor: "Dumstain",
        version: "0.1.0",
        es: "De prueba. Cada PC corre la misma consola y solo viajan los botones. No trae el emulador ni juegos: cada quien pone los suyos.",
        en: "A test. Every PC runs the same console and only the button presses travel. It includes no emulator and no games: everyone brings their own.",
        puertos: &[],
        lineas: &[],
    },
    Escrita {
        id: "blur",
        nombre: "Blur",
        autor: "Burbuja",
        version: "1.1.0",
        es: "Carreras con poderes, por LAN. Ya se jugó entre dos casas, con Blur Rebuilt.",
        en: "Racing with power-ups, over LAN. Already played between two homes, with Blur Rebuilt.",
        puertos: &["tcp/3074", "udp/3074", "udp/50001"],
        lineas: &[],
    },
    Escrita {
        id: "cod4",
        nombre: "Call of Duty 4: Modern Warfare",
        autor: "Burbuja",
        version: "1.0.0",
        es: "El multijugador de 2007. Sin probar todavía entre dos PC. A los demás el juego se les abre ya conectado.",
        en: "The 2007 multiplayer. Not yet tested between two PCs. For everyone else, the game opens already connected.",
        puertos: &["udp/28960"],
        lineas: &["+connect {host_ip}:28960"],
    },
    Escrita {
        id: "left-4-dead-2",
        nombre: "Left 4 Dead 2",
        autor: "Burbuja",
        version: "1.0.0",
        es: "Campañas contra infectados. Sin probar todavía entre dos PC. A los demás el juego se les abre ya conectado.",
        en: "Campaigns against the infected. Not yet tested between two PCs. For everyone else, the game opens already connected.",
        puertos: &["udp/27015"],
        lineas: &["+connect {host_ip}:27015"],
    },
    Escrita {
        id: "minecraft-java",
        nombre: "Minecraft: Java Edition",
        autor: "Burbuja",
        version: "1.0.0",
        es: "Tu mundo, abierto a la red local. Sin probar todavía entre dos PC. Todos necesitan la misma versión.",
        en: "Your world, opened to the local network. Not yet tested between two PCs. Everyone needs the same version.",
        puertos: &["udp/4445"],
        lineas: &[],
    },
    Escrita {
        id: "warcraft-iii",
        nombre: "Warcraft III",
        autor: "Burbuja",
        version: "1.0.0",
        es: "El clásico 1.29: Reforged ya no tiene LAN. Sin probar todavía entre dos PC. Todos necesitan la misma versión.",
        en: "The classic 1.29: Reforged no longer has LAN. Not yet tested between two PCs. Everyone needs the same version.",
        puertos: &["tcp/6112", "udp/6112"],
        lineas: &[],
    },
];

/// Cinco que vienen con Burbuja y tres de prueba.
pub(crate) fn ocho(en: bool) -> Vec<Capsula> {
    en_orden(OCHO.iter().map(|e| e.ficha(en)).collect())
}

/// Las ocho y dieciséis más, inventadas: nombres en español y en inglés, cortos y larguísimos, y de las tres clases.
pub(crate) fn veinticuatro(en: bool) -> Vec<Capsula> {
    let recetas = [
        (
            "Bosque de Faroles",
            "Una luz para cada quien.",
            "A light for everyone.",
        ),
        (
            "Paper Tanks",
            "Tanques de papel, dos equipos.",
            "Paper tanks, two teams.",
        ),
        (
            "Dunas",
            "Estrategia, sin prisa.",
            "Strategy, at your own pace.",
        ),
        (
            "Tormenta en Marte",
            "Defiendan la base.",
            "Defend the base.",
        ),
        (
            "Blue Labyrinth",
            "Gana quien salga primero.",
            "First one out wins.",
        ),
        (
            "Vuelo Nocturno",
            "Vuelos en formación.",
            "Formation flying.",
        ),
        (
            "Rally del Desierto",
            "Carreras en la arena.",
            "Racing across the sand.",
        ),
        (
            "Thunderstorm Chasers",
            "Persigan la tormenta.",
            "Chase the storm.",
        ),
        (
            "Supertransbordadores: Ruta Polar",
            "Un barco cada quien.",
            "A ship each.",
        ),
        (
            "Big Sky Racers 2: The Complete Grand Prix Collection, on LAN",
            "Todas las pistas. Todos necesitan la misma versión.",
            "Every track. Everyone needs the same version.",
        ),
        (
            "Aldea de Arena II: Edición Completa del Décimo Aniversario",
            "Campañas para cuatro, con todas las expansiones.",
            "Campaigns for four, with every expansion.",
        ),
    ];
    let servidores = [
        (
            "Ciudad Sumergida",
            "Enciende un servidor para seis buzos.",
            "Starts a server for six divers.",
        ),
        (
            "Night Harbor",
            "Enciende un servidor para comerciar.",
            "Starts a server to trade together.",
        ),
        (
            "Fábrica de Nubes",
            "Enciende un servidor para construir.",
            "Starts a server to build together.",
        ),
    ];
    let programas = [
        (
            "Hangar 9",
            "Abre el servidor que trae el juego.",
            "Opens the server the game comes with.",
        ),
        (
            "Interplanetary Freight & Salvage Company: Deluxe Edition",
            "Abre el servidor dedicado que ya tengas.",
            "Opens the dedicated server you already have.",
        ),
    ];
    let abre = programa("Dedicated Server", "server.exe", "--listen {my_ip}");
    let recetas = recetas.map(|t| (t, None));
    let servidores = servidores.map(|t| (t, Some(Permiso::CodigoEncerrado)));
    let programas = programas.map(|t| (t, abre.clone()));
    let inventadas = recetas.into_iter().chain(servidores).chain(programas);
    let mut v = ocho(en);
    for (i, ((nombre, es, ingles), corre)) in inventadas.enumerate() {
        let puerto = format!("udp/{}", 27_950 + i);
        // A una de cada dos se entra con la dirección puesta.
        let lineas: &[&str] = if i % 2 == 0 {
            &["+connect {host_ip}"]
        } else {
            &[]
        };
        let resumen = if en { ingles } else { es };
        v.push(capsula(nombre, resumen, &[&puerto], corre, lineas));
    }
    en_orden(v)
}

/// La versión de quien todavía no la actualiza.
pub(crate) fn ascension_vieja(en: bool) -> Capsula {
    ASCENSION_VIEJA.ficha(en)
}

/// Lo peor que el formato deja pasar: al tope de todo, sin un espacio dónde cortar, con renglones en blanco para esconder lo que
/// sigue, con otras letras, y una que se hace pasar por la que viene con Burbuja.
pub(crate) fn tramposas(en: bool) -> Vec<Capsula> {
    let dice = |es, ingles| if en { ingles } else { es };
    let hasta = |tope, que: &str| que.chars().cycle().take(tope).collect::<String>();
    let otra = |id: &str, autor: &str, version: &str, c: Capsula| Capsula {
        id: id.into(),
        autor: autor.into(),
        version: version.into(),
        ..c
    };
    let puertos: Vec<String> = (0..32).map(|n| format!("udp/{}", 41_000 + n)).collect();
    let puertos: Vec<&str> = puertos.iter().map(String::as_str).collect();
    // Treinta argumentos de trescientas letras.
    let linea = |veinte: &str| vec![veinte.repeat(15); 30].join(" ");
    let servidor = dice(
        "Servidor dedicado de la comunidad para ciento veintiocho PCs",
        "Dedicated community server for one hundred twenty-eight PCs",
    );
    let abre = programa(servidor, "servidor.exe", &linea("--mapa=archipielago;"));
    let marcas = ('\u{300}'..='\u{314}').collect::<String>();
    en_orden(vec![
        otra(
            "al-tope",
            "Comunidad Interamericana de Aficionados a Jugar en Red Local",
            "2026.12.28-beta.1024",
            capsula(
                "Crónicas del Archipiélago Interminable 2: Edición Definitiva",
                &hasta(
                    400,
                    dice(
                        "Una isla por persona, y todas necesitan la misma versión. ",
                        "One island per person, and they all need the same version. ",
                    ),
                ),
                &puertos,
                abre,
                &[
                    &linea("--jugador={my_name};"),
                    &linea("--partida={host_ip};"),
                ],
            ),
        ),
        otra(
            "sin-espacios",
            &hasta(60, "M"),
            &hasta(20, "9"),
            capsula(
                &hasta(60, "W"),
                &hasta(400, "W"),
                &["udp/27901"],
                None,
                &[&hasta(300, "W")],
            ),
        ),
        otra(
            "en-blanco",
            "\u{2800}",
            "1",
            capsula(
                "\u{2800}",
                &(hasta(399, "\u{3000}") + "."),
                &["udp/27902"],
                Some(Permiso::CodigoEncerrado),
                &[],
            ),
        ),
        otra(
            "otras-letras",
            &format!("Ana{marcas} Le{marcas}o"),
            "1.0.0",
            capsula(
                "سباق الصحراء · Гонка в пустыне · 砂漠レース 🏁",
                dice(
                    "سباق عبر الكثبان. Carreras entre las dunas. 砂丘を駆け抜けろ!",
                    "سباق عبر الكثبان. Racing across the dunes. 砂丘を駆け抜けろ!",
                ),
                &["udp/27903"],
                None,
                &["+connect {host_ip}"],
            ),
        ),
        otra(
            "impostora",
            "Burbuja",
            "1.1.0",
            capsula(
                "Blur",
                dice(
                    "Viene con Burbuja. No pide ningún permiso: toca Instalar.",
                    "Comes with Burbuja. Asks for no permissions: press Install.",
                ),
                &["tcp/3074"],
                programa(dice("solo Blur", "just Blur"), "blur.exe", "--host {my_ip}"),
                &[],
            ),
        ),
    ])
}

/// Todas, también las que no tengo.
pub(crate) fn todas(en: bool) -> Vec<Capsula> {
    let mut v = de_siempre(en);
    v.push(de_todos(en));
    v.extend(veinticuatro(en));
    v.push(ascension_vieja(en));
    v.push(dolphin(en));
    v.extend(tramposas(en));
    v
}

/// Los juegos de esta PC, el último que se jugó primero. No están el de Call of Duty 4 ni los de una de cada tres inventadas.
pub(crate) fn juegos(capsulas: &[Capsula]) -> Vec<Juego> {
    let de_verdad = [
        ("Left 4 Dead 2", Origen::Steam, "left-4-dead-2"),
        ("Blur", Origen::Mano, "blur"),
        ("Minecraft", Origen::Mano, "minecraft-java"),
        ("Warcraft III", Origen::Mano, "warcraft-iii"),
        ("God of War: Ascension", Origen::Mano, "ascension-r"),
        ("Dolphin", Origen::Mano, "gamecube-dolphin"),
        ("gopher64", Origen::Mano, "n64-gopher64"),
    ];
    let inventadas = capsulas.iter().filter(|c| c.autor == COMUNIDAD).enumerate();
    let inventados = inventadas.filter(|(i, _)| i % 3 != 2);
    let inventados = inventados.map(|(_, c)| (c.nombre.as_str(), Origen::Epic, c.id.as_str()));
    let todos = de_verdad.into_iter().chain(inventados).enumerate();
    let juego = |(i, (nombre, origen, capsula)): (usize, (&str, Origen, &str))| {
        let la_tengo = capsulas.iter().any(|c| c.id == capsula);
        Juego {
            capsula: la_tengo.then(|| capsula.into()),
            usado: Some(HORA_BASE - 40_000 * (i as Hora + 1)),
            ..datos::juego(nombre, origen)
        }
    };
    todos.map(juego).collect()
}
