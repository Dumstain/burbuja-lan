//! Los enlaces que abre el sistema: de quién son, de uno en uno y sin contestar por accidente.
use super::*;
use comun::enlace;

const RARO: Persona = Persona([200; 32]);
const SUYO: &str = "4539148803436467";

fn de_burbuja(de: Persona) -> String {
    enlace::de_burbuja(&de, &[7; 16], "Valentina", &Default::default(), Idioma::Es)
}

fn llega(m: &mut Mesa, enlace: String) {
    m.i.enlace_de_fuera(enlace);
    m.pasar(1.);
}
impl Mesa {
    /// El de una persona que no es de mis amigos; con otro número, es otra.
    pub(super) fn llega_un_enlace(&mut self, de: u8) {
        let de = Persona([de; 32]);
        let enlace = enlace::de_amistad(&de, "X", &Default::default(), Idioma::Es);
        self.i.enlace_de_fuera(enlace);
    }
}

#[test]
fn dice_de_quien_es() {
    let mut m = Mesa::nueva("casa");
    let amiga = m.amigo("Valentina");
    llega(&mut m, de_burbuja(amiga));
    assert!(m.dice("De Valentina, de tus amigos."), "{:?}", m.nombres());
    assert!(m.falsos.calculo.borrow().is_empty());
    m.tocar("Ahora no");

    // El nombre que trae el enlace lo escribió quien lo mandó: no se enseña.
    *m.falsos.numero.borrow_mut() = Some(SUYO.into());
    llega(&mut m, de_burbuja(RARO));
    let dice = "No es de tus amigos. Su número: 4539 1488 0343 6467";
    assert!(m.dice(dice) && !m.dice("De Valentina"), "{:?}", m.nombres());
    assert_eq!(*m.falsos.calculo.borrow(), [RARO]);
    m.tocar("Ahora no");
    llega(
        &mut m,
        enlace::de_amistad(&RARO, "Valentina", &Default::default(), Idioma::Es),
    );
    assert!(m.dice(dice) && m.dice("¿Agregar a esta persona?"));
}

#[test]
fn mientras_no_se_sabe_el_numero_no_se_inventa() {
    let mut m = Mesa::nueva("casa");
    let (dice, oye) = std::sync::mpsc::channel();
    *m.falsos.canal.borrow_mut() = Some(oye);
    llega(&mut m, de_burbuja(RARO));
    let espera = "No es de tus amigos. Su número: …";
    assert!(m.dice(espera), "{:?}", m.nombres());
    // No se pudo calcular: no se queda esperando para siempre.
    drop(dice);
    m.pasar(0.2);
    let solo = |m: &Mesa| m.leido.iter().any(|n| n.1 == "No es de tus amigos.");
    assert!(solo(&m) && !m.dice("Su número"), "{:?}", m.nombres());
    m.tocar("Ahora no");
    // Lo que contestaron no es un número.
    *m.falsos.numero.borrow_mut() = Some("48".into());
    llega(&mut m, de_burbuja(RARO));
    assert!(solo(&m) && !m.dice("48"), "{:?}", m.nombres());
}

#[test]
fn otro_enlace_espera_a_que_conteste_el_primero() {
    for escena in ["casa", "sala"] {
        let mut m = Mesa::nueva(escena);
        let amiga = m.amigo("Valentina");
        let (bueno, malo) = (de_burbuja(amiga), de_burbuja(RARO));
        llega(&mut m, bueno.clone());
        // Una página insiste con el suyo mientras la persona lee.
        m.i.enlace_de_fuera(malo.clone());
        m.pasar(1.);
        let abierto = |m: &Mesa| m.i.memoria.enlace.as_ref().map(|p| p.texto.clone());
        assert_eq!(abierto(&m).as_ref(), Some(&bueno), "{escena}");
        assert!(m.dice("De Valentina, de tus amigos."));
        m.tocar("Entrar");
        let sala = m.motor.estado().sala.clone().unwrap();
        assert_eq!(sala.anfitrion, amiga, "{escena}");
        // Al contestar, se pregunta por el otro, y que es otro se ve.
        m.pasar(0.5);
        assert_eq!(abierto(&m).as_ref(), Some(&malo));
        assert!(m.dice("No es de tus amigos."), "{:?}", m.nombres());
        assert_eq!(m.motor.estado().sala.as_ref().unwrap().anfitrion, amiga);
    }
    // El mismo dos veces no pregunta dos veces.
    let mut m = Mesa::nueva("casa");
    let enlace = de_burbuja(RARO);
    llega(&mut m, enlace.clone());
    llega(&mut m, enlace);
    m.tocar("Ahora no");
    m.pasar(1.);
    assert_eq!(m.hoja(), None);
}

#[test]
fn un_toque_que_iba_a_otra_cosa_no_contesta() {
    let mut m = Mesa::nueva("casa");
    let amiga = m.amigo("Valentina");
    m.i.enlace_de_fuera(de_burbuja(amiga));
    m.pasar(0.2);
    let gel = |m: &Mesa| {
        let suyo = m.leido.iter().find(|n| n.1 == "Entrar");
        suyo.map(|n| (n.2.center(), n.3))
    };
    let (donde, activo) = gel(&m).expect("ya se ve");
    assert!(!activo);
    for pressed in [true, false] {
        m.cuadro(vec![
            Event::PointerMoved(donde),
            Event::PointerButton {
                pos: donde,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    assert!(m.motor.estado().sala.is_none());
    m.pasar(0.8);
    assert!(gel(&m).unwrap().1);
    m.tocar("Entrar");
    assert!(m.motor.estado().sala.is_some());
}

#[test]
fn avisa_de_que_dejo_la_burbuja_en_la_que_estoy() {
    let (sales, cierra) = (
        "Vas a salir de la burbuja en la que estás.",
        "Se va a cerrar tu burbuja.",
    );
    let mut m = Mesa::nueva("casa");
    llega(&mut m, de_burbuja(RARO));
    assert!(!m.dice(sales) && !m.dice(cierra));

    let mut m = Mesa::nueva("sala");
    llega(&mut m, de_burbuja(RARO));
    assert!(m.dice(cierra) && !m.dice(sales), "{:?}", m.nombres());
    m.tocar("Ahora no");
    // Agregar a alguien no me saca de ningún lado.
    llega(
        &mut m,
        enlace::de_amistad(&RARO, "X", &Default::default(), Idioma::Es),
    );
    assert!(!m.dice(cierra) && !m.dice(sales));

    // En la de Valentina, volviendo a conectar.
    let mut m = Mesa::nueva("reconectando");
    let anfitriona = m.motor.estado().sala.as_ref().unwrap().anfitrion;
    llega(&mut m, de_burbuja(RARO));
    assert!(m.dice(sales) && !m.dice(cierra), "{:?}", m.nombres());
    m.tocar("Ahora no");
    llega(&mut m, de_burbuja(anfitriona));
    assert!(!m.dice(sales), "es la misma burbuja");
}

#[test]
fn lo_que_no_hace_falta_preguntar_se_dice() {
    let mut m = Mesa::nueva("casa");
    let (yo, amiga) = (m.motor.estado().yo.id, m.amigo("Marisol"));
    for (enlace, dice) in [
        (
            enlace::de_amistad(&yo, "X", &Default::default(), Idioma::Es),
            "Ese eres tú.",
        ),
        (de_burbuja(yo), "Ese eres tú."),
        (
            enlace::de_amistad(&amiga, "X", &Default::default(), Idioma::Es),
            "Ya se tienen agregados.",
        ),
    ] {
        llega(&mut m, enlace);
        assert!(m.dice(dice) && m.hoja().is_none(), "{:?}", m.nombres());
    }
}
