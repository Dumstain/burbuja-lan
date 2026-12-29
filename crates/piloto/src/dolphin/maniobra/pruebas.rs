use super::{falso::*, *};
use crate::apoyo::ahora;

fn nunca() -> Alto {
    Box::new(|| false)
}

fn tomado(como: Falso) -> Maniobra<Manitas> {
    falso(|f| *f = como);
    Maniobra::tomar(0, nunca()).unwrap()
}

fn pregunta<T>(dice: &str) -> Result<T, Tropiezo> {
    Err(Tropiezo::Pregunta(dice.into()))
}

const ALOJA: [&str; 2] = ["comenzar", "alojar"];

#[test]
fn aloja_en_cualquier_idioma() {
    for en_espanol in [false, true] {
        for sin_clase in [false, true] {
            let mut m = tomado(Falso {
                en_espanol,
                sin_clase,
                ..Falso::nuevo()
            });
            m.alojar("(DBUEBL", 2626).unwrap();
            assert_eq!(toques(), ALOJA);
            let sala = m.sala().unwrap().unwrap();
            assert_eq!(sala.personas[0].nombre, "Ana");
            assert_eq!(sala.personas[0].juego, Juego::Bien);
            assert!(!sala.jugando);
        }
    }
}

#[test]
fn entra() {
    let mut m = tomado(Falso::nuevo());
    m.entrar(false).unwrap();
    assert_eq!(toques(), ["comenzar", "conectar"]);
    // Cuando regresa ya se ve a quien aloja.
    assert_eq!(m.sala().unwrap().unwrap().personas[0].nombre, "Ana");
    // Dolphin no le enseña a quien entró si hay partida: se sabe por la ventana del juego, que puede ser la principal.
    let mut jugando = |f: fn(&mut Falso)| {
        falso(f);
        m.sala().unwrap().unwrap().jugando
    };
    assert!(!jugando(|_| ()));
    assert!(jugando(|f| f.otras.push(("RenderWidget", ""))));
    assert!(!jugando(|f| f.otras.clear()));
    assert!(jugando(|f| f.adentro = true));
}

/// Windows deja la partida detrás de Burbuja, y a Burbuja detrás de Dolphin.
#[test]
fn al_frente_queda_lo_que_la_persona_va_a_usar() {
    let aparte: fn(&mut Falso) = |f| f.otras.push(("RenderWidget", ""));
    let adentro: fn(&mut Falso) = |f| f.adentro = true;
    let se_quita: fn(&mut Falso) = |f| (f.otras, f.adentro) = (Vec::new(), false);
    for (aloja, sale) in [
        (true, aparte),
        (false, aparte),
        (true, adentro),
        (false, adentro),
    ] {
        let mut m = tomado(Falso::nuevo());
        match aloja {
            true => m.alojar(JUEGO, 2626).unwrap(),
            false => m.entrar(false).unwrap(),
        }
        let mut van = |cambio: fn(&mut Falso), segundos: u64| {
            falso(cambio);
            for _ in 0..segundos {
                m.sala().unwrap().unwrap();
                sleep(ms(1000));
            }
            falso(|f| f.al_frente.clone())
        };
        assert_eq!(van(|_| (), 5), ["Burbuja"]);
        // Una sola vez: si la persona vuelve a Burbuja a media partida, ahí se queda.
        assert_eq!(van(sale, 9), ["Burbuja", "la partida"]);
        // Desaparecer un instante no es acabarse.
        falso(|f| f.despues(ms(300), sale));
        assert_eq!(van(se_quita, 9).len(), 2);
        assert_eq!(van(se_quita, 1), ["Burbuja", "la partida", "Burbuja"]);
        assert_eq!(van(sale, 9).len(), 4);
        assert_eq!(van(se_quita, 9).len(), 5);
    }
}

/// La primera vez, Windows pregunta por el Firewall justo cuando se abre la sala. Y mientras empiezan, quien entró puede andar en otra cosa.
#[test]
fn a_otro_programa_no_se_le_quita_el_frente() {
    let mirar = |m: &mut Maniobra<_>, segundos: u64| {
        for _ in 0..segundos {
            m.sala().unwrap().unwrap();
            sleep(ms(1000));
        }
        falso(|f| f.al_frente.clone())
    };
    let en_otro = |si| falso(|f| f.en_otro = si);
    let mut m = tomado(Falso::nuevo());
    en_otro(true);
    m.alojar(JUEGO, 2626).unwrap();
    assert!(mirar(&mut m, 20).is_empty());
    en_otro(false);
    assert_eq!(mirar(&mut m, 5), ["Burbuja"]);
    en_otro(true);
    falso(|f| f.otras.push(("RenderWidget", "")));
    assert_eq!(mirar(&mut m, 200).len(), 1);
    en_otro(false);
    assert_eq!(mirar(&mut m, 5), ["Burbuja", "la partida"]);
    // Si se tardó mucho en volver, la persona ya sabe dónde está cada cosa.
    en_otro(true);
    falso(|f| f.otras.clear());
    mirar(&mut m, 70);
    en_otro(false);
    assert_eq!(mirar(&mut m, 5).len(), 2);
}

/// En un Dolphin que se quedó abierto, la persona puede ponerse a jugar por su cuenta.
#[test]
fn un_juego_sin_sala_no_sale_al_frente() {
    let mut m = tomado(Falso::nuevo());
    falso(|f| f.otras.push(("RenderWidget", "")));
    for _ in 0..5 {
        assert_eq!(m.sala(), Ok(None));
        sleep(ms(1000));
    }
    assert!(falso(|f| f.al_frente.is_empty()));
}

#[test]
fn lo_que_pregunta_dolphin_no_se_tapa() {
    let mut m = tomado(Falso {
        en_vez: Some("No se pudo."),
        ..Falso::nuevo()
    });
    assert_eq!(m.alojar(JUEGO, 2626), pregunta("No se pudo."));
    assert_eq!(m.sala(), pregunta("No se pudo."));
    falso(|f| f.otras.clear());
    assert_eq!(m.sala(), Ok(None));
    assert!(falso(|f| f.al_frente.is_empty()));
    // Con lo que no salió, en cambio, Burbuja tiene que decir qué hacer.
    let mut m = tomado(Falso::nuevo());
    assert_eq!(m.alojar("(RMCE01", 2626), Err(Tropiezo::SinJuego));
    assert_eq!(m.sala(), Ok(None));
    assert_eq!(falso(|f| f.al_frente.clone()), ["Burbuja"]);
}

/// Dolphin no cierra la sala de quien entró cuando se acaba.
#[test]
fn nota_que_la_sala_se_acabo() {
    for (en_espanol, perdida) in [(false, PERDIDA), (true, PERDIDA_ES)] {
        let adentro = || {
            let mut m = tomado(Falso {
                en_espanol,
                ..Falso::nuevo()
            });
            m.entrar(false).unwrap();
            m
        };
        let con = |m: &mut Maniobra<_>, f: &dyn Fn(&mut Falso)| {
            falso(f);
            m.sala().unwrap().is_some()
        };
        // Quien aloja la cerró. Que se vaya otro no la acaba.
        let mut m = adentro();
        let [ana, beto, carla] = ["Ana", "Beto", "Carla"].map(|n| [n, "OK"]);
        assert!(con(&mut m, &|f| f.personas = vec![ana, beto, carla]));
        assert!(con(&mut m, &|f| f.personas = vec![ana, carla]));
        assert!(!con(&mut m, &|f| f.personas = vec![carla]) && !m.se_corto());
        // Se le cayó. Que alguien lo escriba no cuenta.
        let mut m = adentro();
        let bromea: &str = format!("Ana[1]: {perdida}").leak();
        assert!(con(&mut m, &|f| f.chat = vec!["Hola", bromea]));
        assert!(!con(&mut m, &|f| f.chat.push(perdida)) && m.se_corto());
    }
}

/// Darla otra vez por buena sería decir que entró a la nueva.
#[test]
fn la_sala_de_antes_no_es_la_que_se_pide() {
    let mut m = tomado(Falso::nuevo());
    m.entrar(false).unwrap();
    for ya in [true, false] {
        assert_eq!(m.entrar(ya), Err(Tropiezo::SalaDeAntes));
    }
    assert_eq!(m.alojar(JUEGO, 2626), Err(Tropiezo::SalaDeAntes));
    assert_eq!(toques().len(), 2);
    // Cuando la persona la cierra, ya se puede.
    falso(|f| f.sala = false);
    m.entrar(true).unwrap();
    assert_eq!(toques().len(), 4);

    // Quien aloja se fue mientras se entraba.
    let mut m = tomado(Falso::en_sala());
    falso(|f| (f.aloja, f.chat) = (false, vec![PERDIDA]));
    assert_eq!(m.entrar(false), Err(Tropiezo::SalaDeAntes));
}

/// Dolphin llena la lista una sola vez, al abrir la ventana, aunque todavía esté leyendo los juegos.
#[test]
fn espera_a_que_el_juego_salga_en_la_lista() {
    let mut como = Falso::nuevo();
    let leidos = std::mem::take(&mut como.leidos);
    como.despues(ms(3000), |f| f.leidos = leidos);
    let mut m = tomado(como);
    m.alojar(JUEGO, 2626).unwrap();
    assert_eq!(toques().last(), Some(&"alojar"));

    let mut m = tomado(Falso::nuevo());
    assert_eq!(m.alojar("(RMCE01", 2626), Err(Tropiezo::SinJuego));
    assert!(!toques().contains(&"alojar"));
    // En algunos escritorios, cada vez que se vuelve a llenar la ventana se pone al frente.
    assert!(toques().len() < 10, "{:?}", toques());
}

/// El sistema contesta de vez en cuando con un error, a veces cuando el toque ya llegó. Dos toques sacarían un aviso.
#[test]
fn insiste_sin_tocar_dos_veces() {
    for azar in 1..400 {
        let mut m = tomado(Falso {
            fallas: 15,
            azar,
            // Al abrir la sala se queda un buen rato sin contestar.
            tarda: ms(azar % 13 * 1000),
            ..Falso::nuevo()
        });
        assert_eq!(m.alojar(JUEGO, 2626), Ok(()), "con {azar}");
        let veces = |cual| toques().iter().filter(|t| **t == cual).count();
        assert_eq!(veces("alojar"), 1, "con {azar}");
        assert_eq!(m.empezar(1), Ok(()), "con {azar}");
        assert!(falso(|f| f.jugando));
    }
}

#[test]
fn ninguna_pregunta_se_contesta() {
    // Antes de que salga su ventana.
    falso(|f| *f = Falso::nuevo());
    falso(|f| f.otras.push(("QMessageBox", "¿Mandar estadísticas?")));
    let salio = Maniobra::<Manitas>::tomar(0, nunca()).map(drop);
    assert_eq!(salio, pregunta("¿Mandar estadísticas?"));

    // Al abrir la sala. Cuando la persona cierra el aviso, lo mismo sigue donde iba.
    let nadie = "Failed to connect to server: Could not communicate with host.";
    let mut m = tomado(Falso {
        en_vez: Some(nadie),
        ..Falso::nuevo()
    });
    assert_eq!(m.entrar(false), pregunta(nadie));
    assert_eq!(m.entrar(false), pregunta(nadie), "sigue ahí");
    assert_eq!(toques(), ["comenzar", "conectar"]);
    falso(|f| (f.otras, f.en_vez) = (Vec::new(), None));
    m.entrar(false).unwrap();
    assert_eq!(toques(), ["comenzar", "conectar", "conectar"]);

    // Ya en la sala: se dice, y no se empieza.
    let mut m = tomado(Falso::en_sala());
    falso(|f| f.otras.push(("QUnaCosaNueva", "Algo pasó")));
    assert_eq!(m.sala(), pregunta("Algo pasó"));
    assert_eq!(m.empezar(2), pregunta("Algo pasó"));
    assert_eq!(toques().len(), 0);
}

/// La persona puede tener abiertos los ajustes, y Dolphin saca menús, letreros, globos de ayuda y avances.
#[test]
fn lo_que_no_pregunta_no_estorba() {
    let mut como = Falso::en_sala();
    let ventanas = ["SettingsWindow", "MappingWindow", "PropertiesDialog"];
    let sueltas = ["LogWidget", "QMenu", "QTipLabel", "BalloonTip"];
    for clase in ventanas.into_iter().chain(sueltas) {
        como.otras.push((clase, "x"));
    }
    como.otras.push(("ChunkedProgressDialog", "avance"));
    let mut m = tomado(como);
    m.empezar(2).unwrap();

    // Sin la clase, un avance se conoce por su barra.
    let mut m = tomado(Falso {
        sin_clase: true,
        otras: vec![("QMessageBox", "avance"), ("SettingsWindow", "x")],
        ..Falso::en_sala()
    });
    m.empezar(2).unwrap();
    falso(|f| f.otras.push(("QMessageBox", "Algo pasó")));
    assert_eq!(m.sala(), pregunta("Algo pasó"));
}

/// Una que solo enseña cuánto falta, y que no se conoce, tampoco tapa la pregunta que salga después.
#[test]
fn un_avance_no_deja_ciego() {
    let mut m = tomado(Falso::en_sala());
    falso(|f| f.otras.push(("QUnaCosaNueva", "avance")));
    assert!(m.sala().unwrap().is_some());
    falso(|f| f.otras.push(("QMessageBox", "Algo pasó")));
    assert_eq!(m.sala(), pregunta("Algo pasó"));
    // Ya cerrada, Windows le puede dar su número a una pregunta: el de aquí sale de las letras.
    falso(|f| f.otras.clear());
    assert!(m.sala().unwrap().is_some());
    falso(|f| f.otras.push(("QMessageBox", "evanca")));
    assert_eq!(m.sala(), pregunta("evanca"));
}

/// Con la de repartir los controles abierta se ve quién está, pero no se empieza. Windows dice de cualquiera que tapa; Linux, de ninguna.
#[test]
fn no_toca_lo_que_la_persona_tiene_tapado() {
    let suyas = ["PadMappingDialog", "GameListDialog", "GameDigestDialog"];
    for (clase, tapada) in suyas
        .map(|s| (s, false))
        .into_iter()
        .chain([("AboutDialog", true)])
    {
        let mut m = tomado(Falso::en_sala());
        falso(|f| (f.otras, f.tapada) = (vec![(clase, "x")], tapada));
        assert!(m.sala().unwrap().is_some(), "{clase}");
        assert!(matches!(m.empezar(2), Err(Tropiezo::Tardo(_))), "{clase}");
        assert_eq!(toques().len(), 0);
        falso(|f| (f.otras, f.tapada) = (Vec::new(), false));
        m.empezar(2).unwrap();
    }
}

#[test]
fn una_ventana_recien_nacida_no_es_una_pregunta() {
    let mut m = tomado(Falso::en_sala());
    falso(|f| f.otras.push(("QDialog", "x")));
    falso(|f| f.despues(ms(200), |f| f.otras[0].0 = "SettingsWindow"));
    assert!(m.sala().unwrap().is_some());
}

#[test]
fn minimizada_y_sin_clase_se_acuerda_de_cual_era() {
    let mut m = tomado(Falso {
        sin_clase: true,
        aloja: false,
        otras: vec![("RenderWidget", "")],
        ..Falso::en_sala()
    });
    assert!(m.sala().unwrap().unwrap().jugando);
    falso(|f| f.minimizado = true);
    assert!(m.sala().unwrap().unwrap().jugando);
    falso(|f| f.sala = false);
    assert_eq!(m.sala(), Ok(None));
}

#[test]
fn si_no_se_parece_no_toca_nada() {
    falso(|f| *f = Falso::nuevo());
    falso(|f| f.menus_raros = true);
    let salio = Maniobra::<Manitas>::tomar(0, nunca()).map(drop);
    // Los menús que tenga otro programa no se cuentan.
    assert!(
        matches!(&salio, Err(Tropiezo::NoSeParece(q)) if !q.contains("Cosas")),
        "{salio:?}"
    );

    let mut m = tomado(Falso {
        pestanas: ["Join", "Create"],
        ..Falso::nuevo()
    });
    let salio = m.alojar(JUEGO, 2626);
    assert!(matches!(salio, Err(Tropiezo::NoSeParece(_))), "{salio:?}");
    assert_eq!(toques(), ["comenzar"]);

    // Buscar la opción se ve: el menú se abre y se cierra.
    let mut m = tomado(Falso {
        opcion: "Play &Online...",
        ..Falso::nuevo()
    });
    let salio = m.entrar(false);
    assert!(matches!(salio, Err(Tropiezo::NoSeParece(_))), "{salio:?}");
    assert!(falso(|f| f.desplegados) <= 3);

    // Si cambiaran las columnas, ahí iría el nombre de alguien. Lo que faltó va al registro, y el nombre no.
    let mut m = tomado(Falso {
        personas: vec![["12 ms", "Beto Ñandú"]],
        ..Falso::en_sala()
    });
    let Err(Tropiezo::NoSeParece(falto)) = m.sala() else {
        panic!("no era lo que se conoce");
    };
    assert!(!falto.contains("Beto"), "{falto}");
    // Quien entró no tiene con qué empezar.
    falso(|f| *f = Falso::en_sala());
    falso(|f| f.aloja = false);
    assert!(matches!(m.empezar(2), Err(Tropiezo::NoSeParece(_))));
    assert_eq!(toques().len(), 0);
}

/// Los nombres los escribe cada quien, y el del juego, quien aloja. Dolphin solo los mide en la PC de quien aloja.
#[test]
fn lo_que_escriben_otros_no_pasa_tal_cual() {
    let mut m = tomado(Falso::nuevo());
    m.entrar(false).unwrap();
    let enorme: &str = "ñ".repeat(1_000_000).leak();
    falso(|f| {
        f.personas = vec![["Ana", "OK"], [enorme, "OK"], ["B\u{202e}e\nto", "OK"]];
        f.boton_del_juego = "Start";
    });
    let sala = m.sala().unwrap().unwrap();
    assert_eq!(sala.personas[1].nombre, "ñ".repeat(30));
    assert_eq!(sala.personas[2].nombre, "Beto");
    assert!(!sala.jugando, "un juego no se hace pasar por el botón");
    assert!(m.empezar(3).is_err());
    assert_eq!(toques(), ["comenzar", "conectar"]);
}

#[test]
fn dice_como_va_el_juego_de_cada_quien() {
    let estados = [
        ("?", Juego::Comparando),
        ("OK", Juego::Bien),
        ("Not found", Juego::Falta),
        ("Wrong region", Juego::OtraRegion),
        ("Wrong revision", Juego::OtraEdicion),
        ("Wrong disc number", Juego::OtroDisco),
        ("Wrong hash", Juego::Distinto),
    ];
    let mut m = tomado(Falso {
        personas: estados.iter().map(|e| ["Ana", e.0]).collect(),
        ..Falso::en_sala()
    });
    let sala = m.sala().unwrap().unwrap();
    let leidos: Vec<Juego> = sala.personas.iter().map(|p| p.juego).collect();
    assert_eq!(leidos, estados.map(|e| e.1));
    // Con alguien así Dolphin preguntaría: no se toca.
    assert!(matches!(m.empezar(7), Err(Tropiezo::Tardo(_))));
    assert_eq!(toques().len(), 0);
    // Si se arregla mientras, empieza.
    falso(|f| f.despues(ms(5000), |f| f.personas = vec![["Ana", "OK"]]));
    m.empezar(1).unwrap();
}

/// La persona tocó «Empezar» con los dos en la sala, y uno se fue mientras se esperaba.
#[test]
fn no_empieza_sin_el_que_se_fue() {
    let mut m = tomado(Falso::en_sala());
    falso(|f| f.despues(ms(1000), |f| f.personas = vec![["Ana", "OK"]]));
    let salio = m.empezar(2);
    assert!(matches!(salio, Err(Tropiezo::Tardo(_))), "{salio:?}");
    assert_eq!(toques().len(), 0);
}

#[test]
fn la_revancha_espera_a_que_acabe_la_de_antes() {
    // En una sala recién abierta no hay de qué esperar.
    let mut m = tomado(Falso::nuevo());
    m.alojar(JUEGO, 2626).unwrap();
    let antes = ahora();
    m.empezar(1).unwrap();
    assert!(ahora() - antes < ms(1000));
    falso(|f| f.toques.clear());
    // El botón tarda en encenderse, y a Dolphin todavía le falta: si se toca enseguida, truena.
    falso(|f| {
        f.despues(ms(2000), |f| {
            (f.jugando, f.termino) = (false, Some(ahora()));
        })
    });
    m.empezar(1).unwrap();
    assert!(falso(|f| f.toques[0].0 - f.termino.unwrap()) >= REVANCHA);
    // Si ya se venía viendo la sala sin partida, no hay nada que esperar.
    falso(|f| (f.jugando, f.termino) = (false, Some(ahora())));
    m.sala().unwrap();
    sleep(ms(4000));
    let antes = ahora();
    m.empezar(1).unwrap();
    assert!(ahora() - antes < ms(1000));
}

/// Quien llega después puede estar más lejos.
#[test]
fn cambia_el_retraso_de_la_sala() {
    let mut m = tomado(Falso::nuevo());
    m.alojar(JUEGO, 2626).unwrap();
    m.retraso(22).unwrap();
    assert_eq!(falso(|f| f.bufer), 22);
    assert_eq!(toques(), ALOJA);
    // Si no hay sala, o la aloja otra persona, no se toca nada.
    falso(|f| f.sala = false);
    assert!(m.retraso(5).is_err());
    let mut m = tomado(Falso::nuevo());
    m.entrar(false).unwrap();
    assert!(matches!(m.retraso(22), Err(Tropiezo::NoSeParece(_))));
    assert_eq!(falso(|f| f.bufer), 5);
}

#[test]
fn se_puede_acabar_en_cualquier_momento() {
    let alojar = |m: &mut Maniobra<_>| m.alojar(JUEGO, 2626);
    en_cualquier_momento(&alojar, &|m| m.empezar(1), "alojar");
    en_cualquier_momento(&|m| m.entrar(false), &|_| Ok(()), "conectar");
}

type Paso<'a> = &'a dyn Fn(&mut Maniobra<Manitas>) -> Result<(), Tropiezo>;

/// Dolphin se cierra, o la persona toca «Detener», a media sala o a medio empezar.
fn en_cualquier_momento(abrir: Paso, empezar: Paso, boton: &str) {
    let camino = |tomada: &mut Result<Maniobra<Manitas>, Tropiezo>| {
        let m = tomada.as_mut().map_err(|t| t.clone())?;
        abrir(m)?;
        empezar(m)
    };
    let desde = ahora();
    falso(|f| *f = Falso::nuevo());
    camino(&mut Maniobra::tomar(0, nunca())).unwrap();
    let dura = (ahora() - desde).as_millis() as u64;
    // Los últimos milisegundos ya no miran si hay que seguir.
    for t in (0..dura - 20).step_by(3) {
        let mut como = Falso::nuevo();
        como.despues(ms(t), |f| f.cerrado = true);
        falso(|f| *f = como);
        let salio = camino(&mut Maniobra::tomar(0, nunca()));
        assert_eq!(salio, Err(Tropiezo::SeCerro), "a los {t} ms");

        falso(|f| *f = Falso::nuevo());
        let limite = ahora() + ms(t);
        let mut tomada = Maniobra::tomar(0, Box::new(move || ahora() >= limite));
        assert_eq!(camino(&mut tomada), Err(Tropiezo::Detenido), "a los {t} ms");
        // Ni un toque después: el que iba a la mitad cuesta un milisegundo.
        let tarde = |f: &mut Falso| f.toques.iter().any(|t| t.0 > limite + ms(1));
        assert!(!falso(tarde), "a los {t} ms");

        // Si se vuelve a pedir, sigue donde iba. El botón que ya estaba tocado no se toca otra vez.
        if let Ok(mut m) = tomada {
            m.alto = nunca();
            assert_eq!(abrir(&mut m), Ok(()), "a los {t} ms");
            let veces = toques().iter().filter(|t| **t == boton).count();
            assert_eq!(veces, 1, "a los {t} ms");
        }
    }
}

/// Lo que nunca llega se acaba en su tiempo.
#[test]
fn nada_se_espera_para_siempre() {
    let tarda = |que: &mut dyn FnMut() -> Result<(), Tropiezo>| {
        let desde = ahora();
        let salio = que();
        assert!(matches!(salio, Err(Tropiezo::Tardo(_))), "{salio:?}");
        (ahora() - desde).as_secs()
    };
    // No sale su ventana.
    falso(|f| *f = Falso::nuevo());
    falso(|f| f.pendientes.clear());
    let tomar = &mut || Maniobra::<Manitas>::tomar(0, nunca()).map(drop);
    assert!(tarda(tomar) <= 31);
    // Se traba para siempre al alojar.
    let mut m = tomado(Falso {
        tarda: Duration::from_secs(1_000_000),
        ..Falso::nuevo()
    });
    assert!(tarda(&mut || m.alojar(JUEGO, 2626)) <= 60);
    // Hay una sala, pero en otro puerto.
    let mut m = tomado(Falso::en_sala());
    let desde = ahora();
    assert_eq!(m.alojar(JUEGO, 2626), Err(Tropiezo::SalaDeAntes));
    assert!((ahora() - desde).as_secs() <= 6);
    // Se abre, y nunca sale quien aloja.
    let mut m = tomado(Falso::en_sala());
    falso(|f| f.personas = vec![["Beto", "OK"]]);
    assert!(tarda(&mut || m.entrar(false)) <= 11);
}
