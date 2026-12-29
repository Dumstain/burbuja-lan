//! Lo que se hace desde dentro de una burbuja: cambiar de juego, pasar a otra, hablar y llegar a «Tú».
use super::*;
use comun::{
    api::{Aloja, Fase},
    enlace,
};

const CIERRA: &str = "Se va a cerrar tu burbuja.";
const SALES: &str = "Vas a salir de la burbuja en la que estás.";

impl Mesa {
    /// Llega con el tabulador a lo que se llama así.
    pub fn enfocar(&mut self, nombre: &str) {
        let suyo = self.caja(nombre).center();
        for _ in 0..40 {
            self.tecla(Key::Tab);
            let foco = self.ctx.memory(|m| m.focused());
            let donde = foco.and_then(|id| self.ctx.read_response(id));
            if donde.is_some_and(|r| r.rect.center().distance(suyo) < 2.) {
                return;
            }
        }
        panic!("el tabulador no llega a «{nombre}»");
    }

    /// Deja `Enter` apretado: el sistema lo repite.
    fn sostener_enter(&mut self, segundos: f32) {
        self.cuadro(vec![tecla(Key::Enter, true, false)]);
        self.pasar(0.3);
        for _ in 0..(segundos * 30.) as u32 {
            self.cuadro(vec![tecla(Key::Enter, true, true)]);
        }
        self.cuadro(vec![tecla(Key::Enter, false, false)]);
        self.pasar(0.3);
    }
}

/// Una sala de Valentina, a la que entré con un juego y su cápsula.
fn de_invitado() -> Mesa {
    let m = Mesa::nueva("entrar-directo");
    assert!(!m.motor.estado().sala.as_ref().unwrap().soy_anfitrion);
    m
}
fn anfitrion(m: &Mesa) -> Option<Persona> {
    m.motor.estado().sala.as_ref().map(|s| s.anfitrion)
}

#[test]
fn desde_como_jugar_se_cambia_de_juego_o_se_dice_que_no_es_ese() {
    let mut m = de_invitado();
    let mio = |m: &Mesa| m.motor.estado().sala.clone().unwrap().juego.unwrap().mio;
    let antes = mio(&m);
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(0.8);
    assert!(!m.dice("Cambiar de juego") && !m.dice("Quitar de la burbuja"));
    m.i.memoria.juegos.en_capsulas(true);
    m.tocar("No es este programa");
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    // El que se agrega ahí queda como el mío, aunque ya tuviera otro.
    let (_c, programa) = Carpeta::con("otro-programa", "El Bueno.exe");
    *m.falsos.archivo.borrow_mut() = Some(programa);
    m.tocar("Agregar un juego");
    m.pasar(0.5);
    assert_eq!(m.falsos.pidio.borrow().last(), Some(&QueArchivo::Programa));
    assert!(mio(&m).is_some() && mio(&m) != antes && m.hoja().is_none());

    // Sin programa no hay cuál corregir: eso lo pregunta el botón del centro.
    let id = mio(&m).unwrap();
    m.motor.mandar(Orden::OlvidarJuego(id));
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(0.8);
    assert!(!m.dice("No es este programa"), "{:?}", m.nombres());

    let mut m = Mesa::nueva("sala");
    let id = m.motor.estado().capsulas[0].id.clone();
    m.motor.mandar(Orden::UsarCapsula { id, programa: None });
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(0.8);
    assert!(!m.dice("No es este programa"));
    m.tocar("Cambiar de juego");
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

#[test]
fn pasar_a_otra_burbuja_avisa_y_pide_confirmar() {
    let mut m = Mesa::nueva("sala");
    let valentina = m.amigo("Valentina");
    let yo = anfitrion(&m);
    // Un enlace pegado, con mi burbuja abierta.
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(0.6);
    m.i.memoria.agregar.texto = enlace::de_burbuja(
        &valentina,
        &[7; 16],
        "Valentina",
        &Default::default(),
        comun::api::Idioma::Es,
    );
    m.pasar(0.1);
    m.tocar("Agregar");
    assert_eq!((m.hoja(), anfitrion(&m)), (Some(Hoja::DejarBurbuja), yo));
    assert!(m.dice(CIERRA) && m.dice("De Valentina, de tus amigos."));
    m.tocar("Ahora no");
    assert_eq!((m.hoja(), anfitrion(&m)), (None, yo));

    // Su invitación.
    let invita = |m: &mut Mesa| {
        let pide = Pedido::EntrarA {
            orden: Orden::Entrar(valentina),
            de: Some(valentina),
        };
        m.i.cumplir(&m.ctx.clone(), vec![pide]);
        m.pasar(0.8);
    };
    invita(&mut m);
    assert!(m.dice(CIERRA) && anfitrion(&m) == yo);
    m.tocar("Entrar");
    assert_eq!((m.hoja(), anfitrion(&m)), (None, Some(valentina)));

    // Sin burbuja no se pregunta nada, y volver a la misma tampoco es dejarla.
    let mut m = Mesa::nueva("casa");
    invita(&mut m);
    assert_eq!((m.hoja(), anfitrion(&m)), (None, Some(valentina)));
    let mut m = de_invitado();
    invita(&mut m);
    assert_eq!((m.hoja(), anfitrion(&m)), (None, Some(valentina)));
}

/// Dentro de la burbuja de Valentina, con la hoja abierta de otro amigo que tiene la suya.
fn ante_otra_burbuja() -> (Mesa, Arc<Titere>, Orden) {
    let mut m = de_invitado();
    let mio = anfitrion(&m);
    let mut e = (*m.motor.estado()).clone();
    let otro = e.amigos.iter_mut().find(|a| Some(a.id) != mio).unwrap();
    otro.presencia = comun::api::Presencia::Anfitrion {
        gente: 1,
        juego: None,
    };
    let id = otro.id;
    let motor = m.con_estado(e);
    m.i.abrir(&m.ctx.clone(), Hoja::Persona(id));
    m.pasar(0.6);
    (m, motor, Orden::Entrar(id))
}

#[test]
fn pedir_entrar_estando_en_la_de_otro_tambien_pregunta() {
    let (mut m, motor, entrar) = ante_otra_burbuja();
    m.tocar("Pedir entrar");
    assert_eq!(m.hoja(), Some(Hoja::DejarBurbuja));
    assert!(m.dice(SALES) && !m.dice(CIERRA), "{:?}", m.nombres());
    assert!(motor.ordenes.lock().unwrap().is_empty());
    // Leída, contesta.
    m.pasar(0.3);
    m.tocar("Entrar");
    assert_eq!(m.hoja(), None);
    assert_eq!(*motor.ordenes.lock().unwrap(), [entrar]);
}

#[test]
fn tocar_dos_veces_pedir_entrar_no_contesta_la_pregunta() {
    let sin_contestar = |m: &Mesa, motor: &Titere| {
        assert_eq!(m.hoja(), Some(Hoja::DejarBurbuja));
        assert!(motor.ordenes.lock().unwrap().is_empty());
    };
    let (mut m, motor, _) = ante_otra_burbuja();
    let p = m.caja("Pedir entrar").center();
    m.clic(p);
    m.pasar(0.25);
    m.clic(p);
    m.pasar(0.5);
    // El segundo toque cayó en el botón que contesta, no en otro lado.
    assert!(m.caja("Entrar").contains(p));
    sin_contestar(&m, &motor);

    let (mut m, motor, _) = ante_otra_burbuja();
    m.enfocar("Pedir entrar");
    for _ in 0..4 {
        m.tecla(Key::Enter);
    }
    sin_contestar(&m, &motor);

    let (mut m, motor, entrar) = ante_otra_burbuja();
    m.enfocar("Pedir entrar");
    m.sostener_enter(1.);
    sin_contestar(&m, &motor);
    // Con el teclado también se contesta: el foco se quedó en la pregunta.
    m.enfocar("Entrar");
    m.tecla(Key::Enter);
    assert_eq!(m.hoja(), None);
    assert_eq!(*motor.ordenes.lock().unwrap(), [entrar]);
}

#[test]
fn elegir_juego_con_enter_de_mas_no_lo_abre() {
    let centro = Some(Id::unique("orilla-centro"));
    let ante_la_portada = || {
        let mut m = Mesa::nueva("sala");
        m.enfocar("Elegir juego");
        // Si no se elige nada, el foco vuelve al botón.
        m.tecla(Key::Enter);
        assert_eq!(m.hoja(), Some(Hoja::Juegos));
        m.tecla(Key::Escape);
        assert_eq!(m.ctx.memory(|x| x.focused()), centro);
        m.tecla(Key::Enter);
        m.pasar(0.3);
        m.enfocar("Carrera Lunar");
        m
    };
    let en_la_sala = |m: &Mesa| {
        let j = m.motor.estado().sala.clone().unwrap().juego.unwrap();
        (j.nombre, j.en_marcha, j.abriendo || j.abierto)
    };
    let elegido = ("Carrera Lunar".to_string(), false, false);
    let mut m = ante_la_portada();
    m.tecla(Key::Enter);
    m.tecla(Key::Enter);
    assert_eq!(en_la_sala(&m), elegido);
    let mut m = ante_la_portada();
    m.sostener_enter(1.);
    assert_eq!(en_la_sala(&m), elegido);
    // Y con el tabulador se llega a jugar.
    m.tecla(Key::Escape);
    m.enfocar("Alojar");
    m.tecla(Key::Enter);
    assert!(en_la_sala(&m).1);
}

/// Aunque la última vez se hayan visto las cápsulas. Y si lo pide una hoja que a la vez se cierra, manda la que se abre.
#[test]
fn elegir_juego_lleva_a_los_juegos() {
    for desde_una_hoja in [false, true] {
        let mut m = Mesa::nueva("sala");
        m.i.memoria.juegos.en_capsulas(true);
        if desde_una_hoja {
            let ctx = m.ctx.clone();
            m.i.abrir(&ctx, Hoja::Escudo);
            m.pasar(0.6);
            let pedidos = vec![Pedido::ElegirJuego(Rect::ZERO), Pedido::Cerrar];
            m.i.cumplir(&ctx, pedidos);
            m.pasar(0.6);
        } else {
            m.tocar("Elegir juego");
        }
        assert_eq!(m.hoja(), Some(Hoja::Juegos));
        assert!(m.dice("Carrera Lunar") && !m.dice("Instalar una cápsula"));
    }
}

/// Quien abrió la burbuja lo abre por fuera, y el motor le da la partida.
#[test]
fn con_el_juego_abierto_por_fuera_no_hay_nada_que_tocar() {
    let mut m = Mesa::nueva("juego");
    let mut e = (*m.motor.estado()).clone();
    let (quien, lista) = (e.yo.id, true);
    let s = e.sala.as_mut().unwrap();
    s.juego.as_mut().unwrap().abierto = true;
    (s.aloja, s.puedo_alojar) = (Some(Aloja { quien, lista }), false);
    m.con_estado(e);
    let botones: Vec<_> = m.leido.iter().filter(|n| n.1.contains("Cometa")).collect();
    let gel = botones.iter().find(|n| n.1 == "Jugando Cometa");
    assert!(gel.is_some_and(|n| !n.3), "{botones:?}");
    assert!(!m.dice("Alojar") && !m.dice("Estoy listo"));
}

#[test]
fn desde_la_sala_se_llega_a_tu_con_raton_y_con_teclado() {
    let mut m = Mesa::nueva("sala");
    assert!(!m.dice("Tú"), "nada fijo de más: {:?}", m.nombres());
    m.tecla(Key::Enter);
    m.escribir("a medias");
    m.tocar("Tú");
    assert_eq!(m.hoja(), Some(Hoja::Tu));
    m.tecla(Key::Escape);
    // Lo que estaba escribiendo sigue ahí.
    m.tecla(Key::Enter);
    assert!(m.dice("a medias"), "{:?}", m.nombres());
    m.tecla(Key::Tab);
    assert!(m.i.decir.abierto(), "se cerró antes de poder tocarlo");
    m.tecla(Key::Enter);
    assert_eq!(m.hoja(), Some(Hoja::Tu));
    assert!(m.i.mundo.dichos.is_empty(), "dijo lo que estaba a medias");
}

#[test]
fn mientras_entro_no_se_abre_el_campo() {
    for fase in [Fase::Entrando, Fase::Permiso, Fase::Preparando] {
        let mut m = Mesa::nueva("sala");
        let mut e = (*m.motor.estado()).clone();
        e.sala.as_mut().unwrap().fase = fase;
        m.con_estado(e);
        m.tecla(Key::Enter);
        assert!(!m.i.decir.abierto(), "{fase:?}");
    }
}

#[test]
fn lo_que_no_se_pudo_decir_vuelve_al_campo() {
    let mut m = Mesa::nueva("sala");
    for i in 0..5 {
        m.motor.mandar(Orden::Decir(format!("ya {i}")));
    }
    m.tecla(Key::Enter);
    m.escribir("esto importa");
    m.tecla(Key::Enter);
    let espera = "Espera un momento para decir otra cosa.";
    assert!(m.dice(espera), "{:?}", m.nombres());
    assert!(m.i.decir.abierto() && m.dice("esto importa"));
    m.pasar(6.);
    m.tecla(Key::Enter);
    let ultimo = m.i.mundo.dichos.last().map(|d| d.texto.as_str());
    assert_eq!(ultimo, Some("esto importa"));
    assert!(!m.i.decir.abierto());
}

#[test]
fn lo_que_dice_la_gente_se_anuncia_con_su_nombre() {
    let mut m = Mesa::nueva("sala");
    assert!(m.anuncia.is_empty());
    let de = m.amigo("Marisol");
    m.i.mundo
        .dijo(escenario::Quien::Persona(de), "Ya estoy".into(), m.reloj);
    m.motor.mandar(Orden::Decir("Voy".into()));
    m.pasar(0.2);
    m.anuncia.sort();
    assert_eq!(m.anuncia, ["Camila: Voy", "Marisol: Ya estoy"]);
    // También con una hoja encima, que tapa los globos.
    m.i.abrir(&m.ctx.clone(), Hoja::Escudo);
    m.pasar(0.5);
    assert_eq!(m.anuncia.len(), 2);
    m.pasar(7.);
    assert!(m.anuncia.is_empty());
}

#[test]
fn a_quien_le_falta_la_red_se_le_dice_que_hacer() {
    let mut m = Mesa::nueva("sala");
    let mut e = (*m.motor.estado()).clone();
    let diego = m.amigo("Diego");
    let gente = &mut e.sala.as_mut().unwrap().gente;
    gente
        .iter_mut()
        .find(|g| g.id == diego)
        .unwrap()
        .con_tarjeta = false;
    m.con_estado(e);
    let detalle = |m: &Mesa| {
        let suyo = |p: &&escenario::Puesto| p.nombre == "Diego";
        m.i.mundo
            .ahora
            .puestos
            .iter()
            .find(suyo)
            .unwrap()
            .detalle
            .clone()
    };
    assert_eq!(detalle(&m).as_deref(), Some("Le falta activar la red"));
    m.i.abrir(&m.ctx.clone(), Hoja::Persona(diego));
    m.pasar(0.6);
    assert!(
        m.dice("Pídele que toque Activar la red."),
        "{:?}",
        m.nombres()
    );
}

#[test]
fn con_la_pregunta_de_una_capsula_abierta_se_suelta_cualquier_archivo() {
    let mut m = Mesa::nueva("sala");
    let mut e = (*m.motor.estado()).clone();
    let mut de_quien = String::new();
    for c in &mut e.capsulas {
        for p in &mut c.permisos {
            if let Permiso::AbrirPrograma { busca, .. } = p {
                *busca = vec!["mp_server.py".into()];
                de_quien.clone_from(&c.id);
            }
        }
    }
    m.con_estado(e);
    m.ver_capsulas();
    *m.falsos.archivo.borrow_mut() = Some("D:/tanques/mp_server.py".into());
    m.de_cerca("Fortaleza Polar");
    m.tocar("Usar en mi burbuja");
    let busca = QueArchivo::Llamado(vec!["mp_server.py".into()]);
    assert_eq!(*m.falsos.pidio.borrow(), [busca]);
    assert_eq!(m.hoja(), Some(Hoja::ProgramaCapsula));
    for otro in [
        "D:/otra/mp_server.py",
        "D:/otra/servidor",
        "D:/otra/foto.png",
    ] {
        m.i.soltar(&m.ctx.clone(), otro.into());
        m.pasar(0.3);
        assert_eq!(m.hoja(), Some(Hoja::ProgramaCapsula), "{otro}");
        let p = m.i.memoria.por_encender.as_ref().unwrap();
        assert_eq!((&p.id, &p.ruta), (&de_quien, &PathBuf::from(otro)));
    }
}

/// La señal sale cuando el enlace ya es otro, no al tocar.
#[test]
fn cambiar_el_enlace_se_ve_y_lo_que_se_copia_es_el_nuevo() {
    let palomita = |m: &Mesa| vista::se_hizo(&m.ctx, Id::unique("cambiar-enlace"));
    let mut m = Mesa::nueva("sala");
    m.i.abrir(&m.ctx.clone(), Hoja::Invitar);
    m.pasar(0.6);
    m.tocar("Copiar invitación");
    let antes = std::mem::take(&mut m.copiado);
    m.tocar("Cambiar enlace");
    assert!(palomita(&m));
    m.tocar("Copiar invitación");
    let enlace = m.motor.estado().sala.clone().unwrap().enlace.unwrap();
    assert!(m.copiado.contains(&enlace) && m.copiado != antes);
    m.pasar(2.);
    assert!(!palomita(&m));

    // Si no cambió, no se dice que sí.
    let mut m = Mesa::nueva("sala");
    let motor = m.con_estado((*m.motor.estado()).clone());
    m.i.abrir(&m.ctx.clone(), Hoja::Invitar);
    m.pasar(0.6);
    m.tocar("Cambiar enlace");
    assert_eq!(*motor.ordenes.lock().unwrap(), [Orden::RenovarEnlace]);
    assert!(!palomita(&m));
}

/// Quien aprieta despacio también toca.
#[test]
fn un_toque_largo_cuenta() {
    let mut m = Mesa::nueva("sala");
    let p = m.caja("Elegir juego").center();
    m.cuadro(vec![Event::PointerMoved(p)]);
    m.cuadro(vec![boton(p, true)]);
    m.pasar(3.);
    m.cuadro(vec![boton(p, false)]);
    m.pasar(0.3);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
}

/// Para un lector de pantalla la hoja mide lo que se ve, no cero.
#[test]
fn la_hoja_dice_cuanto_mide() {
    let mut m = Mesa::nueva("sala");
    m.i.abrir(&m.ctx.clone(), Hoja::Invitar);
    m.pasar(1.);
    let hoja = m.leido.iter().find(|n| n.0 == accesskit::Role::Dialog);
    let caja = hoja.unwrap().2;
    assert!(caja.width() > 300., "{caja}");
    assert!(caja.contains_rect(m.caja("Cambiar enlace")), "{caja}");
}

/// Primero el botón, y debajo por qué conviene.
#[test]
fn en_tu_la_explicacion_va_debajo_de_su_boton() {
    for (copia, boton, explica) in [
        (
            Copia::Falta,
            "Dejar Burbuja en el menú Inicio",
            "Se copia a tus programas y los enlaces de tus amigos la abren. Puedes borrar el archivo que descargaste.",
        ),
        (
            Copia::Vieja,
            "Actualizarla",
            "Esta Burbuja es más nueva que la de tu menú Inicio.",
        ),
    ] {
        let mut m = Mesa::con("casa", Idioma::Es, copia);
        m.i.abrir(&m.ctx.clone(), Hoja::Tu);
        m.pasar(1.);
        let (b, e) = (m.caja(boton), m.caja(explica));
        assert!(
            e.top() > b.bottom() && e.top() - b.bottom() < 20.,
            "{b} {e}"
        );
    }
}
