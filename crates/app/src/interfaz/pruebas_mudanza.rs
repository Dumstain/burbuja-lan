//! El juego que se movió de carpeta y cómo se vuelve a encontrar, la hoja de cada uno, y el botón chico de la esquina: el «…» de una
//! portada y el basurero de una cápsula.
use super::*;
use comun::api::{Juego, Origen};

const PERDIDO: &str = "Isla de Cubos, no lo encuentro";
const POR_QUE: &str = "No está donde estaba. Si lo moviste, dime dónde quedó.";
const DOLPHIN: &str = "GameCube / Wii (Dolphin)";

impl Mesa {
    fn abre(&mut self, h: Hoja) {
        self.i.abrir(&self.ctx.clone(), h);
        self.pasar(1.);
    }
    fn abre_repisa(&mut self, en_capsulas: bool) {
        self.i.memoria.juegos.en_capsulas(en_capsulas);
        self.abre(Hoja::Juegos);
    }
    fn raton(&mut self, donde: Pos2) {
        self.cuadro(vec![Event::PointerMoved(donde)]);
        self.pasar(0.4);
    }
    fn derecho(&mut self, nombre: &str) {
        let pos = self.caja(nombre).center();
        for pressed in [true, false] {
            let boton = Event::PointerButton {
                pos,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.cuadro(vec![Event::PointerMoved(pos), boton]);
        }
        self.pasar(0.5);
    }
    /// En la repisa, una cápsula dice su nombre y luego en qué va.
    fn la_que_empieza(&self, nombre: &str) -> String {
        let suya = self.nombres().into_iter().find(|n| n.starts_with(nombre));
        suya.expect("está en la repisa").to_owned()
    }
    /// Los botones chicos de la esquina que se ven.
    fn esquinas(&self) -> Vec<Rect> {
        let suyas = self.formas.iter().filter_map(|s| match s {
            Shape::Rect(r) if r.rect.size() == Vec2::splat(30.) && r.fill.a() > 200 => Some(r.rect),
            _ => None,
        });
        suyas.collect()
    }
    /// El mío de la sala.
    fn mio(&self) -> Option<Juego> {
        let e = self.motor.estado();
        let mio = e.sala.as_ref()?.juego.as_ref()?.mio.as_ref()?;
        e.juegos.iter().find(|j| j.id == *mio).cloned()
    }
    fn elige_archivo(&mut self, ruta: &std::path::Path, tocando: &str) {
        *self.falsos.archivo.borrow_mut() = Some(ruta.into());
        self.tocar(tocando);
        self.pasar(0.5);
    }
    /// Se ve y se puede tocar, o solo se ve.
    fn contesta(&self, nombre: &str) -> bool {
        self.leido.iter().any(|n| n.1 == nombre && n.3)
    }
}

/// Uno puesto a mano que sí está.
fn de_mano(id: &str, nombre: &str, carpetas: [&str; 2]) -> Juego {
    Juego {
        id: id.into(),
        nombre: nombre.into(),
        origen: Origen::Mano,
        imagen: None,
        capsula: None,
        usado: None,
        carpetas: carpetas.map(String::from).into(),
        falta: false,
    }
}

/// Con mi burbuja abierta y un programa de verdad elegido en ella.
fn con_dolphin(carpeta: &str) -> (Mesa, Carpeta, PathBuf) {
    let mut m = Mesa::nueva("sala");
    let (c, ruta) = Carpeta::con(carpeta, "Dolphin.exe");
    m.abre_repisa(false);
    m.elige_archivo(&ruta, "Agregar un juego");
    assert_eq!(m.mio().unwrap().nombre, "Dolphin");
    assert!(m.hoja().is_none());
    (m, c, ruta)
}

// --- El botón de la esquina ---

#[test]
fn los_puntos_salen_con_raton_y_con_teclado_y_abren_su_hoja() {
    let mut m = Mesa::nueva("juego");
    m.abre_repisa(false);
    let portada = m.caja("Isla de Cubos");
    assert_eq!(m.esquinas(), []);
    // Un lector de pantalla los encuentra aunque no se vean.
    assert!(m.contesta("Más de Isla de Cubos"));
    m.raton(portada.center());
    let [suya] = m.esquinas()[..] else {
        panic!("{:?}", m.esquinas());
    };
    // Arriba a la izquierda: a la derecha va la marca de cápsula.
    assert!(portada.contains_rect(suya) && suya.right() < portada.center().x);
    m.clic(suya.center());
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
    assert_ne!(m.mio().unwrap().nombre, "Isla de Cubos", "no se elige");
    // Se regresa a la repisa, con el foco en su portada.
    m.tecla(Key::Escape);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    m.raton(pos2(5., 400.));
    let suyo = |m: &Mesa| m.ctx.memory(|x| x.focused());
    assert_eq!(
        suyo(&m),
        Some(Id::unique(("portada", Some(&"isla-de-cubos".to_owned()))))
    );

    m.tecla(Key::Tab);
    assert_eq!(m.esquinas().len(), 1);
    m.tecla(Key::Enter);
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
    m.tecla(Key::Escape);
    m.pasar(0.7);
    m.derecho("Isla de Cubos");
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
}

#[test]
fn el_basurero_sale_con_raton_y_con_teclado_y_pregunta_antes() {
    let pregunta = format!("¿Quitar {DOLPHIN} de esta PC?");
    let quitar = format!("Quitar {DOLPHIN} de esta PC");
    let mut m = Mesa::nueva("ocho-en-casa");
    m.abre_repisa(true);
    let caja = m.caja(&format!("{DOLPHIN}, sin escribir nada"));
    assert_eq!(m.esquinas(), []);
    m.raton(caja.center());
    let [suyo] = m.esquinas()[..] else {
        panic!("{:?}", m.esquinas());
    };
    let nadie_quito = |m: &Mesa| m.motor.estado().capsulas.len() == 8;
    let dice_que_no = |m: &mut Mesa| {
        assert_eq!(m.hoja(), Some(Hoja::QuitarCapsula));
        assert!(m.dice(&pregunta) && nadie_quito(m));
        m.tocar("Ahora no");
        // De donde salió: la repisa, no la hoja de la cápsula.
        assert_eq!(m.hoja(), Some(Hoja::Juegos));
        assert!(nadie_quito(m));
        m.raton(pos2(5., 400.));
        m.pasar(0.7);
    };
    // Se sale por arriba de su cápsula, y ahí también contesta.
    let orilla = suyo.center_top() + vec2(0., 2.);
    m.raton(orilla);
    m.clic(orilla);
    m.pasar(0.5);
    dice_que_no(&mut m);
    m.derecho(&format!("{DOLPHIN}, sin escribir nada"));
    dice_que_no(&mut m);
    // El foco quedó en la cápsula, y el tabulador pasa a su basurero.
    m.tecla(Key::Tab);
    assert_eq!(m.esquinas().len(), 1);
    m.tecla(Key::Enter);
    dice_que_no(&mut m);

    m.raton(caja.center());
    m.tocar(&quitar);
    m.tocar("Quitar");
    assert_eq!(m.motor.estado().capsulas.len(), 7);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    assert!(!m.dice(DOLPHIN), "{:?}", m.nombres());
}

/// En una versión futura ya no van a venir: mientras, se quedan como están.
#[test]
fn las_que_vienen_con_burbuja_no_llevan_basurero() {
    let mut m = Mesa::nueva("ocho-en-casa");
    m.abre_repisa(true);
    let e = m.motor.estado();
    for c in &e.capsulas {
        let quitar = format!("Quitar {} de esta PC", c.nombre);
        assert_eq!(m.contesta(&quitar), !c.incluida, "{quitar}");
    }
    let suya = e.capsulas.iter().find(|c| c.incluida).unwrap();
    let nombre = m.la_que_empieza(&suya.nombre);
    m.raton(m.caja(&nombre).center());
    assert_eq!(m.esquinas(), []);
    m.derecho(&nombre);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

#[test]
fn quitar_la_que_esta_puesta_la_suelta_primero() {
    let mut m = Mesa::nueva("por-compartir");
    m.abre_repisa(true);
    let e = m.motor.estado();
    let id = e.sala.as_ref().unwrap().capsula.clone().unwrap().id;
    let suya = e.capsulas.iter().find(|c| c.id == id).unwrap();
    m.derecho(&m.la_que_empieza(&suya.nombre));
    m.tocar("Quitar");
    let e = m.motor.estado();
    assert!(e.capsulas.iter().all(|c| c.id != id));
    assert!(e.sala.as_ref().unwrap().capsula.is_none());
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

// --- El que se movió ---

#[test]
fn tocar_uno_que_falta_abre_su_hoja_y_no_lo_elige() {
    let mut m = Mesa::nueva("juego-perdido");
    m.motor.mandar(Orden::ElegirJuego("carrera-lunar".into()));
    m.abre_repisa(false);
    m.tocar(PERDIDO);
    m.pasar(0.6);
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
    assert_eq!(m.mio().unwrap().id, "carrera-lunar");
    assert!(
        m.dice(POR_QUE) && m.contesta("Buscarlo"),
        "{:?}",
        m.nombres()
    );
    // De la ruta, solo las dos últimas carpetas.
    let donde = ["…", "Juegos", "Isla de Cubos"].join(std::path::MAIN_SEPARATOR_STR);
    assert!(m.dice(&donde), "{:?}", m.nombres());
    assert!(!m.dice("Usar en mi burbuja") && !m.dice("Cambiar de lugar"));
}

#[test]
fn alojar_con_el_archivo_movido_lleva_a_buscarlo_y_la_partida_sigue() {
    let (mut m, _aqui, ruta) = con_dolphin("se-mueve");
    std::fs::remove_file(&ruta).unwrap();
    m.sonidos.clear();
    m.tocar("Alojar");
    let e = m.motor.estado();
    assert!(e.sala.as_ref().unwrap().aloja.is_none());
    assert!(m.dice("No encuentro ese juego. Dime dónde está."));
    // No es un error: ya se sabe qué sigue.
    assert!(!m.sonidos.contains(&Sonido::Error), "{:?}", m.sonidos);
    assert!(m.hoja().is_none());
    m.tocar("¿Dónde está Dolphin?");
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));

    // Con otro nombre: es ese porque lo dice la persona.
    let (_alla, nueva) = Carpeta::con("aqui-quedo", "Slippi Dolphin.exe");
    m.elige_archivo(&nueva, "Buscarlo");
    assert!(m.hoja().is_none(), "ya no hay nada que preguntar");
    let mio = m.mio().unwrap();
    assert!(mio.nombre == "Dolphin" && !mio.falta, "{mio:?}");
    let suyos = m.motor.estado();
    assert_eq!(
        suyos
            .juegos
            .iter()
            .filter(|j| j.nombre == "Dolphin")
            .count(),
        1
    );
    // El foco no cae en el botón que ahora aloja.
    m.tecla(Key::Enter);
    assert!(m.motor.estado().sala.as_ref().unwrap().aloja.is_none());
    m.tecla(Key::Escape);
    m.tocar("Alojar");
    let e = m.motor.estado();
    assert_eq!(
        e.sala.as_ref().unwrap().aloja.map(|a| a.quien),
        Some(e.yo.id)
    );
}

/// Lo que hizo la persona: lo cambió de carpeta y lo volvió a agregar.
#[test]
fn agregarlo_otra_vez_no_lo_duplica_ni_reinicia_la_sala() {
    let (mut m, _aqui, ruta) = con_dolphin("se-agrega-otra-vez");
    std::fs::remove_file(&ruta).unwrap();
    m.motor.mandar(Orden::Listo(true));
    let (_alla, nueva) = Carpeta::con("en-otra", "Dolphin.exe");
    m.abre_repisa(false);
    m.elige_archivo(&nueva, "Agregar un juego");
    let e = m.motor.estado();
    let suyos: Vec<_> = e.juegos.iter().filter(|j| j.nombre == "Dolphin").collect();
    assert!(suyos.len() == 1 && !suyos[0].falta, "{suyos:?}");
    assert_eq!(m.mio().unwrap().id, suyos[0].id);
    assert!(e.sala.as_ref().unwrap().listo, "la partida sigue como iba");
    assert!(m.hoja().is_none());
}

/// Un acceso directo con instrucciones se lee antes, y sirve igual.
#[test]
fn buscarlo_con_un_acceso_directo_pregunta_antes() {
    let atajo = format!("Isla de Cubos.{ACCESO}");
    let (_c, ruta) = Carpeta::con("atajo-mudado", &atajo);
    let mut m = Mesa::nueva("juego-perdido");
    m.abre_repisa(false);
    m.tocar(PERDIDO);
    m.elige_archivo(&ruta, "Buscarlo");
    assert_eq!(m.hoja(), Some(Hoja::Atajo));
    m.tocar("Ahora no");
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
    assert!(m.mio().unwrap().falta);
    m.elige_archivo(&ruta, "Buscarlo");
    m.tocar("Agregar");
    m.pasar(0.5);
    assert!(!m.mio().unwrap().falta && m.hoja().is_none());
}

/// Un disco que alguien conecta: con la hoja abierta se nota solo, sin tocar nada.
#[test]
fn si_vuelve_su_disco_se_quita_el_aviso() {
    let mut m = Mesa::nueva("casa");
    let (_c, ruta) = Carpeta::con("disco", "Dolphin.exe");
    m.abre_repisa(false);
    m.elige_archivo(&ruta, "Agregar un juego");
    let lejos = ruta.with_extension("lejos");
    std::fs::rename(&ruta, &lejos).unwrap();
    m.tecla(Key::Escape);
    m.pasar(0.5);
    m.abre_repisa(false);
    assert!(m.dice("Dolphin, no lo encuentro"), "{:?}", m.nombres());
    std::fs::rename(&lejos, &ruta).unwrap();
    m.pasar(3.5);
    assert!(!m.dice("no lo encuentro") && m.contesta("Dolphin"));
}

/// Mirar el disco es trabajo del motor: se le pide al abrir la hoja y, solo si alguno falta, cada tanto.
#[test]
fn se_revisan_al_abrir_su_hoja() {
    let revisa = |escena: &str, segundos: f32| {
        let mut m = Mesa::nueva(escena);
        let motor = m.con_estado((*m.motor.estado()).clone());
        m.abre_repisa(false);
        m.pasar(segundos);
        let ordenes = motor.ordenes.lock().unwrap();
        let suyas = ordenes.iter().filter(|o| **o == Orden::RevisarJuegos);
        suyas.count()
    };
    assert_eq!(revisa("juego", 9.), 1);
    assert_eq!(revisa("juego-perdido", 8.), 3);
}

// --- La hoja de uno ---

/// El botón grande de cada caso, y lo que se puede hacer con uno puesto a mano.
#[test]
fn su_hoja_dice_lo_que_sigue_segun_donde_estoy() {
    let mover = ["Cambiar de lugar", "Quitar de la lista"];
    let casos = [
        ("casa", "Abrir mi burbuja", Some(Orden::AbrirSala)),
        ("sala", "Usar en mi burbuja", None),
        ("entrar-directo", "Es este", None),
    ];
    for (escena, dice, antes) in casos {
        let mut m = Mesa::nueva(escena);
        let mut e = (*m.motor.estado()).clone();
        let id = String::from("otro");
        e.juegos
            .push(de_mano(&id, "Otro Juego", ["Juegos", "Otro"]));
        let motor = m.con_estado(e);
        m.i.memoria.juegos.elegido = Some(id.clone());
        m.abre(Hoja::UnJuego);
        let a_mano: Vec<_> = mover.iter().filter(|b| m.contesta(b)).collect();
        assert_eq!(a_mano.len(), 2, "{escena}: {:?}", m.nombres());
        assert!(m.dice("No se borra nada de tu PC."));
        motor.ordenes.lock().unwrap().clear();
        m.tocar(dice);
        let espera: Vec<_> = antes.into_iter().chain([Orden::ElegirJuego(id)]).collect();
        assert_eq!(*motor.ordenes.lock().unwrap(), espera, "{escena}");
        assert!(m.hoja().is_none(), "{escena}");
    }

    // El que ya está puesto no lleva botón. Y mientras se juega, tampoco los que terminarían la partida de todos.
    let mut m = Mesa::nueva("juego");
    let mut e = (*m.motor.estado()).clone();
    let id = m.mio().unwrap().id;
    let suyo = e.juegos.iter_mut().find(|j| j.id == id);
    suyo.unwrap().origen = Origen::Mano;
    for abierto in [false, true] {
        let puesto = e.sala.as_mut().unwrap().juego.as_mut();
        puesto.unwrap().abierto = abierto;
        m.con_estado(e.clone());
        m.i.memoria.juegos.elegido = Some(id.clone());
        m.abre(Hoja::UnJuego);
        assert!(m.dice("En tu burbuja") && !m.dice("Usar en mi burbuja"));
        for boton in mover {
            assert_eq!(m.contesta(boton), !abierto, "{boton}, abierto: {abierto}");
        }
    }

    // Los de las tiendas volverían a salir en la siguiente búsqueda: ni se mueven ni se quitan.
    let mut m = Mesa::nueva("sala");
    m.i.memoria.juegos.elegido = Some("carrera-lunar".into());
    m.abre(Hoja::UnJuego);
    assert!(m.dice("Steam") && m.contesta("Usar en mi burbuja"));
    assert!(!mover.iter().any(|b| m.dice(b)));

    // En la de alguien más, mientras nadie elige: se dice por qué no hay nada que tocar.
    let mut m = Mesa::nueva("sala");
    let mut e = (*m.motor.estado()).clone();
    e.sala.as_mut().unwrap().soy_anfitrion = false;
    m.con_estado(e);
    m.i.memoria.juegos.elegido = Some("isla-de-cubos".into());
    m.abre(Hoja::UnJuego);
    assert!(m.dice("Esperando el juego") && !m.contesta("Esperando el juego"));
}

#[test]
fn cambiar_de_lugar_uno_que_si_esta() {
    let mut m = Mesa::nueva("casa");
    let (_c, ruta) = Carpeta::con("version-vieja", "Dolphin.exe");
    m.abre_repisa(false);
    m.elige_archivo(&ruta, "Agregar un juego");
    m.derecho("Dolphin");
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
    let (_d, nueva) = Carpeta::con("version-nueva", "Dolphin 2.exe");
    m.elige_archivo(&nueva, "Cambiar de lugar");
    // Sigue en su hoja, que ya dice dónde quedó.
    assert_eq!(m.hoja(), Some(Hoja::UnJuego));
    assert!(
        m.dice("version-nueva") && !m.dice("version-vieja"),
        "{:?}",
        m.nombres()
    );
    let e = m.motor.estado();
    let suyos: Vec<_> = e
        .juegos
        .iter()
        .filter(|j| j.nombre.contains("Dolphin"))
        .collect();
    assert!(
        suyos.len() == 1 && suyos[0].nombre == "Dolphin",
        "{suyos:?}"
    );
}

#[test]
fn quitarlo_de_la_lista_con_la_burbuja_abierta() {
    let (mut m, _c, ruta) = con_dolphin("se-quita");
    m.abre_repisa(false);
    m.derecho("Dolphin");
    m.tocar("Quitar de la lista");
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    assert!(!m.dice("Más de Dolphin"));
    let e = m.motor.estado();
    assert!(e.juegos.iter().all(|j| j.nombre != "Dolphin"));
    // La sala sigue preguntando por él, y su archivo sigue donde estaba.
    assert_eq!(
        e.sala.as_ref().unwrap().juego.as_ref().unwrap().nombre,
        "Dolphin"
    );
    assert!(ruta.is_file());
}

#[test]
fn dos_que_se_llaman_igual_dicen_su_carpeta() {
    let mut m = Mesa::nueva("casa");
    let mut e = (*m.motor.estado()).clone();
    e.juegos.extend([
        // Los dos primeros solo se distinguen por la de afuera.
        de_mano("a", "Dolphin", ["Emuladores", "Dolphin"]),
        de_mano("b", "Dolphin", ["Respaldo", "Dolphin"]),
        de_mano("c", "Dolphin", ["Emuladores", "Dolphin beta"]),
    ]);
    m.con_estado(e);
    m.abre_repisa(false);
    for dice in ["Emuladores", "Respaldo", "Dolphin beta"] {
        assert!(m.contesta(&format!("Dolphin, {dice}")), "{:?}", m.nombres());
        assert!(m.contesta(&format!("Más de Dolphin, {dice}")));
        let entero = (dice.to_owned(), false);
        assert!(m.pintado.contains(&entero), "{:?}", m.pintado);
    }
    // El que no se repite, no.
    assert!(m.contesta("Isla de Cubos"));
}
