use super::*;
use red::Llave;

fn senas() -> Senas {
    Senas::inventadas(Llave::nueva().id(), None, vec![])
}
const SALA: ClaveSala = [5; 16];
fn llave(n: u8) -> Llave {
    Llave::de_bytes(&[n; 32])
}
fn ficha(n: u8, lugar: u8) -> Ficha {
    let senas = senas();
    Ficha {
        id: llave(n).id(),
        nombre: format!("P{n}"),
        foto: Foto::default(),
        lugar,
        turno: n.into(),
        firma: Firma::nueva(&llave(n), &SALA, llave(1).id(), senas.id()),
        senas,
        como: Como::default(),
    }
}
fn lista(gente: Vec<Ficha>) -> Lista {
    Lista { version: 1, gente }
}

#[test]
fn listas_tramposas() {
    let comprobar = |l: Lista| l.comprobar(llave(1).id(), &SALA, |_| false);
    let buena = lista(vec![ficha(1, 1), ficha(2, 2), ficha(3, 9)]);
    assert!(comprobar(buena.clone()).is_some());
    let mut repetida = buena.clone();
    repetida.gente[2].senas = repetida.gente[1].senas.clone();
    repetida.gente[2].firma = Firma::nueva(
        &llave(3),
        &SALA,
        llave(1).id(),
        repetida.gente[2].senas.id(),
    );
    // El anfitrión pone un cable suyo a nombre de alguien que no vino, con la firma que sí puede hacer: la propia.
    let mut suplantada = buena.clone();
    let cable = senas();
    suplantada.gente[2].firma = Firma::nueva(&llave(1), &SALA, llave(1).id(), cable.id());
    suplantada.gente[2].senas = cable;
    for (que, mala) in [
        ("vacía", lista(vec![])),
        ("sin anfitrión", lista(vec![ficha(2, 2)])),
        (
            "alguien se sienta en su lugar",
            lista(vec![ficha(1, 5), ficha(2, 1)]),
        ),
        (
            "lugar repetido",
            lista(vec![ficha(1, 1), ficha(2, 2), ficha(3, 2)]),
        ),
        (
            "persona repetida",
            lista(vec![ficha(1, 1), ficha(2, 2), ficha(2, 3)]),
        ),
        ("lugar 0", lista(vec![ficha(1, 1), ficha(2, 0)])),
        ("lugar 255", lista(vec![ficha(1, 1), ficha(2, 255)])),
        ("mismo cable", repetida),
        ("alguien que no vino", suplantada),
        (
            "17 personas",
            lista((1..=17).map(|n| ficha(n, n)).collect()),
        ),
    ] {
        assert!(comprobar(mala).is_none(), "{que}");
    }
    assert!(comprobar(lista((1..=16).map(|n| ficha(n, n)).collect())).is_some());
    let mut sucia = lista(vec![ficha(1, 1), ficha(2, 2)]);
    sucia.gente[1].nombre = "\u{202e}\u{200b}".into();
    assert_eq!(comprobar(sucia).unwrap().gente[1].nombre, "");
}

#[test]
fn lo_que_cuenta_otro_llega_limpio_y_acotado() {
    let paso = |es: &str| PasoContado {
        es: es.into(),
        en: String::new(),
        copiar: Some("\u{7}".into()),
    };
    let mut pasos = vec![paso("uno\u{202e}\n dos"), paso("\u{0}")];
    pasos.extend((0..100).map(|_| paso(&"x".repeat(5000))));
    let c = CapsulaContada {
        id: "x".into(),
        nombre: "Cometa".into(),
        pasos,
        grupos: vec![Ipv4Addr::LOCALHOST; 90],
        servidor: None,
        directa: false,
    };
    let c = c.comprobar().unwrap();
    assert_eq!(
        c.pasos(true)[0],
        Paso {
            texto: "uno  dos".into(),
            copiar: None,
            a_mano: false
        }
    );
    assert!(c.pasos.len() < 30 && c.grupos.len() == 8 && c.pasos[1].es.len() == TOPE_PASO);
    assert_eq!(
        FichaJuego {
            nombre: " ".into(),
            ..FichaJuego::default()
        }
        .comprobar(),
        None
    );
    assert_eq!(
        EstoyEn::MiSala {
            gente: 255,
            juego: Some("\u{0}".into())
        }
        .presencia(),
        Presencia::Anfitrion {
            gente: 16,
            juego: None
        }
    );
}

#[test]
fn direcciones_mentirosas() {
    let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
    let buenas = vec![ip("26.10.20.30"), ip("172.20.16.1"), ip("192.168.1.40")];
    assert_eq!(otras_limpias(buenas.clone()), Some(buenas.clone()));
    for mala in [
        "8.8.8.8",
        "127.0.0.1",
        "169.254.1.1",
        "224.0.2.60",
        "0.0.0.0",
        "255.255.255.255",
        "172.32.0.1",
        "100.128.0.1",
        "27.0.0.1",
    ] {
        let v = vec![buenas[0], ip(mala)];
        assert_eq!(otras_limpias(v), None, "{mala}");
    }
    assert_eq!(otras_limpias(vec![buenas[0]; 2]), None, "repetida");
    let muchas = |n: u32| (0..n).map(|n| Ipv4Addr::from((10 << 24) + n)).collect();
    assert!(otras_limpias(muchas(8)).is_some());
    assert!(otras_limpias(muchas(300)).is_none());

    let todas = |v: Vec<u8>| todas_limpias(v.into_iter().map(|l| (l, muchas(2))).collect());
    assert_eq!(todas(vec![1, 2, 9]).unwrap().len(), 3);
    assert!(todas(vec![1, 2, 2]).is_none() && todas(vec![0]).is_none());
    assert!(todas((1..=17).collect()).is_none());
    assert!(todas_limpias(vec![(1, buenas), (2, vec![ip("8.8.8.8")])]).is_none());
}

/// Lo que escribía la 0.1.2 para [`de_la_012`], sacado con su propio código.
const ESCRITO_POR_LA_012: [&str; 18] = [
    "0001018139770ea87d175f56a35466c34c7ecccb8d8a91b4ee37a25df60f5b8fc9b3940250320b666967757261\
     3a676f74610502fd1724385aa0c75b64fb78cd602fa1d991fdebf76b13c58ed702eac835e9f618011568747470\
     733a2f2f6661726f2e6578616d706c652f0100cb007107d1220000000000000000000000000000000075ed9d5e\
     258d4f7222e4e0a45af94e1673ed75b54ec91507a469467087b91b7055f1b6ee0892a3aabb135a7eb9f1322f72\
     66cf257831595d30186404b4a5ff08010000",
    "010106436f6d65746101e003010a636f6d6574612e65786501",
    "020106636f6d65746106436f6d6574610105456e747261044a6f696e010d3139322e3136382e3231332e3101e0\
     00023c010101",
    "03",
    "04010501ac02",
    "0505025961",
    "06",
    "07",
    "08000001",
    "09025961",
    "0a",
    "0b05018407",
    "0c0303030303030303030303030303030303030303030303030303030303030303",
    "0d0303030303030303030303030303030303030303030303030303030303030303030102ff",
    "0e010504040404040404040404040404040404",
    "0f050175ed9d5e258d4f7222e4e0a45af94e1673ed75b54ec91507a469467087b91b7055f1b6ee0892a3aabb13\
     5a7eb9f1322f7266cf257831595d30186404b4a5ff08",
    "1001c0a80128",
    "11010501c0a80128",
];

/// Uno de cada mensaje que ya conocía la 0.1.2, en su orden.
fn de_la_012() -> [MsjSala; 18] {
    let cable = llave(9).id();
    let firma = Firma::nueva(&llave(2), &SALA, llave(1).id(), cable);
    let directas = vec![([203, 0, 113, 7], 4433).into()];
    let ficha = Ficha {
        senas: Senas::inventadas(cable, Some("https://faro.example/"), directas),
        firma,
        como: Como {
            con_tarjeta: true,
            ..Como::default()
        },
        ..ficha(2, 5)
    };
    let otra_tarjeta = Ipv4Addr::new(192, 168, 1, 40);
    [
        MsjSala::Lista(lista(vec![ficha])),
        MsjSala::Juego(Some(FichaJuego {
            nombre: "Cometa".into(),
            steam: Some(480),
            ejecutable: Some("cometa.exe".into()),
            en_marcha: true,
        })),
        MsjSala::Capsula(Some(CapsulaContada {
            id: "cometa".into(),
            nombre: "Cometa".into(),
            pasos: vec![PasoContado {
                es: "Entra".into(),
                en: "Join".into(),
                copiar: Some("192.168.213.1".into()),
            }],
            grupos: vec![Ipv4Addr::new(224, 0, 2, 60)],
            servidor: Some(ServidorContado::Listo),
            directa: true,
        })),
        MsjSala::AJugar,
        MsjSala::Tramos(vec![Tramo {
            lugar: 5,
            directo: true,
            ms: 300,
        }]),
        MsjSala::Dijo {
            lugar: 5,
            texto: "Ya".into(),
        },
        MsjSala::Fuera,
        MsjSala::Revento,
        MsjSala::Yo(Como {
            jugando: true,
            ..Como::default()
        }),
        MsjSala::Digo("Ya".into()),
        MsjSala::Adios,
        MsjSala::Oi {
            de: 5,
            para: 1,
            numero: 900,
        },
        MsjSala::DameImagen([3; 32]),
        MsjSala::Imagen([3; 32], vec![1, 2, 255]),
        MsjSala::Reto {
            de: 1,
            para: 5,
            reto: [4; 16],
        },
        MsjSala::SigoAqui {
            de: 5,
            para: 1,
            firma,
        },
        MsjSala::TambienSoy(vec![otra_tarjeta]),
        MsjSala::Tambien(vec![(5, vec![otra_tarjeta])]),
    ]
}

/// Va y vuelve por esos bytes exactos, y no por otros.
#[track_caller]
fn se_escribe<M: Serialize + for<'a> Deserialize<'a>>(m: &M, hex: &str) {
    let escribir = |m: &M| -> String {
        let bytes = postcard::to_allocvec(m).unwrap();
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    };
    assert_eq!(escribir(m), hex);
    let par = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).map(par).collect();
    assert_eq!(escribir(&postcard::from_bytes(&bytes).unwrap()), hex);
}

/// Quien no se ha actualizado tiene que seguir entendiéndose con quien sí.
#[test]
fn los_mensajes_de_la_012_no_cambian() {
    for (m, hex) in de_la_012().iter().zip(ESCRITO_POR_LA_012) {
        se_escribe(m, hex);
    }
}

/// Los nuevos van al final: una versión anterior no los conoce, los pasa por alto y entiende todo lo demás.
#[test]
fn los_mensajes_nuevos_van_al_final() {
    let huella = "03".repeat(32);
    let aloja = Alojando {
        lugar: 5,
        lista: true,
    };
    for (m, hex) in [
        (MsjSala::Alojo(Alojar::No), "1200".into()),
        (MsjSala::Alojo(Alojar::Quiero), "1201".into()),
        (MsjSala::Alojo(Alojar::Lista), "1202".into()),
        (MsjSala::Aloja(None), "1300".into()),
        (MsjSala::Aloja(Some(aloja)), "13010501".into()),
        (
            MsjSala::Ofrece(oferta()),
            format!("1406636f6d65746106436f6d65746105312e302e30{huella}dc0b"),
        ),
        (MsjSala::DameCapsula([3; 32]), format!("15{huella}")),
        (
            MsjSala::Llevate([3; 32], vec![1, 2, 255]),
            format!("16{huella}030102ff"),
        ),
        (MsjSala::YaLaTengo([3; 32]), format!("17{huella}")),
        (MsjSala::Traigo(Traigo::default()), "1800000000".into()),
        (
            MsjSala::Traen(vec![(5, traigo())]),
            "190105010432363132010647414c4530310002044d656c650103416e6101010802010500".into(),
        ),
        (MsjSala::Atajo(Id([3; 32])), format!("1a{huella}")),
        (MsjSala::PorElFaro(true), "1b01".into()),
    ] {
        se_escribe(&m, &hex);
    }
    // El de la puerta, el 15.
    let distancias = MsjPuerta::Distancias(vec![("https://a.org/".into(), 290)]);
    se_escribe(&distancias, "0f010e68747470733a2f2f612e6f72672fa202");
}

fn oferta() -> OfertaContada {
    OfertaContada {
        id: "cometa".into(),
        nombre: "Cometa".into(),
        version: "1.0.0".into(),
        huella: [3; 32],
        peso: 1500,
    }
}

#[test]
fn una_oferta_llega_limpia_o_no_llega() {
    assert_eq!(oferta().comprobar(), Some(oferta()));
    let con = |cambia: fn(&mut OfertaContada)| {
        let mut o = oferta();
        cambia(&mut o);
        o.comprobar()
    };
    let larga = con(|o| {
        (o.id, o.nombre) = (
            "x".repeat(5000),
            format!("\u{202e}Cometa\n{}", "y".repeat(5000)),
        );
        (o.version, o.peso) = ("9".repeat(5000), TOPE_CAPSULA as u32);
    });
    let larga = larga.unwrap();
    assert!(larga.nombre.starts_with("Cometa y"));
    assert_eq!(
        [&larga.id, &larga.nombre, &larga.version].map(String::len),
        [40, 60, 20]
    );
    for (que, mala) in [
        ("sin id", con(|o| o.id = "\u{200b}".into())),
        ("sin nombre", con(|o| o.nombre = " \u{0} ".into())),
        ("vacía", con(|o| o.peso = 0)),
        ("no cabe", con(|o| o.peso = TOPE_CAPSULA as u32 + 1)),
    ] {
        assert_eq!(mala, None, "{que}");
    }
}

/// Un mensaje más grande que esto corta el cable de quien lo recibe.
#[test]
fn la_capsula_mas_pesada_cabe_en_un_mensaje() {
    let m = MsjSala::Llevate([255; 32], vec![255; TOPE_CAPSULA]);
    let largo = postcard::to_allocvec(&m).unwrap().len();
    let cabe = red::Limites::default().mensaje_amigo;
    assert!(largo <= cabe, "{largo} de {cabe}");
}

/// Lo más grande que manda el anfitrión cabe de sobra en un mensaje entre conocidos (256 KB).
#[test]
fn caben_en_un_mensaje() {
    let mut l = lista((1..=16).map(|n| ficha(n, n)).collect());
    let directas: Vec<std::net::SocketAddr> = (0..16)
        .map(|n| ([0x2001, 0xdb8, 0, 0, 0, 0, 0, n], 60000).into())
        .collect();
    let puente = format!("https://{}.org/", "a".repeat(180));
    for f in &mut l.gente {
        f.senas = Senas::inventadas(Llave::nueva().id(), Some(&puente), directas.clone());
        f.nombre = "ñ".repeat(24);
    }
    let largo = postcard::to_allocvec(&MsjSala::Lista(l)).unwrap().len();
    assert!((4096..64 << 10).contains(&largo), "{largo}");
}

fn traigo() -> Traigo {
    Traigo {
        version: Some("2612".into()),
        disco: Some(Disco {
            id: "GALE01".into(),
            numero: 0,
            revision: 2,
            titulo: "Mele".into(),
        }),
        apodo: Some("Ana".into()),
        sala: Some(SalaDelEmulador {
            ronda: Ronda::Jugando,
            bufer: 8,
            dentro: vec![1, 5],
            bloqueada: false,
        }),
    }
}

#[test]
fn lo_que_trae_otro_llega_limpio_o_como_que_no_se_sabe() {
    assert_eq!(traigo().comprobar(), traigo());
    for (version, vale) in [
        ("2603a", true),
        ("5.0-21449", true),
        (&"9".repeat(20), true),
        ("", false),
        (&"9".repeat(21), false),
        ("2612 beta", false),
        ("C:\\Dolphin", false),
        ("26\u{202e}12", false),
    ] {
        let t = Traigo {
            version: Some(version.into()),
            ..traigo()
        };
        let quedo = t.comprobar();
        assert_eq!(quedo.version.is_some(), vale, "{version}");
        assert_eq!(quedo.disco, traigo().disco);
    }
    let con = |cambia: fn(&mut Disco)| {
        let mut t = traigo();
        cambia(t.disco.as_mut().unwrap());
        t.comprobar().disco
    };
    for malo in [
        con(|d| d.id = "GALE0".into()),
        con(|d| d.id = "GALE012".into()),
        con(|d| d.id = "GAL/01".into()),
        con(|d| d.id = "ñññ".into()),
    ] {
        assert_eq!(malo, None);
    }
    let largo = con(|d| d.titulo = format!("\u{202e}Mele\n{}", "y".repeat(5000)));
    let titulo = largo.unwrap().titulo;
    assert!(titulo.starts_with("Mele y") && titulo.len() == NOMBRE_JUEGO);
    let mut lento = traigo();
    lento.apodo = Some(format!("\u{202e}{}", "z".repeat(5000)));
    lento.sala = lento.sala.map(|s| SalaDelEmulador {
        bufer: 255,
        dentro: vec![1; 5000],
        ..s
    });
    let lento = lento.comprobar();
    assert_eq!(lento.apodo, Some("z".repeat(TOPE_APODO)));
    let sala = lento.sala.unwrap();
    assert_eq!((sala.bufer, sala.dentro.len()), (99, TOPE_GENTE));

    let todos = |lugares: Vec<u8>| {
        let de_cada_quien = lugares.into_iter().map(|l| (l, traigo()));
        traen_limpio(de_cada_quien.collect())
    };
    assert_eq!(todos(vec![1, 2, 9]).unwrap().len(), 3);
    for malos in [vec![0], vec![255], vec![1, 2, 2], (1..=17).collect()] {
        assert_eq!(todos(malos), None);
    }
}
