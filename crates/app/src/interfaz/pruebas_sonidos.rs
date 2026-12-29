//! Qué suena en cada momento, y que ninguno suene doble.
use super::*;
use comun::api::Fase;

impl Mesa {
    pub fn con_titere(escena: &str) -> (Mesa, Arc<Titere>) {
        let mut m = Mesa::nueva(escena);
        let motor = m.con_estado((*m.motor.estado()).clone());
        (m, motor)
    }

    /// Lo que sonó desde la última vez.
    fn suena(&mut self) -> Vec<Sonido> {
        std::mem::take(&mut self.sonidos)
    }
}

#[test]
fn dos_cosas_seguidas_de_la_misma_persona_suenan_una_vez() {
    let (mut m, motor) = Mesa::con_titere("casa");
    let (a, b) = (m.amigo("Marisol"), m.amigo("Diego"));
    let mut suenan = |v: &[Suceso], espera: f32| {
        m.sonidos.clear();
        motor.suceden(v);
        m.pasar(espera);
        m.suena()
    };
    use Sonido::*;
    let entro = |a| Suceso::Entro(a);
    // Agregar a alguien y que despierte, en cualquier orden.
    for v in [
        [Suceso::AmigoNuevo(a), Suceso::Desperto(a)],
        [Suceso::Desperto(a), Suceso::AmigoNuevo(a)],
    ] {
        assert_eq!(suenan(&v, 1.5), [Entrar]);
    }
    assert_eq!(suenan(&[Suceso::AmigoNuevo(a)], 0.4), [Entrar]);
    assert_eq!(
        suenan(&[Suceso::Desperto(a)], 1.5),
        [],
        "un instante después"
    );
    assert_eq!(suenan(&[entro(a), entro(b)], 1.5), [Entrar, Entrar]);
    assert_eq!(suenan(&[entro(a)], 0.5), [Entrar]);
    assert_eq!(suenan(&[Suceso::Salio(a)], 0.6), [], "a medio segundo");
    let ya_paso = suenan(&[entro(a)], 0.1);
    assert_eq!(ya_paso, [Entrar], "ya pasó más de un segundo");
    // Lo que no es de nadie suena siempre.
    assert_eq!(suenan(&[Suceso::AJugar, Suceso::AJugar], 0.1), [Jugar; 2]);
}

/// Quien empieza a alojar y «a jugar» llegan juntos.
#[test]
fn que_alguien_aloje_suena_una_vez() {
    let (mut m, motor) = Mesa::con_titere("sala");
    let (yo, a) = (m.motor.estado().yo.id, m.amigo("Marisol"));
    for (quien, como) in [(yo, Sonido::Jugar), (a, Sonido::Invitacion)] {
        m.pasar(1.5);
        m.sonidos.clear();
        motor.suceden(&[Suceso::Aloja(quien), Suceso::AJugar]);
        m.pasar(0.2);
        assert_eq!(m.suena(), [como]);
    }
    motor.suceden(&[Suceso::Comparte(m.amigo("Diego"))]);
    m.pasar(0.2);
    assert_eq!(m.suena(), [Sonido::Invitacion]);
}

/// Un amigo me espera en su burbuja: en cuanto se conectan nuestras PC, despierta y me invita.
#[test]
fn quien_despierta_suena_y_no_calla_su_invitacion() {
    let (mut m, motor) = Mesa::con_titere("casa");
    let a = m.amigo("Marisol");
    motor.suceden(&[Suceso::Desperto(a)]);
    m.pasar(0.2);
    assert_eq!(m.suena(), [Sonido::Despertar]);
    motor.suceden(&[Suceso::InvitacionDe(a)]);
    m.pasar(0.2);
    assert_eq!(m.suena(), [Sonido::Invitacion]);
}

#[test]
fn lo_que_digo_yo_no_suena_como_lo_que_me_dicen() {
    let (mut m, motor) = Mesa::con_titere("sala");
    let (yo, a) = (m.motor.estado().yo.id, m.amigo("Marisol"));
    for (de, como) in [(yo, Sonido::Gota), (a, Sonido::Mensaje)] {
        m.sonidos.clear();
        let texto = "hola".to_owned();
        motor.suceden(&[Suceso::Dijo { de, texto }]);
        m.pasar(0.2);
        assert_eq!(m.suena(), [como]);
    }
}

#[test]
fn entrar_a_una_burbuja_con_gente_suena_una_vez() {
    let (mut m, motor) = Mesa::con_titere("casa");
    let mut sala = Mesa::nueva("sala-llena").motor.estado().sala.clone();
    let s = sala.as_mut().unwrap();
    (s.soy_anfitrion, s.anfitrion) = (false, s.gente[0].id);
    // Algunos ya dijeron que están listos.
    s.gente.iter_mut().for_each(|p| p.listo = true);
    let casa = (*m.motor.estado()).clone();
    let mut tocando = s.clone();
    (tocando.fase, tocando.gente) = (Fase::Tocando, vec![]);
    for sala in [Some(tocando), sala] {
        let e = Estado {
            sala,
            ..casa.clone()
        };
        *motor.estado.lock().unwrap() = Arc::new(e);
        m.pasar(0.5);
    }
    assert_eq!(m.suena(), [Sonido::Inflar]);

    // Y con la imitación entera.
    let mut m = Mesa::nueva("invitacion");
    m.sonidos.clear();
    m.motor.mandar(Orden::Entrar(m.amigo("Valentina")));
    m.pasar(3.);
    assert!(m.motor.estado().sala.as_ref().unwrap().gente.len() > 1);
    assert_eq!(m.suena(), [Sonido::Inflar]);
}

#[test]
fn reventar_mi_burbuja_no_despide_a_cada_quien() {
    let mut m = Mesa::nueva("sala");
    assert!(m.motor.estado().sala.as_ref().unwrap().gente.len() > 1);
    m.sonidos.clear();
    m.motor.mandar(Orden::Salir);
    m.pasar(1.);
    assert_eq!(m.suena(), [Sonido::Reventar]);
}

#[test]
fn abrir_una_hoja_con_un_toque_suena_a_hoja_y_nada_mas() {
    let mut m = Mesa::nueva("casa");
    m.sonidos.clear();
    m.tocar("Tú");
    assert_eq!((m.hoja(), m.suena()), (Some(Hoja::Tu), vec![Sonido::Hoja]));
    // Cambiar de página en la misma hoja es un toque cualquiera.
    m.tocar("Más ajustes");
    m.tocar("Quitar Burbuja de esta PC");
    assert_eq!(m.hoja(), Some(Hoja::Quitar));
    assert_eq!(m.suena(), [Sonido::Gota, Sonido::Gota]);
    m.tecla(Key::Escape);
    m.pasar(0.5);
    // Sin botón, también.
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(0.2);
    assert_eq!(m.suena(), [Sonido::Hoja]);
}

#[test]
fn un_interruptor_suena_a_como_quedo() {
    let mut m = Mesa::nueva("casa");
    m.tocar("Tú");
    m.sonidos.clear();
    m.tocar("Mar de fondo");
    assert!(!m.motor.estado().ajustes.ambiente);
    m.tocar("Mar de fondo");
    assert_eq!(m.suena(), [Sonido::Cambio(false), Sonido::Cambio(true)]);
    // Sin sonidos no hay mar que apagar.
    m.tocar("Sonidos");
    let mar = m.leido.iter().find(|n| n.1 == "Mar de fondo").unwrap();
    assert!(!mar.3);
}

#[test]
fn cada_quien_suena_de_su_lado() {
    let (mut m, motor) = Mesa::con_titere("casa");
    let e = m.motor.estado();
    let mut lados = vec![];
    for a in &e.amigos {
        motor.suceden(&[Suceso::Toco(a.id)]);
        m.i.logica(&m.ctx.clone(), m.reloj);
        let suyo = m.i.mundo.ahora.puestos.iter();
        let x = suyo
            .clone()
            .find(|p| p.quien == escenario::Quien::Persona(a.id));
        let x = x.unwrap().sitio.lugar.0;
        for (_, lado) in m.i.sonidos() {
            assert!((-1. ..=1.).contains(&lado) && lado * x >= 0., "{lado} {x}");
            lados.push(lado);
        }
    }
    assert!(
        lados.iter().any(|l| *l > 0.3) && lados.iter().any(|l| *l < -0.3),
        "{lados:?}"
    );
    motor.suceden(&[Suceso::Toco(Persona([99; 32])), Suceso::AJugar]);
    m.i.logica(&m.ctx.clone(), m.reloj);
    assert!(m.i.sonidos().iter().all(|s| s.1 == 0.));
}
