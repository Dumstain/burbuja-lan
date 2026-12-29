//! Un doble clic no contesta ninguna pregunta: ni en el lugar de siempre ni con la hoja desplazada.
use super::hojas::PorQuitar;
use super::*;
use comun::api::Presencia;

/// Abre «Tú» con todos sus ajustes, baja lo que diga la rueda y toca donde está ese botón: queda la pregunta recién salida, y
/// dónde se tocó. `None`: así desplazada, el botón no quedó a la vista.
fn preguntar(medida: Vec2, tu: &str, sin_instalar: bool, rueda: f32) -> Option<(Mesa, Pos2)> {
    let mut m = Mesa::nueva("casa");
    m.falsos.sin_instalar.set(sin_instalar);
    m.medida = medida;
    m.i.memoria.tu.mas = true;
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.5);
    m.cuadro(vec![
        Event::PointerMoved((medida / 2.).to_pos2()),
        Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., -rueda),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Trackpad,
            modifiers: Modifiers::NONE,
        },
    ]);
    m.pasar(0.4);
    let b = m.leido.iter().find(|n| n.1 == tu)?.2;
    let p = pos2(b.left() + 60., b.center().y);
    m.clic(p);
    matches!(m.hoja(), Some(Hoja::Quitar | Hoja::BorrarPerfil)).then_some((m, p))
}

/// Mientras la pregunta sale, y ya quieta, el botón que borra no contesta debajo del puntero en ningún cuadro: el segundo
/// toque puede caer en cualquiera. Y al final se toca de verdad.
#[test]
fn ningun_doble_clic_en_tu_borra_ni_quita_nada() {
    let casos = [
        (false, "Quitar Burbuja de esta PC", "Quitar"),
        (true, "Borrar mi perfil y mis amigos", "Borrar"),
    ];
    for medida in [vec2(900., 600.), vec2(1180., 760.), vec2(1920., 1080.)] {
        for (sin_instalar, tu, si) in casos {
            let mut alturas = vec![];
            for rueda in (0..20).map(|n| 60. * n as f32) {
                let Some((mut m, p)) = preguntar(medida, tu, sin_instalar, rueda) else {
                    continue;
                };
                // Al llegar al fondo la hoja ya no baja más.
                if alturas.contains(&p.y) {
                    break;
                }
                alturas.push(p.y);
                for n in 0..36 {
                    m.cuadro(vec![]);
                    let mut suyos = m.leido.iter().filter(|n| n.1 == si && n.3);
                    let debajo = suyos.any(|n| n.2.expand(4.).contains(p));
                    assert!(!debajo, "{medida:?} «{tu}», rueda {rueda}, cuadro {n}");
                }
                m.clic(p);
                m.pasar(0.2);
                let hizo = m.falsos.al_cerrar.borrow();
                assert!(hizo.is_empty() && !m.cerro, "{medida:?}: {hizo:?}");
            }
            assert!(alturas.len() >= 2, "{medida:?} «{tu}»: {alturas:?}");
        }
    }
}

/// Quien duerme solo tiene «Quitar amigo» en su hoja, hasta la izquierda; los demás, otro botón antes.
#[test]
fn ningun_doble_clic_en_la_hoja_de_un_amigo_lo_quita() {
    let amigos = Mesa::nueva("casa").motor.estado().amigos.clone();
    assert!(amigos.iter().any(|a| a.presencia == Presencia::Dormido));
    for medida in [vec2(900., 600.), vec2(1180., 760.)] {
        for (a, parte) in (amigos.iter()).flat_map(|a| [0.1, 0.5, 0.9].map(|parte| (a, parte))) {
            let mut m = Mesa::nueva("casa");
            m.medida = medida;
            m.i.abrir(&m.ctx.clone(), Hoja::Persona(a.id));
            m.pasar(1.);
            let quitar = m.caja("Quitar amigo");
            let p = pos2(quitar.left() + quitar.width() * parte, quitar.center().y);
            m.clic(p);
            assert_eq!(m.hoja(), Some(Hoja::QuitarAmigo(a.id)));
            for n in 0..36 {
                m.cuadro(vec![]);
                let mut suyos = m.leido.iter().filter(|n| n.1 == "Quitar" && n.3);
                let debajo = suyos.any(|n| n.2.expand(4.).contains(p));
                assert!(!debajo, "{medida:?} {} en {parte}, cuadro {n}", a.nombre);
            }
            m.clic(p);
            m.pasar(0.3);
            assert_eq!(m.motor.estado().amigos, amigos, "{medida:?} {}", a.nombre);
        }
    }
    // Y diciendo que sí, se quita y la hoja se va.
    let mut m = Mesa::nueva("casa");
    let id = m.amigo("Bruno");
    m.i.abrir(&m.ctx.clone(), Hoja::Persona(id));
    m.pasar(0.6);
    m.tocar("Quitar amigo");
    assert!(m.dice("¿Quitar a Bruno de tus amigos?"));
    m.tocar("Quitar");
    assert_eq!(m.hoja(), None);
    assert!(m.motor.estado().amigos.iter().all(|a| a.id != id));
}

/// El respiro lo pone quien abre la hoja: vale para todas.
#[test]
fn toda_pregunta_espera_a_que_se_pueda_leer() {
    let diego = Mesa::nueva("sala").amigo("Diego");
    let preguntas = [
        (Hoja::InstalarCapsula, "Instalar"),
        (Hoja::ProgramaCapsula, "Encender"),
        (Hoja::Atajo, "Agregar"),
        (Hoja::AntesDeEmpezar, "Entendido"),
        (Hoja::EnlaceDeFuera, "Agregar"),
        (Hoja::DejarBurbuja, "Entrar"),
        (Hoja::CerrarBurbuja, "Cerrar mi burbuja"),
        (Hoja::VersionNueva, "Cerrar y pasar"),
        (Hoja::QuitarAmigo(diego), "Quitar"),
        (Hoja::QuitarCapsula, "Quitar"),
        (Hoja::Quitar, "Quitar"),
        (Hoja::BorrarPerfil, "Borrar"),
    ];
    for (hoja, si) in preguntas {
        assert!(hoja.pregunta());
        let mut m = Mesa::nueva("sala");
        let enlace =
            comun::enlace::de_amistad(&Persona([9; 32]), "Ana", &Default::default(), Idioma::Es);
        let capsula = m.motor.estado().capsulas[0].clone();
        match hoja {
            Hoja::EnlaceDeFuera => m.i.enlace_de_fuera(enlace),
            _ => {
                let recuerda = &mut m.i.memoria;
                recuerda.por_encender = Some(PorEncender {
                    id: capsula.id.clone(),
                    nombre: "Servidor".into(),
                    ruta: "D:/polar/servidor.exe".into(),
                    orden: "servidor.exe".into(),
                });
                recuerda.por_quitar = Some(PorQuitar {
                    id: capsula.id.clone(),
                    nombre: capsula.nombre.clone(),
                    vecina: None,
                });
                recuerda.por_agregar = Some(PorAgregar {
                    ruta: "D:/x.lnk".into(),
                    linea: "x.exe --algo".into(),
                    mueve: None,
                });
                recuerda.por_instalar = Some(PorInstalar {
                    de: hojas::Origen::Archivo("D:/x.burbuja".into()),
                    capsula,
                    reemplaza: None,
                    juegos: vec![],
                });
                recuerda.por_entrar = Some((Orden::AbrirEnlace(enlace), None));
                m.i.abrir(&m.ctx.clone(), hoja);
            }
        }
        let activo = |m: &Mesa| {
            let suyo = m.leido.iter().filter(|n| n.1 == si);
            let suyo: Vec<bool> = suyo.map(|n| n.3).collect();
            assert!(!suyo.is_empty(), "{hoja:?}: {:?}", m.nombres());
            suyo.contains(&true)
        };
        m.pasar(0.4);
        assert_eq!(m.hoja(), Some(hoja));
        assert!(!activo(&m), "{hoja:?}");
        m.pasar(0.4);
        assert!(activo(&m), "{hoja:?}");
    }
}
