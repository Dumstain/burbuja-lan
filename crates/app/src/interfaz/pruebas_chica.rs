//! Lo que en la ventana más chica quedaba fuera de la vista o cortado, y lo que lleva imagen.
use super::*;

const CHICA: Vec2 = vec2(900., 600.);
/// Hasta dónde llega ahí una hoja.
const ORILLA: f32 = 600. - 146. + 30.;

fn abierta(escena: &str, hoja: Hoja) -> Mesa {
    let mut m = Mesa::nueva(escena);
    m.medida = CHICA;
    m.i.abrir(&m.ctx.clone(), hoja);
    m.pasar(1.);
    m
}

impl Mesa {
    pub fn rueda(&mut self, y: f32) {
        self.rueda_de(MouseWheelSource::Trackpad, y);
    }
    pub fn rueda_de(&mut self, source: MouseWheelSource, y: f32) {
        self.cuadro(vec![
            Event::PointerMoved((self.medida / 2.).to_pos2()),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., y),
                phase: TouchPhase::Move,
                source,
                modifiers: Modifiers::NONE,
            },
        ]);
        self.pasar(0.3);
    }

    /// El renglón de una solicitud enviada a ese número.
    fn enviada(&self, clave: &str) -> Rect {
        let numero = palabras::numero(clave).unwrap();
        let suyo = self.leido.iter().find(|n| n.1.starts_with(&numero));
        suyo.unwrap_or_else(|| panic!("{:?}", self.nombres())).2
    }
}

#[test]
fn lo_que_acabo_de_agregar_queda_arriba_y_a_la_vista() {
    let mut m = abierta("estorbado", Hoja::Agregar);
    let antes = m.motor.estado().enviadas.clone();
    let viejo = antes[0].clave.clone();
    m.i.memoria.agregar.texto = "4539 1488 0343 6467".into();
    m.pasar(0.1);
    let agregar = m.caja("Agregar").center();
    m.clic(agregar);
    m.pasar(1.5);
    assert_eq!(m.motor.estado().enviadas.len(), antes.len() + 1);
    let caja = m.enviada("4539148803436467");
    assert!(caja.bottom() < ORILLA - 8., "{caja:?}");
    assert!(m.enviada(&viejo).top() > caja.bottom());
    // Al abrirla otro día se nota que hay más: de la segunda asoma medio renglón.
    m.tecla(Key::Escape);
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(1.);
    let caja = m.enviada(&viejo);
    assert!(caja.center().y < ORILLA, "{caja:?}");

    // Y si la lista estaba abajo, sube hasta la nueva.
    let mut numeros = (0..).map(|n| format!("45391488034{n:05}"));
    let mut otro = || numeros.find(|n| comun::enlace::luhn(n)).unwrap();
    for _ in 0..8 {
        m.motor.mandar(Orden::AbrirEnlace(otro()));
    }
    m.pasar(0.5);
    for _ in 0..6 {
        m.rueda(-120.);
    }
    let nuevo = otro();
    assert!(m.enviada(&viejo).center().y < ORILLA, "no bajó");
    m.motor.mandar(Orden::AbrirEnlace(nuevo.clone()));
    m.pasar(1.5);
    let caja = m.enviada(&nuevo);
    assert!(caja.top() > 100. && caja.bottom() < ORILLA, "{caja:?}");
}

/// Volver a agregar un número que sigue pendiente también se nota: sube, y la hoja va hasta él.
#[test]
fn un_numero_que_ya_estaba_pendiente_vuelve_arriba_al_agregarlo_otra_vez() {
    let mut m = Mesa::nueva("casa");
    m.medida = CHICA;
    let mut numeros = (0..).map(|n| format!("45391488034{n:05}"));
    let mut otro = || numeros.find(|n| comun::enlace::luhn(n)).unwrap();
    let (viejo, sigue) = (otro(), otro());
    for n in [&viejo, &sigue, &otro(), &otro(), &otro(), &otro()] {
        m.motor.mandar(Orden::AbrirEnlace(n.clone()));
    }
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(1.);
    assert!(m.enviada(&viejo).top() > ORILLA, "no estaba abajo");
    let arriba = |m: &Mesa, cual: &str| {
        let e = m.motor.estado();
        assert_eq!((e.enviadas.len(), &*e.enviadas[5].clave), (6, cual));
        let caja = m.enviada(cual);
        assert!(caja.top() > 100. && caja.bottom() < ORILLA - 8., "{caja:?}");
        for e in &e.enviadas[..5] {
            assert!(m.enviada(&e.clave).top() > caja.bottom(), "{}", e.clave);
        }
    };
    // La segunda vez ya es la más nueva.
    for _ in 0..2 {
        m.i.memoria.agregar.texto = viejo.clone();
        m.pasar(0.1);
        let agregar = m.caja("Agregar").center();
        m.clic(agregar);
        m.pasar(0.8);
        arriba(&m, &viejo);
    }
    // Con la hoja hasta abajo, sube.
    for _ in 0..4 {
        m.rueda(-120.);
    }
    assert!(m.enviada(&viejo).bottom() < 100., "no bajó");
    m.motor.mandar(Orden::AbrirEnlace(sigue.clone()));
    m.pasar(0.8);
    arriba(&m, &sigue);
}

#[test]
fn lo_que_dice_el_servidor_se_abre_debajo_de_su_boton_y_a_la_vista() {
    let boton = "Lo que dice el servidor";
    let mut m = Mesa::nueva("sala");
    m.medida = CHICA;
    let mut e = (*m.motor.estado()).clone();
    let otra = Mentira::escena("entrar-directo").unwrap().estado();
    let mut capsula = otra.sala.as_ref().unwrap().capsula.clone().unwrap();
    capsula.registro = (0..12).map(|n| format!("renglón {n}")).collect();
    let sala = e.sala.as_mut().unwrap();
    sala.capsula = Some(capsula);
    m.con_estado(e);
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(1.);
    // Es lo último de la hoja: hay que bajar para verlo.
    for _ in 0..6 {
        m.rueda(-120.);
    }
    let otros = m.caja("Quitar de la burbuja");
    assert!(m.caja(boton).top() > otros.bottom());
    m.clic(m.caja(boton).center());
    m.pasar(1.);
    let suyo = m.leido.iter().find(|n| n.1.starts_with("renglón 0\n"));
    let (cuadro, b) = (suyo.expect("sin cuadro").2, m.caja(boton));
    assert!(
        (0. ..24.).contains(&(cuadro.top() - b.bottom())),
        "{b:?} {cuadro:?}"
    );
    assert!(
        b.top() > 60. && cuadro.top() + 80. < ORILLA,
        "{b:?} {cuadro:?}"
    );
}

/// En la ventana más baja las figuras encogen para que se note que hay más abajo.
#[test]
fn en_tu_se_asoma_el_primer_ajuste() {
    let m = abierta("casa", Hoja::Tu);
    let opciones = (m.leido.iter()).filter(|n| n.0 == accesskit::Role::RadioButton);
    let figuras = opciones.filter(|n| n.2.height() > 55.9 && n.2.width() > 55.9);
    assert_eq!(figuras.count(), 12, "encogieron de más");
    let ajuste = m.caja("Sonidos");
    assert!(ajuste.center().y < ORILLA, "{ajuste:?}");
}

/// Primero baja la letra; si ni así cabe, el gel se queda sin el nombre. El lector de pantalla siempre dice todo.
#[test]
fn un_nombre_largo_no_corta_el_boton() {
    let juego = "El Último Tren a Ninguna Parte: Edición Completa";
    let quien = "Maximiliano Alejandro R";
    let casos = [
        ("juego", "¿Dónde está?", juego, ""),
        ("creada-por-pasos", "Abrir", juego, "La partida es de "),
        ("creada", "Entrar a la partida", quien, "La partida es de "),
        ("creando", "Creando la partida…", quien, "La partida es de "),
        ("alojo", "Jugando", juego, ""),
    ];
    for (escena, corto, largo, nota) in casos {
        let mut m = Mesa::nueva(escena);
        m.medida = CHICA;
        let mut e = (*m.motor.estado()).clone();
        let s = e.sala.as_mut().unwrap();
        let j = s.juego.as_mut().unwrap();
        j.nombre = juego.into();
        match s.aloja {
            None => j.mio = None,
            Some(a) => {
                let suyos = s.gente.iter_mut().filter(|m| m.id == a.quien);
                suyos.for_each(|m| m.nombre = format!("{quien}."));
                let amigos = e.amigos.iter_mut().filter(|m| m.id == a.quien);
                amigos.for_each(|m| m.nombre = format!("{quien}."));
            }
        }
        m.con_estado(e);
        m.pasar(0.5);
        let entero = (m.leido.iter()).find(|n| {
            n.1.contains(largo) && n.1.len() > largo.len() && n.0 == accesskit::Role::Button
        });
        assert!(entero.is_some(), "{corto}: {:?}", m.nombres());
        assert!(
            m.pintado.contains(&(corto.into(), false)),
            "{:?}",
            m.pintado
        );
        let nota = m.pintado.iter().any(|p| p.0.starts_with(nota) && !p.1);
        assert!(nota, "{:?}", m.pintado);
    }
    // El de Marisol cabe, aunque sea en letra más chica: no hace falta decirlo aparte.
    let mut m = Mesa::nueva("creando");
    m.medida = CHICA;
    m.pasar(0.5);
    let dice = "Marisol está creando la partida…";
    assert!(m.pintado.contains(&(dice.into(), false)), "{:?}", m.pintado);
    assert!(!m.dice("La partida es de"));
}

/// Cuántas imágenes con las esquinas redondas hay pintadas, que así van las portadas y no los iconos; y, dentro de las cápsulas,
/// cuántas distintas.
fn imagenes(m: &Mesa) -> usize {
    let con_imagen = |s: &&Shape| matches!(s, Shape::Rect(r) if r.brush.is_some());
    let en_malla = m.formas.iter().filter_map(|s| match s {
        Shape::Mesh(m) => Some(m.texture_id),
        _ => None,
    });
    let en_malla: std::collections::HashSet<_> = en_malla.collect();
    m.formas.iter().filter(con_imagen).count() + en_malla.len()
}

#[test]
fn capsulas_y_escudo_llevan_la_portada_del_juego_si_la_hay() {
    let (_c, ruta) = Carpeta::con("portada", "portada.png");
    image::RgbaImage::from_pixel(60, 90, image::Rgba([200, 90, 40, 255]))
        .save(&ruta)
        .unwrap();
    for hoja in [Hoja::Juegos, Hoja::Escudo] {
        let cuantas = |con_imagen: bool| {
            let mut m = Mesa::nueva("escudo");
            let mut e = (*m.motor.estado()).clone();
            for j in &mut e.juegos {
                j.imagen = con_imagen.then(|| ruta.clone());
            }
            m.con_estado(e);
            m.i.memoria.juegos.en_capsulas(true);
            m.i.abrir(&m.ctx.clone(), hoja);
            m.pasar(1.);
            imagenes(&m)
        };
        let (con, sin) = (cuantas(true), cuantas(false));
        assert!(con > sin, "{hoja:?}: {con} {sin}");
    }
}
