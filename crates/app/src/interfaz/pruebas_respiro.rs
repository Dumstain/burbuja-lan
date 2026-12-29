//! El respiro de lo que se toca: el segundo toque de un doble clic no cae en lo que subió al lugar de lo primero.
use super::*;

pub const MEDIDAS: [Vec2; 2] = [vec2(900., 600.), vec2(1180., 760.)];

/// Dónde están los botones de quitar que se pueden tocar sin bajar la hoja, de arriba abajo.
pub fn quitar(m: &Mesa) -> Vec<Rect> {
    let suyos = m.leido.iter().filter(|n| n.1 == "Quitar" && n.3);
    let suyos = suyos
        .map(|n| n.2)
        .filter(|c| c.bottom() < m.medida.y - 150.);
    let mut suyos: Vec<Rect> = suyos.collect();
    suyos.sort_by(|a, b| a.top().total_cmp(&b.top()));
    suyos
}

/// La hoja de agregar, con tres solicitudes mandadas.
fn con_enviadas(medida: Vec2) -> Mesa {
    let mut m = Mesa::nueva("casa");
    m.medida = medida;
    let numeros = (0..).map(|n| format!("45391488034{n:05}"));
    for n in numeros.filter(|n| comun::enlace::luhn(n)).take(3) {
        m.motor.mandar(Orden::AbrirEnlace(n));
    }
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(1.);
    m
}

/// Toca dos veces ahí, con esos cuadros de más entre un clic y otro: el clic ya dura tres.
pub fn doble(m: &mut Mesa, p: Pos2, cuadros: u32) {
    m.clic(p);
    for _ in 0..cuadros {
        m.cuadro(vec![]);
    }
    m.clic(p);
    m.pasar(1.);
}

#[test]
fn un_doble_clic_cancela_una_sola_solicitud() {
    for medida in MEDIDAS {
        for cuadros in 0..15 {
            let mut m = con_enviadas(medida);
            let p = quitar(&m)[0].center();
            doble(&mut m, p, cuadros);
            let quedan = m.motor.estado().enviadas.len();
            assert_eq!(quedan, 2, "{medida:?}, {cuadros} cuadros");
        }
    }
}

#[test]
fn un_doble_clic_cierra_un_solo_puerto() {
    for medida in MEDIDAS {
        for cuadros in 0..15 {
            let mut m = Mesa::nueva("escudo");
            m.medida = medida;
            m.i.abrir(&m.ctx.clone(), Hoja::Escudo);
            m.pasar(1.);
            let abiertos = |m: &Mesa| {
                let e = m.motor.estado();
                let puertas = &e.sala.as_ref().unwrap().escudo.puertas;
                puertas.iter().filter(|p| p.abierta).count()
            };
            let antes = abiertos(&m);
            let mut suyos = m.leido.iter().filter(|n| n.0 == accesskit::Role::Switch);
            let p = suyos.next().unwrap().2.center();
            doble(&mut m, p, cuadros);
            assert_eq!(abiertos(&m), antes - 1, "{medida:?}, {cuadros} cuadros");
        }
    }
}

/// La pastilla del juego sale donde estaba el botón de una hoja que se cerró: el segundo toque no abre la suya.
#[test]
fn un_doble_clic_no_abre_la_pastilla_que_queda_debajo() {
    let un_juego = |m: &mut Mesa| {
        let suyo = m.motor.estado().juegos[0].id.clone();
        m.i.memoria.juegos.elegido = Some(suyo);
        m.i.abrir(&m.ctx.clone(), Hoja::UnJuego);
    };
    let una_de_un_amigo = |m: &mut Mesa| {
        let i = &mut m.i;
        i.mandados
            .mandar(&*i.motor, Orden::MirarOferta, Asunto::MirarOferta);
    };
    for medida in [MEDIDAS[0], MEDIDAS[1], vec2(1920., 1040.)] {
        for (n, cuadros) in (0..15).step_by(3).enumerate() {
            for (escena, abre, boton) in [
                ("casa", &un_juego as &dyn Fn(&mut Mesa), "Abrir mi burbuja"),
                ("oferta-servidor", &una_de_un_amigo, "Ahora no"),
            ] {
                let mut m = Mesa::nueva(escena);
                m.medida = medida;
                abre(&mut m);
                m.pasar(1.5);
                let caja = m.caja(boton);
                let p = caja.center() + vec2(caja.width() * [-0.38, 0.38][n % 2], 0.);
                doble(&mut m, p, cuadros);
                let que = format!("«{boton}» {medida:?}, {cuadros} cuadros");
                assert!(m.motor.estado().sala.is_some(), "{que}");
                assert_eq!(m.hoja(), None, "{que}");
            }
        }
    }
}

/// Con `Enter` sostenido se va una; al soltarlo, el foco sigue ahí para la que sigue.
#[test]
fn enter_sostenido_quita_una_y_no_pierde_el_foco() {
    let mut m = con_enviadas(MEDIDAS[1]);
    let primera = quitar(&m)[0];
    let enfocada = |m: &Mesa| {
        let id = m.ctx.memory(|x| x.focused())?;
        Some(m.ctx.read_response(id)?.rect)
    };
    for _ in 0..30 {
        if enfocada(&m) == Some(primera) {
            break;
        }
        m.tecla(Key::Tab);
    }
    assert_eq!(enfocada(&m), Some(primera));
    m.cuadro(vec![tecla(Key::Enter, true, false)]);
    for _ in 0..60 {
        m.cuadro(vec![tecla(Key::Enter, true, true)]);
    }
    assert_eq!(m.motor.estado().enviadas.len(), 2);
    m.cuadro(vec![tecla(Key::Enter, false, false)]);
    m.pasar(0.8);
    m.tecla(Key::Enter);
    assert_eq!(m.motor.estado().enviadas.len(), 1);
}

/// El aviso del siguiente programa sale donde estaba el que se acaba de contestar.
#[test]
fn dos_toques_en_un_aviso_no_dejan_pasar_a_dos_programas() {
    for medida in MEDIDAS {
        for (boton, abiertos) in [("Dejarlo pasar", 1), ("Cerrar", 0)] {
            for cuadros in 0..18 {
                let mut m = Mesa::nueva("escudo-pregunta");
                m.medida = medida;
                m.pasar(1.5);
                let p = m.caja(boton).center();
                doble(&mut m, p, cuadros);
                let e = m.motor.estado();
                let puertas = &e.sala.as_ref().unwrap().escudo.puertas;
                let pasa = |programa: &str| {
                    let suya = puertas.iter().find(|p| p.programa == programa);
                    suya.unwrap().abierta as u32
                };
                let pasaron = pasa("Fábrica de Nubes") + pasa("Hangar 9");
                assert_eq!(pasaron, abiertos, "{medida:?} {boton}, {cuadros} cuadros");
                // El otro sigue esperando respuesta, y ya la acepta.
                assert!(
                    m.dice("La sala no ve Hangar 9"),
                    "{medida:?} {boton}, {cuadros}"
                );
                assert!(m.leido.iter().any(|n| n.1 == boton && n.3));
            }
        }
    }
}

/// Lo que abre o cierra otro programa solo apaga los interruptores si mueve un renglón de los que se ven.
#[test]
fn un_puerto_que_no_se_ensena_no_apaga_el_escudo() {
    use comun::api::{Motivo, Puerta};
    let (mut m, motor) = Mesa::con_titere("escudo");
    let e = (*m.motor.estado()).clone();
    m.i.abrir(&m.ctx.clone(), Hoja::Escudo);
    m.pasar(1.);
    let vivos = |m: &Mesa| {
        let suyos = m.leido.iter().filter(|n| n.0 == accesskit::Role::Switch);
        suyos.map(|n| n.3).collect::<Vec<bool>>()
    };
    let con = |puerto, abierta, motivo| {
        let mut e = e.clone();
        let puertas = &mut e.sala.as_mut().unwrap().escudo.puertas;
        // De primera: si contara, cambiaría el orden de todas.
        puertas.insert(
            0,
            Puerta {
                puerto,
                udp: false,
                programa: "otro".into(),
                abierta,
                motivo,
                tocada: false,
            },
        );
        Arc::new(e)
    };
    let (sistema, cerrado) = (
        con(49_152, false, Motivo::Sistema),
        con(50_000, false, Motivo::Trabajo),
    );
    for desplegado in [false, true] {
        m.i.memoria.escudo.cerradas = desplegado;
        m.pasar(1.);
        let cuantos = vivos(&m).len();
        for otro in [&sistema, &cerrado] {
            // El cerrado sí se ve con su grupo desplegado.
            let se_mueve = desplegado && Arc::ptr_eq(otro, &cerrado);
            for estado in [otro.clone(), Arc::new(e.clone())] {
                *motor.estado.lock().unwrap() = estado;
                m.cuadro(vec![]);
                m.cuadro(vec![]);
                let hay = vivos(&m);
                assert!(cuantos > 0 && hay.iter().all(|v| *v != se_mueve), "{hay:?}");
                m.pasar(1.);
                assert!(vivos(&m).iter().all(|v| *v));
            }
        }
    }
}

/// Las portadas que se pueden tocar sin bajar la hoja: de qué juego y dónde.
fn portadas(m: &Mesa) -> Vec<(String, Pos2)> {
    let e = m.motor.estado();
    let suya = |id: &String| {
        let r = m.ctx.read_response(Id::unique(("portada", Some(id))))?;
        (r.rect.bottom() < m.medida.y - 140.).then(|| (id.clone(), r.rect.center()))
    };
    e.juegos.iter().filter_map(|j| suya(&j.id)).collect()
}

/// La hoja del juego releva a la repisa: «Abrir mi burbuja» puede quedar justo donde estaba la portada.
#[test]
fn un_doble_clic_en_una_portada_solo_abre_su_hoja() {
    for medida in MEDIDAS {
        let mut m = Mesa::nueva("casa");
        m.medida = medida;
        m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
        m.pasar(0.8);
        let todas = portadas(&m);
        assert!(todas.len() >= 3, "{todas:?}");
        for (id, p) in todas {
            for cuadros in [0, 3, 6, 9, 12] {
                m.clic(p);
                m.pasar(cuadros as f32 / 30.);
                m.clic(p);
                m.pasar(0.5);
                let que = format!("{medida:?}, {id}, {cuadros} cuadros");
                assert_eq!(m.hoja(), Some(Hoja::UnJuego), "{que}");
                assert_eq!(m.i.memoria.juegos.elegido.as_ref(), Some(&id), "{que}");
                assert!(m.motor.estado().sala.is_none(), "{que}");
                m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
                m.pasar(0.8);
            }
        }
        // Quien lee antes de tocar no espera nada.
        let p = portadas(&m)[0].1;
        m.clic(p);
        m.pasar(0.7);
        m.clic(m.caja("Abrir mi burbuja").center());
        m.pasar(0.2);
        assert!(m.motor.estado().sala.is_some());
    }
}

#[test]
fn un_doble_clic_en_cambiar_de_juego_no_elige_el_que_quedo_debajo() {
    for medida in MEDIDAS {
        for cuadros in [0, 3, 6, 9, 12] {
            let mut m = Mesa::nueva("sala");
            m.medida = medida;
            let id = "isla-de-cubos".into();
            m.motor.mandar(Orden::UsarCapsula { id, programa: None });
            m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
            m.pasar(1.);
            // En la ventana chica hay que bajar para verlo.
            m.rueda(-600.);
            m.pasar(1.);
            let p = m.caja("Cambiar de juego").center();
            doble(&mut m, p, cuadros);
            assert_eq!(m.hoja(), Some(Hoja::Juegos), "{medida:?} {cuadros}");
            let e = m.motor.estado();
            let puesto = e.sala.as_ref().unwrap().juego.as_ref().unwrap();
            assert_eq!(puesto.nombre, "Isla de Cubos", "{medida:?} {cuadros}");
        }
    }
}
