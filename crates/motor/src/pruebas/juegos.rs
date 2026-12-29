use super::{intruso::*, *};
use crate::mensajes::{Como, MsjSala};
use comun::api::{Ajustes, ClaseCapsula, Codigo, EstadoServidor, Idioma, Respuesta};
use std::net::UdpSocket;

fn con_juegos(nombre: &str, v: &[(&str, &str, Option<u32>)]) -> Nodo {
    let n = Nodo::nuevo(nombre);
    for (nombre, programa, steam) in v {
        n.juegos.poner(nombre, programa, *steam);
    }
    n.bien(Orden::BuscarJuegos);
    assert_eq!(n.estado().juegos.len(), v.len());
    n
}
fn puesto(n: &Nodo) -> Option<comun::api::JuegoEnSala> {
    n.estado().sala.as_ref()?.juego.clone()
}

#[test]
fn proponer_reconocer_y_jugar() {
    let ana = con_juegos(
        "Ana",
        &[
            ("Blur", "Blur.exe", Some(42640)),
            ("Otro", "otro.exe", None),
        ],
    );
    let beto = con_juegos("Beto", &[("Blur (copia)", "BLUR.EXE", None)]);
    let caro = con_juegos("Caro", &[("Mi carpeta rara", "x.exe", None)]);
    sala_de(&[&ana, &beto, &caro]);
    assert_eq!(
        beto.pedir(Orden::Jugar).unwrap_err().codigo,
        Codigo::Interno
    );
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    beto.espera("reconocerlo por el programa", |e| {
        e.sala
            .as_ref()
            .unwrap()
            .juego
            .as_ref()
            .is_some_and(|j| j.mio.as_deref() == Some("falso:Blur (copia)"))
    });
    caro.espera("saber cuál es", |e| {
        e.sala
            .as_ref()
            .unwrap()
            .juego
            .as_ref()
            .is_some_and(|j| j.nombre == "Blur")
    });
    assert_eq!(puesto(&caro).unwrap().mio, None);
    assert_eq!(
        caro.pedir(Orden::Jugar).unwrap_err().codigo,
        Codigo::JuegoNoEsta
    );
    // Dice cuál de los suyos es, y se le recuerda.
    caro.bien(Orden::ElegirJuego("falso:Mi carpeta rara".into()));

    // La cápsula de Blur se puso sola, y sus pasos llegan a todos con la dirección de cada quien.
    let capsula = |n: &Nodo| n.estado().sala.as_ref().unwrap().capsula.clone();
    assert_eq!(capsula(&ana).unwrap().id, "blur");
    beto.espera("la cápsula", |e| {
        e.sala
            .as_ref()
            .unwrap()
            .capsula
            .as_ref()
            .is_some_and(|c| !c.pasos.is_empty())
    });

    beto.bien(Orden::Listo(true));
    ana.espera("listo", |_| ana.miembro(beto.id()).unwrap().listo);
    ana.bien(Orden::Jugar);
    for n in [&beto, &caro] {
        n.suceso("a jugar", |s| *s == Suceso::AJugar);
        n.bien(Orden::Jugar);
    }
    ana.espera("todos jugando", |e| {
        e.sala.as_ref().unwrap().gente.iter().all(|m| m.jugando)
    });
    assert!(puesto(&ana).unwrap().abierto && puesto(&beto).unwrap().en_marcha);
    assert!(ana.estado().juegos.iter().any(|j| j.usado.is_some()));
    // Otra vez «jugar» con todo abierto no abre otro ni vuelve a avisar.
    ana.bien(Orden::Jugar);
    assert_eq!(ana.juegos.0.historia.lock().unwrap().len(), 1);
    assert_eq!(beto.hubo(|s| *s == Suceso::AJugar), 1);

    ana.juegos.cerrar();
    beto.espera("acabó", |e| {
        !e.sala.as_ref().unwrap().juego.as_ref().unwrap().en_marcha
    });
    ana.bien(Orden::QuitarJuego);
    beto.espera("sin juego", |e| {
        let s = e.sala.as_ref().unwrap();
        s.juego.is_none() && s.capsula.is_none() && !s.listo
    });
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    caro.espera("recordar cuál era", |e| {
        e.sala
            .as_ref()
            .unwrap()
            .juego
            .as_ref()
            .is_some_and(|j| j.mio.as_deref() == Some("falso:Mi carpeta rara"))
    });
}

/// Lo abre en Steam: la sala se entera igual que si hubiera tocado «Jugar».
#[test]
fn el_juego_abierto_por_fuera_anuncia_la_partida() {
    let ana = con_juegos(
        "Ana",
        &[("Blur", "Blur.exe", None), ("Otro", "o.exe", None)],
    );
    let beto = con_juegos("Beto", &[("Blur", "Blur.exe", None)]);
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    beto.espera("el juego", |_| puesto(&beto).is_some());
    let empezo = |n: &Nodo| puesto(n).unwrap().en_marcha;
    // Otro de los míos no es asunto de la sala.
    ana.juegos.aparece("Otro");
    thread::sleep(Duration::from_secs(1));
    assert!(!empezo(&ana) && !empezo(&beto));
    for vez in 1..=2 {
        ana.juegos.aparece("Blur");
        for n in [&ana, &beto] {
            n.espera("la partida", |_| empezo(n));
            n.espera("«a jugar»", |_| n.hubo(|s| *s == Suceso::AJugar) == vez);
        }
        assert!(puesto(&ana).unwrap().abierto && !puesto(&beto).unwrap().abierto);
        ana.juegos.cerrar();
        for n in [&ana, &beto] {
            n.espera("que terminó", |_| !empezo(n));
        }
    }
    // Lo abrió por fuera mientras Windows pregunta, y a la pregunta le dice que no: el juego sigue abierto.
    *ana.juegos.0.pregunta.lock().unwrap() = Duration::from_secs(1);
    *ana.juegos.0.sin_permiso.lock().unwrap() = true;
    let pedido = ana.mandar(Orden::Jugar);
    ana.juegos.aparece("Blur");
    ana.espera("verlo abierto", |_| puesto(&ana).unwrap().abierto);
    pedido.recv_timeout(PACIENCIA).unwrap().unwrap_err();
    assert!(empezo(&ana));
    assert!(ana.juegos.0.historia.lock().unwrap().is_empty());
}

/// Pasa el tiempo de mirar los juegos por lo menos una vez más.
fn que_mire(n: &Nodo) {
    let miradas = || *n.juegos.0.miradas.lock().unwrap();
    let hasta = miradas() + 2 * n.estado().juegos.len();
    n.espera("que mire sus juegos", |_| miradas() >= hasta);
}
fn cual(n: &Nodo) -> Option<String> {
    puesto(n).map(|j| j.nombre)
}

#[test]
fn sin_juego_elegido_el_que_se_abre_es_el_de_la_sala() {
    let ana = con_juegos(
        "Ana",
        &[("Blur", "Blur.exe", None), ("Otro", "o.exe", None)],
    );
    let beto = con_juegos(
        "Beto",
        &[("Blur", "Blur.exe", None), ("Otro", "o.exe", None)],
    );
    // Ese ya corría.
    ana.juegos.aparece("Otro");
    thread::sleep(Duration::from_secs(1));
    assert_eq!(
        *ana.juegos.0.miradas.lock().unwrap(),
        0,
        "fuera de una sala no se mira nada"
    );
    sala_de(&[&ana, &beto]);
    que_mire(&ana);
    assert_eq!(cual(&ana), None);

    // Lo que abre un invitado no se le cuenta a nadie.
    beto.juegos.aparece("Blur");
    thread::sleep(Duration::from_millis(1500));
    assert_eq!((cual(&ana), cual(&beto)), (None, None));
    assert!(!ana.miembro(beto.id()).unwrap().jugando);
    assert_eq!(*beto.juegos.0.miradas.lock().unwrap(), 0);
    beto.juegos.cerrar();

    ana.juegos.aparece("Blur");
    beto.espera("la partida", |_| puesto(&beto).is_some_and(|j| j.en_marcha));
    beto.suceso("a jugar", |s| *s == Suceso::AJugar);
    assert_eq!(cual(&beto).as_deref(), Some("Blur"));
    assert!(puesto(&ana).unwrap().abierto);

    // Lo quita sin cerrarlo: no se vuelve a poner solo.
    ana.bien(Orden::QuitarJuego);
    que_mire(&ana);
    assert_eq!(cual(&ana), None);
    // Hasta que cierra y abre otra vez. El que ya corría también vale así.
    ana.juegos.cerrar();
    que_mire(&ana);
    ana.juegos.aparece("Otro");
    beto.espera("el otro", |_| cual(&beto).as_deref() == Some("Otro"));

    // Ya hay uno: abrir otro no lo cambia, ni aunque el de la sala se cierre.
    ana.juegos.aparece("Blur");
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(cual(&ana).as_deref(), Some("Otro"));
    ana.juegos.cerrar();
    ana.espera("que se cierre", |_| !puesto(&ana).unwrap().abierto);
    ana.juegos.aparece("Blur");
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(cual(&ana).as_deref(), Some("Otro"));
    assert!(!puesto(&beto).unwrap().en_marcha);
}

#[test]
fn de_dos_que_se_abren_a_la_vez_gana_el_que_mas_se_usa() {
    let ana = con_juegos(
        "Ana",
        &[("Alfa", "a.exe", None), ("Blur", "Blur.exe", None)],
    );
    ana.bien(Orden::AbrirSala);
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    ana.bien(Orden::Jugar);
    ana.espera("abierto", |_| puesto(&ana).unwrap().abierto);
    ana.bien(Orden::QuitarJuego);
    ana.juegos.cerrar();
    que_mire(&ana);
    {
        let mut abiertos = ana.juegos.0.abiertos.lock().unwrap();
        abiertos.extend(["falso:Alfa", "falso:Blur"].map(String::from));
    }
    ana.espera("elegir uno", |_| puesto(&ana).is_some());
    assert_eq!(cual(&ana).as_deref(), Some("Blur"));
    // El otro ya estaba abierto: no toma su lugar.
    ana.bien(Orden::QuitarJuego);
    que_mire(&ana);
    assert_eq!(cual(&ana), None);

    // Tampoco uno que se agrega a la lista cuando ya corría.
    ana.juegos.poner("Nuevo", "n.exe", None);
    ana.juegos.aparece("Nuevo");
    ana.bien(Orden::BuscarJuegos);
    que_mire(&ana);
    assert_eq!(cual(&ana), None);
}

#[test]
fn el_invitado_que_abre_antes_ya_cuenta() {
    let ana = con_juegos("Ana", &[("Blur", "Blur.exe", None)]);
    let beto = con_juegos(
        "Beto",
        &[("Blur", "Blur.exe", None), ("Otro", "o.exe", None)],
    );
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    beto.espera("el juego", |_| puesto(&beto).is_some());
    beto.juegos.aparece("Otro");
    thread::sleep(Duration::from_secs(1));
    assert!(
        !ana.miembro(beto.id()).unwrap().jugando,
        "no es el de la sala"
    );
    beto.juegos.aparece("Blur");
    ana.espera("verlo jugar", |_| ana.miembro(beto.id()).unwrap().jugando);
    let j = puesto(&beto).unwrap();
    assert!(j.abierto && !j.en_marcha, "nadie ha dicho «a jugar»");
    assert!(!puesto(&ana).unwrap().en_marcha);
    beto.juegos.cerrar();
    ana.espera("verlo volver", |_| !ana.miembro(beto.id()).unwrap().jugando);
}

/// Quien trae la versión anterior oye lo mismo de siempre, y lo que él dice se entiende igual.
#[test]
fn con_un_invitado_de_antes_no_hay_mensajes_nuevos() {
    let ana = con_juegos("Ana", &[("Blur", "Blur.exe", None)]);
    let enlace = abrir(&ana);
    let zoe = Intruso::nuevo();
    let dentro = zoe.entrar(&ana, &enlace);
    let oye = || {
        let siguiente = async {
            loop {
                match dentro.enlace.control().recibir().await.unwrap() {
                    MsjSala::Juego(j) => return j.map(|j| j.en_marcha),
                    MsjSala::AJugar => return Some(true),
                    _ => {}
                }
            }
        };
        a_tiempo(PACIENCIA, siguiente).expect("nunca llegó")
    };
    assert_eq!(oye(), None, "al llegar, sin juego");
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    assert_eq!(oye(), Some(false));
    let como = Como {
        jugando: true,
        ..Como::default()
    };
    manda_en_sala(&dentro.enlace, &MsjSala::Yo(como));
    ana.espera("verla jugar", |_| ana.miembro(zoe.id()).unwrap().jugando);
    ana.juegos.aparece("Blur");
    assert_eq!(oye(), Some(true));
    ana.juegos.cerrar();
    assert_eq!(oye(), Some(false));
}

#[test]
fn mi_lista_de_juegos() {
    let ana = con_juegos("Ana", &[("Blur", "Blur.exe", None)]);
    ana.bien(Orden::AgregarJuego {
        programa: "C:/y/raro.exe".into(),
        nombre: Some("Raro".into()),
        linea: None,
    });
    assert_eq!(ana.estado().juegos.len(), 2);
    ana.bien(Orden::OlvidarJuego("falso:Blur".into()));
    ana.bien(Orden::BuscarJuegos);
    assert_eq!(
        ana.estado()
            .juegos
            .iter()
            .map(|j| j.nombre.as_str())
            .collect::<Vec<_>>(),
        ["Raro"]
    );
}

/// Una cápsula que dice así cuál es su juego.
pub(super) fn capsula_de(id: &str, juego: &str) -> Carpeta {
    let carpeta = Carpeta::nueva(id);
    let ficha = format!(
        "format = 1\nid = \"{id}\"\nname = \"{id}\"\nauthor = \"yo\"\nversion = \"1\"\nlicense = \"MIT\"\n\
         kind = \"recipe\"\n[summary]\nes = \"Prueba\"\n[game]\n{juego}"
    );
    std::fs::write(carpeta.ruta().join("capsule.toml"), ficha).unwrap();
    carpeta
}

/// A cada cápsula se le dice si me falta su juego, desde que se mira. Dos del mismo emulador no se quitan el suyo, aunque solo una
/// traiga su número de Steam.
#[test]
fn a_que_capsula_le_falta_su_juego() {
    let ana = con_juegos(
        "Ana",
        &[
            ("Emulador", "Emula.exe", Some(77)),
            ("Blur", "BLUR.EXE", None),
        ],
    );
    for (id, juego, falta) in [
        (
            "emula-carreras",
            "steam = [77]\nexecutables = [\"emula.exe\"]",
            false,
        ),
        ("emula-peleas", "executables = [\"emula.exe\"]", false),
        ("nada-dice", "", false),
        ("no-lo-tengo", "executables = [\"otro.exe\"]", true),
        ("tampoco", "steam = [78]", true),
    ] {
        let carpeta = capsula_de(id, juego);
        let mirada = ana.pedir(Orden::MirarCapsula(carpeta.ruta().into()));
        let Ok(Respuesta::Capsula { capsula, .. }) = mirada else {
            panic!("{id}: {mirada:?}")
        };
        assert_eq!(capsula.falta_juego, falta, "{id}, sin instalar");
        ana.bien(Orden::InstalarCapsula(carpeta.ruta().into()));
    }
    let les_falta = || {
        let e = ana.estado();
        let falta = e.capsulas.iter().filter(|c| c.falta_juego);
        falta.map(|c| c.id.clone()).collect::<Vec<_>>()
    };
    let (sin, incluidas) = (
        ["no-lo-tengo", "tampoco"],
        ["cod4", "left-4-dead-2", "minecraft-java", "warcraft-iii"],
    );
    assert_eq!(les_falta(), [&sin[..], &incluidas].concat());
    // Con cada juego que llega o que se quita, se sabe al momento.
    ana.bien(Orden::AgregarJuego {
        programa: "C:/y/Otro.exe".into(),
        nombre: Some("Cualquiera".into()),
        linea: None,
    });
    assert_eq!(les_falta(), [&sin[1..], &incluidas].concat());
    ana.bien(Orden::OlvidarJuego("falso:Emulador".into()));
    let sin_emulador = ["emula-carreras", "emula-peleas", "tampoco"];
    assert_eq!(les_falta(), [&sin_emulador[..], &incluidas].concat());
}

pub(super) fn usar(n: &Nodo, id: &str) {
    n.bien(Orden::UsarCapsula {
        id: id.into(),
        programa: None,
    });
}
fn puesta(n: &Nodo) -> Option<String> {
    n.estado().sala.as_ref()?.capsula.clone().map(|c| c.id)
}
/// El juego de la sala es ese de los suyos.
#[track_caller]
fn es_el_suyo(n: &Nodo, cual: Option<&str>) {
    n.espera(&format!("que sea {cual:?}"), |_| {
        puesto(n).is_some_and(|j| j.mio.as_deref() == cual)
    });
}

/// Con usarla basta: se pone mi juego, aunque no se llame como ella, y cada quien encuentra el suyo.
#[test]
fn usar_una_capsula_pone_su_juego() {
    let ana = con_juegos(
        "Ana",
        &[("Otro", "otro.exe", None), ("El de Ana", "Emula.exe", None)],
    );
    let beto = con_juegos(
        "Beto",
        &[
            ("El de Beto", "emula-qt", None),
            ("Guerra", "x.exe", Some(7940)),
        ],
    );
    let caro = con_juegos("Caro", &[("El de Caro", "EMULA.EXE", None)]);
    let c = capsula_de("cubos", "executables = [\"Emula.exe\", \"emula-qt\"]");
    for n in [&ana, &beto] {
        n.instalar(c.ruta());
    }
    sala_de(&[&ana, &beto, &caro]);
    usar(&ana, "cubos");
    es_el_suyo(&ana, Some("falso:El de Ana"));
    assert_eq!(cual(&ana).as_deref(), Some("El de Ana"));
    es_el_suyo(&caro, Some("falso:El de Caro"));
    // En su sistema el programa se llama distinto: lo dice la cápsula, que también tiene.
    es_el_suyo(&beto, Some("falso:El de Beto"));

    // Había elegido otro: con la cápsula se cambia.
    ana.bien(Orden::ElegirJuego("falso:Otro".into()));
    assert_eq!(puesta(&ana), None);
    usar(&ana, "cubos");
    es_el_suyo(&ana, Some("falso:El de Ana"));

    // Uno que no tengo: con las señas de la cápsula, quien lo tiene lo encuentra y puede alojar.
    usar(&ana, "cod4");
    es_el_suyo(&ana, None);
    assert_eq!(
        cual(&ana).as_deref(),
        Some("Call of Duty 4: Modern Warfare")
    );
    es_el_suyo(&beto, Some("falso:Guerra"));
    es_el_suyo(&caro, None);
    let puede = |n: &Nodo| n.estado().sala.as_ref().unwrap().puedo_alojar;
    assert!(puede(&beto) && !puede(&ana) && !puede(&caro));
    beto.bien(Orden::Alojar);
    ana.espera("a Beto alojando", |e| {
        let aloja = e.sala.as_ref().unwrap().aloja;
        aloja.is_some_and(|a| a.quien == beto.id())
    });
}

/// Si no se supo cuál de los míos es, lo digo: la cápsula se queda, nadie pierde su «listo» y la próxima vez ya se sabe.
#[test]
fn digo_cual_es_el_juego_de_una_capsula() {
    let ana = con_juegos(
        "Ana",
        &[("Blur", "Blur.exe", None), ("Cualquiera", "raro.exe", None)],
    );
    let beto = con_juegos("Beto", &[("Emulador", "Emula.exe", None)]);
    for id in ["cubos", "esferas"] {
        ana.instalar(capsula_de(id, "executables = [\"Emula.exe\"]").ruta());
    }
    sala_de(&[&ana, &beto]);
    usar(&ana, "cubos");
    es_el_suyo(&beto, Some("falso:Emulador"));
    beto.bien(Orden::Listo(true));
    let listo = || ana.miembro(beto.id()).unwrap().listo;
    ana.espera("listo", |_| listo());
    es_el_suyo(&ana, None);
    ana.bien(Orden::ElegirJuego("falso:Cualquiera".into()));
    es_el_suyo(&ana, Some("falso:Cualquiera"));
    assert_eq!(puesta(&ana).as_deref(), Some("cubos"));
    thread::sleep(Duration::from_millis(500));
    es_el_suyo(&beto, Some("falso:Emulador"));
    assert!(listo());

    ana.bien(Orden::SoltarCapsula);
    assert_eq!(puesto(&ana), None, "lo puso la cápsula");
    usar(&ana, "cubos");
    es_el_suyo(&ana, Some("falso:Cualquiera"));

    // El que tiene su propia cápsula es otro juego.
    usar(&ana, "esferas");
    es_el_suyo(&ana, None);
    ana.bien(Orden::ElegirJuego("falso:Blur".into()));
    es_el_suyo(&ana, Some("falso:Blur"));
    assert_eq!(puesta(&ana).as_deref(), Some("blur"));
}

/// Tengo dos para el mismo juego: elegirlo no me quita la que puse.
#[test]
fn elegir_el_juego_no_cambia_la_capsula_que_ya_es_suya() {
    let ana = con_juegos(
        "Ana",
        &[("Emulador", "Emula.exe", None), ("Otro", "o.exe", None)],
    );
    for id in ["cubos", "esferas"] {
        ana.instalar(capsula_de(id, "executables = [\"Emula.exe\"]").ruta());
    }
    ana.bien(Orden::AbrirSala);
    let elegir = |id: &str| ana.bien(Orden::ElegirJuego(format!("falso:{id}")));
    elegir("Emulador");
    assert_eq!(puesta(&ana).as_deref(), Some("cubos"));
    usar(&ana, "esferas");
    es_el_suyo(&ana, Some("falso:Emulador"));
    elegir("Emulador");
    assert_eq!(puesta(&ana).as_deref(), Some("esferas"));
    elegir("Otro");
    assert_eq!(puesta(&ana), None);
}

#[test]
fn capsula_con_servidor() {
    let _turno = TURNO_DE_SALUDO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    let saludo = PathBuf::from(SALUDO);
    let malo = ana
        .pedir(Orden::MirarCapsula(ana.carpeta.ruta().into()))
        .unwrap_err();
    assert!(malo.codigo == Codigo::CapsulaNoSirve && malo.dato.is_some());
    let Respuesta::Capsula { capsula: c, .. } =
        ana.pedir(Orden::MirarCapsula(saludo.clone())).unwrap()
    else {
        panic!()
    };
    assert_eq!((c.id.as_str(), c.clase), ("hello", ClaseCapsula::Servidor));
    assert!(
        ana.estado().capsulas.iter().all(|c| c.id != "hello"),
        "mirar no instala"
    );
    ana.instalar(&saludo);
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::UsarCapsula {
        id: "hello".into(),
        programa: None,
    });
    ana.espera("encendido", |e| {
        e.sala.as_ref().unwrap().capsula.as_ref().unwrap().servidor == Some(EstadoServidor::Listo)
    });
    // A Beto, que no la tiene, le llega todo contado.
    let suya = beto.hasta("los pasos", |e| {
        let c = e.sala.as_ref()?.capsula.clone()?;
        (c.servidor == Some(EstadoServidor::Listo)).then_some(c)
    });
    let ip_ana = ana.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    assert_eq!(
        suya.pasos[0].copiar.as_deref(),
        Some(ip_ana.to_string().as_str())
    );
    assert!(beto.estado().capsulas.iter().all(|c| c.id != "hello"));
    assert_eq!(puesto(&beto).unwrap().nombre, "Hello");

    // El servidor contesta de verdad, y sabe quién está.
    let s = UdpSocket::bind("127.0.0.1:0").unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let estan = |esperados: &str| {
        ana.espera(&format!("que el servidor vea a {esperados}"), |_| {
            s.send_to(b"who", "127.0.0.1:47800").unwrap();
            let mut b = [0; 200];
            let n = s.recv(&mut b).unwrap();
            &b[..n] == esperados.as_bytes()
        });
    };
    estan("Ana, Beto");
    // Siempre están todos: quien llega, quien cambia de nombre y quien ya no.
    let caro = Nodo::nuevo("Caro");
    caro.bien(Orden::AbrirEnlace(
        ana.estado().sala.as_ref().unwrap().enlace.clone().unwrap(),
    ));
    estan("Ana, Beto, Caro");
    caro.bien(Orden::PonerNombre("Carolina".into()));
    ana.bien(Orden::PonerNombre("Anita".into()));
    estan("Anita, Beto, Carolina");
    beto.espera("los nombres nuevos", |e| {
        let gente = &e.sala.as_ref().unwrap().gente;
        gente
            .iter()
            .map(|m| m.nombre.as_str())
            .eq(["Anita", "Carolina"])
    });
    caro.bien(Orden::Salir);
    estan("Anita, Beto");

    ana.bien(Orden::SoltarCapsula);
    beto.espera("sin cápsula", |e| {
        e.sala.as_ref().unwrap().capsula.is_none()
    });
    ana.bien(Orden::QuitarCapsula("hello".into()));
    assert!(ana.estado().capsulas.iter().all(|c| c.id != "hello"));
}

#[test]
fn capsula_que_pide_un_programa() {
    let ana = Nodo::nuevo("Ana");
    let programa = ejemplo();
    let archivo = programa.file_name().unwrap().to_str().unwrap();
    let carpeta = ana.carpeta.ruta().join("prueba-capsula");
    std::fs::create_dir_all(&carpeta).unwrap();
    let instalar = |version: &str, argumento: &str| {
        let ficha = format!(
            "format = 1\nid = \"mio\"\nname = \"Mio\"\nauthor = \"yo\"\nversion = \"{version}\"\nlicense = \"MIT\"\n\
             kind = \"program\"\n[summary]\nes = \"Prueba\"\nen = \"Test\"\n\
             [program]\nfiles = [\"{archivo}\"]\nargs = [\"no\", \"{argumento}\"]\n\
             [program.name]\nes = \"El servidor\"\nen = \"The server\"\n"
        );
        std::fs::write(carpeta.join("capsule.toml"), ficha).unwrap();
        ana.instalar(&carpeta);
    };
    instalar("1.0.0", "sirve");
    let usar = |programa| Orden::UsarCapsula {
        id: "mio".into(),
        programa,
    };
    ana.bien(Orden::AbrirSala);
    ana.espera("abierta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::Abierta
    });
    let sin = ana.pedir(usar(None)).unwrap_err();
    assert_eq!(
        sin.codigo,
        Codigo::CapsulaNoSirve,
        "sin que la persona elija el programa no se corre nada"
    );
    assert!(ana.estado().sala.as_ref().unwrap().capsula.is_none());

    let mirar = |programa: PathBuf| Orden::MirarPrograma {
        id: "mio".into(),
        programa,
    };
    let Respuesta::Programa { orden } = ana.pedir(mirar(programa.clone())).unwrap() else {
        panic!()
    };
    assert!(
        orden.contains(archivo) && orden.contains("sirve"),
        "{orden}"
    );
    assert!(ana.pedir(mirar("C:/otra/cosa.exe".into())).is_err());
    assert!(
        ana.estado().capsulas.iter().all(|c| c.programa.is_none()),
        "mirar no es decir que sí"
    );

    // Este programa se queja de sus argumentos y termina: el servidor se cayó, y se ve por qué.
    ana.bien(usar(Some(programa.clone())));
    ana.espera("caído", |e| {
        e.problema
            .as_ref()
            .is_some_and(|p| p.codigo == Codigo::CapsulaFallo)
    });
    let c = ana.estado().sala.as_ref().unwrap().capsula.clone().unwrap();
    assert_eq!(c.servidor, Some(EstadoServidor::Cayo));
    // Lo que dijo se lee aparte: puede llegar un poco después que el aviso de que terminó.
    ana.espera("lo que dijo el programa", |e| {
        let c = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
        c.is_some_and(|c| c.registro.iter().any(|r| r.contains("Uso:")))
    });
    // El sí queda recordado.
    let recordado = || {
        let e = ana.estado();
        let c = e.capsulas.iter().find(|c| c.id == "mio");
        c.unwrap().programa.clone()
    };
    assert_eq!(recordado(), Some(programa.clone()));
    ana.bien(Orden::SoltarCapsula);
    ana.bien(usar(None));
    ana.bien(Orden::SoltarCapsula);

    // Vale para lo que se enciende, no para el nombre ni la versión de la cápsula.
    instalar("2.0.0", "sirve");
    assert_eq!(recordado(), Some(programa.clone()));
    instalar("2.0.0", "borra");
    assert_eq!(recordado(), None, "ahora correría otra orden");
    ana.bien(Orden::Ajustar(Ajustes {
        idioma: Idioma::En,
        ..Ajustes::default()
    }));
    let sin = ana.pedir(usar(None)).unwrap_err();
    assert_eq!(sin.codigo, Codigo::CapsulaNoSirve);
    assert_eq!(
        sin.dato.as_deref(),
        Some("program: its file has not been picked yet")
    );
    assert!(ana.estado().sala.as_ref().unwrap().capsula.is_none());
}

/// El que puso una cápsula se va con ella; el que eligió la persona, no.
#[test]
fn quitar_la_capsula_se_lleva_el_juego_que_puso() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    let programa = ana.carpeta.ruta().join("cubos.exe");
    std::fs::write(&programa, "x").unwrap();
    sala_de(&[&ana, &beto]);
    let usar = |id: &str| {
        ana.bien(Orden::UsarCapsula {
            id: id.into(),
            programa: None,
        });
    };
    let nombre = |n: &Nodo| puesto(n).map(|j| j.nombre);
    let es = |dice: Option<&str>| {
        beto.espera("el mismo juego", |_| nombre(&beto).as_deref() == dice);
        assert_eq!(nombre(&ana).as_deref(), dice);
    };
    const MINECRAFT: &str = "Minecraft: Java Edition";
    usar("minecraft-java");
    es(Some(MINECRAFT));
    ana.bien(Orden::SoltarCapsula);
    es(None);
    // Cambiar una por otra también.
    usar("minecraft-java");
    usar("cod4");
    es(Some("Call of Duty 4: Modern Warfare"));

    usar("minecraft-java");
    ana.bien(Orden::AgregarJuego {
        programa,
        nombre: Some(MINECRAFT.into()),
        linea: None,
    });
    let mio = ana.hasta("reconocerlo", |_| puesto(&ana)?.mio);
    ana.bien(Orden::ElegirJuego(mio.clone()));
    usar("minecraft-java");
    ana.bien(Orden::SoltarCapsula);
    assert_eq!(puesto(&ana).unwrap().mio, Some(mio));
    es(Some(MINECRAFT));
    let capsula = |n: &Nodo| n.estado().sala.as_ref().unwrap().capsula.is_some();
    beto.espera("sin cápsula", |_| !capsula(&beto));
}
