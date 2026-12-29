//! Lo que se añadió al contrato: accesos directos con instrucciones, restos, números para no confundirse.
use super::*;
use comun::api::{Juego, Origen, Solicitud};
use std::sync::Mutex;

#[test]
fn un_acceso_directo_ensena_su_linea_antes_de_guardarse() {
    let mut m = Mesa::nueva("casa");
    let antes = m.motor.estado().juegos.len();
    let (_c, atajo) = Carpeta::con(
        "atajo",
        &format!("Rally Nocturno.{}", ACCESO.to_uppercase()),
    );
    m.i.soltar(&m.ctx.clone(), atajo.clone());
    m.pasar(0.6);
    assert_eq!(m.hoja(), Some(Hoja::Atajo));
    assert!(m.dice("-perfil \"Noche de carreras\""), "{:?}", m.nombres());
    m.tocar("Ahora no");
    assert_eq!((m.hoja(), m.motor.estado().juegos.len()), (None, antes));

    m.i.soltar(&m.ctx.clone(), atajo);
    m.pasar(0.6);
    m.tocar("Agregar");
    assert_eq!(m.motor.estado().juegos.len(), antes + 1);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

#[test]
fn con_sala_el_acceso_directo_aceptado_es_el_juego_de_la_sala() {
    let mut m = Mesa::nueva("sala");
    let (_c, atajo) = Carpeta::con("atajo-sala", &format!("Rally Nocturno.{ACCESO}"));
    m.i.soltar(&m.ctx.clone(), atajo);
    m.pasar(0.6);
    m.tocar("Agregar");
    m.pasar(0.5);
    let sala = m.motor.estado().sala.clone().unwrap();
    assert_eq!(
        sala.juego.map(|j| j.nombre).as_deref(),
        Some("Rally Nocturno")
    );
    assert_eq!(m.hoja(), None);
}

#[test]
fn un_archivo_ajeno_se_dice_y_las_mayusculas_no_estorban() {
    let mut m = Mesa::nueva("casa");
    m.i.soltar(&m.ctx.clone(), "tarea.docx".into());
    m.pasar(0.3);
    let dice = "Ese archivo no es un juego, una cápsula ni una foto.";
    assert!(m.dice(dice), "{:?}", m.nombres());
    assert!(m.hoja().is_none());
    let (_c, capsula) = Carpeta::con("mayusculas", "Granja.BURBUJA");
    m.i.soltar(&m.ctx.clone(), capsula);
    let (_d, juego) = Carpeta::con("mayusculas-juego", "PISTA.EXE");
    m.i.soltar(&m.ctx.clone(), juego);
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    m.tocar("Ahora no");
    assert!(m.motor.estado().juegos.iter().any(|j| j.nombre == "PISTA"));
}

#[test]
fn los_restos_se_ofrecen_en_la_casa_y_se_quitan_si_dice_que_si() {
    let dice = "Burbuja se cerró de golpe y dejó su regla en el firewall.";
    let mut m = Mesa::nueva("restos");
    m.pasar(15.);
    assert!(m.dice(dice), "{:?}", m.nombres());
    // Con una hoja encima no estorba, y al cerrarla vuelve.
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.6);
    assert!(!m.dice(dice));
    m.tecla(Key::Escape);
    m.pasar(0.6);
    m.tocar("Quitarla");
    m.pasar(0.5);
    assert!(!m.motor.estado().restos && !m.dice(dice));

    // Cerrarlo es contestar: no insiste, y no manda nada.
    let mut m = Mesa::nueva("restos");
    m.pasar(0.5);
    // «Cerrar» también se llama la equis de una hoja, pero aquí no hay ninguna abierta.
    m.tocar("Cerrar");
    m.pasar(3.);
    assert!(m.motor.estado().restos && !m.dice(dice));
    assert!(!Mesa::nueva("casa").dice(dice));
}

#[test]
fn el_numero_dice_quien_es_quien() {
    let grupos = |n: &str| palabras::numero(n).unwrap();
    let mut m = Mesa::nueva("casa");
    let amigo = m.motor.estado().amigos[0].clone();
    m.i.abrir(&m.ctx.clone(), Hoja::Persona(amigo.id));
    m.pasar(0.6);
    assert!(
        m.dice("Su número") && m.dice(&grupos(&amigo.numero)),
        "{:?}",
        m.nombres()
    );

    // En la lista de a quién invitar, dos Marisoles no se confunden.
    let mut m = Mesa::nueva("tocayos");
    m.motor.mandar(Orden::AbrirSala);
    m.pasar(2.5);
    m.i.abrir(&m.ctx.clone(), Hoja::Invitar);
    m.pasar(0.6);
    let e = m.motor.estado();
    for a in e.amigos.iter().filter(|a| a.nombre == "Marisol") {
        assert!(m.dice(&grupos(&a.numero)), "{:?}", m.nombres());
    }
}

#[test]
fn una_solicitud_por_enlace_no_ensena_letras_de_la_llave() {
    let mut m = Mesa::nueva("casa");
    let extrano = Persona([200; 32]);
    let enlace = comun::enlace::de_amistad(&extrano, "Sol", &Default::default(), Idioma::Es);
    m.motor.mandar(Orden::AbrirEnlace(enlace));
    m.motor
        .mandar(Orden::AbrirEnlace("9999 0000 0000 0004".into()));
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(2.);
    assert_eq!(m.motor.estado().enviadas.len(), 2);
    assert!(!m.dice(&extrano.corta()), "{:?}", m.nombres());
    assert!(m.dice("9999 0000 0000 0004"));
    assert!(m.dice("Alguien está estorbando ese número. Pídele su enlace."));
}

/// Publica como el motor de verdad: primero la foto y luego los sucesos. La pantalla pregunta justo en medio.
struct Partido {
    fotos: Mutex<Vec<Arc<Estado>>>,
    sucesos: Mutex<Vec<Suceso>>,
}
impl Motor for Partido {
    fn estado(&self) -> Arc<Estado> {
        self.fotos.lock().unwrap()[0].clone()
    }
    fn mandar(&self, _: Orden) -> Receiver<Resultado> {
        std::sync::mpsc::channel().1
    }
    fn sucesos(&self) -> Vec<Suceso> {
        let mut fotos = self.fotos.lock().unwrap();
        if fotos.len() > 1 {
            fotos.remove(0);
        }
        std::mem::take(&mut *self.sucesos.lock().unwrap())
    }
    fn imagen(&self, _: &comun::api::Foto) -> Option<PathBuf> {
        None
    }
    fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
    fn apagar(&self) {}
}

#[test]
fn un_suceso_nunca_se_mira_con_una_foto_mas_vieja() {
    let mut m = Mesa::nueva("casa-sola");
    let de = Persona([9; 32]);
    let antes = (*m.motor.estado()).clone();
    let mut despues = antes.clone();
    despues.version += 1;
    despues.solicitudes = vec![Solicitud {
        de,
        nombre: "Mateo".into(),
        numero: String::new(),
        foto: Default::default(),
        cuando: 0,
    }];
    let motor = Arc::new(Partido {
        fotos: Mutex::new(vec![Arc::new(antes), Arc::new(despues)]),
        sucesos: Mutex::new(vec![Suceso::SolicitudDe(de)]),
    });
    let caras = Caras::inmediatas(&m.ctx);
    m.i = Interfaz::nueva(motor, Box::new(m.falsos.clone()), caras);
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.5);
    assert!(m.dice("Mateo quiere agregarte"), "{:?}", m.nombres());
}

/// Al agregar un juego termina la búsqueda de los instalados. Contesta lo que se le diga o, sin nada, lo de siempre.
struct ConBusqueda(Arc<Mentira>, Mutex<Option<Arc<Estado>>>, Option<Resultado>);
impl Motor for ConBusqueda {
    fn estado(&self) -> Arc<Estado> {
        let puesto = self.1.lock().unwrap().clone();
        puesto.unwrap_or_else(|| self.0.estado())
    }
    fn mandar(&self, orden: Orden) -> Receiver<Resultado> {
        if !matches!(orden, Orden::AgregarJuego { .. }) {
            return self.0.mandar(orden);
        }
        let suya = self.0.mandar(orden);
        let mut e = (*self.0.estado()).clone();
        let hallado = Juego {
            id: "de-la-tienda".into(),
            nombre: "De la tienda".into(),
            origen: Origen::Steam,
            imagen: None,
            capsula: None,
            usado: None,
            carpetas: vec![],
            falta: false,
        };
        e.juegos.insert(0, hallado);
        *self.1.lock().unwrap() = Some(Arc::new(e));
        let Some(r) = self.2.clone() else {
            return suya;
        };
        let (dice, oye) = std::sync::mpsc::channel();
        let _ = dice.send(r);
        oye
    }
    fn sucesos(&self) -> Vec<Suceso> {
        self.0.sucesos()
    }
    fn imagen(&self, foto: &comun::api::Foto) -> Option<PathBuf> {
        self.0.imagen(foto)
    }
    fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
    fn apagar(&self) {}
}

#[test]
fn lo_que_encuentra_la_busqueda_no_se_confunde_con_el_que_se_agrego() {
    let mut m = Mesa::nueva("casa");
    let motor = Arc::new(ConBusqueda(m.motor.clone(), Mutex::new(None), None));
    let caras = Caras::inmediatas(&m.ctx);
    m.i = Interfaz::nueva(motor.clone(), Box::new(m.falsos.clone()), caras);
    m.motor.mandar(Orden::AbrirSala);
    m.pasar(3.);
    let (_c, programa) = Carpeta::con("busqueda", "a-mano.exe");
    m.i.elegido(ParaQue::Juego, programa);
    m.pasar(0.5);
    let sala = m.motor.estado().sala.clone().unwrap();
    assert_eq!(sala.juego.map(|j| j.nombre).as_deref(), Some("a-mano"));
}

#[test]
fn agregar_otra_vez_un_juego_que_ya_tenia_lo_pone_en_la_sala() {
    let mut m = Mesa::nueva("sala");
    assert!(
        m.motor
            .estado()
            .juegos
            .iter()
            .any(|j| j.nombre == "Carrera Lunar")
    );
    let (_c, programa) = Carpeta::con("ya-estaba", "Carrera Lunar.exe");
    m.i.soltar(&m.ctx.clone(), programa);
    m.pasar(0.5);
    let sala = m.motor.estado().sala.clone().unwrap();
    assert_eq!(
        sala.juego.map(|j| j.nombre).as_deref(),
        Some("Carrera Lunar")
    );
    assert_eq!(m.hoja(), None);
}

#[test]
fn una_respuesta_rara_al_agregar_un_juego_no_pasa_por_buena() {
    let mut m = Mesa::nueva("casa");
    let motor = Arc::new(ConBusqueda(
        m.motor.clone(),
        Mutex::new(None),
        Some(Ok(Respuesta::Oyeron(vec![]))),
    ));
    let caras = Caras::inmediatas(&m.ctx);
    m.i = Interfaz::nueva(motor, Box::new(m.falsos.clone()), caras);
    m.i.elegido(ParaQue::Juego, "x.exe".into());
    m.pasar(0.3);
    assert!(m.dice("Algo salió mal"), "{:?}", m.nombres());
}

/// Lo peligroso puede ir al final de una línea muy larga: se pinta entera, y el botón que la acepta queda después.
#[test]
fn lo_que_se_acepta_leyendo_nunca_sale_cortado() {
    let larga = format!("{} --borrar-todo", "--relleno 123456789 ".repeat(400));
    let casos: [(Hoja, &str); 3] = [
        (Hoja::ProgramaCapsula, "Encender"),
        (Hoja::Atajo, "Agregar"),
        (Hoja::InstalarCapsula, "Instalar"),
    ];
    for (hoja, boton) in casos {
        let mut m = Mesa::nueva("sala");
        m.i.memoria.por_encender = Some(PorEncender {
            id: "fortaleza-polar".into(),
            nombre: "Servidor".into(),
            ruta: "D:/polar/servidor.exe".into(),
            orden: larga.clone(),
        });
        m.i.memoria.por_agregar = Some(PorAgregar {
            ruta: "D:/x.lnk".into(),
            linea: larga.clone(),
            mueve: None,
        });
        let mut capsula = m.motor.estado().capsulas[0].clone();
        capsula.permisos = vec![
            Permiso::Argumentos {
                lineas: vec![larga.clone()],
            },
            Permiso::AbrirPrograma {
                nombre: "Servidor".into(),
                busca: vec![],
                linea: Some(larga.clone()),
            },
        ];
        m.i.memoria.por_instalar = Some(PorInstalar {
            de: hojas::Origen::Archivo("D:/x.burbuja".into()),
            capsula,
            reemplaza: None,
            juegos: vec![],
        });
        m.i.abrir(&m.ctx.clone(), hoja);
        m.pasar(0.8);
        let suyas = m.pintado.iter().filter(|p| p.0.contains("--relleno"));
        let suyas: Vec<_> = suyas.collect();
        assert!(!suyas.is_empty(), "{hoja:?}");
        for (texto, cortado) in suyas {
            assert!(texto.ends_with("--borrar-todo") && !cortado, "{hoja:?}");
        }
        // Hay que bajar hasta el final para poder tocarlo: o está allá, o a la vista y apagado.
        let (recuadro, abajo) = (m.caja(&larga), m.caja(boton));
        assert!(recuadro.bottom() > 760., "{hoja:?}: {recuadro:?}");
        assert!(
            !m.activo(boton) || abajo.top() > recuadro.bottom(),
            "{hoja:?}: {recuadro:?} {abajo:?}"
        );
    }
}

#[test]
fn la_copia_del_menu_se_ofrece_en_tu_y_la_vieja_tambien_en_la_casa() {
    let vieja = "Esta Burbuja es más nueva que la de tu menú Inicio.";
    let en_el_menu = "Dejar Burbuja en el menú Inicio";
    let abre_tu = |m: &mut Mesa| {
        m.i.abrir(&m.ctx.clone(), Hoja::Tu);
        m.pasar(0.8);
    };
    // Quien dijo que no al nacer puede cambiar de idea.
    let mut m = Mesa::con("casa", Idioma::Es, Copia::Falta);
    m.pasar(1.);
    assert!(!m.dice(vieja) && !m.dice(en_el_menu));
    abre_tu(&mut m);
    m.tocar(en_el_menu);
    assert_eq!(m.falsos.instalo.get(), 1);
    assert!(!m.dice(en_el_menu), "ya está puesta");

    let mut m = Mesa::con("casa", Idioma::Es, Copia::Vieja);
    m.pasar(1.);
    assert!(m.dice(vieja) && m.falsos.instalo.get() == 0);
    m.tocar("Actualizarla");
    m.pasar(0.5);
    assert!(!m.dice(vieja) && m.falsos.instalo.get() == 1);

    // Cerrar el aviso es contestar, pero en «Tú» se sigue pudiendo.
    let mut m = Mesa::con("casa", Idioma::Es, Copia::Vieja);
    m.pasar(1.);
    m.tocar("Cerrar");
    m.pasar(3.);
    assert!(!m.dice(vieja));
    abre_tu(&mut m);
    m.tocar("Actualizarla");
    assert_eq!(m.falsos.instalo.get(), 1);

    let mut m = Mesa::nueva("casa");
    abre_tu(&mut m);
    assert!(!m.dice(vieja) && !m.dice(en_el_menu));
}

#[test]
fn licencias_abre_las_de_esta_copia() {
    let mut m = Mesa::nueva("casa");
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.8);
    m.tocar("Licencias");
    assert_eq!(m.falsos.licencias.get(), 1);
}

#[test]
fn un_gif_se_rechaza_de_entrada() {
    let mut m = Mesa::nueva("casa");
    m.i.soltar(&m.ctx.clone(), "gato.GIF".into());
    m.pasar(0.3);
    assert!(m.dice("Ese archivo no es un juego, una cápsula ni una foto."));
    assert_eq!(m.hoja(), None);
}

#[test]
fn en_ingles_se_abre_se_invita_y_se_mira_el_escudo() {
    let mut m = Mesa::con("casa", Idioma::En, Copia::AlDia);
    m.tocar("Open my bubble");
    m.pasar(3.);
    assert!(
        m.dice("Choose a game") && m.dice("Leave"),
        "{:?}",
        m.nombres()
    );
    m.i.abrir(&m.ctx.clone(), Hoja::Invitar);
    m.pasar(0.6);
    assert!(
        m.dice("Copy invite") && m.dice("Marisol"),
        "{:?}",
        m.nombres()
    );
    m.tecla(Key::Escape);
    m.tocar("Shield");
    assert_eq!(m.hoja(), Some(Hoja::Escudo));
    assert!(m.dice("Always closed: shared files, remote desktop and system services."));
    let espanol = |n: &&str| {
        ["Tu ", "burbuja", "Cerrar", "Invitar"]
            .iter()
            .any(|x| n.contains(x))
    };
    assert_eq!(m.nombres().into_iter().find(espanol), None);
}
