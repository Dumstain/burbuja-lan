//! La repisa de cápsulas, y quitar una: sin su archivo no hay regreso, así que se pregunta; y contestada, se sigue donde estaba.
use super::{
    respiro::{MEDIDAS, doble},
    *,
};
use comun::api::Capsula;

const NUEVAS: [&str; 6] = ["Aaa", "Bbb", "Ccc", "Ddd", "Eee", "Fff"];
/// Los que pasan entre un toque y el otro de un doble clic.
pub const CUADROS: [u32; 5] = [0, 3, 6, 9, 12];
/// El basurero de la hoja de cerca.
const BASURERO: &str = "Quitar de esta PC";

impl Mesa {
    /// La pestaña de las cápsulas, ya con los juegos buscados.
    pub fn ver_capsulas(&mut self) {
        self.i.memoria.juegos.en_capsulas(true);
        self.i.abrir(&self.ctx.clone(), Hoja::Juegos);
        self.pasar(1.7);
    }

    /// Lo que se lee en la repisa de una pestaña: son los únicos botones así de altos.
    fn repisa(&self) -> impl Iterator<Item = (&str, Rect)> {
        let alto = |n: &&(accesskit::Role, String, Rect, bool)| {
            n.0 == accesskit::Role::Button && n.2.height() > 100.
        };
        (self.leido.iter().filter(alto)).map(|n| (n.1.as_str(), n.2))
    }

    /// El botón de esa cápsula: dice su nombre y cómo está.
    pub fn en_la_repisa(&self, nombre: &str) -> Rect {
        let suyo = |dice: &str| {
            let sigue = dice.strip_prefix(nombre);
            sigue.is_some_and(|s| s.is_empty() || s.starts_with(", "))
        };
        let suyo = self.repisa().find(|n| suyo(n.0));
        suyo.unwrap_or_else(|| panic!("no está «{nombre}» en {:?}", self.nombres()))
            .1
    }

    /// Baja la repisa hasta que se pueda tocar esa cápsula, y dice dónde quedó.
    pub fn asomar(&mut self, nombre: &str) -> Pos2 {
        // La hoja recién llegada todavía no contesta.
        self.pasar(0.6);
        let (arriba, abajo) = (230., self.medida.y - 170.);
        for _ in 0..12 {
            let p = self.en_la_repisa(nombre).center();
            if p.y > arriba && p.y < abajo {
                return p;
            }
            self.rueda((arriba + abajo) / 2. - p.y);
            // Hasta que se detiene.
            self.pasar(1.);
        }
        panic!("«{nombre}» no se asoma");
    }

    /// Toca una de la repisa: se ve de cerca.
    pub fn de_cerca(&mut self, nombre: &str) {
        let p = self.asomar(nombre);
        self.clic(p);
        self.pasar(0.8);
        assert_eq!(self.hoja(), Some(Hoja::UnaCapsula), "{nombre}");
    }

    /// Con el tabulador, hasta lo que está ahí.
    fn tabular(&mut self, a: Pos2) {
        for _ in 0..40 {
            if enfocado(self).is_some_and(|r| r.contains(a)) {
                return;
            }
            self.tecla(Key::Tab);
        }
        panic!("el tabulador no llegó");
    }
}

/// La pestaña de las cápsulas, con estas de más.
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

fn nombres(m: &Mesa, cuales: impl Fn(&Capsula) -> bool) -> Vec<String> {
    let e = m.motor.estado();
    let suyas = e.capsulas.iter().filter(|c| cuales(c));
    suyas.map(|c| c.nombre.clone()).collect()
}
fn mias(m: &Mesa) -> Vec<String> {
    nombres(m, |_| true)
}
/// Las que se pueden quitar: las otras vienen con Burbuja.
fn instaladas(m: &Mesa) -> Vec<String> {
    nombres(m, |c| !c.incluida)
}

/// De quién se está preguntando.
fn pregunta_por(m: &Mesa) -> String {
    assert_eq!(m.hoja(), Some(Hoja::QuitarCapsula));
    m.i.memoria.por_quitar.as_ref().unwrap().nombre.clone()
}

/// Pregunta por esa: se ve de cerca y se toca su basurero.
fn preguntar_por(m: &mut Mesa, nombre: &str) {
    m.de_cerca(nombre);
    m.tocar(BASURERO);
    m.pasar(0.3);
    assert_eq!(pregunta_por(m), nombre);
}

fn enfocado(m: &Mesa) -> Option<Rect> {
    let id = m.ctx.memory(|x| x.focused())?;
    Some(m.ctx.read_response(id)?.rect)
}

/// Verla nunca cambia lo que se está jugando: ni aquí ni en la burbuja de otra persona.
#[test]
fn tocar_una_capsula_no_manda_nada_solo_la_ensena() {
    for escena in [
        "ocho-en-casa",
        "ocho-capsulas",
        "ocho-en-uso",
        "ocho-ajena",
        "ocho-sin-juego",
        "muchas-capsulas",
    ] {
        let (mut m, motor) = Mesa::con_titere(escena);
        m.ver_capsulas();
        motor.ordenes.lock().unwrap().clear();
        let antes = motor.estado();
        for c in antes.capsulas.iter().step_by(1 + antes.capsulas.len() / 9) {
            m.de_cerca(&c.nombre);
            assert_eq!(m.i.memoria.de_cerca.as_ref(), Some(&c.id), "{escena}");
            m.tecla(Key::Escape);
            assert_eq!(m.hoja(), Some(Hoja::Juegos), "{escena}: {}", c.nombre);
        }
        let ordenes = motor.ordenes.lock().unwrap();
        assert!(ordenes.is_empty(), "{escena}: {ordenes:?}");
    }
}

/// El segundo toque cae donde estén los botones de su hoja, y ninguno contesta todavía.
#[test]
fn un_doble_clic_en_una_capsula_solo_la_ensena() {
    for medida in MEDIDAS {
        for (i, cuadros) in CUADROS.into_iter().enumerate() {
            let (mut m, motor) = Mesa::con_titere("ocho-capsulas");
            m.medida = medida;
            m.ver_capsulas();
            let nombre = motor.estado().capsulas[i].nombre.clone();
            let p = m.asomar(&nombre);
            motor.ordenes.lock().unwrap().clear();
            doble(&mut m, p, cuadros);
            let que = format!("{medida:?} «{nombre}», {cuadros} cuadros");
            assert_eq!(m.hoja(), Some(Hoja::UnaCapsula), "{que}");
            assert!(motor.ordenes.lock().unwrap().is_empty(), "{que}");
        }
    }
}

#[test]
fn un_toque_en_el_basurero_pregunta_y_no_quita() {
    for medida in MEDIDAS {
        for no in ["Ahora no", "Escape", "afuera", "Cerrar"] {
            let mut m = con_capsulas("casa", medida, &NUEVAS[..2]);
            let antes = instaladas(&m);
            preguntar_por(&mut m, "Aaa");
            assert!(m.dice("¿Quitar Aaa de esta PC?"), "{:?}", m.nombres());
            assert!(m.dice("Para volver a usarla necesitarás su archivo."));
            match no {
                "Escape" => m.tecla(Key::Escape),
                "afuera" => m.clic(pos2(40., 300.)),
                _ => m.tocar(no),
            }
            m.pasar(0.5);
            // Se sigue viendo la misma, y de ahí se regresa a la repisa.
            assert_eq!(m.hoja(), Some(Hoja::UnaCapsula), "{medida:?} {no}");
            assert!(m.dice(BASURERO), "{no}");
            assert_eq!(instaladas(&m), antes, "{medida:?} {no}");
            m.tecla(Key::Escape);
            assert_eq!(m.hoja(), Some(Hoja::Juegos), "{medida:?} {no}");
            // La repisa ya no tiene a dónde regresar: se cierra.
            m.tecla(Key::Escape);
            assert_eq!(m.hoja(), None);
        }
    }
}

#[test]
fn decir_que_si_quita_solo_esa_y_regresa_a_la_repisa() {
    for medida in MEDIDAS {
        for nombre in instaladas(&con_capsulas("casa", medida, &NUEVAS[..2])) {
            let mut m = con_capsulas("casa", medida, &NUEVAS[..2]);
            let mut espera = mias(&m);
            preguntar_por(&mut m, &nombre);
            m.tocar("Quitar");
            espera.retain(|c| *c != nombre);
            assert_eq!(mias(&m), espera, "{medida:?} {nombre}");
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
    preguntar_por(&mut m, "Aaa");
    assert!(puesta(&m));
    m.tocar("Quitar");
    assert!(!puesta(&m) && !instaladas(&m).contains(&"Aaa".into()));
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

/// La que viene con Burbuja volvería a aparecer: no tiene basurero.
#[test]
fn la_que_viene_con_burbuja_no_se_quita() {
    let mut m = Mesa::nueva("ocho-capsulas");
    m.ver_capsulas();
    for c in &m.motor.estado().capsulas {
        m.de_cerca(&c.nombre);
        assert_eq!(m.dice(BASURERO), !c.incluida, "{}", c.nombre);
        m.tecla(Key::Escape);
    }
}

/// Ni que sí ni que no: el segundo toque cae en cualquier lado de la pregunta, o fuera de ella.
#[test]
fn un_doble_clic_en_el_basurero_no_contesta() {
    for medida in MEDIDAS {
        for cual in 0..3 {
            for cuadros in CUADROS {
                let mut m = con_capsulas("casa", medida, &NUEVAS);
                let antes = instaladas(&m);
                m.de_cerca(&antes[cual]);
                let p = m.caja(BASURERO).center();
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
fn un_doble_clic_en_la_pregunta_no_toca_lo_que_vuelve() {
    for medida in MEDIDAS {
        for (boton, vuelve) in [("Quitar", Hoja::Juegos), ("Ahora no", Hoja::UnaCapsula)] {
            for cuadros in CUADROS {
                let mut m = con_capsulas("sala", medida, &NUEVAS);
                let antes = instaladas(&m).len();
                preguntar_por(&mut m, "Bbb");
                let p = m.caja(boton).center();
                doble(&mut m, p, cuadros);
                let que = format!("{medida:?} «{boton}», {cuadros} cuadros");
                assert_eq!(m.hoja(), Some(vuelve), "{que}");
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
    preguntar_por(&mut m, "Bbb");
    // Que cambie otra no le hace nada.
    let e = m.motor.estado();
    let id = |nombre: &str| {
        let suya = e.capsulas.iter().find(|c| c.nombre == nombre);
        suya.unwrap().id.clone()
    };
    m.motor.mandar(Orden::QuitarCapsula(id("Aaa")));
    m.pasar(0.3);
    assert!(pregunta_por(&m) == "Bbb" && m.dice("¿Quitar Bbb de esta PC?"));
    // De su hoja ya no hay nada que enseñar: se regresa hasta la repisa.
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
    m.ver_capsulas();
    preguntar_por(&mut m, "Aaa");
    let c = e.capsulas.iter_mut().find(|c| c.nombre == "Aaa").unwrap();
    c.nombre = "Otra".into();
    let id = c.id.clone();
    *motor.estado.lock().unwrap() = Arc::new(e);
    m.pasar(0.5);
    assert!(
        m.dice("¿Quitar Aaa de esta PC?") && !m.dice("Otra"),
        "{:?}",
        m.nombres()
    );
    motor.ordenes.lock().unwrap().clear();
    m.tocar("Quitar");
    let ordenes = motor.ordenes.lock().unwrap();
    assert_eq!(*ordenes, [Orden::QuitarCapsula(id)]);
}

/// Desplazada, la repisa vuelve a la misma altura: después de ver una, de preguntar por ella y de quitarla.
#[test]
fn al_regresar_la_repisa_esta_donde_estaba() {
    for medida in MEDIDAS {
        for (nombre, hace) in [("Fff", ""), ("Fff", "Ahora no"), ("Bbb", "Quitar")] {
            // Con una menos, en la grande ya caben todas.
            if hace == "Quitar" && medida == MEDIDAS[1] {
                continue;
            }
            let mut m = con_capsulas("casa", medida, &NUEVAS);
            m.pasar(1.);
            let hasta_arriba = m.en_la_repisa("Ccc").top();
            m.rueda(-60.);
            m.asomar(nombre);
            let antes = m.en_la_repisa("Ccc").top();
            assert!(antes < hasta_arriba - 20., "{medida:?} no bajó");
            m.de_cerca(nombre);
            if !hace.is_empty() {
                m.tocar(BASURERO);
                m.pasar(0.3);
                m.tocar(hace);
                m.pasar(0.6);
            }
            if hace != "Quitar" {
                m.tocar("Volver");
                m.pasar(0.6);
            }
            assert_eq!(m.hoja(), Some(Hoja::Juegos));
            let corrio = m.en_la_repisa("Ccc").top() - antes;
            assert!(corrio.abs() < 1., "{medida:?} «{hace}»: {corrio}");
        }
    }
}

/// Con el teclado: aprieta esa tecla y queda en esa hoja.
fn hoja(m: &mut Mesa, tecla: Key, cual: Hoja) {
    m.tecla(tecla);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(cual), "{tecla:?}");
}
/// Va con el tabulador a ese botón, y `Enter`.
fn contesta(m: &mut Mesa, dice: &str, cual: Hoja) {
    let p = m.caja(dice).center();
    m.tabular(p);
    hoja(m, Key::Enter, cual);
}
#[track_caller]
fn el_foco_esta_en(m: &Mesa, donde: Rect) {
    let foco = enfocado(m).unwrap();
    assert!(foco.contains(donde.center()), "{foco} {donde}");
}
/// Se va y se regresa por el mismo camino, y el foco queda en lo que se tocó. Al quitarla, en la que toma su lugar.
#[test]
fn el_foco_regresa_a_un_lugar_con_sentido() {
    let mut m = con_capsulas("casa", MEDIDAS[1], &NUEVAS[..2]);
    let aaa = m.en_la_repisa("Aaa");
    m.tabular(aaa.center());
    hoja(&mut m, Key::Enter, Hoja::UnaCapsula);
    let basurero = m.caja(BASURERO);
    m.tabular(basurero.center());
    hoja(&mut m, Key::Enter, Hoja::QuitarCapsula);
    hoja(&mut m, Key::Escape, Hoja::UnaCapsula);
    el_foco_esta_en(&m, basurero);
    hoja(&mut m, Key::Enter, Hoja::QuitarCapsula);
    contesta(&mut m, "Ahora no", Hoja::UnaCapsula);
    el_foco_esta_en(&m, basurero);
    hoja(&mut m, Key::Escape, Hoja::Juegos);
    el_foco_esta_en(&m, aaa);
    hoja(&mut m, Key::Enter, Hoja::UnaCapsula);
    contesta(&mut m, BASURERO, Hoja::QuitarCapsula);
    contesta(&mut m, "Quitar", Hoja::Juegos);
    el_foco_esta_en(&m, m.en_la_repisa("Bbb"));
}

/// Si era la última de la repisa, el foco pasa a la de antes.
#[test]
fn al_quitar_la_ultima_el_foco_pasa_a_la_de_antes() {
    let mut m = Mesa::nueva("casa");
    let mut e = (*m.motor.estado()).clone();
    e.capsulas.sort_by_key(|c| !c.incluida);
    let motor = m.con_estado(e.clone());
    m.ver_capsulas();
    let [.., antes, ultima] = &e.capsulas[..] else {
        panic!("{:?}", e.capsulas)
    };
    let (antes, ultima) = (antes.nombre.clone(), ultima.nombre.clone());
    let p = m.en_la_repisa(&ultima).center();
    m.tabular(p);
    hoja(&mut m, Key::Enter, Hoja::UnaCapsula);
    contesta(&mut m, BASURERO, Hoja::QuitarCapsula);
    quitarla(&mut m, &motor, &ultima);
    el_foco_esta_en(&m, m.en_la_repisa(&antes));
}

/// Dice que sí con el teclado, y el motor contesta en ese mismo cuadro.
fn quitarla(m: &mut Mesa, motor: &Titere, nombre: &str) {
    let p = m.caja("Quitar").center();
    m.tabular(p);
    m.cuadro(vec![tecla(Key::Enter, true, false)]);
    let mut e = (*motor.estado()).clone();
    e.capsulas.retain(|c| c.nombre != nombre);
    *motor.estado.lock().unwrap() = Arc::new(e);
    m.cuadro(vec![tecla(Key::Enter, false, false)]);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

/// Al quedar una sola, la pestaña es su hoja; al quitar esa, dice para qué sirve una. Ya no hay repisa a dónde regresar, y el foco
/// va al título.
#[test]
fn al_quitarlas_todas_el_foco_queda_en_el_titulo() {
    let mut m = Mesa::nueva("casa");
    let mut e = (*m.motor.estado()).clone();
    e.capsulas.retain(|c| !c.incluida);
    let motor = m.con_estado(e.clone());
    m.ver_capsulas();
    let [una, otra] = &e.capsulas[..] else {
        panic!("{:?}", e.capsulas)
    };
    let en_el_titulo = |m: &Mesa| {
        let titulo = |n: &&(accesskit::Role, String, Rect, bool)| {
            n.0 == accesskit::Role::Heading && n.1 == "Juegos"
        };
        el_foco_esta_en(m, m.leido.iter().find(titulo).unwrap().2);
    };
    let p = m.en_la_repisa(&una.nombre).center();
    m.tabular(p);
    hoja(&mut m, Key::Enter, Hoja::UnaCapsula);
    contesta(&mut m, BASURERO, Hoja::QuitarCapsula);
    quitarla(&mut m, &motor, &una.nombre);
    assert!(
        m.dice(&otra.nombre) && m.dice(BASURERO),
        "{:?}",
        m.nombres()
    );
    en_el_titulo(&m);
    contesta(&mut m, BASURERO, Hoja::QuitarCapsula);
    quitarla(&mut m, &motor, &otra.nombre);
    en_el_titulo(&m);
    let para_que = "Una cápsula le enseña un juego a Burbuja";
    assert!(m.dice(para_que), "{:?}", m.nombres());
}

/// El motor tarda en quitarla: el foco no se va con ella.
#[test]
fn el_foco_no_se_pierde_si_la_capsula_tarda_en_irse() {
    let mut m = con_capsulas("casa", MEDIDAS[1], &NUEVAS[..2]);
    let mut e = (*m.motor.estado()).clone();
    let motor = m.con_estado(e.clone());
    m.ver_capsulas();
    preguntar_por(&mut m, "Aaa");
    m.tocar("Quitar");
    let bbb = m.en_la_repisa("Bbb");
    assert_eq!(enfocado(&m).unwrap(), bbb);
    e.capsulas.retain(|c| c.nombre != "Aaa");
    *motor.estado.lock().unwrap() = Arc::new(e);
    m.pasar(1.);
    let sube = m.en_la_repisa("Bbb");
    let foco = enfocado(&m).unwrap();
    assert!(foco.contains(sube.center()), "{foco} {sube} {bbb}");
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
        m.tocar(t.quitar_de_esta_pc);
        for dice in [&*t.quitar_capsula_titulo(nombre), t.quitar_capsula_texto] {
            let entera = (dice.to_owned(), false);
            assert!(m.pintado.contains(&entera), "{:?}", m.pintado);
        }
    }
}

// --- Ir por la repisa ---

/// Las flechas pasan a la vecina, y la repisa la sigue: con muchas, la que tiene el foco nunca queda fuera de la vista.
#[test]
fn las_flechas_van_de_una_a_otra_y_siempre_se_ve_cual_es() {
    for medida in MEDIDAS {
        let mut m = Mesa::nueva("muchas-capsulas");
        m.medida = medida;
        m.ver_capsulas();
        let e = m.motor.estado();
        // Primero la que está puesta.
        let mut orden: Vec<&str> = e.capsulas.iter().map(|c| c.nombre.as_str()).collect();
        orden.sort_by_key(|n| *n != "Left 4 Dead 2");
        // La hoja, menos su cabeza.
        let se_ve = |m: &Mesa| {
            let foco = enfocado(m).unwrap();
            let abajo = if medida.y > 700. { 614. } else { 484. };
            assert!(
                foco.top() > 190. && foco.bottom() < abajo,
                "{medida:?} {foco}"
            );
        };
        let primera = m.en_la_repisa(orden[0]).center();
        m.tabular(primera);
        let mut va = 0;
        for (tecla, salto, veces) in [
            (Key::ArrowRight, 1, 5),
            (Key::ArrowDown, 4, 4),
            (Key::ArrowLeft, -1, 2),
            (Key::ArrowUp, -4, 4),
        ] {
            for _ in 0..veces {
                m.tecla(tecla);
                m.pasar(0.3);
                va += salto;
                let suya = m.en_la_repisa(orden[va as usize]);
                assert_eq!(
                    enfocado(&m),
                    Some(suya),
                    "{tecla:?} «{}»",
                    orden[va as usize]
                );
                se_ve(&m);
            }
        }
        // El tabulador también la trae.
        for _ in 0..8 {
            m.tecla(Key::Tab);
            m.pasar(0.3);
            se_ve(&m);
        }
    }
}

/// Título, pestañas, instalar, buscar, la que está puesta, las cápsulas y cerrar.
#[test]
fn el_tabulador_va_en_el_orden_en_que_se_ve() {
    let mut m = Mesa::nueva("muchas-capsulas");
    m.ver_capsulas();
    let dice = |m: &Mesa| {
        let foco = enfocado(m).unwrap();
        let suyo = m.leido.iter().filter(|n| n.0 != accesskit::Role::Heading);
        let suyo = suyo.filter(|n| !n.1.is_empty() && n.3);
        let cerca =
            |n: &&(accesskit::Role, String, Rect, bool)| n.2.center().distance(foco.center());
        let suyo = suyo.min_by(|a, b| cerca(a).total_cmp(&cerca(b)));
        suyo.unwrap().1.clone()
    };
    let mut va = vec![];
    for _ in 0..5 {
        m.tecla(Key::Tab);
        m.pasar(0.3);
        va.push(dice(&m));
    }
    let espera = [
        "Cápsulas",
        "Instalar una cápsula",
        "Buscar",
        "Left 4 Dead 2, en tu burbuja",
        "Left 4 Dead 2, en tu burbuja",
    ];
    assert_eq!(va, espera);
}

/// La que está puesta va junto al buscador: se ve aunque la repisa vaya abajo, y se regresa a ella.
#[test]
fn la_que_esta_puesta_siempre_esta_a_la_vista() {
    let mut m = Mesa::nueva("muchas-capsulas");
    m.ver_capsulas();
    m.asomar("Vuelo Nocturno");
    let suyos = m
        .leido
        .iter()
        .filter(|n| n.1 == "Left 4 Dead 2, en tu burbuja");
    let suyos = suyos.filter(|n| n.2.height() < 60.);
    let arriba = suyos.map(|n| n.2).next().expect("sin pastilla");
    assert!(arriba.top() > 150. && arriba.bottom() < 212., "{arriba}");
    m.clic(arriba.center());
    m.pasar(0.8);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    assert!(m.dice("Left 4 Dead 2"));
    m.tecla(Key::Escape);
    m.pasar(0.5);
    el_foco_esta_en(&m, arriba);
    // Sin ninguna puesta, el buscador ocupa todo el renglón.
    let ancho = m.caja("Buscar").width();
    m.motor.mandar(Orden::SoltarCapsula);
    m.pasar(0.5);
    let entero = m.caja("Buscar").width();
    assert!(
        !m.dice("en tu burbuja") && entero > ancho + 200.,
        "{ancho} {entero}"
    );
}

/// Buscar no distingue acentos. Lo que se escribió en una pestaña no esconde nada en la otra.
#[test]
fn se_busca_por_nombre_en_cada_pestana() {
    let mut m = Mesa::nueva("muchas-capsulas");
    m.ver_capsulas();
    let campo = m.caja("Buscar");
    m.clic(campo.center());
    m.escribir("fabrica");
    m.pasar(0.5);
    let hay: Vec<&str> = m.repisa().map(|n| n.0).collect();
    assert_eq!(hay, ["Fábrica de Nubes"]);
    // Con pocas que enseñar, el campo no se mueve mientras se escribe.
    assert_eq!(m.caja("Buscar"), campo);
    for pestana in ["Tus juegos", "Cápsulas"] {
        m.tocar(pestana);
        assert!(m.repisa().count() > 8, "{pestana}: {:?}", m.nombres());
        // Lo que no está se dice, y un lector de pantalla lo anuncia.
        let nada = m.i.frases().nada_con_ese_nombre;
        assert!(!m.dice(nada));
        m.clic(campo.center());
        m.escribir("zzz");
        assert_eq!(m.repisa().count(), 0);
        assert!(m.dice(nada) && m.anuncia == [nada], "{:?}", m.anuncia);
    }
}

/// El que no cabe se queda con su comienzo, también si se escribe de derecha a izquierda.
#[test]
fn un_nombre_que_no_cabe_no_se_revuelve() {
    let mut m = Mesa::nueva("capsulas-tramposas");
    m.ver_capsulas();
    let enteros: Vec<String> = nombres(&m, |_| true);
    let cortados = m.pintado.iter().filter_map(|p| p.0.strip_suffix('…'));
    let cortados: Vec<&str> = cortados.collect();
    for corto in &cortados {
        let suyo = enteros.iter().any(|n| n.starts_with(corto));
        assert!(suyo, "«{corto}» {enteros:?}");
    }
    let arabe = |n: &&str| n.contains(|c| ('\u{600}'..='\u{6ff}').contains(&c));
    assert!(cortados.iter().any(arabe), "{cortados:?}");
}

/// Cómo está cada una va en su renglón y con su signo, si no choca con la de al lado. Dos que chocan se quedan sin él.
#[test]
fn como_esta_cada_una_cabe_en_un_renglon() {
    for idioma in [Idioma::Es, Idioma::En] {
        for escena in ["cinco-capsulas", "ocho-sin-juego", "muchas-capsulas"] {
            for faltan in [false, true] {
                let mut m = Mesa::con(escena, idioma, Copia::AlDia);
                let mut e = (*m.motor.estado()).clone();
                for c in &mut e.capsulas {
                    c.falta_juego |= faltan;
                }
                m.con_estado(e);
                m.ver_capsulas();
                let t = m.i.frases();
                let marcas = [t.en_tu_burbuja, t.falta_el_juego, t.sin_escribir];
                let suyas = m.formas.iter().filter_map(|s| match s {
                    Shape::Text(x) if marcas.contains(&x.galley.text()) => {
                        Some((x.galley.rows.len(), x.visual_bounding_rect()))
                    }
                    _ => None,
                });
                let suyas: Vec<_> = suyas.collect();
                let que = format!("{idioma:?} {escena} {faltan}: {suyas:?}");
                assert!(suyas.len() > 1 && suyas.iter().all(|s| s.0 == 1), "{que}");
                for (i, a) in suyas.iter().enumerate() {
                    let aire = a.1.expand2(vec2(8., 0.));
                    let choca = suyas[i + 1..].iter().any(|b| aire.intersects(b.1));
                    assert!(!choca, "{que}");
                }
            }
        }
    }
}

/// Lo que dice un campo vacío lo pinta egui, y a su modo no se alcanza a leer.
#[test]
fn la_pista_de_un_campo_se_lee() {
    let mut m = Mesa::nueva("muchas-capsulas");
    crate::aplicacion::vestir(&m.ctx, &Colores::dia());
    m.ver_capsulas();
    let color = m.formas.iter().find_map(|f| match f {
        Shape::Text(t) if t.galley.text() == "Buscar" => {
            Some(t.galley.job.sections[0].format.color)
        }
        _ => None,
    });
    assert_eq!(color, Some(Colores::dia().suave));
}

/// Mientras se buscan los juegos instalados no se sabe si falta alguno: decirlo sería mentira.
#[test]
fn que_falta_el_juego_se_dice_cuando_ya_se_sabe() {
    const SUYA: &str = "Call of Duty 4: Modern Warfare";
    let mut m = Mesa::nueva("ocho-capsulas");
    m.i.memoria.juegos.en_capsulas(true);
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(0.6);
    assert!(!m.dice("falta el juego"), "{:?}", m.nombres());
    let p = m.en_la_repisa(SUYA).center();
    m.clic(p);
    m.pasar(0.3);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    assert!(m.dice("Usar en mi burbuja") && !m.dice("No encontré este juego"));
    m.pasar(1.);
    assert!(m.dice("Agregar el juego") && m.dice("No encontré este juego"));
    m.tecla(Key::Escape);
    let falta: Vec<&str> = (m.nombres().into_iter())
        .filter(|n| n.ends_with("falta el juego"))
        .collect();
    assert_eq!(falta, [format!("{SUYA}, falta el juego")]);
    // Una que no dice cómo se llama su juego no lo sabe nunca, y no se queja.
    let (mut m, motor) = Mesa::con_titere("ocho-capsulas");
    let mut e = (*motor.estado()).clone();
    e.juegos.clear();
    e.capsulas.iter_mut().for_each(|c| c.falta_juego = false);
    *motor.estado.lock().unwrap() = Arc::new(e);
    m.ver_capsulas();
    assert!(!m.dice("falta el juego"));
}

/// Con las que sean, en reposo no se pide ni un cuadro.
#[test]
fn quieta_la_repisa_no_pide_cuadros() {
    for escena in [
        "muchas-capsulas",
        "ocho-en-uso",
        "una-capsula",
        "sin-capsulas",
    ] {
        let mut m = Mesa::nueva(escena);
        m.pasar(4.);
        m.ver_capsulas();
        m.pasar(3.);
        for _ in 0..30 {
            m.cuadro(vec![]);
            assert!(!m.pide, "{escena}");
        }
    }
}
