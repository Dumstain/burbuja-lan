//! Que cualquiera aloje la partida, y los demás entren con esa persona.
mod ayudas;

use ayudas::{amigo, codigo, coherente, escena, hacer, ms, pedir, sala};
use comun::api::{Aloja, Codigo, Entrada, Motor, Orden, Problema, Suceso};
use mentira::Mentira;

/// Quién aloja, por su nombre, y si ya se puede entrar.
fn aloja(m: &Mentira) -> Option<(String, bool)> {
    let s = sala(m);
    let Aloja { quien, lista } = s.aloja?;
    let suyo = s.gente.iter().find(|g| g.id == quien);
    let nombre = suyo.map_or("yo".into(), |g| g.nombre.clone());
    Some((nombre, lista))
}
fn hay(quien: &str, lista: bool) -> Option<(String, bool)> {
    Some((quien.into(), lista))
}

#[test]
fn las_escenas_de_alojar() {
    let como = |nombre| {
        let m = escena(nombre);
        // Quien las dibuja las ve quietas.
        m.avanzar(ms(120_000));
        let s = sala(&m);
        assert!(s.juego.unwrap().mio.is_some(), "{nombre}");
        let entrada = s.capsula.unwrap().entrada;
        (s.soy_anfitrion, aloja(&m), s.puedo_alojar, entrada)
    };
    use Entrada::{Directa, PorPasos};
    assert_eq!(como("alojar"), (false, None, true, Directa));
    assert_eq!(como("alojar-mia"), (true, None, true, PorPasos));
    let marisol = hay("Marisol", false);
    assert_eq!(como("creando"), (true, marisol, false, Directa));
    let mateo = hay("Mateo", true);
    assert_eq!(como("creada"), (false, mateo.clone(), false, Directa));
    assert_eq!(como("creada-por-pasos"), (false, mateo, false, PorPasos));
    let yo = hay("yo", true);
    assert_eq!(como("alojo"), (false, yo.clone(), false, PorPasos));
    for alojo in ["alojo", "jugando"] {
        let m = escena(alojo);
        assert!(aloja(&m) == yo && sala(&m).juego.unwrap().abierto);
    }
}

/// Un invitado pide alojar y le toca: los pasos pasan a ser los de quien crea la partida.
#[test]
fn alojar_siendo_invitado() {
    let m = escena("alojar");
    let primero = |m: &Mentira| sala(m).capsula.unwrap().pasos[0].clone();
    assert!(primero(&m).texto.contains("la partida de Valentina"));
    assert_eq!(primero(&m).copiar.as_deref(), Some("192.168.77.1"));
    hacer(&m, Orden::Alojar);
    let yo = m.estado().yo.id;
    assert_eq!(m.sucesos(), [Suceso::Aloja(yo), Suceso::AJugar]);
    assert_eq!(aloja(&m), hay("yo", false));
    assert!(sala(&m).juego.unwrap().abriendo);
    assert!(primero(&m).texto.contains("crea la partida") && primero(&m).copiar.is_none());
    m.avanzar(ms(1_200));
    assert_eq!(aloja(&m), hay("yo", true));
    assert!(sala(&m).juego.unwrap().abierto);
    // Tocar otra vez no abre otro ni vuelve a avisar.
    hacer(&m, Orden::Alojar);
    assert!(m.sucesos().is_empty());
    coherente(&m.estado());
}

#[test]
fn solo_aloja_el_primero() {
    let m = escena("creada");
    let antes = m.estado();
    let tarde = Problema::con(Codigo::YaAlojan, "Mateo");
    assert_eq!(pedir(&m, Orden::Alojar), Err(tarde));
    assert_eq!(*m.estado(), *antes, "no se abrió nada");
    // Lo que sí puede es entrar, y se le dice con quién.
    let paso = sala(&m).capsula.unwrap().pasos[0].clone();
    let mateo = sala(&m)
        .gente
        .iter()
        .find(|g| g.nombre == "Mateo")
        .unwrap()
        .ip;
    assert!(paso.texto.contains("la partida de Mateo"));
    assert_eq!(paso.copiar, Some(mateo.to_string()));
    hacer(&m, Orden::Jugar);
    m.avanzar(ms(1_200));
    assert!(sala(&m).juego.unwrap().abierto);
    assert_eq!(aloja(&m), hay("Mateo", true));
    assert!(m.sucesos().is_empty());

    // Quien abrió la burbuja tampoco se la quita a nadie.
    let m = escena("creando");
    assert_eq!(codigo(&m, Orden::Alojar), Codigo::YaAlojan);
    hacer(&m, Orden::Jugar);
    assert_eq!(aloja(&m), hay("Marisol", false));
}

#[test]
fn si_se_va_quien_alojaba_cualquiera_puede() {
    let m = escena("creando");
    hacer(&m, Orden::Sacar(amigo(&m, "Marisol")));
    assert_eq!((aloja(&m), sala(&m).puedo_alojar), (None, true));
    coherente(&m.estado());
    // Para quien abrió la burbuja, «Jugar» sin nadie alojando es alojar.
    hacer(&m, Orden::Jugar);
    assert_eq!(aloja(&m), hay("yo", false));
}

/// Con la de las canicas se es anfitrión desde que se abre el juego. Sin ella se aloja con el que ya está abierto, y no se sabe cuándo
/// se creó la partida.
#[test]
fn con_mi_juego_ya_abierto() {
    let m = escena("alojar");
    let puedo = |m: &Mentira| (sala(m).puedo_alojar, sala(m).cierra_para_alojar);
    hacer(&m, Orden::Jugar);
    m.avanzar(ms(1_200));
    assert!(aloja(&m).is_none() && sala(&m).juego.unwrap().abierto);
    assert_eq!(puedo(&m), (false, true));
    coherente(&m.estado());
    hacer(&m, Orden::QuitarCapsula("torneo-de-canicas".into()));
    assert_eq!(puedo(&m), (true, false));
    hacer(&m, Orden::Alojar);
    m.avanzar(ms(1_200));
    assert_eq!(aloja(&m), hay("yo", false));
    let suya = sala(&m).capsula.unwrap();
    assert_eq!(suya.entrada, Entrada::FaltaCapsula);
    assert!(suya.pasos[0].texto.contains("crea la partida"));
    coherente(&m.estado());
}

/// Quien abrió la burbuja se me adelanta: su juego tarda un poco en contestar.
#[test]
fn alojan_mientras_miro() {
    let m = escena("alojar");
    hacer(&m, Orden::Listo(true));
    m.avanzar(ms(2_000));
    let suya = sala(&m).anfitrion;
    assert_eq!(m.sucesos(), [Suceso::Aloja(suya), Suceso::AJugar]);
    assert_eq!(aloja(&m), hay("Valentina", false));
    m.avanzar(ms(3_000));
    assert_eq!(aloja(&m), hay("Valentina", true));
    assert!(sala(&m).gente.iter().all(|g| g.jugando));
    // Si la alojo yo antes, ya no se me adelanta nadie.
    let m = escena("alojar");
    hacer(&m, Orden::Listo(true));
    hacer(&m, Orden::Alojar);
    m.avanzar(ms(10_000));
    assert_eq!(aloja(&m), hay("yo", true));
}

/// El servidor de una cápsula corre en la PC de quien abrió la burbuja: nadie más puede alojar.
#[test]
fn lo_que_no_se_puede_alojar() {
    let servidor = Orden::UsarCapsula {
        id: "isla-de-cubos".into(),
        programa: None,
    };
    let m = escena("sala");
    hacer(&m, servidor);
    assert!(sala(&m).puedo_alojar);

    let m = escena("entrar-directo");
    assert_eq!(aloja(&m), hay("Valentina", true));
    assert_eq!(codigo(&m, Orden::Alojar), Codigo::YaAlojan);

    for (nombre, esperado) in [
        ("casa", Codigo::SalaCerrada),
        ("sala", Codigo::Interno),
        // Quien da el turno es quien abrió la burbuja, y no contesta.
        ("reconectando", Codigo::Interno),
    ] {
        let m = escena(nombre);
        let antes = m.estado();
        assert_eq!(codigo(&m, Orden::Alojar), esperado, "{nombre}");
        assert_eq!(*m.estado(), *antes, "{nombre}");
    }
    let m = escena("alojar");
    hacer(&m, Orden::OlvidarJuego("torneo-de-canicas".into()));
    assert!(!sala(&m).puedo_alojar);
    assert_eq!(codigo(&m, Orden::Alojar), Codigo::JuegoNoEsta);
}
