use super::{
    ayuda::{Temporal, zip_con},
    *,
};

fn capsula(id: &str, version: &str) -> Vec<u8> {
    let toml = format!(
        "format = 1\nid = \"{id}\"\nname = \"N\"\nauthor = \"A\"\nversion = \"{version}\"\nlicense = \"MIT\"\nkind = \"recipe\"\n[summary]\nes = \"x\"\n[game]\nexecutables = [\"IW3MP.exe\", \"{id}.exe\"]\nsteam = [777]\n"
    );
    zip_con(&[("capsule.toml", toml.as_bytes())])
}

#[test]
fn las_incluidas_estan_bien_escritas() {
    let t = Tienda::abrir("no-existe-esta-carpeta");
    let lista = t.listar(Idioma::Es);
    assert_eq!(
        lista.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        [
            "blur",
            "cod4",
            "left-4-dead-2",
            "minecraft-java",
            "warcraft-iii"
        ]
    );
    assert!(lista.iter().all(|c| c.incluida));
    // Blur ya se jugó entre dos casas; las demás dicen que les falta.
    for (idioma, falta) in [
        (Idioma::Es, "Sin probar todavía"),
        (Idioma::En, "Not yet tested"),
    ] {
        for c in t.listar(idioma) {
            assert_eq!(c.resumen.contains(falta), c.id != "blur", "{}", c.id);
        }
    }
    assert_eq!(
        t.dar("minecraft-java").unwrap().manifiesto.grupos,
        [std::net::Ipv4Addr::new(224, 0, 2, 60)]
    );
}

#[test]
fn cod4_y_left_4_dead_2_meten_directo_a_los_invitados() {
    let t = Tienda::abrir("no-existe-esta-carpeta");
    let sala = |soy_anfitrion| crate::DatosSala {
        soy_anfitrion,
        anfitrion: "Ana".into(),
        ip_anfitrion: [192, 168, 213, 1].into(),
        mi_nombre: "Beto".into(),
        mi_ip: [192, 168, 213, 2].into(),
    };
    let lista = t.listar(Idioma::Es);
    let directo = |id: &str| lista.iter().any(|c| c.id == id && c.directa);
    for id in ["blur", "minecraft-java", "warcraft-iii"] {
        assert!(!directo(id), "{id}");
    }
    for (id, direccion) in [
        ("cod4", "192.168.213.1:28960"),
        ("left-4-dead-2", "192.168.213.1:27015"),
    ] {
        let m = &t.dar(id).unwrap().manifiesto;
        assert!(directo(id), "{id}");
        assert_eq!(m.argumentos(&sala(false)), ["+connect", direccion]);
        assert!(m.argumentos(&sala(true)).is_empty(), "él crea la partida");
        // Quien no puede entrar con el botón tiene la misma dirección para pegarla.
        assert!(
            m.pasos(&sala(false), Idioma::Es)
                .iter()
                .any(|p| p.copiar.as_ref().is_some_and(|c| c.ends_with(direccion))),
            "{id}"
        );
    }
}

#[test]
fn instalar_actualizar_y_quitar() {
    let t = Temporal::nueva("tienda");
    let (carpeta, archivo) = (t.0.join("instaladas"), t.0.join("cualquier nombre.burbuja"));
    fs::write(&archivo, capsula("mia", "1")).unwrap();
    let mut tienda = Tienda::abrir(&carpeta);
    assert_eq!(tienda.mirar(&archivo, Idioma::Es).unwrap().id, "mia");
    assert!(!carpeta.exists(), "mirar no debe instalar ni crear nada");
    assert!(!tienda.instalar(&archivo, Idioma::Es).unwrap().incluida);
    fs::write(&archivo, capsula("mia", "2")).unwrap();
    tienda.instalar(&archivo, Idioma::Es).unwrap();
    // Un corte a media instalación y un archivo que se dañó no estorban al volver a abrir.
    fs::write(carpeta.join("otra.nueva"), b"medio").unwrap();
    fs::write(carpeta.join("rota.burbuja"), b"PK").unwrap();
    fs::write(carpeta.join("disfraz.burbuja"), capsula("mia", "3")).unwrap();
    let mut tienda = Tienda::abrir(&carpeta);
    assert!(!carpeta.join("otra.nueva").exists());
    let lista = tienda.listar(Idioma::Es);
    assert_eq!(
        (lista.len(), lista[0].id.as_str(), lista[0].version.as_str()),
        (6, "mia", "2")
    );
    tienda.quitar("mia").unwrap();
    assert!(!carpeta.join("mia.burbuja").exists() && tienda.dar("mia").is_none());
    for malo in ["mia", "blur", "../tienda", ""] {
        assert!(tienda.quitar(malo).is_err(), "{malo}");
    }
}

#[test]
fn una_instalada_del_formato_viejo_no_estorba() {
    let t = Temporal::nueva("vieja");
    let (carpeta, archivo) = (t.0.join("instaladas"), t.0.join("nueva.burbuja"));
    let vieja = b"formato = 1\nid = \"mia\"\n[juego]\nsteam = [777]\n";
    fs::create_dir_all(&carpeta).unwrap();
    fs::write(
        carpeta.join("mia.burbuja"),
        zip_con(&[("capsula.toml", vieja)]),
    )
    .unwrap();
    let mut tienda = Tienda::abrir(&carpeta);
    assert!(tienda.listar(Idioma::Es).iter().all(|c| c.incluida));
    assert!(tienda.dar("mia").is_none() && tienda.para_juego(None, Some(777)).is_none());
    // La nueva, con el mismo id, ocupa su lugar.
    fs::write(&archivo, capsula("mia", "2")).unwrap();
    tienda.instalar(&archivo, Idioma::Es).unwrap();
    let puesta = Tienda::abrir(&carpeta).dar("mia").unwrap();
    assert_eq!(puesta.manifiesto.version, "2");
}

#[test]
fn se_instala_lo_que_se_vio() {
    let t = Temporal::nueva("cambiazo");
    let (carpeta, archivo) = (t.0.join("instaladas"), t.0.join("x.burbuja"));
    fs::write(&archivo, capsula("mia", "1")).unwrap();
    let mut tienda = Tienda::abrir(&carpeta);
    let vista = tienda.revisar(&archivo).unwrap();
    assert_eq!(vista.manifiesto.version, "1");
    fs::write(&archivo, capsula("mia", "2")).unwrap();
    // Puede ser otra tienda abierta sobre la misma carpeta.
    tienda = Tienda::abrir(&carpeta);
    let puesta = tienda.instalar_revisada(vista, Idioma::Es).unwrap();
    assert_eq!(puesta.version, "1");
    assert_eq!(
        Tienda::abrir(&carpeta)
            .dar("mia")
            .unwrap()
            .manifiesto
            .version,
        "1"
    );
    fs::write(&archivo, capsula("blur", "9")).unwrap();
    assert!(tienda.revisar(&archivo).is_err());
    assert!(
        tienda
            .instalar_revisada(leer(&archivo).unwrap(), Idioma::Es)
            .is_err()
    );
}

#[test]
fn nadie_se_hace_pasar_por_una_incluida() {
    let t = Temporal::nueva("impostora");
    let archivo = t.0.join("x.burbuja");
    fs::write(&archivo, capsula("blur", "9")).unwrap();
    let mut tienda = Tienda::abrir(t.0.join("instaladas"));
    assert_eq!(
        tienda.instalar(&archivo, Idioma::Es).unwrap_err().campo,
        "id"
    );
    fs::create_dir_all(t.0.join("instaladas")).unwrap();
    fs::copy(&archivo, t.0.join("instaladas/blur.burbuja")).unwrap();
    assert_eq!(
        Tienda::abrir(t.0.join("instaladas"))
            .dar("blur")
            .unwrap()
            .manifiesto
            .autor,
        "Burbuja"
    );
}

#[test]
fn la_que_manda_otra_persona_se_revisa_igual_que_un_archivo() {
    let t = Temporal::nueva("recibida");
    let carpeta = t.0.join("instaladas");
    let mut tienda = Tienda::abrir(&carpeta);
    let vista = tienda.revisar_recibida(&capsula("mia", "1")).unwrap();
    assert!(!carpeta.exists(), "mirarla no escribe nada");
    let huella = vista.huella();
    tienda.instalar_revisada(vista, Idioma::Es).unwrap();
    assert_eq!(Tienda::abrir(&carpeta).dar("mia").unwrap().huella(), huella);

    let mut cortada = capsula("mia", "2");
    cortada.pop();
    let pesada = vec![0; (2 << 20) + 1];
    for (mala, dice) in [
        (capsula("blur", "9"), "ya viene con Burbuja"),
        (cortada, "no es un .burbuja válido"),
        (b"cualquier cosa".to_vec(), "no es un .burbuja válido"),
        (vec![], "no es un .burbuja válido"),
        (pesada, "pesa más de 2 MB"),
    ] {
        let e = tienda.revisar_recibida(&mala).unwrap_err();
        assert!(e.es.contains(dice), "{e}");
    }
    assert!(tienda.es_incluida("blur") && !tienda.es_incluida("mia"));
}

#[test]
fn reconoce_el_juego() {
    let t = Temporal::nueva("juego");
    let mut tienda = Tienda::abrir(t.0.join("i"));
    let exe = |s: &str| Some(PathBuf::from("juegos").join(s));
    let de = |tienda: &Tienda, e: Option<PathBuf>, s| {
        tienda.para_juego(e.as_deref(), s).map(String::from)
    };
    assert_eq!(de(&tienda, exe("BLUR.EXE"), None).as_deref(), Some("blur"));
    assert_eq!(de(&tienda, None, Some(7940)).as_deref(), Some("cod4"));
    assert_eq!(
        de(&tienda, None, Some(550)).as_deref(),
        Some("left-4-dead-2")
    );
    assert_eq!(
        de(&tienda, exe("Warcraft III.exe"), None).as_deref(),
        Some("warcraft-iii")
    );
    assert_eq!(de(&tienda, exe("otro.exe"), Some(1)), None);
    assert_eq!(de(&tienda, exe("xblur.exe"), None), None);
    let archivo = t.0.join("x.burbuja");
    fs::write(&archivo, capsula("mia", "1")).unwrap();
    tienda.instalar(&archivo, Idioma::Es).unwrap();
    // La instalada gana por archivo, pero el número de Steam manda sobre el nombre.
    assert_eq!(de(&tienda, exe("iw3mp.exe"), None).as_deref(), Some("mia"));
    assert_eq!(
        de(&tienda, exe("iw3mp.exe"), Some(7940)).as_deref(),
        Some("cod4")
    );
    let todas = |s| -> Vec<&str> {
        let v = tienda.de_juego(exe("iw3mp.exe").as_deref(), s);
        v.iter().map(|p| p.manifiesto.id.as_str()).collect()
    };
    assert_eq!(todas(None), ["mia", "cod4"]);
    assert_eq!(todas(Some(7940)), ["cod4"]);
}
