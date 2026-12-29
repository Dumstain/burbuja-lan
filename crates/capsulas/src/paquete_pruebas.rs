use super::*;
use crate::tienda::ayuda::{Temporal, zip_con};
use comun::api::Idioma;

const TOML: &str = "format = 1\nid = \"uno\"\nname = \"Uno\"\nauthor = \"A\"\nversion = \"1\"\nlicense = \"MIT\"\nkind = \"recipe\"\n[summary]\nes = \"x\"\n";
const CON_SERVIDOR: &str = "format = 1\nid = \"uno\"\nname = \"Uno\"\nauthor = \"A\"\nversion = \"1\"\nlicense = \"MIT\"\nkind = \"server\"\n[summary]\nes = \"x\"\n[server]\nfile = \"js/s.js\"\nlisten = [\"udp/9000\"]\n";

#[track_caller]
fn zip_falla(entradas: &[(&str, &[u8])], pista: &str) {
    let e = leer_zip("x.burbuja", &zip_con(entradas))
        .and_then(Paquete::nuevo)
        .expect_err("debió rechazarse");
    assert!(e.to_string().contains(pista), "{e} (se esperaba «{pista}»)");
}

#[test]
fn carpeta_y_zip_dan_lo_mismo() {
    let t = Temporal::nueva("igual");
    fs::create_dir_all(t.0.join("js/.git")).unwrap();
    fs::write(t.0.join("capsule.toml"), format!("\u{feff}{CON_SERVIDOR}")).unwrap();
    fs::write(t.0.join("js/s.js"), "1").unwrap();
    fs::write(t.0.join("js/.git/config"), "x").unwrap();
    let a = leer(&t.0).unwrap();
    assert_eq!(a.guion(), Some("1"));
    let ruta = t.0.join("c.burbuja");
    fs::write(&ruta, a.comprimir().unwrap()).unwrap();
    assert_eq!(leer(&ruta).unwrap().archivos, a.archivos);
    // Comprimiendo la carpeta en vez de lo que lleva dentro, como hace casi todo el mundo.
    fs::write(
        &ruta,
        zip_con(&[
            ("uno/", b""),
            ("uno/capsule.toml", CON_SERVIDOR.as_bytes()),
            ("uno/js/", b""),
            ("uno/js/s.js", b"1"),
        ]),
    )
    .unwrap();
    assert_eq!(leer(&ruta).unwrap().archivo("js/s.js"), Some(&b"1"[..]));
}

#[test]
fn una_del_formato_viejo_lo_dice() {
    let viejo = b"formato = 1\nid = \"uno\"\n";
    // Suelta o dentro de su carpeta, como la comprime mucha gente.
    for ruta in ["capsula.toml", "uno/capsula.toml"] {
        let e = leer_zip("x", &zip_con(&[(ruta, viejo)]))
            .and_then(Paquete::nuevo)
            .unwrap_err();
        assert_eq!(
            e.texto(Idioma::Es) + ".",
            "capsula.toml: Es del formato viejo, en español. Pídele la versión nueva a quien la hizo."
        );
        assert_eq!(
            e.texto(Idioma::En) + ".",
            "capsula.toml: It uses the old Spanish format. Ask its author for the new version."
        );
    }
}

#[test]
fn la_huella_es_de_lo_que_se_enciende() {
    let con = |version: &str, orden: &str, demas: &[(&str, &[u8])]| {
        let toml = format!(
            "format = 1\nid = \"uno\"\nname = \"Uno\"\nauthor = \"A\"\nversion = \"{version}\"\nlicense = \"MIT\"\nkind = \"program\"\n[summary]\nes = \"x\"\n[program]\nname = {{ es = \"S\" }}\n{orden}"
        );
        let mut archivos = vec![("capsule.toml", toml.as_bytes())];
        archivos.extend(demas);
        let p = leer_zip("x", &zip_con(&archivos)).and_then(Paquete::nuevo);
        p.unwrap().huella_del_programa().unwrap().to_string()
    };
    let orden = "files = [\"s.exe\"]\nargs = [\"a\", \"b\"]";
    let una = con("1", orden, &[]);
    assert_eq!(con("2", orden, &[]), una, "la versión no cambia la orden");
    for otra in [
        "files = [\"t.exe\"]\nargs = [\"a\", \"b\"]",
        "files = [\"s.exe\"]\nargs = [\"a\", \"c\"]",
        "files = [\"s.exe\"]\nargs = [\"a b\"]",
        "files = [\"s.jar\"]\nrun_with = \"java\"\nargs = [\"a\", \"b\"]",
        "files = [\"s.exe\"]\nargs = [\"a\", \"b\"]\nready = \"ya\"",
    ] {
        assert_ne!(con("1", otra, &[]), una, "{otra}");
    }
    let trae = con("1", orden, &[("x.json", b"1")]);
    assert_ne!(trae, una);
    assert_ne!(con("1", orden, &[("x.json", b"2")]), trae);
    let receta = Paquete::nuevo([("capsule.toml".into(), TOML.into())].into()).unwrap();
    assert_eq!(receta.huella_del_programa(), None);
}

/// Con ella se nombran entre Burbujas de distinta versión: si la cuenta cambia, dejan de reconocerse.
#[test]
fn la_huella_es_de_todo_lo_que_trae() {
    let leida = |v: &[(&str, &[u8])]| leer_comprimida("x", &zip_con(v)).unwrap();
    let toml = TOML.as_bytes();
    let una = leida(&[("capsule.toml", toml), ("a.txt", b"uno"), ("b.txt", b"dos")]);
    assert_eq!(
        blake3::Hash::from(una.huella()).to_hex().as_str(),
        "78b343fc25664ff98c45ccf4de78597c856b79887305b8ea31e8059af0f05ab5"
    );
    // Comprimida por otro programa, en otro orden y dentro de su carpeta.
    let otra_vez = [
        una.comprimir().unwrap(),
        zip_con(&[
            ("uno/b.txt", b"dos"),
            ("uno/a.txt", b"uno"),
            ("uno/capsule.toml", toml),
        ]),
    ];
    for zip in otra_vez {
        assert_eq!(leer_comprimida("x", &zip).unwrap().huella(), una.huella());
    }
    for (a, b) in [
        (("a.txt", &b"unodos"[..]), ("b.txt", &b""[..])),
        (("a.txt", b"uno"), ("c.txt", b"dos")),
        (("a.txt", b"dos"), ("b.txt", b"uno")),
    ] {
        let otra = leida(&[("capsule.toml", toml), a, b]);
        assert_ne!(otra.huella(), una.huella(), "{a:?} {b:?}");
    }
}

#[test]
fn rutas_hostiles() {
    let toml = ("capsule.toml", TOML.as_bytes());
    for ruta in [
        "../fuera.txt",
        "a/../../fuera.txt",
        "/etc/x.txt",
        "//servidor/x.txt",
        "./x.txt",
        "a//x.txt",
        "../",
    ] {
        zip_falla(&[toml, (ruta, b"x")], "se sale de la cápsula");
    }
    for ruta in [
        "C:\\x.txt",
        "C:x.txt",
        "a\\..\\x.txt",
        "x.txt:oculto",
        "x.txt ",
        " x.txt",
        ".oculto.txt",
        "ñ.txt",
        "a\u{0}.txt",
        "x*.txt",
    ] {
        zip_falla(&[toml, (ruta, b"x")], "los nombres de archivo solo llevan");
    }
    for ruta in [
        "CON.txt",
        "nul.js",
        "a/Aux.md",
        "COM1.txt",
        "lpt9.json",
        "con /x.txt",
    ] {
        let e = leer_zip("z", &zip_con(&[toml, (ruta, b"x")]))
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("Windows reserva") || e.contains("solo llevan"),
            "{ruta}: {e}"
        );
    }
    zip_falla(&[toml, ("a/b/c/x.txt", b"x")], "2 carpetas");
    zip_falla(&[toml, ("a/b/c/", b"")], "2 carpetas");
    zip_falla(&[toml, ("X.txt", b"1"), ("x.TXT", b"2")], "repetido");
    for ruta in [
        "juego.exe",
        "x.dll",
        "x.bat",
        "x.lnk",
        "sin_extension",
        "x.js.scr",
    ] {
        zip_falla(&[toml, (ruta, b"x")], "archivos de este tipo");
    }
    assert!(
        leer_zip(
            "z",
            &zip_con(&[toml, ("a/b/x.txt", b"x"), ("LICENSE", b"x")])
        )
        .is_ok()
    );
    zip_falla(&[("otra.txt", b"x")], "capsule.toml");
    zip_falla(&[("capsule.toml", CON_SERVIDOR.as_bytes())], "server.file");
    zip_falla(
        &[
            ("capsule.toml", CON_SERVIDOR.as_bytes()),
            ("js/s.js", b"\xff\xfe"),
        ],
        "UTF-8",
    );
}

#[test]
fn bombas() {
    let toml = ("capsule.toml", TOML.as_bytes());
    // 9 MB de ceros caben en unos cuantos KB comprimidos.
    let ceros = vec![0u8; 9 << 20];
    let bomba = zip_con(&[toml, ("x.txt", &ceros)]);
    assert!(bomba.len() < 64 << 10);
    assert!(leer_zip("z", &bomba).unwrap_err().es.contains("8 MB"));
    // Repartida entre varios.
    let parte = vec![0u8; 3 << 20];
    zip_falla(
        &[
            toml,
            ("a.txt", &parte),
            ("b.txt", &parte),
            ("c.txt", &parte),
        ],
        "8 MB",
    );
    let nombres: Vec<String> = (0..64).map(|i| format!("{i}.txt")).collect();
    let muchos: Vec<(&str, &[u8])> = std::iter::once(toml)
        .chain(nombres.iter().map(|n| (n.as_str(), &b""[..])))
        .collect();
    zip_falla(&muchos, "más de 64");
    assert!(leer_zip("z", &zip_con(&muchos[..64])).is_ok());
    let t = Temporal::nueva("bombas");
    let ruta = t.0.join("grande.burbuja");
    fs::write(&ruta, vec![0u8; (2 << 20) + 1]).unwrap();
    assert!(leer(&ruta).unwrap_err().es.contains("2 MB"));
}

#[test]
fn una_bomba_que_miente_sobre_su_peso() {
    let mut z = zip_con(&[
        ("capsule.toml", TOML.as_bytes()),
        ("x.txt", &vec![0u8; 9 << 20]),
    ]);
    // Se cambia el peso declarado en la cabecera y en el índice: de 9 MB a 1 byte.
    let (viejo, nuevo) = ((9u32 << 20).to_le_bytes(), 1u32.to_le_bytes());
    let mut cambios = 0;
    for i in 0..z.len() - 4 {
        if z[i..i + 4] == viejo {
            z[i..i + 4].copy_from_slice(&nuevo);
            cambios += 1;
        }
    }
    assert!(cambios >= 2);
    assert!(leer_zip("z", &z).is_err());
}

#[test]
fn zips_retorcidos() {
    let bueno = zip_con(&[
        ("capsule.toml", TOML.as_bytes()),
        ("a.txt", b"aaaa"),
        ("b.txt", b"bbbb"),
    ]);
    // Dos entradas con el mismo nombre: el lector solo vería la segunda.
    let mut doble = bueno.clone();
    for i in 0..doble.len() - 5 {
        if &doble[i..i + 5] == b"b.txt" {
            doble[i] = b'a';
        }
    }
    assert!(leer_zip("z", &doble).unwrap_err().es.contains("repetidos"));
    let con_cola = [&bueno[..], b"MZ y un programa escondido"].concat();
    assert!(leer_zip("z", &con_cola).is_err());
    // Cortado o con un byte cambiado: puede salir bien o mal, pero nunca tronar ni inventar archivos.
    for n in 0..bueno.len() {
        assert!(leer_zip("z", &bueno[..n]).is_err(), "cortado en {n}");
        let mut v = bueno.clone();
        v[n] ^= 0x55;
        if let Ok(a) = leer_zip("z", &v) {
            assert!(a.len() <= 3);
        }
    }
}

#[test]
fn enlaces() {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("capsule.toml", SimpleFileOptions::default())
        .unwrap();
    zip.write_all(TOML.as_bytes()).unwrap();
    zip.add_symlink("x.txt", "/etc/passwd", SimpleFileOptions::default())
        .unwrap();
    let z = zip.finish().unwrap().into_inner();
    assert!(leer_zip("z", &z).unwrap_err().es.contains("enlace"));
}

/// Una unión de carpetas se puede crear sin permisos en Windows; en Linux, un enlace.
#[test]
fn enlaces_en_una_carpeta() {
    let t = Temporal::nueva("enlaces");
    let (capsula, ajena) = (t.0.join("capsula"), t.0.join("ajena"));
    fs::create_dir_all(&capsula).unwrap();
    fs::create_dir_all(&ajena).unwrap();
    fs::write(capsula.join("capsule.toml"), TOML).unwrap();
    fs::write(ajena.join("secreto.txt"), "x").unwrap();
    assert!(leer(&capsula).is_ok());
    let enlace = capsula.join("adentro");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&ajena, &enlace).unwrap();
    #[cfg(windows)]
    assert!(
        std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&enlace)
            .arg(&ajena)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(leer(&capsula).unwrap_err().es.contains("enlace"));
}
