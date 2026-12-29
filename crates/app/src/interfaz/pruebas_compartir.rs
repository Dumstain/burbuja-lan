//! La cápsula que se comparte con todos: quién la tiene, quién la pide y lo que se lee antes de instalarla.
use super::{
    partida::{LARGO, PERSONA},
    respiro::MEDIDAS,
    tarjetas::ante_la_escena,
    *,
};
use comun::api::{Aloja, ParaJuego, Sala};
use lienzo::Lienzo;

const TARJETA: &str = "Valentina comparte la cápsula Torneo de Canicas";

#[test]
fn compartir_con_todos_cuenta_quienes_ya_la_tienen() {
    let mut m = Mesa::nueva("alojar-mia");
    m.como_jugar();
    // Se comparte la cápsula, no el juego.
    assert!(m.dice("Cápsula Torneo de Canicas") && m.dice("Todavía no la tiene nadie."));
    m.enfocar("Compartir con todos");
    m.tecla(Key::Enter);
    let manda = "Se la mandé a Marisol, Diego, Bruno. Falta que acepten.";
    assert!(m.dice(manda) && !m.dice("Compartir con todos"));
    m.pasar(4.5);
    assert!(m.dice("Diego, ya la tiene") && m.dice("Marisol, ya la tiene"));
    let falta = "Se la mandé a Bruno. Falta que acepte.";
    assert!(m.dice(falta), "{:?}", m.nombres());
    // Con todos adentro ya no hay a quién.
    m.pasar(2.);
    assert!(m.dice("Ya la tienen todos.") && !m.dice("Falta que"));

    // En la burbuja de otro no hay nada que compartir, ni con una cápsula que ya trae Burbuja.
    for escena in ["alojar", "sala"] {
        let mut m = Mesa::nueva(escena);
        let e = m.motor.estado();
        if let Some(c) = e.capsulas.iter().find(|c| c.incluida && escena == "sala") {
            let (id, programa) = (c.id.clone(), None);
            m.motor.mandar(Orden::UsarCapsula { id, programa });
        }
        m.como_jugar();
        assert_eq!(m.hoja(), Some(Hoja::ComoJugar), "{escena}");
        assert!(!m.dice("Compartir con todos") && !m.dice("ya la tienen"));
    }
}

/// A quien no le puede llegar se le nombra. Y si nadie la puede recibir, no hay botón.
#[test]
fn a_quien_tiene_una_burbuja_vieja_se_le_nombra() {
    let mut m = Mesa::nueva("comparto-vieja");
    m.como_jugar();
    assert!(m.dice("2 de 3 ya la tienen") && m.dice("Bruno necesita actualizar Burbuja"));
    let (mut m, motor) = Mesa::con_titere("comparto-vieja");
    motor.cambia(|s| {
        let r = s.capsula.as_mut().unwrap().reparto.as_mut().unwrap();
        r.ofrecida = false;
        r.no_pueden = r.tienen.drain(..).chain(r.no_pueden.drain(..)).collect();
    });
    m.como_jugar();
    assert!(!m.dice("Compartir con todos") && m.dice("Todavía no la tiene nadie."));
    let nombra = "Necesitan actualizar Burbuja: Marisol, Diego, Bruno";
    assert!(m.dice(nombra), "{:?}", m.nombres());
}

/// Pedirla es decirlo, y lo dicho se va en unos segundos: a quien la puso le queda un aviso que la comparte.
#[test]
fn si_me_piden_la_capsula_queda_un_aviso() {
    let pide = |motor: &Titere, de, texto: &str| {
        let texto = texto.to_owned();
        motor.suceden(&[Suceso::Dijo { de, texto }]);
    };
    // La pide con el botón, en su idioma.
    for texto in [
        "¿Me compartes la cápsula Torneo de Canicas?",
        "Could you share the Torneo de Canicas capsule?",
    ] {
        let (mut m, motor) = Mesa::con_titere("alojar-mia");
        m.i.atencion();
        pide(&motor, m.amigo("Marisol"), texto);
        m.pasar(9.);
        assert!(m.i.atencion() && m.dice(PIDE), "{:?}", m.nombres());
        m.tocar("Compartir con todos");
        assert_eq!(motor.pidieron(), [Orden::CompartirCapsula]);
    }
    // Lo que ya se contestó no se vuelve a preguntar, y si la pide otra persona, sí.
    let (mut m, motor) = Mesa::con_titere("alojar-mia");
    let texto = "¿Me compartes la cápsula Torneo de Canicas?";
    pide(&motor, m.amigo("Marisol"), texto);
    m.pasar(1.);
    m.tocar("Cerrar");
    m.i.atencion();
    pide(&motor, m.amigo("Marisol"), texto);
    m.pasar(1.);
    assert!(!m.dice(PIDE) && !m.i.atencion());
    pide(&motor, m.amigo("Diego"), texto);
    m.pasar(1.);
    assert!(m.dice("Diego te pide la cápsula Torneo de Canicas.") && m.i.atencion());
    // En cuanto la tiene, por donde haya sido, no queda nada que contestar.
    let diego = m.amigo("Diego");
    motor.cambia(|s| {
        let r = s.capsula.as_mut().unwrap().reparto.as_mut().unwrap();
        r.tienen.push(diego);
    });
    m.pasar(1.);
    assert!(!m.dice("te pide la cápsula") && motor.pidieron().is_empty());
}
const PIDE: &str = "Marisol te pide la cápsula Torneo de Canicas.";

/// Sin ella puede alojar, pero nada crea la partida por él.
#[test]
fn a_quien_aloja_tambien_se_le_dice_que_le_falta() {
    let (mut m, motor) = Mesa::con_titere("falta-capsula");
    let quien = m.motor.estado().yo.id;
    let lista = false;
    motor.cambia(|s| s.aloja = Some(Aloja { quien, lista }));
    m.pasar(1.);
    let dice = "Te falta la cápsula Isla de Cubos: tienes que crear la partida a mano.";
    assert!(m.dice(dice), "{:?}", m.nombres());
    m.como_jugar();
    assert!(m.dice(dice) && m.dice("Pedírsela a Valentina"));
    assert!(!m.dice("entrarías directo"));
}

/// La que se acepta se pone sola en los juegos que declara, también en uno que ya tenía la suya.
#[test]
fn antes_de_instalarla_se_lee_con_que_juegos_se_usa() {
    let mut m = Mesa::nueva("oferta");
    let mut lee = |juegos: &[(&str, Option<&str>)]| {
        let e = m.motor.estado();
        let juego = |(juego, quita): &(&str, Option<&str>)| ParaJuego {
            juego: juego.to_string(),
            quita: quita.map(str::to_owned),
        };
        m.i.memoria.por_instalar = Some(PorInstalar {
            de: hojas::Origen::Archivo("D:/x.burbuja".into()),
            capsula: e.capsulas[0].clone(),
            reemplaza: None,
            juegos: juegos.iter().map(juego).collect(),
        });
        m.i.abrir(&m.ctx.clone(), Hoja::InstalarCapsula);
        m.pasar(0.8);
        let suyas = |s: &&str| s.starts_with("Se va a usar") || s.contains("el lugar de");
        let suyas = m.nombres().into_iter().filter(suyas);
        let mut suyas: Vec<String> = suyas.map(str::to_owned).collect();
        suyas.sort();
        suyas
    };
    assert!(lee(&[]).is_empty());
    let dos = [("Rally de Arena", Some("Rally")), ("Isla Perdida", None)];
    let dice = [
        "En Rally de Arena va a ocupar el lugar de la cápsula Rally.",
        "Se va a usar con: Rally de Arena, Isla Perdida.",
    ];
    assert_eq!(lee(&dos), dice);
}

/// Lo que mi juego va a recibir lo escribió quien la comparte: se lee con cuidado, y no se dice que no corre nada.
#[test]
fn los_argumentos_de_una_compartida_se_leen_con_cuidado() {
    let (nada, abre) = ("No corre nada", "Abre el juego así:");
    let color = |m: &Mesa, dice: &str| {
        let suyo = m.formas.iter().find_map(|f| match f {
            Shape::Text(x) if x.galley.text() == dice => Some(x.galley.job.sections[0].clone()),
            _ => None,
        });
        suyo.unwrap_or_else(|| panic!("no está «{dice}»"))
            .format
            .color
    };
    let mut m = Mesa::nueva("oferta");
    m.como_jugar();
    m.tocar("Ver");
    m.pasar(1.2);
    assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    assert!(!m.dice(nada) && m.dice("-host"));
    assert_eq!(color(&m, abre), Colores::dia().ojo);
    // De un archivo que yo elegí se lee como siempre.
    let ruta = "D:/x.burbuja".into();
    let p = m.i.memoria.por_instalar.as_mut().unwrap();
    p.de = hojas::Origen::Archivo(ruta);
    m.pasar(0.2);
    assert!(!m.dice(nada) && color(&m, abre) == Colores::dia().tinta);
}

/// La tarjeta lleva a la hoja de siempre, que dice de quién viene, y nada se instala sin tocar «Instalar».
#[test]
fn la_capsula_que_me_comparten_se_ve_antes_de_instalarla() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    let mut m = ante_la_escena(&l, "oferta", MEDIDAS[1]);
    m.pasar(2.);
    assert!(m.dice(TARJETA) && m.sonidos.contains(&Sonido::Invitacion));
    // Lo dice su tarjeta: no hace falta otro aviso de que me falta.
    assert!(!m.dice("Te falta la cápsula") && !m.dice("Pedírsela"));
    let tengo = |m: &Mesa| m.motor.estado().capsulas.len();
    let antes = tengo(&m);
    m.tocar("Ver");
    // Viene en camino, y la tarjeta espera.
    assert!(!m.activo("Ver") && !m.activo("Ahora no"));
    m.pasar(1.2);
    assert_eq!((m.hoja(), tengo(&m)), (Some(Hoja::InstalarCapsula), antes));
    for avisa in [
        "Te la comparte Valentina.",
        "Solo acéptala de alguien de confianza.",
    ] {
        assert!(m.dice(avisa), "{:?}", m.nombres());
    }
    m.tocar("Instalar");
    m.pasar(0.5);
    assert_eq!((m.hoja(), tengo(&m)), (None, antes + 1));
    assert!(!m.dice(TARJETA) && m.dice("Alojar"));
}

/// En la ventana chica no hay más lugar que encima de la pastilla del juego: se va, y vuelve al contestar.
#[test]
fn la_pastilla_del_juego_le_deja_su_lugar_a_la_tarjeta() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    let mut m = ante_la_escena(&l, "oferta", MEDIDAS[0]);
    let pastilla = |m: &Mesa| m.leido.iter().any(|n| n.1 == "Torneo de Canicas");
    m.pasar(2.);
    assert!(m.dice(TARJETA) && !pastilla(&m), "{:?}", m.nombres());
    m.tocar("Ahora no");
    m.pasar(0.5);
    assert!(pastilla(&m));
}

/// Con su nota y su cápsula es alta, y aun así encuentra dónde: ni encima de una cara ni pegada a la pastilla del juego.
#[test]
fn la_tarjeta_de_quien_comparte_no_tapa_a_nadie() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    let mas = [vec2(960., 600.), vec2(1093., 566.), vec2(1920., 1080.)];
    for medida in MEDIDAS.into_iter().chain(mas) {
        let mut m = ante_la_escena(&l, "oferta", medida);
        m.pasar(2.);
        let suya = m
            .leido
            .iter()
            .find(|n| n.1.starts_with(TARJETA) && n.2.is_positive());
        let caja = suya.expect("no salió su tarjeta").2;
        let caras = crate::interfaz::momento::caras(&m.ctx, &m.fondo, &m.i.mundo);
        for (centro, r) in caras {
            assert!(
                caja.distance_to_pos(centro) > 0.95 * r,
                "{medida:?}: {caja:?} {centro:?}"
            );
        }
        let pastilla = m.leido.iter().find(|n| n.1 == "Torneo de Canicas");
        assert!(
            pastilla.is_none_or(|n| !n.2.expand(8.).intersects(caja)),
            "{medida:?}"
        );
        assert!(pastilla.is_some() || medida.y <= 600., "{medida:?}");
    }
}

/// Los milisegundos cambian cada segundo y acercan o alejan la burbuja: su tarjeta va con ella, sin brincar ni apagarse.
#[test]
fn la_tarjeta_sigue_a_su_burbuja_y_no_deja_de_contestar() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for medida in MEDIDAS {
        let mut m = ante_la_escena(&l, "oferta", medida);
        let quien = m.amigo("Valentina");
        let motor = m.con_estado((*m.motor.estado()).clone());
        m.pasar(2.);
        let mut antes = m.caja("Ver");
        for (segundo, ms) in [40, 46, 38, 90, 20, 110, 60, 75].into_iter().enumerate() {
            motor.cambia(|s| {
                let suyo = s.gente.iter_mut().find(|g| g.id == quien);
                suyo.unwrap().ms = Some(ms);
            });
            for _ in 0..30 {
                m.cuadro(vec![]);
                let dice = format!("{medida:?}, segundo {segundo}, {ms} ms");
                assert!(m.activo("Ver") && m.activo("Ahora no"), "{dice}");
                let ahora = m.caja("Ver");
                assert!(
                    ahora.min.distance(antes.min) < 8.,
                    "{dice}: {antes} {ahora}"
                );
                antes = ahora;
            }
        }
    }
}

/// «Ahora no» no vuelve a preguntar, pero se puede cambiar de idea en «Cómo jugar».
#[test]
fn la_que_no_quise_queda_a_la_mano() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    let mut m = ante_la_escena(&l, "oferta", MEDIDAS[1]);
    m.pasar(2.);
    m.tocar("Ahora no");
    m.pasar(1.);
    assert!(!m.dice("Ver") && !m.dice("Te falta la cápsula"));
    m.como_jugar();
    assert!(m.dice(TARJETA), "{:?}", m.nombres());
    m.enfocar("Ver");
    m.tecla(Key::Enter);
    m.pasar(1.5);
    assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    // Decir que no desde ahí tampoco la instala.
    m.tocar("Ahora no");
    assert_eq!(m.hoja(), None);
    assert!(m.motor.estado().sala.as_ref().unwrap().oferta.is_some());
}

/// Si deja de compartirla, o cambia de cápsula, la pregunta se va: contestar sería instalar otra.
#[test]
fn si_ya_no_la_comparte_la_pregunta_se_cierra() {
    for cambia in [(|s| s.oferta = None) as fn(&mut Sala), |s| {
        s.oferta.as_mut().unwrap().version = "2.0".into()
    }] {
        let (mut m, motor) = Mesa::con_titere("oferta");
        m.como_jugar();
        m.tocar("Ver");
        m.pasar(1.2);
        assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
        motor.cambia(cambia);
        m.pasar(0.5);
        assert_eq!(m.hoja(), None);
        assert_eq!(motor.pidieron(), [Orden::MirarOferta]);
    }
}

#[test]
fn la_tarjeta_dice_entero_lo_que_comparten() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for idioma in [Idioma::Es, Idioma::En] {
        for medida in MEDIDAS {
            let fondo = Fondo::nuevo(l.gl());
            let mut m = Mesa::ante("oferta", idioma, Copia::AlDia, fondo);
            m.medida = medida;
            let mut e = (*m.motor.estado()).clone();
            let s = e.sala.as_mut().unwrap();
            let o = s.oferta.as_mut().unwrap();
            o.nombre = LARGO.into();
            let suyos = s.gente.iter_mut().filter(|g| g.id == o.de);
            suyos.for_each(|g| g.nombre = PERSONA.into());
            let suyos = e.amigos.iter_mut().filter(|a| a.id == o.de);
            suyos.for_each(|a| a.nombre = PERSONA.into());
            m.con_estado(e);
            m.pasar(3.);
            let dice = textos::para(idioma).comparte(PERSONA, LARGO);
            assert!(m.pintado.contains(&(dice, false)), "{:?}", m.pintado);
        }
    }
}
