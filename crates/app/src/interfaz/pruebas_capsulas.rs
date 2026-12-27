//! Quitar una cápsula: sin su archivo no hay regreso, así que se pregunta; y contestada, se sigue donde estaba.
use super::{
    respiro::{MEDIDAS, doble, quitar},
    *,
};

const NUEVAS: [&str; 6] = ["Aaa", "Bbb", "Ccc", "Ddd", "Eee", "Fff"];

/// La hoja de las cápsulas, con estas de más.
fn con_capsulas(escena: &str, medida: Vec2, nuevas: &[&str]) -> Mesa {
    let mut m = Mesa::nueva(escena);
    m.medida = medida;
    for nombre in nuevas {
        let hilo = format!("{:?}", std::thread::current().id());
        let (_c, ruta) = Carpeta::con(&hilo, &format!("{nombre}.burbuja"));
        for orden in [
            Orden::MirarCapsula(ruta.clone()),
            Orden::InstalarCapsula(ruta),
        ] {
            m.motor.mandar(orden).recv().unwrap().unwrap();
        }
    }
    m.i.memoria.juegos.en_capsulas(true);
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(1.);
    m
}

fn instaladas(m: &Mesa) -> Vec<String> {
    let e = m.motor.estado();
    e.capsulas.iter().map(|c| c.nombre.clone()).collect()
}

/// De quién se está preguntando.
fn pregunta_por(m: &Mesa) -> String {
    assert_eq!(m.hoja(), Some(Hoja::QuitarCapsula));
    m.i.memoria.por_quitar.as_ref().unwrap().nombre.clone()
}

fn enfocado(m: &Mesa) -> Option<Rect> {
    let id = m.ctx.memory(|x| x.focused())?;
    Some(m.ctx.read_response(id)?.rect)
}

/// El centro del basurero de esa cápsula: el que cae a la altura de su nombre.
fn basurero(m: &Mesa, nombre: &str) -> Pos2 {
    let suyo = |n: &&(accesskit::Role, String, Rect, bool)| {
        n.0 == accesskit::Role::Row && n.1.starts_with(nombre)
    };
    let renglon = m.leido.iter().find(suyo).unwrap().2;
    let mut suyos = m.leido.iter().filter(|n| n.1 == "Quitar");
    let r = suyos.find(|n| renglon.y_range().contains(n.2.center().y));
    r.unwrap().2.center()
}

/// Baja la lista hasta que se pueda tocar el basurero de esa cápsula, y dice dónde quedó.
fn asomar(m: &mut Mesa, nombre: &str) -> Pos2 {
    let (arriba, abajo) = (190., m.medida.y - 170.);
    for _ in 0..6 {
        let p = basurero(m, nombre);
        if p.y > arriba && p.y < abajo {
            return p;
        }
        m.cuadro(vec![
            Event::PointerMoved(pos2(m.medida.x / 2., 300.)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., (arriba + abajo) / 2. - p.y),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Trackpad,
                modifiers: Modifiers::NONE,
            },
        ]);
        m.pasar(0.5);
    }
    panic!("«{nombre}» no se asoma");
}

/// Las que se pueden quitar: la que ya traía y las nuevas.
fn con_basurero(m: &Mesa) -> Vec<String> {
    let e = m.motor.estado();
    let suyas = e.capsulas.iter().filter(|c| !c.incluida);
    suyas.map(|c| c.nombre.clone()).collect()
}

#[test]
fn un_toque_en_el_basurero_pregunta_y_no_quita() {
    for medida in MEDIDAS {
        for no in ["Ahora no", "Escape", "afuera", "Cerrar"] {
            let mut m = con_capsulas("casa", medida, &NUEVAS[..2]);
            let antes = instaladas(&m);
            m.clic(quitar(&m)[0].center());
            m.pasar(0.7);
            let nombre = pregunta_por(&m);
            assert!(m.dice(&format!("¿Quitar {nombre}?")), "{:?}", m.nombres());
            assert!(m.dice("Para volver a usarla necesitarás su archivo."));
            match no {
                "Escape" => m.tecla(Key::Escape),
                "afuera" => m.clic(pos2(40., 300.)),
                _ => m.tocar(no),
            }
            m.pasar(0.5);
            assert_eq!(m.hoja(), Some(Hoja::Juegos), "{medida:?} {no}");
            assert!(m.dice("Suelta aquí un archivo .burbuja"), "{no}");
            assert_eq!(instaladas(&m), antes, "{medida:?} {no}");
            // La hoja de las cápsulas ya no tiene a dónde regresar: se cierra.
            m.tecla(Key::Escape);
            assert_eq!(m.hoja(), None);
        }
    }
}

#[test]
fn decir_que_si_quita_solo_esa_y_regresa_a_la_lista() {
    for medida in MEDIDAS {
        for cual in 0..4 {
            let mut m = con_capsulas("casa", medida, &NUEVAS[..2]);
            let mut espera = instaladas(&m);
            let nombre = con_basurero(&m)[cual].clone();
            let p = asomar(&mut m, &nombre);
            m.clic(p);
            m.pasar(0.7);
            assert_eq!(pregunta_por(&m), nombre);
            m.tocar("Quitar");
            espera.retain(|c| *c != nombre);
            assert_eq!(instaladas(&m), espera, "{medida:?} {cual}");
            assert_eq!(m.hoja(), Some(Hoja::Juegos));
            assert!(!m.dice(&nombre), "{:?}", m.nombres());
        }
    }
}

/// La que se usa en mi burbuja se puede quitar, y la sala la suelta.
#[test]
fn la_que_se_esta_usando_tambien_se_quita() {
    let mut m = con_capsulas("sala", MEDIDAS[1], &NUEVAS[..1]);
    let id = m.motor.estado().capsulas.last().unwrap().id.clone();
    m.motor.mandar(Orden::UsarCapsula { id, programa: None });
    m.pasar(0.3);
    let puesta = |m: &Mesa| m.motor.estado().sala.as_ref().unwrap().capsula.is_some();
    assert!(puesta(&m));
    let p = asomar(&mut m, "Aaa");
    m.clic(p);
    m.pasar(0.7);
    assert!(pregunta_por(&m) == "Aaa" && puesta(&m));
    m.tocar("Quitar");
    assert!(!puesta(&m) && !instaladas(&m).contains(&"Aaa".into()));
}

/// Ni que sí ni que no: el segundo toque cae en cualquier lado de la pregunta, o fuera de ella.
#[test]
fn un_doble_clic_en_el_basurero_no_contesta() {
    for medida in MEDIDAS {
        for cual in 0..3 {
            for cuadros in 0..14 {
                let mut m = con_capsulas("casa", medida, &NUEVAS);
                let nombre = con_basurero(&m)[cual].clone();
                let (antes, p) = (instaladas(&m), asomar(&mut m, &nombre));
                doble(&mut m, p, cuadros);
                assert_eq!(
                    (m.hoja(), instaladas(&m)),
                    (Some(Hoja::QuitarCapsula), antes),
                    "{medida:?}, basurero {cual}, {cuadros} cuadros"
                );
            }
        }
    }
}

/// Contestada la pregunta con un doble clic, lo que vuelve debajo del puntero no contesta: ni pregunta por otra ni la usa.
#[test]
fn un_doble_clic_en_la_pregunta_no_toca_la_lista_que_vuelve() {
    for medida in MEDIDAS {
        for boton in ["Quitar", "Ahora no"] {
            for cuadros in 0..14 {
                let mut m = con_capsulas("sala", medida, &NUEVAS);
                let antes = instaladas(&m).len();
                let p = asomar(&mut m, "Bbb");
                m.clic(p);
                m.pasar(0.8);
                let p = m.caja(boton).center();
                doble(&mut m, p, cuadros);
                let que = format!("{medida:?} «{boton}», {cuadros} cuadros");
                assert_eq!(m.hoja(), Some(Hoja::Juegos), "{que}");
                let quedan = antes - (boton == "Quitar") as usize;
                assert_eq!(instaladas(&m).len(), quedan, "{que}");
                let e = m.motor.estado();
                assert!(e.sala.as_ref().unwrap().capsula.is_none(), "{que}");
            }
        }
    }
}

#[test]
fn si_la_capsula_ya_no_esta_la_pregunta_se_quita_sola() {
    let mut m = con_capsulas("casa", MEDIDAS[0], &NUEVAS[..2]);
    let p = asomar(&mut m, "Bbb");
    m.clic(p);
    m.pasar(0.7);
    assert_eq!(pregunta_por(&m), "Bbb");
    // Que cambie otra no le hace nada.
    let e = m.motor.estado();
    let id = |nombre: &str| {
        let suya = e.capsulas.iter().find(|c| c.nombre == nombre);
        suya.unwrap().id.clone()
    };
    m.motor.mandar(Orden::QuitarCapsula(id("Aaa")));
    m.pasar(0.3);
    assert!(pregunta_por(&m) == "Bbb" && m.dice("¿Quitar Bbb?"));
    m.motor.mandar(Orden::QuitarCapsula(id("Bbb")));
    m.pasar(0.3);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

/// El nombre es el que se leyó al tocar, aunque la cápsula cambie mientras tanto.
#[test]
fn la_pregunta_no_cambia_de_nombre() {
    let mut m = con_capsulas("casa", MEDIDAS[0], &NUEVAS[..1]);
    let mut e = (*m.motor.estado()).clone();
    let motor = m.con_estado(e.clone());
    m.i.memoria.juegos.en_capsulas(true);
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(1.);
    let p = asomar(&mut m, "Aaa");
    m.clic(p);
    m.pasar(0.3);
    let c = e.capsulas.iter_mut().find(|c| c.nombre == "Aaa").unwrap();
    c.nombre = "Otra".into();
    let id = c.id.clone();
    *motor.estado.lock().unwrap() = Arc::new(e);
    m.pasar(0.5);
    assert!(
        m.dice("¿Quitar Aaa?") && !m.dice("Otra"),
        "{:?}",
        m.nombres()
    );
    motor.ordenes.lock().unwrap().clear();
    m.tocar("Quitar");
    let ordenes = motor.ordenes.lock().unwrap();
    assert_eq!(*ordenes, [Orden::QuitarCapsula(id)]);
}

/// Desplazada hasta abajo, la lista vuelve a la misma altura.
#[test]
fn al_regresar_la_lista_esta_donde_estaba() {
    for (si, medida) in [(false, MEDIDAS[0]), (true, MEDIDAS[0]), (false, MEDIDAS[1])] {
        let mut m = con_capsulas("casa", medida, &NUEVAS);
        let p = asomar(&mut m, "Bbb");
        let (tipo, antes) = (accesskit::Role::Row, m.leido.clone());
        let altura = |leido: &[(accesskit::Role, String, Rect, bool)], n: &str| {
            let suyo = leido.iter().find(|x| x.0 == tipo && x.1.starts_with(n));
            suyo.unwrap().2.top()
        };
        m.clic(p);
        m.pasar(0.8);
        assert_eq!(pregunta_por(&m), "Bbb");
        m.tocar(if si { "Quitar" } else { "Ahora no" });
        m.pasar(0.6);
        let corrio = altura(&m.leido, "Aaa") - altura(&antes, "Aaa");
        assert!(corrio.abs() < 1., "{medida:?} {si}: {corrio}");
    }
}

/// Con el teclado: decir que no regresa al mismo basurero; que sí, al de la que sube; y sin ninguna más, al título.
#[test]
fn el_foco_regresa_a_un_lugar_con_sentido() {
    let mut m = con_capsulas("casa", MEDIDAS[1], &NUEVAS[..2]);
    let ir_a = |m: &mut Mesa, p: Pos2| {
        for _ in 0..30 {
            if enfocado(m).is_some_and(|r| r.contains(p) && r.width() < 60.) {
                return;
            }
            m.tecla(Key::Tab);
        }
        panic!("el tabulador no llegó");
    };
    let contesta = |m: &mut Mesa, dice: &str| {
        m.pasar(0.5);
        let p = m.caja(dice).center();
        for _ in 0..6 {
            m.tecla(Key::Tab);
            if enfocado(m).is_some_and(|r| r.contains(p)) {
                break;
            }
        }
        m.tecla(Key::Enter);
        m.pasar(1.);
        assert_eq!(m.hoja(), Some(Hoja::Juegos));
    };
    let aaa = basurero(&m, "Aaa");
    ir_a(&mut m, aaa);
    m.tecla(Key::Enter);
    assert_eq!(pregunta_por(&m), "Aaa");
    m.tecla(Key::Escape);
    m.pasar(1.);
    assert!(enfocado(&m).unwrap().contains(aaa));
    m.tecla(Key::Enter);
    contesta(&mut m, "Ahora no");
    assert!(enfocado(&m).unwrap().contains(aaa));
    // La que sube queda justo ahí.
    m.tecla(Key::Enter);
    contesta(&mut m, "Quitar");
    assert_eq!(basurero(&m, "Bbb"), aaa);
    assert!(enfocado(&m).unwrap().contains(aaa));
    // Era la última: el foco pasa a la de arriba, hasta que no queda ninguna.
    while let Some(ultima) = quitar(&m).last().copied() {
        ir_a(&mut m, ultima.center());
        m.tecla(Key::Enter);
        contesta(&mut m, "Quitar");
        let arriba = quitar(&m).last().map(|r| r.center());
        let foco = enfocado(&m).unwrap();
        assert!(foco.contains(arriba.unwrap_or(m.caja("Juegos").center())));
    }
}

/// El motor tarda en quitarla: el foco no se va con ella.
#[test]
fn el_foco_no_se_pierde_si_la_capsula_tarda_en_irse() {
    let mut m = con_capsulas("casa", MEDIDAS[1], &NUEVAS[..2]);
    let mut e = (*m.motor.estado()).clone();
    let motor = m.con_estado(e.clone());
    m.i.memoria.juegos.en_capsulas(true);
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(1.);
    let p = asomar(&mut m, "Aaa");
    m.clic(p);
    m.pasar(0.7);
    m.tocar("Quitar");
    let bbb = basurero(&m, "Bbb");
    assert!(enfocado(&m).unwrap().contains(bbb));
    e.capsulas.retain(|c| c.nombre != "Aaa");
    *motor.estado.lock().unwrap() = Arc::new(e);
    m.pasar(1.);
    let sube = basurero(&m, "Bbb");
    let foco = enfocado(&m).unwrap();
    assert!(foco.contains(sube), "{foco} {sube} {bbb}");
}

#[test]
fn la_pregunta_cabe_con_un_nombre_largo() {
    // De 60 letras, lo más que se acepta al instalar.
    let nombre = "SERVIDOR DE LA COMUNIDAD PARA LA GRAN CARRERA LUNAR DEL 2009";
    assert_eq!(nombre.chars().count(), 60);
    for idioma in [Idioma::Es, Idioma::En] {
        let mut m = Mesa::con("casa", idioma, Copia::AlDia);
        m.medida = MEDIDAS[0];
        let t = m.i.frases();
        let mut e = (*m.motor.estado()).clone();
        e.capsulas.retain(|c| !c.incluida);
        e.capsulas.truncate(1);
        e.capsulas[0].nombre = nombre.into();
        m.con_estado(e);
        m.i.memoria.juegos.en_capsulas(true);
        m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
        m.pasar(1.);
        m.tocar(t.quitar);
        for dice in [&*t.quitar_capsula_titulo(nombre), t.quitar_capsula_texto] {
            let entera = (dice.to_owned(), false);
            assert!(m.pintado.contains(&entera), "{:?}", m.pintado);
        }
    }
}
