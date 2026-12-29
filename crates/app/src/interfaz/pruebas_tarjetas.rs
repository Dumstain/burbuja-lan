//! Las tarjetas de quien llama no contestan sin que se lean: salen o se mudan justo a donde estaba el puntero.
use super::{
    respiro::{MEDIDAS, doble},
    *,
};
use comun::api::Solicitud;
use lienzo::Lienzo;

/// Cuadros de más entre los dos clics.
const ENTRE: [u32; 5] = [0, 2, 5, 8, 11];

pub fn ante_la_escena(l: &Lienzo, escena: &str, medida: Vec2) -> Mesa {
    let mut m = Mesa::ante(escena, Idioma::Es, Copia::AlDia, Fondo::nuevo(l.gl()));
    m.medida = medida;
    m.pasar(0.5);
    m
}

#[test]
fn un_doble_clic_al_quitar_un_amigo_no_contesta_la_tarjeta_que_estaba_debajo() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for escena in ["solicitud", "invitacion", "llaman"] {
        for boton in ["Quitar", "Ahora no"] {
            for entre in ENTRE {
                let mut m = ante_la_escena(&l, escena, MEDIDAS[0]);
                m.pasar(2.);
                let quien = m.motor.estado().amigos.last().unwrap().id;
                m.i.abrir(&m.ctx.clone(), Hoja::QuitarAmigo(quien));
                m.pasar(1.);
                let p = m.caja(boton).center();
                let llaman = |m: &Mesa| {
                    let e = m.motor.estado();
                    (e.solicitudes.len(), e.invitaciones.len(), e.sala.is_some())
                };
                let antes = llaman(&m);
                doble(&mut m, p, entre);
                let que = format!("{escena}, «{boton}», {entre} cuadros");
                assert_eq!((llaman(&m), m.hoja()), (antes, None), "{que}");
                let sigue = m.motor.estado().amigos.iter().any(|a| a.id == quien);
                assert_eq!(sigue, boton == "Ahora no", "{que}");
            }
        }
    }
}

/// Cinco que llaman a la vez, y lo que se contestó.
fn cinco_llaman(l: &Lienzo, en_sala: bool) -> (Mesa, Arc<Titere>) {
    let mut m = ante_la_escena(l, if en_sala { "sala" } else { "casa" }, MEDIDAS[1]);
    let mut e = (*m.motor.estado()).clone();
    let quien = |n: u8| Solicitud {
        de: Persona([n + 1; 32]),
        nombre: format!("Persona {n}"),
        numero: format!("{n:016}"),
        foto: e.yo.foto.clone(),
        cuando: 0,
    };
    let todos: Vec<_> = (0..5).map(quien).collect();
    match &mut e.sala {
        Some(s) => s.tocando = todos[..4].to_vec(),
        None => e.solicitudes = todos,
    }
    let motor = m.con_estado(e);
    m.pasar(3.);
    (m, motor)
}

/// Quita a quien ya se le contestó, como haría el motor. Dice cuántos van.
fn atender(motor: &Titere) -> usize {
    let mut e = (**motor.estado.lock().unwrap()).clone();
    let mut van = 0;
    for o in motor.ordenes.lock().unwrap().iter() {
        let suyo = match (o, &mut e.sala) {
            (Orden::ContestarSolicitud { de, .. }, _) => (*de, &mut e.solicitudes),
            (Orden::ContestarToque { de, .. }, Some(s)) => (*de, &mut s.tocando),
            _ => continue,
        };
        suyo.1.retain(|s| s.de != suyo.0);
        van += 1;
    }
    *motor.estado.lock().unwrap() = Arc::new(e);
    van
}

#[test]
fn un_doble_clic_contesta_a_una_sola_persona() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for (boton, en_sala) in [
        ("Dejar pasar", true),
        ("Aceptar", false),
        ("Ahora no", false),
    ] {
        let (m, _) = cinco_llaman(&l, en_sala);
        let suyos = m.leido.iter().filter(|n| n.1 == boton && n.3);
        let lugares: Vec<Pos2> = suyos.map(|n| n.2.center()).collect();
        assert!(!lugares.is_empty(), "{boton}: {:?}", m.nombres());
        for entre in ENTRE {
            for &p in &lugares {
                let (mut m, motor) = cinco_llaman(&l, en_sala);
                m.clic(p);
                assert_eq!(atender(&motor), 1);
                m.pasar(entre as f32 / 30.);
                m.clic(p);
                assert_eq!(atender(&motor), 1, "«{boton}», {entre} cuadros, {p}");
                // La que quedó ahí contesta en cuanto se pudo leer.
                m.pasar(1.5);
                m.tocar(boton);
                assert_eq!(atender(&motor), 2, "«{boton}»");
            }
        }
    }
}

/// Al saberse el número de quien pide amistad, su tarjeta crece. Si pasa justo al contestar, hay que volver a leerla.
#[test]
fn el_toque_no_contesta_una_tarjeta_que_cambio_en_ese_momento() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for boton_de in ["Aceptar", "Ahora no"] {
        let mut m = ante_la_escena(&l, "casa", MEDIDAS[1]);
        let mut e = (*m.motor.estado()).clone();
        e.solicitudes = vec![Solicitud {
            de: Persona([7; 32]),
            nombre: "Beto".into(),
            numero: String::new(),
            foto: e.yo.foto.clone(),
            cuando: 0,
        }];
        let motor = m.con_estado(e.clone());
        m.pasar(3.);
        let p = m.caja(boton_de).center();
        m.cuadro(vec![Event::PointerMoved(p)]);
        e.solicitudes[0].numero = format!("{:016}", 7);
        *motor.estado.lock().unwrap() = Arc::new(e);
        m.cuadro(vec![boton(p, true), boton(p, false)]);
        m.pasar(0.3);
        assert_eq!(atender(&motor), 0, "«{boton_de}»");
        m.pasar(1.);
        m.tocar(boton_de);
        assert_eq!(atender(&motor), 1, "«{boton_de}»");
    }
}
