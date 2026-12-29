//! Lo que se dicen las PCs sobre quién aloja, escrito a mano: con versiones viejas y con programas cambiados.
use super::{
    alojar::{abrio, aloja, con_raro, listos, no_puede, puedo, veces, ven},
    directo::instalar,
    intruso::{Dentro, Intruso, SalaFalsa, manda_en_sala},
    presencia::{UN_RATO, entra_beto, llega, llegan},
    *,
};
use crate::mensajes::{
    Alojando, Alojar, CapsulaContada, Como, Ficha, FichaJuego, Lista, MsjSala, OfertaContada,
    ServidorContado,
};
use comun::api::{Aloja, Codigo};
use red::Enlace;

const SOLO_QUIEN_ABRIO: &str = "esta partida solo la aloja quien abrió la burbuja";

/// Lo que de verdad entiende una versión vieja.
#[derive(Debug, PartialEq)]
enum Oye {
    EnMarcha(bool),
    AJugar,
    Capsula {
        id: String,
        directa: bool,
        paso: String,
    },
}
#[track_caller]
fn oye(d: &Dentro, espero: &[Oye]) {
    llegan(&d.enlace, espero, |m| match m {
        MsjSala::Juego(j) => j.map(|j| Oye::EnMarcha(j.en_marcha)),
        MsjSala::AJugar => Some(Oye::AJugar),
        MsjSala::Capsula(c) => c.map(|c| Oye::Capsula {
            id: c.id,
            directa: c.directa,
            paso: c.pasos[0].es.clone(),
        }),
        _ => None,
    });
}
/// Lo que Beto contesta de alojar.
#[track_caller]
fn contesta(e: &Enlace, espero: &[Alojar]) {
    llegan(e, espero, |m| match m {
        MsjSala::Alojo(a) => Some(a),
        _ => None,
    });
}
fn le_toca(lugar: u8, lista: bool) -> MsjSala {
    MsjSala::Aloja(Some(Alojando { lugar, lista }))
}
fn raro(en_marcha: bool) -> MsjSala {
    MsjSala::Juego(Some(FichaJuego {
        nombre: "Raro".into(),
        en_marcha,
        ..FichaJuego::default()
    }))
}

/// Si le llegara la cápsula completa, su Burbuja le daría a su juego la dirección de quien abrió la burbuja, que no es la de la partida.
#[test]
fn a_quien_trae_una_version_vieja_se_le_cuenta_a_su_manera() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    instalar(&ana, "1.0.0", "[\"+entra\", \"{host_ip}\"]");
    let enlace = listos(&[&ana, &beto]);
    let con = |quien: &str, directa: bool| Oye::Capsula {
        id: if directa { "raro" } else { "" }.into(),
        directa,
        // Su botón solo abre el juego: antes que nada se le dice.
        paso: if directa {
            format!("Entra con {quien}, Zoe.")
        } else {
            "Abre tu juego y entra a mano con los pasos de abajo. Si actualizas Burbuja, entras de un toque.".into()
        },
    };
    let (x, y) = (Intruso::nuevo(), Intruso::nuevo());
    let x = x.entrar(&ana, &enlace);
    oye(&x, &[Oye::EnMarcha(false), con("Ana", true)]);
    beto.bien(Orden::Alojar);
    oye(&x, &[Oye::AJugar, con("Beto", false)]);
    // Llega con la partida empezada, y resulta que trae la versión nueva.
    let y = y.entrar(&ana, &enlace);
    oye(&y, &[Oye::EnMarcha(true), con("Beto", false)]);
    manda_en_sala(&y.enlace, &MsjSala::Alojo(Alojar::No));
    oye(&y, &[con("Beto", true)]);

    beto.juegos.cerrar();
    ven(&[&ana, &beto], None);
    for d in [&x, &y] {
        oye(d, &[Oye::EnMarcha(false), con("Ana", true)]);
    }
    ana.bien(Orden::Alojar);
    for d in [&x, &y] {
        oye(d, &[Oye::AJugar]);
    }
}

/// Si no entra directo no hay dirección que cuidar, y sin saber cuál es le cerraría el puerto donde su juego busca los mundos.
#[test]
fn a_una_version_vieja_no_se_le_quita_la_que_se_juega_a_mano() {
    let nodos = ["Ana", "Beto"].map(Nodo::nuevo);
    for n in &nodos {
        n.juegos.poner("Minecraft", "MinecraftLauncher.exe", None);
        n.bien(Orden::BuscarJuegos);
    }
    let [ana, beto] = &nodos;
    let enlace = sala_de(&[ana, beto]);
    ana.bien(Orden::ElegirJuego("falso:Minecraft".into()));
    beto.espera("poder alojar", |_| puedo(beto));
    let zoe = Intruso::nuevo().entrar(ana, &enlace);
    beto.bien(Orden::Alojar);
    let cuentan = |quien: &'static str| {
        move |m| match m {
            MsjSala::Capsula(Some(c)) => {
                let de_quien = c.pasos.iter().any(|p| p.es.contains(quien));
                de_quien.then_some((c.id, c.directa))
            }
            _ => None,
        }
    };
    let suya = ("minecraft-java".to_string(), false);
    llegan(&zoe.enlace, &[suya], cuentan("Beto"));
}

#[test]
fn en_una_burbuja_de_antes_aloja_quien_la_abrio() {
    let beto = con_raro("Beto");
    instalar(&beto, "1.0.0", "[\"+entra\", \"{host_ip}\"]");
    let x = Intruso::nuevo();
    let s = SalaFalsa::con_invitado(&x, &beto);
    let (enlace, yo, el) = entra_beto(&x, &s, &beto, &[]);
    let dice = |m: MsjSala| manda_en_sala(&enlace, &m);
    dice(raro(false));
    beto.espera("el juego", |e| {
        let j = e.sala.as_ref().unwrap().juego.as_ref();
        j.is_some_and(|j| j.mio.is_some())
    });
    assert!(!puedo(&beto));
    no_puede(&beto, Codigo::Interno, Some(SOLO_QUIEN_ABRIO));

    let ve = |lista: Option<bool>| {
        let ya = lista.map(|lista| Aloja {
            quien: x.id(),
            lista,
        });
        beto.espera(&format!("{ya:?}"), |_| aloja(&beto) == ya);
    };
    dice(MsjSala::AJugar);
    ve(Some(false));
    dice(MsjSala::AJugar);
    // Se puede entrar en cuanto se ve su juego abierto.
    let como = Como {
        jugando: true,
        ..Como::default()
    };
    let gente = vec![Ficha { como, ..yo }, el];
    dice(MsjSala::Lista(Lista { version: 3, gente }));
    ve(Some(true));
    dice(raro(false));
    ve(None);
    dice(raro(true));
    ve(Some(true));
    let empezo = |s: &Suceso| *s == Suceso::AJugar;
    assert_eq!(beto.hubo(empezo), 1, "entrar a una ya empezada no suena");
    let nuevos = llega(&enlace, UN_RATO, |m| {
        let nuevo = matches!(
            m,
            MsjSala::Alojo(_) | MsjSala::DameCapsula(_) | MsjSala::YaLaTengo(_)
        );
        nuevo.then_some(())
    });
    assert!(nuevos.is_empty(), "no los entiende");
    assert_eq!(abrio(&beto), 0);
}

/// Que me toque es la respuesta a que yo la pedí: la PC de otra persona no abre mi juego.
#[test]
fn el_turno_solo_vale_si_se_pidio() {
    let beto = con_raro("Beto");
    let x = Intruso::nuevo();
    let s = SalaFalsa::con_invitado(&x, &beto);
    let (enlace, ..) = entra_beto(&x, &s, &beto, &[]);
    let dice = |m: MsjSala| manda_en_sala(&enlace, &m);
    dice(MsjSala::Aloja(None));
    dice(raro(false));
    contesta(&enlace, &[Alojar::No]);
    beto.espera("poder alojar", |_| puedo(&beto));
    for lista in [false, true] {
        dice(le_toca(2, lista));
        contesta(&enlace, &[Alojar::No]);
    }
    // En ese lugar no hay nadie.
    dice(le_toca(9, true));
    thread::sleep(UN_RATO);
    assert_eq!((aloja(&beto), abrio(&beto)), (None, 0));

    let pide = || {
        let pedido = beto.mandar(Orden::Alojar);
        contesta(&enlace, &[Alojar::Quiero]);
        assert!(pedido.try_recv().is_err(), "sigue esperando");
        pedido
    };
    // Que nadie la aloje todavía no es un no.
    dice(MsjSala::Aloja(None));
    let pedido = pide();
    dice(MsjSala::Aloja(None));
    thread::sleep(UN_RATO);
    assert_eq!(abrio(&beto), 0);
    dice(le_toca(2, false));
    pedido.recv_timeout(PACIENCIA).unwrap().unwrap();
    contesta(&enlace, &[Alojar::Lista]);
    dice(le_toca(2, false));
    dice(le_toca(2, true));
    contesta(&enlace, &[]);
    assert_eq!((abrio(&beto), veces(&beto, &beto)), (1, 1));
    beto.juegos.cerrar();
    contesta(&enlace, &[Alojar::No]);

    // Mientras espera, la partida ya no es la que pidió: se le dice, y si le toca lo devuelve.
    let capsula = CapsulaContada {
        id: "suya".into(),
        nombre: "Suya".into(),
        pasos: vec![],
        grupos: vec![],
        servidor: Some(ServidorContado::Encendiendo),
        directa: false,
    };
    let otro = FichaJuego {
        nombre: "Otro".into(),
        ..FichaJuego::default()
    };
    dice(MsjSala::Aloja(None));
    for (cambio, porque) in [
        (MsjSala::Juego(Some(otro)), "se cambió de juego"),
        (MsjSala::Capsula(Some(capsula)), "se cambió de cápsula"),
    ] {
        dice(MsjSala::Capsula(None));
        dice(raro(false));
        beto.espera("poder alojar", |_| puedo(&beto));
        let pedido = pide();
        dice(cambio);
        let no = pedido.recv_timeout(PACIENCIA).unwrap().unwrap_err();
        assert_eq!(
            (no.codigo, no.dato.as_deref()),
            (Codigo::Interno, Some(porque))
        );
        assert!(!puedo(&beto));
        dice(le_toca(2, false));
        contesta(&enlace, &[Alojar::No; 2]);
    }
    assert_eq!(abrio(&beto), 1);
}

#[test]
fn quien_no_abrio_la_burbuja_no_dice_quien_aloja() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    let enlace = listos(&todos);
    let x = Intruso::nuevo();
    let dentro = x.entrar(&ana, &enlace);
    let con_beto = dentro.otro_enlace();
    beto.espera("verla", |_| beto.miembro(x.id()).is_some());
    let ficha = OfertaContada {
        id: "raro".into(),
        nombre: "Raro".into(),
        version: "1.0.0".into(),
        huella: [1; 32],
        peso: 1,
    };
    for e in [&dentro.enlace, &con_beto] {
        for m in [
            le_toca(3, true),
            le_toca(2, false),
            MsjSala::Ofrece(ficha.clone()),
            MsjSala::Llevate([1; 32], vec![1]),
        ] {
            manda_en_sala(e, &m);
        }
    }
    // Ni a Beto se le pide turno.
    manda_en_sala(&con_beto, &MsjSala::Alojo(Alojar::Quiero));
    thread::sleep(UN_RATO);
    ven(&todos, None);
    for n in todos {
        let nada = n.hubo(|s| matches!(s, Suceso::Aloja(_) | Suceso::Comparte(_)));
        assert_eq!((nada, abrio(n)), (0, 0));
        assert!(n.estado().sala.as_ref().unwrap().oferta.is_none());
    }
    manda_en_sala(&dentro.enlace, &MsjSala::Alojo(Alojar::Quiero));
    let suya = Some(Aloja {
        quien: x.id(),
        lista: false,
    });
    for n in todos {
        n.espera("que aloja Zoe", |_| aloja(n) == suya);
    }
}

#[test]
fn quien_cambia_sin_parar_no_molesta_a_los_demas() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let enlace = listos(&[&ana, &beto]);
    let (x, y) = (Intruso::nuevo(), Intruso::nuevo());
    let (x, y) = (x.entrar(&ana, &enlace), y.entrar(&ana, &enlace));
    // Beto le llama, y así le consta que está.
    let _con_beto = x.otro_enlace();
    for i in 0..1000 {
        let dice = [Alojar::Quiero, Alojar::Lista, Alojar::No][i % 3];
        manda_en_sala(&x.enlace, &MsjSala::Alojo(dice));
    }
    let desde = Instant::now();
    ana.bien(Orden::Listo(true));
    assert!(desde.elapsed() < Duration::from_secs(3), "Ana sigue atenta");
    let rato = Duration::from_secs(5);
    let oidos = llega(&y.enlace, rato, |m| {
        matches!(m, MsjSala::Aloja(_) | MsjSala::AJugar).then_some(())
    });
    assert!(oidos.len() <= 40, "{}", oidos.len());
    let sonaron = beto.hubo(|s| matches!(s, Suceso::Aloja(_)));
    assert!((1..=3).contains(&sonaron), "{sonaron}");
}
