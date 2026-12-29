//! Una cápsula de cerca: el botón que le toca, quién la tiene ya, y que nada de ella quede cortado ni fuera de alcance.
use super::{capsulas::CUADROS, respiro::MEDIDAS, *};
use comun::api::{EstadoServidor, Sala};

const DOLPHIN: &str = "GameCube y Wii con Dolphin";
const COD: &str = "Call of Duty 4: Modern Warfare";
const GOW: &str = "God of War: Ascension (Ascension-R)";
const L4D: &str = "Left 4 Dead 2";
const PASOS: &str = "Ver los pasos";
const COMPARTIR: &str = "Compartir con todos";
const LA_PONE: &str = "En esta burbuja, la cápsula la pone Valentina.";

/// Un estado que ninguna escena trae.
type Cambia = fn(&mut Sala);

impl Mesa {
    /// Hasta dónde llega la hoja por abajo.
    fn orilla(&self) -> f32 {
        if self.medida.y > 700. { 614. } else { 484. }
    }

    /// Los botones de abajo de la hoja, de izquierda a derecha. Van a media franja.
    fn abajo(&self) -> Vec<String> {
        let medio = self.orilla() - if self.medida.y > 700. { 47. } else { 39. };
        let suyos = self
            .leido
            .iter()
            .filter(|n| n.0 == accesskit::Role::Button && (n.2.center().y - medio).abs() < 1.);
        let mut suyos: Vec<_> = suyos.collect();
        suyos.sort_by(|a, b| a.2.left().total_cmp(&b.2.left()));
        suyos.iter().map(|n| n.1.clone()).collect()
    }

    /// Lo que dicen los geles de la hoja que contestan: son los únicos con esa tinta.
    fn geles(&self) -> Vec<&str> {
        let tinta = eframe::egui::Color32::from_rgb(0x06, 0x2f, 0x45);
        let suyos = self.formas.iter().filter_map(|s| match s {
            Shape::Text(t) if t.fallback_color == tinta && t.pos.y < self.orilla() => {
                Some(t.galley.text())
            }
            _ => None,
        });
        suyos.collect()
    }

    /// Con un estado que ninguna escena trae.
    fn con_la_sala(escena: &str, cambia: impl FnOnce(&mut Sala)) -> (Mesa, Arc<Titere>) {
        let mut m = Mesa::nueva(escena);
        let mut e = (*m.motor.estado()).clone();
        cambia(e.sala.as_mut().unwrap());
        let motor = m.con_estado(e);
        (m, motor)
    }
}

/// Todo lo que se mandó desde la última vez.
fn ordenes(motor: &Titere) -> Vec<Orden> {
    std::mem::take(&mut motor.ordenes.lock().unwrap())
}
fn usar(e: &Estado, nombre: &str) -> Orden {
    let suya = e.capsulas.iter().find(|c| c.nombre == nombre).unwrap();
    Orden::UsarCapsula {
        id: suya.id.clone(),
        programa: None,
    }
}

/// Cada renglón de la tabla: lo que sigue va en gel, y es uno solo.
#[test]
fn abajo_va_lo_que_sigue_y_un_solo_gel() {
    let donde = format!("¿Dónde está {COD}?");
    let casos: [(&str, &str, &[&str]); 11] = [
        ("ocho-en-casa", DOLPHIN, &["Abrir mi burbuja con ella"]),
        ("ocho-capsulas", DOLPHIN, &["Usar en mi burbuja"]),
        (
            "ocho-en-casa",
            COD,
            &["Agregar el juego", "Usarla de todos modos"],
        ),
        (
            "ocho-capsulas",
            COD,
            &["Agregar el juego", "Usarla de todos modos"],
        ),
        ("por-compartir", GOW, &[COMPARTIR, PASOS]),
        ("ocho-en-uso", L4D, &["Alojar", PASOS]),
        // A quien le falta no le puede llegar: no hay a quién mandársela.
        ("por-compartir-vieja", GOW, &["Alojar", PASOS]),
        ("ocho-ajena", DOLPHIN, &["Alojar", PASOS]),
        ("ocho-ajena", "Blur", &[]),
        ("ocho-ajena", COD, &[]),
        ("ocho-sin-juego", COD, &[&donde, PASOS]),
    ];
    for medida in MEDIDAS {
        for (escena, nombre, espera) in casos {
            let mut m = Mesa::nueva(escena);
            m.medida = medida;
            m.ver_capsulas();
            m.de_cerca(nombre);
            let que = format!("{escena}, «{nombre}», {medida:?}");
            assert_eq!(m.abajo(), espera, "{que}");
            assert_eq!(
                m.geles().len(),
                espera.len().min(1),
                "{que}: {:?}",
                m.geles()
            );
            assert_eq!(m.dice(LA_PONE), espera.is_empty(), "{que}");
        }
    }
    // Con una sola cápsula, la pestaña lleva los mismos.
    for (escena, espera) in [
        ("una-capsula", &["Usar en mi burbuja"][..]),
        ("sin-capsulas", &[]),
    ] {
        let mut m = Mesa::nueva(escena);
        m.ver_capsulas();
        assert_eq!(m.abajo(), espera, "{escena}");
        assert_eq!(m.geles().len(), 1, "{escena}: {:?}", m.geles());
    }
}

/// Lo que ninguna escena trae: mi burbuja vacía, sin pasos que ver, y cuando no toca hacer nada.
#[test]
fn abajo_cambia_con_la_burbuja() {
    let casos: [(Cambia, &[&str]); 5] = [
        // Con nadie adentro lo que sigue es jugar. Compartida, le llega a quien entre.
        (|s| s.gente.clear(), &["Alojar", COMPARTIR, PASOS]),
        (
            |s| {
                s.gente.clear();
                s.capsula
                    .as_mut()
                    .unwrap()
                    .reparto
                    .as_mut()
                    .unwrap()
                    .ofrecida = true;
            },
            &["Alojar", PASOS],
        ),
        (|s| s.capsula.as_mut().unwrap().pasos.clear(), &[COMPARTIR]),
        (
            |s| {
                let c = s.capsula.as_mut().unwrap();
                (c.reparto, s.juego.as_mut().unwrap().abriendo) = (None, true);
            },
            &[PASOS],
        ),
        (
            |s| {
                let c = s.capsula.as_mut().unwrap();
                (c.reparto, s.juego.as_mut().unwrap().abriendo) = (None, true);
                c.pasos.clear();
            },
            &[],
        ),
    ];
    for (i, (cambia, espera)) in casos.into_iter().enumerate() {
        let (mut m, _motor) = Mesa::con_la_sala("por-compartir", cambia);
        m.ver_capsulas();
        m.de_cerca(GOW);
        assert_eq!(m.abajo(), espera, "caso {i}");
        assert!(m.geles().len() <= 1, "caso {i}: {:?}", m.geles());
    }
}

/// El servidor se cayó: lo que sigue es volver a encenderlo, y compartirla espera sin gel.
#[test]
fn en_como_jugar_tambien_va_un_solo_gel() {
    for (servidor, gel) in [
        (EstadoServidor::Listo, COMPARTIR),
        (EstadoServidor::Cayo, "Volver a encender"),
    ] {
        let (mut m, _motor) = Mesa::con_la_sala("por-compartir", |s| {
            s.capsula.as_mut().unwrap().servidor = Some(servidor);
        });
        m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
        m.pasar(0.8);
        assert!(m.dice(COMPARTIR));
        assert_eq!(m.geles(), [gel]);
    }
}

#[test]
fn cada_boton_hace_lo_que_dice() {
    // Sin burbuja: se abre la mía con ella puesta.
    let (mut m, motor) = Mesa::con_titere("ocho-en-casa");
    for (nombre, boton) in [
        (DOLPHIN, "Abrir mi burbuja con ella"),
        (COD, "Usarla de todos modos"),
    ] {
        m.ver_capsulas();
        m.de_cerca(nombre);
        ordenes(&motor);
        m.tocar(boton);
        let suya = usar(&motor.estado(), nombre);
        assert_eq!(ordenes(&motor), [Orden::AbrirSala, suya]);
        assert_eq!(m.hoja(), None);
    }
    // En la mía, se usa.
    let (mut m, motor) = Mesa::con_titere("ocho-capsulas");
    for (nombre, boton) in [
        (DOLPHIN, "Usar en mi burbuja"),
        (COD, "Usarla de todos modos"),
    ] {
        m.ver_capsulas();
        m.de_cerca(nombre);
        ordenes(&motor);
        m.tocar(boton);
        assert_eq!(ordenes(&motor), [usar(&motor.estado(), nombre)]);
        assert_eq!(m.hoja(), None);
    }
    // Puesta: lo mismo que el botón grande.
    let (mut m, motor) = Mesa::con_titere("ocho-en-uso");
    m.ver_capsulas();
    m.de_cerca(L4D);
    ordenes(&motor);
    m.tocar(PASOS);
    assert_eq!(m.hoja(), Some(Hoja::ComoJugar));
    m.pasar(0.5);
    m.tocar("Volver");
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    m.pasar(0.5);
    m.tocar("Alojar");
    assert_eq!((ordenes(&motor), m.hoja()), (vec![Orden::Alojar], None));
    // Soltarla no cierra nada: la cápsula vuelve a su tapa.
    m.ver_capsulas();
    m.de_cerca(L4D);
    ordenes(&motor);
    m.tocar("Quitar de la burbuja");
    assert_eq!(ordenes(&motor), [Orden::SoltarCapsula]);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
}

/// La primera vez se lee antes el aviso de con quién juegas, y al aceptarlo se abre ya con ella.
#[test]
fn abrir_mi_burbuja_con_ella_espera_al_aviso() {
    let mut m = Mesa::nueva("ocho-en-casa");
    m.sin_leer_confianza();
    m.ver_capsulas();
    m.de_cerca(DOLPHIN);
    m.tocar("Abrir mi burbuja con ella");
    assert_eq!(m.hoja(), Some(Hoja::AntesDeEmpezar));
    assert!(m.motor.estado().sala.is_none());
    m.pasar(0.5);
    m.tocar("Entendido");
    m.pasar(1.);
    let e = m.motor.estado();
    let puesta = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    assert_eq!(puesta.map(|c| c.nombre.as_str()), Some(DOLPHIN));

    // Y si hay que buscar su programa, la ventana de elegir archivos no se le encima al aviso.
    let mut m = Mesa::nueva("casa");
    m.sin_leer_confianza();
    m.ver_capsulas();
    m.de_cerca("Fortaleza Polar");
    m.tocar("Abrir mi burbuja con ella");
    assert_eq!(m.hoja(), Some(Hoja::AntesDeEmpezar));
    assert!(m.falsos.pidio.borrow().is_empty());
    m.pasar(0.5);
    m.tocar("Entendido");
    assert!(m.motor.estado().sala.is_some());
    assert_eq!(m.falsos.pidio.borrow().len(), 1);
}

/// Quién la puso va centrado bajo el vidrio, quepa o no en un renglón.
#[test]
fn quien_la_puso_va_en_medio_de_su_columna() {
    for idioma in [Idioma::Es, Idioma::En] {
        for (nombre, renglones) in [("Ana", 1), ("María de los Ángeles Gut", 2)] {
            let mut m = Mesa::con("ocho-ajena", idioma, Copia::AlDia);
            let mut e = (*m.motor.estado()).clone();
            let s = e.sala.as_mut().unwrap();
            let quien = s.anfitrion;
            let gente = s.gente.iter_mut().filter(|g| g.id == quien);
            gente.for_each(|g| g.nombre = nombre.into());
            e.amigos.retain(|a| a.id != quien);
            m.con_estado(e);
            m.ver_capsulas();
            m.de_cerca(DOLPHIN);
            let dice = m.i.frases().la_puso(nombre);
            let suyo = m.formas.iter().find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == dice => Some(t),
                _ => None,
            });
            let suyo = suyo.unwrap_or_else(|| panic!("«{dice}» {:?}", m.nombres()));
            assert_eq!(suyo.galley.rows.len(), renglones, "«{dice}»");
            for r in &suyo.galley.rows {
                let medio = suyo.pos.x + r.rect().center().x;
                assert!((medio - 406.).abs() < 2.5, "«{dice}» {medio}");
            }
        }
    }
}

/// El juego que falta se agrega sin salir de la hoja, y ella sola pasa a lo que sigue.
#[test]
fn al_agregar_el_juego_que_falta_la_hoja_se_queda() {
    let (_c, programa) = Carpeta::con("falta", "Call of Duty 4 Modern Warfare.exe");
    for (escena, sigue) in [
        ("ocho-en-casa", "Abrir mi burbuja con ella"),
        ("ocho-capsulas", "Alojar"),
    ] {
        let mut m = Mesa::nueva(escena);
        m.ver_capsulas();
        m.de_cerca(COD);
        assert!(m.dice("No encontré este juego en tu PC."));
        *m.falsos.archivo.borrow_mut() = Some(programa.clone());
        m.tocar("Agregar el juego");
        assert_eq!(*m.falsos.pidio.borrow(), [QueArchivo::Programa]);
        m.pasar(1.);
        assert_eq!(m.hoja(), Some(Hoja::UnaCapsula), "{escena}");
        assert_eq!(
            m.abajo().first().map(String::as_str),
            Some(sigue),
            "{escena}"
        );
        assert!(!m.dice("No encontré este juego"), "{escena}");
        assert_eq!(m.dice("En tu burbuja"), escena == "ocho-capsulas");
    }
}

/// Toca ese botón dos veces, con el ratón o con `Enter`, con esos cuadros en medio. `hace` es lo que el motor contesta al primer
/// toque, en ese mismo cuadro: es cuando más pronto cambia lo que hay debajo. Devuelve lo que se mandó.
fn dos_veces(
    m: &mut Mesa,
    motor: &Titere,
    boton: &str,
    (con_teclado, cuadros): (bool, u32),
    hace: impl FnOnce(&mut Estado),
) -> Vec<Orden> {
    if con_teclado {
        m.enfocar(boton);
    }
    ordenes(motor);
    let p = m.caja(boton).center();
    let toca = |m: &mut Mesa| {
        if con_teclado {
            m.cuadro(vec![tecla(Key::Enter, true, false)]);
            m.cuadro(vec![tecla(Key::Enter, false, false)]);
        } else {
            m.clic(p);
        }
    };
    toca(m);
    let mut e = (*motor.estado()).clone();
    hace(&mut e);
    *motor.estado.lock().unwrap() = Arc::new(e);
    for _ in 0..cuadros {
        m.cuadro(vec![]);
    }
    toca(m);
    m.pasar(1.);
    ordenes(motor)
}

/// El segundo toque de un doble clic, o de un `Enter` de más, cae donde ya dice «Alojar» o «Ver los pasos».
#[test]
fn un_doble_clic_en_compartir_no_aloja() {
    for medida in MEDIDAS {
        for hoja in [Hoja::UnaCapsula, Hoja::ComoJugar] {
            for como in CUADROS.into_iter().flat_map(|n| [(false, n), (true, n)]) {
                let (mut m, motor) = Mesa::con_titere("por-compartir");
                m.medida = medida;
                m.ver_capsulas();
                m.de_cerca(GOW);
                if hoja == Hoja::ComoJugar {
                    m.tocar(PASOS);
                    m.pasar(0.6);
                }
                let mando = dos_veces(&mut m, &motor, COMPARTIR, como, |e| {
                    reparto(e.sala.as_mut().unwrap()).ofrecida = true;
                });
                let que = format!("{medida:?} {hoja:?} {como:?}");
                assert_eq!(mando, [Orden::CompartirCapsula], "{que}");
                assert_eq!(m.hoja(), Some(hoja), "{que}");
                if hoja == Hoja::UnaCapsula {
                    assert_eq!(m.abajo(), ["Alojar", PASOS], "{que}");
                }
            }
        }
    }
}

/// Ni pregunta si se quita de la PC, ni la vuelve a usar.
#[test]
fn un_doble_clic_en_quitar_de_la_burbuja_solo_la_suelta() {
    for medida in MEDIDAS {
        for como in CUADROS.into_iter().flat_map(|n| [(false, n), (true, n)]) {
            let (mut m, motor) = Mesa::con_titere("por-compartir");
            m.medida = medida;
            m.ver_capsulas();
            m.de_cerca(GOW);
            let mando = dos_veces(&mut m, &motor, "Quitar de la burbuja", como, |e| {
                e.sala.as_mut().unwrap().capsula = None;
            });
            let que = format!("{medida:?} {como:?}");
            assert_eq!(mando, [Orden::SoltarCapsula], "{que}");
            assert_eq!(m.hoja(), Some(Hoja::UnaCapsula), "{que}");
            assert_eq!(m.abajo(), ["Usar en mi burbuja"], "{que}");
        }
    }
}

/// Al quitarla, la tapa baja desde más arriba de lo que se desplaza: el vidrio que se mueve no sale rebanado.
#[test]
fn al_quitarla_la_tapa_llega_entera() {
    for medida in MEDIDAS {
        let mut m = Mesa::nueva("ocho-en-uso");
        m.medida = medida;
        m.ver_capsulas();
        m.de_cerca(L4D);
        m.clic(m.caja("Quitar de la burbuja").center());
        let vidrio = m.vidrio();
        for n in 0..12 {
            m.cuadro(vec![]);
            for (s, recorte) in m.formas.iter().zip(&m.recortes) {
                let Shape::Mesh(malla) = s else { continue };
                // Su imagen trae un poco de aire alrededor.
                let arriba = malla.calc_bounds().top() + 2.;
                let entera = malla.texture_id != vidrio || recorte.top() < arriba;
                assert!(entera, "{medida:?} {n}: {arriba} {recorte:?}");
            }
        }
    }
}

/// Lo que cierra la hoja deja otra cosa bajo el puntero, y ahí no pasa nada: ni se aloja, ni contesta la pastilla que apenas sale.
#[test]
fn un_doble_clic_en_usarla_la_usa_una_vez() {
    for medida in MEDIDAS {
        for (escena, cual, boton) in [
            ("ocho-capsulas", DOLPHIN, "Usar en mi burbuja"),
            ("ocho-en-casa", DOLPHIN, "Abrir mi burbuja con ella"),
            ("ocho-en-casa", COD, "Usarla de todos modos"),
        ] {
            for (n, cuadros) in CUADROS.into_iter().enumerate() {
                let mut m = Mesa::nueva(escena);
                m.medida = medida;
                m.ver_capsulas();
                m.de_cerca(cual);
                // En medio y en su orilla derecha, que es la que queda sobre la pastilla.
                let caja = m.caja(boton);
                let p = caja.center() + vec2(caja.width() * [0., 0.38][n % 2], 0.);
                respiro::doble(&mut m, p, cuadros);
                let que = format!("{escena} «{boton}» {medida:?}, {cuadros} cuadros");
                let e = m.motor.estado();
                let s = e.sala.as_ref().unwrap_or_else(|| panic!("{que}"));
                let puesta = s.capsula.as_ref().map(|c| c.nombre.as_str());
                assert_eq!(puesta, Some(cual), "{que}");
                assert!(
                    s.aloja.is_none() && m.hoja().is_none(),
                    "{que}: {:?}",
                    m.hoja()
                );
            }
        }
    }
}

/// Nadie toca el basurero por error: entre los dos botones, cada punto es de uno solo.
#[test]
fn quitar_de_la_burbuja_y_quitar_de_esta_pc_no_se_enciman() {
    for idioma in [Idioma::Es, Idioma::En] {
        for medida in MEDIDAS {
            let mut m = Mesa::con("por-compartir", idioma, Copia::AlDia);
            m.medida = medida;
            let t = m.i.frases();
            m.ver_capsulas();
            m.de_cerca(GOW);
            let (burbuja, pc) = (m.caja(t.soltar_de_burbuja), m.caja(t.quitar_de_esta_pc));
            assert!((burbuja.bottom() - pc.top()).abs() < 0.1, "{burbuja} {pc}");
            assert!(
                burbuja.height() > 43.9 && pc.height() > 43.9,
                "{burbuja} {pc}"
            );
            let entera = |dice: &str| m.pintado.contains(&(dice.to_owned(), false));
            assert!(entera(t.soltar_de_burbuja) && entera(t.quitar_de_esta_pc));
        }
    }
}

/// Título, volver, quitar de la burbuja, quitar de esta PC, el gel, el blanco y cerrar.
#[test]
fn el_tabulador_va_en_el_orden_de_la_hoja() {
    let mut m = Mesa::nueva("por-compartir");
    m.ver_capsulas();
    m.de_cerca(GOW);
    let mut va = vec![];
    for _ in 0..7 {
        m.tecla(Key::Tab);
        let foco = m.ctx.memory(|x| x.focused()).unwrap();
        let donde = m.ctx.read_response(foco).unwrap().rect;
        let suyo = |n: &&(accesskit::Role, String, Rect, bool)| n.2 == donde && !n.1.is_empty();
        va.push(m.leido.iter().find(suyo).unwrap().1.clone());
    }
    // El título lo recibió al abrirse la hoja.
    let espera = [
        "Volver",
        "Quitar de la burbuja",
        "Quitar de esta PC",
        COMPARTIR,
        PASOS,
        "Cerrar",
        GOW,
    ];
    assert_eq!(va, espera);
}

/// Lo que se lee de cada quien, y la frase que las cuenta.
#[test]
fn cada_cara_dice_como_va_y_la_frase_quien_falta() {
    let casos: [(&str, Cambia, &[&str], &str); 6] = [
        (
            "por-compartir",
            |_| {},
            &[
                "Marisol, ya la tiene",
                "Diego, ya la tiene",
                "Bruno, le falta",
            ],
            "2 de 3 ya la tienen. Le falta a Bruno.",
        ),
        (
            "por-compartir",
            |s| reparto(s).ofrecida = true,
            &["Bruno, falta que acepte"],
            "Se la mandé a Bruno. Falta que acepte.",
        ),
        (
            "por-compartir",
            |s| reparto(s).tienen.clear(),
            &["Marisol, le falta", "Diego, le falta", "Bruno, le falta"],
            "Todavía no la tiene nadie.",
        ),
        (
            "por-compartir",
            |s| {
                let r = reparto(s);
                r.tienen.clear();
                r.ofrecida = true;
            },
            &["Marisol, falta que acepte"],
            "Se la mandé a Marisol, Diego, Bruno. Falta que acepten.",
        ),
        (
            "por-compartir",
            |s| {
                let todos = s.gente.iter().map(|m| m.id).collect();
                reparto(s).tienen = todos;
            },
            &["Bruno, ya la tiene"],
            "Ya la tienen todos.",
        ),
        (
            "por-compartir-vieja",
            |_| {},
            &["Bruno, necesita actualizar Burbuja"],
            "2 de 3 ya la tienen.",
        ),
    ];
    for (escena, cambia, caras, frase) in casos {
        let (mut m, _motor) = Mesa::con_la_sala(escena, cambia);
        m.ver_capsulas();
        m.de_cerca(GOW);
        // La misma aquí y en «Cómo jugar».
        for hoja in [Hoja::UnaCapsula, Hoja::ComoJugar] {
            if hoja == Hoja::ComoJugar {
                m.i.abrir(&m.ctx.clone(), hoja);
                m.pasar(0.8);
            }
            for cara in caras {
                let suya = m.leido.iter().find(|n| n.1 == *cara);
                let papel = suya.map(|n| n.0);
                assert_eq!(
                    papel,
                    Some(accesskit::Role::Label),
                    "{hoja:?}: {:?}",
                    m.nombres()
                );
            }
            let nombres = m.nombres();
            assert!(nombres.contains(&frase), "{hoja:?} «{frase}»: {nombres:?}");
            let avisa = nombres.contains(&"Bruno necesita actualizar Burbuja");
            assert_eq!(avisa, escena == "por-compartir-vieja", "{hoja:?}");
        }
    }
}
fn reparto(s: &mut Sala) -> &mut comun::api::Reparto {
    s.capsula.as_mut().unwrap().reparto.as_mut().unwrap()
}

/// Con el nombre, el resumen y la gente más largos que se aceptan, nada se corta ni se sale: se desplaza.
#[test]
fn de_cerca_nada_sale_cortado() {
    const LARGO: &str = "SERVIDOR DE LA COMUNIDAD PARA LA GRAN CARRERA LUNAR DEL 2009";
    const PERSONA: &str = "Maximiliano Alejandro R.";
    let mut mal = vec![];
    for escena in [
        "por-compartir",
        "por-compartir-vieja",
        "ocho-ajena",
        "ocho-sin-juego",
    ] {
        for idioma in [Idioma::Es, Idioma::En] {
            for medida in [vec2(853., 432.), MEDIDAS[0], MEDIDAS[1]] {
                for ofrecida in [false, true] {
                    let mut m = Mesa::con(escena, idioma, Copia::AlDia);
                    m.medida = medida;
                    let mut e = (*m.motor.estado()).clone();
                    let s = e.sala.as_mut().unwrap();
                    s.nombre_anfitrion = PERSONA.into();
                    s.gente.iter_mut().for_each(|g| g.nombre = PERSONA.into());
                    e.amigos.iter_mut().for_each(|a| a.nombre = PERSONA.into());
                    let puesta = s.capsula.as_mut().unwrap();
                    puesta.nombre = LARGO.into();
                    puesta
                        .reparto
                        .iter_mut()
                        .for_each(|r| r.ofrecida = ofrecida);
                    s.juego.as_mut().unwrap().nombre = LARGO.into();
                    let suya = e.capsulas.iter_mut().find(|c| c.id == puesta.id).unwrap();
                    suya.nombre = LARGO.into();
                    suya.autor = "W".repeat(60);
                    suya.version = "1".repeat(20);
                    suya.resumen = "palabras largas ".repeat(25);
                    let ids: Vec<String> = e.capsulas.iter().map(|c| c.id.clone()).collect();
                    m.con_estado(e);
                    m.ver_capsulas();
                    for id in ids {
                        m.i.memoria.de_cerca = Some(id);
                        m.i.abrir(&m.ctx.clone(), Hoja::UnaCapsula);
                        m.pasar(0.5);
                        // Bajo su cara, el puro nombre sí se corta: la frase lo dice entero.
                        let cortados = m.pintado.iter().filter(|p| p.1 && p.0 != PERSONA);
                        let que = format!("{escena} {idioma:?} {medida:?}");
                        mal.extend(cortados.map(|p| format!("{que}: {}", p.0)));
                        for n in &m.leido {
                            let suya =
                                n.0 == accesskit::Role::Button && n.2.top() < m.medida.y - 160.;
                            let mide = n.2.width() >= 40. && n.2.height() >= 32.;
                            assert!(!suya || mide, "{que}: {n:?}");
                        }
                    }
                }
            }
        }
    }
    mal.retain(|m| !m.ends_with(LARGO));
    assert!(mal.is_empty(), "{mal:#?}");
}

/// Con cada escena, cada una de sus cápsulas se puede ver, y también cuando se va mientras se ve.
#[test]
fn ninguna_capsula_se_cae_de_cerca() {
    for escena in mentira::ESCENAS {
        let (mut m, motor) = Mesa::con_titere(escena);
        let mut e = (*motor.estado()).clone();
        if !e.yo.nacido {
            continue;
        }
        for id in e.capsulas.iter().map(|c| c.id.clone()).collect::<Vec<_>>() {
            for medida in [vec2(853., 432.), MEDIDAS[1]] {
                m.medida = medida;
                m.i.memoria.de_cerca = Some(id.clone());
                m.i.abrir(&m.ctx.clone(), Hoja::UnaCapsula);
                m.pasar(0.2);
                assert_eq!(m.hoja(), Some(Hoja::UnaCapsula), "{escena}: {id}");
            }
        }
        e.capsulas.clear();
        *motor.estado.lock().unwrap() = Arc::new(e);
        m.pasar(0.5);
        assert_ne!(m.hoja(), Some(Hoja::UnaCapsula), "{escena}");
    }
}
