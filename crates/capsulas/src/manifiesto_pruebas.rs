use super::*;

const BUENA: &str = r#"
formato = 1
id = "prueba"
nombre = "Prueba"
autor = "Ana"
version = "1.0.0"
licencia = "MIT"
clase = "receta"
[resumen]
es = "Hola"
en = "Hello"
[juego]
ejecutables = ["Juego.exe"]
steam = [10]
[red]
puertos = ["udp/50001", "tcp/3074"]
grupos = ["224.0.2.60"]
[lanzar]
anfitrion = ["+set", "sv_hostname", "{mi_nombre}"]
invitado = ["+connect", "{ip_anfitrion}"]
[[pasos]]
quien = "anfitrion"
es = "Crea la partida."
[[pasos]]
quien = "invitado"
es = "Entra a la partida de {anfitrion}."
en = "Join {anfitrion}'s match."
copiar = "{ip_anfitrion}"
[[pasos]]
quien = "todos"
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
fn lee_lo_bueno_y_lo_resuelve_para_cada_quien() {
    let m = Manifiesto::leer(BUENA).unwrap();
    let textos = |anfitrion, idioma| {
        m.pasos(&sala(anfitrion), idioma)
            .into_iter()
            .map(|p| p.texto)
            .collect::<Vec<_>>()
    };
    assert_eq!(textos(true, Idioma::Es), ["Crea la partida.", "A jugar."]);
    // Lo que no está traducido sale en español.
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
    assert_eq!(
        c.permisos,
        [
            Permiso::Escuchar {
                puertos: vec!["tcp/3074".into(), "udp/50001".into()]
            },
            Permiso::Argumentos {
                lineas: vec![
                    "+set sv_hostname {mi_nombre}".into(),
                    "+connect {ip_anfitrion}".into()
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
        ("formato = 1", "", "formato"),
        ("formato = 1", "formato = 2\ncosa_nueva = 1", "formato"),
        ("formato = 1", "formato = \"1\"", "formato"),
        ("nombre = \"Prueba\"", "", "nombre"),
        ("nombre = \"Prueba\"", "nombre = 5", "nombre"),
        ("nombre = \"Prueba\"", "nombre = \"a\\nb\"", "nombre"),
        ("nombre = \"Prueba\"", "nombre = \"a\\u202Eb\"", "nombre"),
        (
            "licencia = \"MIT\"",
            "licencia = \"MIT\"\nlisencia = \"MIT\"",
            "lisencia",
        ),
        ("version = \"1.0.0\"", "version = \"uno dos\"", "version"),
        ("clase = \"receta\"", "clase = \"virus\"", "clase"),
        ("clase = \"receta\"", "clase = \"servidor\"", "servidor"),
        ("clase = \"receta\"", "clase = \"programa\"", "programa"),
        ("es = \"Hola\"", "", "resumen.es"),
        ("en = \"Hello\"", "ingles = \"Hello\"", "resumen.ingles"),
        (
            "\"Juego.exe\"",
            "\"..\\\\Juego.exe\"",
            "juego.ejecutables[0]",
        ),
        (
            "\"Juego.exe\"",
            "\"a.exe\", \"/bin/sh\"",
            "juego.ejecutables[1]",
        ),
        ("\"Juego.exe\"", "\"NUL.exe\"", "juego.ejecutables[0]"),
        ("steam = [10]", "steam = [\"10\"]", "juego.steam[0]"),
        ("steam = [10]", "steam = [-1]", "juego.steam[0]"),
        ("steam = [10]", "steam = 10", "juego.steam"),
        ("\"tcp/3074\"", "\"tcp/445\"", "red.puertos[1]"),
        ("\"tcp/3074\"", "\"udp/5901\"", "red.puertos[1]"),
        ("\"tcp/3074\"", "\"udp/28790\"", "red.puertos[1]"),
        ("\"tcp/3074\"", "\"3074\"", "red.puertos[1]"),
        ("\"tcp/3074\"", "\"udp/50001\"", "red.puertos[1]"),
        ("224.0.2.60", "192.168.0.1", "red.grupos[0]"),
        ("224.0.2.60", "224.0.0.251", "red.grupos[0]"),
        ("224.0.2.60", "239.255.255.250", "red.grupos[0]"),
        ("\"{mi_nombre}\"", "\"{clave}\"", "lanzar.anfitrion[2]"),
        (
            "quien = \"invitado\"",
            "quien = \"nadie\"",
            "pasos[1].quien",
        ),
        ("de {anfitrion}.", "de {anfitrión}.", "pasos[1].es"),
        (
            "copiar = \"{ip_anfitrion}\"",
            "copiar = \"{ip\"",
            "pasos[1].copiar",
        ),
        ("es = \"A jugar.\"", "en = \"Play.\"", "pasos[2].es"),
        ("es = \"A jugar.\"", "es = \"\"", "pasos[2].es"),
        ("[red]", "color = 1\n[red]", "juego.color"),
        ("steam = [10]", "steam = [10", "capsula.toml"),
    ] {
        falla_en(quita, pon, campo);
    }
    let e = Manifiesto::leer("formato = 1\nid = \"a\"\nid = \"b\"").unwrap_err();
    assert!(e.es.contains("línea 3"), "{e}");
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

fn con_seccion(clase: &str, seccion: &str) -> Resultado<Manifiesto> {
    Manifiesto::leer(
        &(BUENA.replace("clase = \"receta\"", &format!("clase = \"{clase}\"")) + seccion),
    )
}

#[test]
fn clase_servidor() {
    let m = con_seccion(
        "servidor",
        "[servidor]\narchivo = \"s.js\"\nescucha = [\"udp/27900\", \"tcp/3074\"]",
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
                    "+set sv_hostname {mi_nombre}".into(),
                    "+connect {ip_anfitrion}".into()
                ]
            }
        ]
    );
    for (seccion, campo) in [
        ("[servidor]\nescucha = [\"udp/1\"]", "servidor.archivo"),
        (
            "[servidor]\narchivo = \"s.exe\"\nescucha = [\"udp/1\"]",
            "servidor.archivo",
        ),
        ("[servidor]\narchivo = \"s.js\"", "servidor.escucha"),
        (
            "[servidor]\narchivo = \"s.js\"\nescucha = [\"udp/1900\"]",
            "servidor.escucha[0]",
        ),
        (
            "[servidor]\narchivo = \"s.js\"\nescucha = [\"udp/1\"]\nmemoria_mb = 257",
            "servidor.memoria_mb",
        ),
        (
            "[servidor]\narchivo = \"s.js\"\nescucha = [\"udp/1\"]\nmemoria_mb = -1",
            "servidor.memoria_mb",
        ),
        (
            "[servidor]\narchivo = \"s.js\"\nescucha = [\"udp/1\"]\nred = true",
            "servidor.red",
        ),
    ] {
        assert_eq!(
            con_seccion("servidor", seccion).unwrap_err().campo,
            campo,
            "{seccion}"
        );
    }
    assert_eq!(
        con_seccion(
            "receta",
            "[servidor]\narchivo = \"s.js\"\nescucha = [\"udp/1\"]"
        )
        .unwrap_err()
        .campo,
        "servidor"
    );
}

#[test]
fn clase_programa() {
    let m = con_seccion("programa", "[programa]\nnombre = { es = \"Servidor\" }\nbusca = [\"mp.py\"]\ncon = \"python\"\nargumentos = [\"--host\", \"{mi_ip}\"]\nlisto = \"Listening\"").unwrap();
    assert_eq!(
        m.para_mostrar(Idioma::Es, false).permisos[1],
        Permiso::AbrirPrograma {
            nombre: "Servidor".into(),
            busca: vec!["mp.py".into()],
            linea: Some("--host {mi_ip}".into()),
        }
    );
    for (busca, con, campo) in [
        ("a.exe", "", "bien"),
        ("servidor", "", "bien"),
        ("a.jar", "con = \"java\"", "bien"),
        ("a.bat", "", "programa.busca[0]"),
        ("a.CMD", "", "programa.busca[0]"),
        ("a.ps1", "", "programa.busca[0]"),
        ("a.py", "", "programa.busca[0]"),
        ("a.exe", "con = \"python\"", "programa.busca[0]"),
        ("../a.exe", "", "programa.busca[0]"),
        ("a.sh", "con = \"bash\"", "programa.con"),
        ("powershell.exe", "", "programa.busca[0]"),
        ("CMD.exe", "", "programa.busca[0]"),
        ("mshta.exe", "", "programa.busca[0]"),
        ("rundll32.EXE", "", "programa.busca[0]"),
        ("python3.12", "", "programa.busca[0]"),
        ("node", "", "programa.busca[0]"),
        ("env", "", "programa.busca[0]"),
        // Con intérprete, el archivo es el guion de la persona y se puede llamar como sea.
        ("node.js", "con = \"node\"", "bien"),
        ("mi-node-server.exe", "", "bien"),
    ] {
        let r = con_seccion(
            "programa",
            &format!("[programa]\nnombre = {{ es = \"S\" }}\nbusca = [\"{busca}\"]\n{con}"),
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
