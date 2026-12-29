use super::*;

const BUENA: &str = r#"
format = 1
id = "prueba"
name = "Prueba"
author = "Ana"
version = "1.0.0"
license = "MIT"
kind = "recipe"
[summary]
es = "Hola"
en = "Hello"
[game]
executables = ["Juego.exe"]
steam = [10]
[network]
ports = ["udp/50001", "tcp/3074"]
multicast = ["224.0.2.60"]
[launch]
host = ["+set", "sv_hostname", "{my_name}"]
guest = ["+connect", "{host_ip}"]
[[steps]]
who = "host"
es = "Crea la partida."
[[steps]]
who = "guest"
es = "Entra a la partida de {host}."
en = "Join {host}'s match."
copy = "{host_ip}"
[[steps]]
who = "everyone"
es = "A jugar."
"#;

fn sala(soy_anfitrion: bool) -> DatosSala {
    DatosSala {
        soy_anfitrion,
        anfitrion: "Ana".into(),
        ip_anfitrion: [192, 168, 213, 1].into(),
        mi_nombre: "Beto; quit".into(),
        mi_ip: [192, 168, 213, 2].into(),
    }
}

#[test]
fn reconoce_su_juego_por_el_numero_o_por_el_programa() {
    let m = Manifiesto::leer(BUENA).unwrap();
    assert!(m.dice_su_juego() && m.es_su_numero(Some(10)));
    assert!(!m.es_su_numero(Some(11)) && !m.es_su_numero(None));
    let programa = |ruta: &str| m.es_su_programa(Some(Path::new(ruta)));
    assert!(programa("juegos/JUEGO.EXE") && programa("juego.exe"));
    assert!(!programa("juego.exe/otro.exe") && !programa("mi juego.exe") && !programa(".."));
    assert!(!m.es_su_programa(None));
    for (lineas, lo_dice) in [
        ("[game]\nsteam = [10]", true),
        ("[game]\nexecutables = [\"j.exe\"]", true),
        ("[game]", false),
        ("", false),
    ] {
        let suyo = "[game]\nexecutables = [\"Juego.exe\"]\nsteam = [10]";
        let m = Manifiesto::leer(&BUENA.replace(suyo, lineas)).unwrap();
        assert_eq!(m.dice_su_juego(), lo_dice, "{lineas:?}");
    }
}

#[test]
fn lee_lo_bueno_y_lo_resuelve_para_cada_quien() {
    let m = Manifiesto::leer(BUENA).unwrap();
    let textos = |anfitrion, idioma| {
        m.pasos(&sala(anfitrion), idioma)
            .into_iter()
            .map(|p| p.texto)
            .collect::<Vec<_>>()
    };
    assert_eq!(textos(true, Idioma::Es), ["Crea la partida.", "A jugar."]);
    // Lo que no está en su idioma sale en el que hay.
    assert_eq!(textos(false, Idioma::En), ["Join Ana's match.", "A jugar."]);
    assert_eq!(
        m.pasos(&sala(false), Idioma::Es)[0].copiar.as_deref(),
        Some("192.168.213.1")
    );
    assert_eq!(
        m.argumentos(&sala(true)),
        ["+set", "sv_hostname", "Beto quit"]
    );
    assert_eq!(m.argumentos(&sala(false)), ["+connect", "192.168.213.1"]);
    let c = m.para_mostrar(Idioma::En, true);
    assert_eq!((c.resumen.as_str(), c.incluida), ("Hello", true));
    assert!(c.directa, "al invitado se le abre con la dirección");
    assert_eq!(
        c.permisos,
        [
            Permiso::Escuchar {
                puertos: vec!["tcp/3074".into(), "udp/50001".into()]
            },
            Permiso::Argumentos {
                lineas: vec![
                    "+set sv_hostname {my_name}".into(),
                    "+connect {host_ip}".into()
                ]
            }
        ]
    );
}

/// Cambia un pedazo de la buena y comprueba qué campo se señala.
#[track_caller]
fn falla_en(quita: &str, pon: &str, campo: &str) {
    assert!(
        BUENA.contains(quita),
        "la prueba busca algo que no está: {quita}"
    );
    let e = Manifiesto::leer(&BUENA.replacen(quita, pon, 1))
        .expect_err(&format!("debió fallar: {pon}"));
    assert_eq!(e.campo, campo, "{e}");
    assert!(!e.es.is_empty() && !e.en.is_empty());
}

#[test]
fn cada_error_dice_su_campo() {
    for (quita, pon, campo) in [
        ("format = 1", "", "format"),
        ("format = 1", "format = 3\ncosa_nueva = 1", "format"),
        ("format = 1", "format = 0", "format"),
        ("format = 1", "format = \"1\"", "format"),
        ("name = \"Prueba\"", "", "name"),
        ("name = \"Prueba\"", "name = 5", "name"),
        ("name = \"Prueba\"", "name = \"a\\nb\"", "name"),
        ("name = \"Prueba\"", "name = \"a\\u202Eb\"", "name"),
        (
            "license = \"MIT\"",
            "license = \"MIT\"\nlicence = \"MIT\"",
            "licence",
        ),
        ("version = \"1.0.0\"", "version = \"uno dos\"", "version"),
        ("kind = \"recipe\"", "kind = \"virus\"", "kind"),
        ("kind = \"recipe\"", "kind = \"server\"", "server"),
        ("kind = \"recipe\"", "kind = \"program\"", "program"),
        ("en = \"Hello\"", "english = \"Hello\"", "summary.english"),
        ("es = \"Hola\"", "sp = \"Hola\"", "summary.sp"),
        (
            "\"Juego.exe\"",
            "\"..\\\\Juego.exe\"",
            "game.executables[0]",
        ),
        (
            "\"Juego.exe\"",
            "\"a.exe\", \"/bin/sh\"",
            "game.executables[1]",
        ),
        ("\"Juego.exe\"", "\"NUL.exe\"", "game.executables[0]"),
        ("steam = [10]", "steam = [\"10\"]", "game.steam[0]"),
        ("steam = [10]", "steam = [-1]", "game.steam[0]"),
        ("steam = [10]", "steam = 10", "game.steam"),
        ("\"tcp/3074\"", "\"tcp/445\"", "network.ports[1]"),
        ("\"tcp/3074\"", "\"udp/5901\"", "network.ports[1]"),
        ("\"tcp/3074\"", "\"udp/28790\"", "network.ports[1]"),
        ("\"tcp/3074\"", "\"3074\"", "network.ports[1]"),
        ("\"tcp/3074\"", "\"udp/50001\"", "network.ports[1]"),
        ("224.0.2.60", "192.168.0.1", "network.multicast[0]"),
        ("224.0.2.60", "224.0.0.251", "network.multicast[0]"),
        ("224.0.2.60", "239.255.255.250", "network.multicast[0]"),
        ("\"{my_name}\"", "\"{key}\"", "launch.host[2]"),
        ("who = \"guest\"", "who = \"nobody\"", "steps[1].who"),
        ("de {host}.", "de {anfitrion}.", "steps[1].es"),
        ("copy = \"{host_ip}\"", "copy = \"{ip\"", "steps[1].copy"),
        ("es = \"A jugar.\"", "es = \"\"", "steps[2].es"),
        ("[network]", "color = 1\n[network]", "game.color"),
        ("steam = [10]", "steam = [10", "capsule.toml"),
    ] {
        falla_en(quita, pon, campo);
    }
    let e = Manifiesto::leer("format = 1\nid = \"a\"\nid = \"b\"").unwrap_err();
    assert!(e.es.contains("línea 3"), "{e}");
}

/// Con otro juego.
fn de_dolphin(toml: &str, juego: &str) -> String {
    let (antes, resto) = toml.split_once("[game]").unwrap();
    let (_, sigue) = resto.split_once("\n[").unwrap();
    format!("{antes}[game]\n{juego}\n[{sigue}")
}

/// Burbuja abre ese programa y toca sus ventanas: no puede ser el que quiera quien escribió la cápsula.
#[test]
fn con_assist_solo_se_puede_abrir_el_emulador() {
    let dolphin = include_str!("../ejemplos/gamecube-dolphin/capsule.toml");
    assert!(Manifiesto::leer(dolphin).is_ok());
    for juego in [
        "executables = [\"Banco.exe\"]",
        "executables = [\"Dolphin.exe\", \"Banco.exe\"]",
        "executables = [\"Dolphin.exe\"]\nsteam = [10]",
        "steam = [10]",
        "",
    ] {
        let e = Manifiesto::leer(&de_dolphin(dolphin, juego)).unwrap_err();
        assert_eq!(e.campo, "game", "{juego}");
    }
}

#[test]
fn los_pasos_a_mano_son_del_piloto() {
    let m = Manifiesto::leer(include_str!("../ejemplos/gamecube-dolphin/capsule.toml")).unwrap();
    for anfitrion in [true, false] {
        let pasos = m.pasos(&sala(anfitrion), Idioma::Es);
        let a_mano: Vec<_> = pasos.iter().filter(|p| p.a_mano).collect();
        assert_eq!(a_mano.len(), 1);
        assert!(a_mano[0].texto.starts_with("Si Burbuja no pudo"));
    }
    let sin = BUENA.replacen("[[steps]]", "[[steps]]\nby_hand = true", 1);
    let e = Manifiesto::leer(&sin).unwrap_err();
    assert_eq!(
        e.texto(Idioma::En),
        "steps[0].by_hand: only goes with launch.assist"
    );
}

#[test]
fn con_assist_los_argumentos_los_escribe_burbuja() {
    let (antes, resto) = BUENA.split_once("[launch]").unwrap();
    let (suyos, pasos) = resto.split_once("[[steps]]").unwrap();
    let con = |formato: u8, clase: &str, launch: &str| {
        let antes = antes.replace("format = 1", &format!("format = {formato}"));
        let antes = antes.replace("\"recipe\"", &format!("\"{clase}\""));
        let antes = match launch.contains("assist") {
            true => de_dolphin(&antes, "executables = [\"dolphin.exe\"]"),
            false => antes,
        };
        Manifiesto::leer(&format!("{antes}[launch]\n{launch}\n[[steps]]{pasos}"))
    };
    let assist = "assist = \"dolphin-netplay\"";
    let m = con(2, "recipe", assist).unwrap();
    assert_eq!(m.asistencia, Some(Emulador::Dolphin));
    assert!(m.entra_directo() && m.aloja_al_abrir());
    for anfitrion in [true, false] {
        assert!(m.argumentos(&sala(anfitrion)).is_empty());
    }
    let c = m.para_mostrar(Idioma::Es, false);
    assert!(c.directa);
    assert_eq!(c.permisos[1..], [Permiso::Manejar(Emulador::Dolphin)]);
    // Sin ella, el formato 2 es igual al 1.
    let sin = con(2, "recipe", suyos).unwrap();
    assert_eq!(sin.asistencia, None);
    assert_eq!(sin.argumentos(&sala(false)), ["+connect", "192.168.213.1"]);

    for (formato, clase, launch, dice) in [
        (1, "recipe", assist, "launch.assist: needs format = 2"),
        (
            2,
            "recipe",
            "assist = \"xemu\"",
            "launch.assist: this version of Burbuja doesn't know \"xemu\"; you can use dolphin-netplay",
        ),
        (
            2,
            "recipe",
            &format!("{assist}\nguest = [\"--exec\", \"{{host_ip}}\"]"),
            "launch.guest: remove it: with assist, Burbuja writes the arguments",
        ),
        (
            2,
            "recipe",
            &format!("{assist}\nhost = []"),
            "launch.host: remove it: with assist, Burbuja writes the arguments",
        ),
        (
            2,
            "recipe",
            "assist = [\"dolphin-netplay\"]",
            "launch.assist: must be a quoted string",
        ),
    ] {
        let e = con(formato, clase, launch).unwrap_err();
        assert_eq!(e.texto(Idioma::En), dice);
    }
    let servidor = de_dolphin(BUENA, "executables = [\"Dolphin.exe\"]")
        .replace("format = 1", "format = 2")
        .replace("\"recipe\"", "\"server\"")
        .replace(
            &format!("[launch]{suyos}"),
            &format!("[launch]\n{assist}\n"),
        )
        + "[server]\nfile = \"s.js\"\nlisten = [\"udp/27900\"]";
    let e = Manifiesto::leer(&servidor).unwrap_err();
    assert_eq!(
        e.texto(Idioma::En),
        "launch.assist: only goes with kind = \"recipe\""
    );
}

/// Lo que escribe quien nunca ha visto TOML: el error le dice cómo va.
#[test]
fn los_tropiezos_de_quien_llega_dicen_que_escribir() {
    let resumen = "[summary]\nes = \"Hola\"\nen = \"Hello\"";
    let (sin_pasos, _) = BUENA.split_once("[[steps]]").unwrap();
    for (toml, dice) in [
        (
            BUENA.replace(resumen, "summary = \"Hello\""),
            "summary: needs one text per language, like { en = \"Hello\" }",
        ),
        (
            sin_pasos.to_string() + "[steps]\nwho = \"host\"\nen = \"Hi\"",
            "steps: must be a list: write [[steps]]",
        ),
        (
            BUENA.replace("{my_name}", "maps\\bubble"),
            "launch.host[2]: contains an invisible character (U+0008): no line breaks here, and a \\ goes in single quotes",
        ),
    ] {
        let e = Manifiesto::leer(&toml).unwrap_err();
        assert_eq!(e.texto(Idioma::En), dice);
    }
}

#[test]
fn identificadores() {
    for malo in [
        "a",
        "Cometa",
        "ñu",
        "a b",
        "a_b",
        "-ab",
        "ab-",
        "../x",
        "con",
        "nul",
        "com1",
        "lpt9",
        &"a".repeat(41),
    ] {
        falla_en("id = \"prueba\"", &format!("id = \"{malo}\""), "id");
    }
    for bueno in ["ab", "cod4", "a-b-1", "consola", "com10", &"a".repeat(40)] {
        assert!(leer_id(bueno).is_ok(), "{bueno}");
    }
}

#[test]
fn cada_texto_va_en_ingles_o_en_espanol() {
    // Gana el idioma de la persona; si no está: inglés, luego español, luego el que haya.
    for (hay, en_espanol, en_ingles) in [
        ("de en es", "es", "en"),
        ("de en", "en", "en"),
        ("de es", "es", "es"),
        ("fr pt", "fr", "fr"),
    ] {
        let t = Texto(hay.split(' ').map(|i| (i.into(), i.into())).collect());
        assert_eq!(t.en(Idioma::Es), en_espanol, "{hay}");
        assert_eq!(t.en(Idioma::En), en_ingles, "{hay}");
    }
    // Basta con uno de los dos. Si no está ninguno, la falla dice de qué texto habla.
    let con = |resumen: &str, paso: &str, nombre: &str| {
        Manifiesto::leer(&format!(
            "format = 1\nid = \"uno\"\nname = \"Uno\"\nauthor = \"A\"\nversion = \"1\"\nlicense = \"MIT\"\nkind = \"program\"\nsummary = {{ {resumen} = \"x\" }}\nsteps = [{{ who = \"host\", {paso} = \"x\" }}]\nprogram = {{ files = [\"s.exe\"], name = {{ {nombre} = \"x\" }} }}"
        ))
    };
    assert!(con("en", "es", "en").is_ok() && con("es", "en", "es").is_ok());
    for (leida, campo) in [
        (con("fr", "en", "en"), "summary"),
        (con("en", "fr", "en"), "steps[0]"),
        (con("en", "en", "fr"), "program.name"),
    ] {
        let e = leida.unwrap_err();
        assert_eq!(e.campo, campo);
        assert!(e.es.contains("inglés (en)") && e.en.contains("Spanish (es)"));
    }
}

fn con_seccion(clase: &str, seccion: &str) -> Resultado<Manifiesto> {
    Manifiesto::leer(
        &(BUENA.replace("kind = \"recipe\"", &format!("kind = \"{clase}\"")) + seccion),
    )
}

#[test]
fn clase_servidor() {
    let m = con_seccion(
        "server",
        "[server]\nfile = \"s.js\"\nlisten = [\"udp/27900\", \"tcp/3074\"]",
    )
    .unwrap();
    let Clase::Servidor(s) = &m.clase else {
        panic!()
    };
    assert_eq!((s.memoria_mb, s.escucha.len()), (64, 2));
    let permisos = m.para_mostrar(Idioma::Es, false).permisos;
    assert_eq!(
        permisos,
        [
            Permiso::Escuchar {
                puertos: vec!["tcp/3074".into(), "udp/27900".into(), "udp/50001".into()]
            },
            Permiso::CodigoEncerrado,
            Permiso::Argumentos {
                lineas: vec![
                    "+set sv_hostname {my_name}".into(),
                    "+connect {host_ip}".into()
                ]
            }
        ]
    );
    for (seccion, campo) in [
        ("[server]\nlisten = [\"udp/1\"]", "server.file"),
        (
            "[server]\nfile = \"s.exe\"\nlisten = [\"udp/1\"]",
            "server.file",
        ),
        ("[server]\nfile = \"s.js\"", "server.listen"),
        (
            "[server]\nfile = \"s.js\"\nlisten = [\"udp/1900\"]",
            "server.listen[0]",
        ),
        (
            "[server]\nfile = \"s.js\"\nlisten = [\"udp/1\"]\nmemory_mb = 257",
            "server.memory_mb",
        ),
        (
            "[server]\nfile = \"s.js\"\nlisten = [\"udp/1\"]\nmemory_mb = -1",
            "server.memory_mb",
        ),
        (
            "[server]\nfile = \"s.js\"\nlisten = [\"udp/1\"]\nnetwork = true",
            "server.network",
        ),
    ] {
        assert_eq!(
            con_seccion("server", seccion).unwrap_err().campo,
            campo,
            "{seccion}"
        );
    }
    assert_eq!(
        con_seccion("recipe", "[server]\nfile = \"s.js\"\nlisten = [\"udp/1\"]")
            .unwrap_err()
            .campo,
        "server"
    );
}

#[test]
fn clase_programa() {
    let m = con_seccion("program", "[program]\nname = { es = \"Servidor\" }\nfiles = [\"mp.py\"]\nrun_with = \"python\"\nargs = [\"--host\", \"{my_ip}\"]\nready = \"Listening\"").unwrap();
    assert_eq!(
        m.para_mostrar(Idioma::Es, false).permisos[1],
        Permiso::AbrirPrograma {
            nombre: "Servidor".into(),
            busca: vec!["mp.py".into()],
            linea: Some("--host {my_ip}".into()),
        }
    );
    for (busca, con, campo) in [
        ("a.exe", "", "bien"),
        ("servidor", "", "bien"),
        ("a.jar", "run_with = \"java\"", "bien"),
        ("a.bat", "", "program.files[0]"),
        ("a.CMD", "", "program.files[0]"),
        ("a.ps1", "", "program.files[0]"),
        ("a.py", "", "program.files[0]"),
        ("a.exe", "run_with = \"python\"", "program.files[0]"),
        ("../a.exe", "", "program.files[0]"),
        ("a.sh", "run_with = \"bash\"", "program.run_with"),
        ("powershell.exe", "", "program.files[0]"),
        ("CMD.exe", "", "program.files[0]"),
        ("mshta.exe", "", "program.files[0]"),
        ("rundll32.EXE", "", "program.files[0]"),
        ("python3.12", "", "program.files[0]"),
        ("node", "", "program.files[0]"),
        ("env", "", "program.files[0]"),
        // Con intérprete, el archivo es el guion de la persona y se puede llamar como sea.
        ("node.js", "run_with = \"node\"", "bien"),
        ("mi-node-server.exe", "", "bien"),
    ] {
        let r = con_seccion(
            "program",
            &format!("[program]\nname = {{ es = \"S\" }}\nfiles = [\"{busca}\"]\n{con}"),
        );
        assert_eq!(
            r.map_or_else(|e| e.campo, |_| "bien".into()),
            campo,
            "{busca} {con}"
        );
    }
}

#[test]
fn la_basura_no_tumba() {
    // Cortes y letras cambiadas en un manifiesto bueno: puede salir bien o mal, pero nunca tronar.
    let bytes = BUENA.as_bytes();
    let mut s = 7u64;
    for i in 0..4000usize {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut v = bytes[..if i % 3 == 0 {
            s as usize % bytes.len()
        } else {
            bytes.len()
        }]
            .to_vec();
        if !v.is_empty() {
            let donde = (s >> 20) as usize % v.len();
            v[donde] = (s >> 50) as u8;
        }
        let _ = Manifiesto::leer(&String::from_utf8_lossy(&v));
    }
    assert!(Manifiesto::leer(&("a = ".to_string() + &"[".repeat(50_000))).is_err());
}
