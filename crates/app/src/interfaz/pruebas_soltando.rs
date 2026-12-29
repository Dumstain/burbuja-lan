//! Traer cápsulas arrastrando sobre la ventana: se dice qué va a pasar, y no pasa nada más.
use super::{respiro::MEDIDAS, *};

fn traen(nombres: &[&str]) -> Vec<HoveredFile> {
    let archivo = |n: &&str| HoveredFile {
        path: Some(PathBuf::from("D:/bajadas").join(n)),
        ..Default::default()
    };
    nombres.iter().map(archivo).collect()
}

#[test]
fn una_en_el_aire_dice_que_se_va_a_mirar() {
    for idioma in [Idioma::Es, Idioma::En] {
        for medida in MEDIDAS {
            let mut m = Mesa::con("casa", idioma, Copia::AlDia);
            m.medida = medida;
            let t = m.i.frases();
            m.en_el_aire = traen(&["Fortaleza Polar.burbuja"]);
            m.pasar(0.5);
            for frase in [
                t.sueltala,
                "Fortaleza Polar.burbuja",
                t.todavia_nada,
                t.primero_ves,
            ] {
                assert!(m.dice(frase), "«{frase}» {:?}", m.nombres());
            }
            assert!(m.anuncia.iter().any(|a| a == t.sueltala), "{:?}", m.anuncia);
            assert_eq!(m.hoja(), None);
            // Se arrepiente.
            m.en_el_aire.clear();
            m.pasar(0.1);
            assert!(m.dice(t.sueltala), "se va, no desaparece");
            m.pasar(0.2);
            assert!(!m.dice(t.sueltala));

            m.en_el_aire = traen(&["a.burbuja", "B.BURBUJA", "c.burbuja"]);
            m.pasar(0.5);
            for frase in [t.sueltalas, &t.varias_capsulas(3), t.todavia_nada] {
                assert!(m.dice(frase), "«{frase}» {:?}", m.nombres());
            }
            assert!(!m.dice(t.primero_ves) && !m.dice(t.sueltala));
        }
    }
}

/// Al soltarla, la pregunta toma su lugar de un cuadro a otro, haya o no otra hoja abierta: nunca se leen las dos encimadas.
#[test]
fn la_pregunta_la_releva() {
    let (_c, capsula) = Carpeta::con("la-releva", "Rally de Arena.burbuja");
    for abierta in [None, Some(Hoja::Tu)] {
        let mut m = Mesa::nueva("casa");
        let (t, ctx) = (m.i.frases(), m.ctx.clone());
        if let Some(h) = abierta {
            m.i.abrir(&ctx, h);
        }
        m.pasar(1.);
        m.en_el_aire = traen(&["Rally de Arena.burbuja"]);
        m.pasar(0.6);
        m.en_el_aire.clear();
        m.i.soltar_todo(&ctx, [capsula.clone()]);
        for n in 0..30 {
            m.cuadro(vec![]);
            let dice = |que: &str| m.pintado.iter().any(|p| p.0.starts_with(que));
            assert!(!dice(t.sueltala) || !dice("¿Instalar"), "{abierta:?} {n}");
        }
        assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    }
}

/// Va encima de la hoja que haya, sin cerrarla ni quitarle el foco. Al soltarla, la pregunta toma su lugar.
#[test]
fn no_cierra_la_que_estaba_ni_le_quita_el_foco() {
    let (_c, capsula) = Carpeta::con("en-el-aire", "Rally de Arena.burbuja");
    let mut m = Mesa::nueva("casa");
    let (t, ctx) = (m.i.frases(), m.ctx.clone());
    m.i.abrir(&ctx, Hoja::Tu);
    m.pasar(1.);
    m.tecla(Key::Tab);
    let foco = m.ctx.memory(|x| x.focused());
    m.en_el_aire = traen(&["Rally de Arena.burbuja"]);
    m.pasar(0.6);
    assert!(m.dice(t.sueltala) && m.hoja() == Some(Hoja::Tu));
    assert!(foco.is_some() && m.ctx.memory(|x| x.focused()) == foco);

    m.en_el_aire.clear();
    m.i.soltar_todo(&ctx, [capsula]);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    assert!(!m.dice(t.sueltala) && m.dice("Rally de Arena.burbuja"));
}

/// Lo demás solo lleva el aro: lo que no es una cápsula, lo que el sistema no dice qué es, y donde soltar significa otra cosa.
#[test]
fn lo_demas_no_abre_la_hoja() {
    let sin_nombre = vec![HoveredFile::default()];
    let mezcla = [traen(&["a.burbuja"]), sin_nombre.clone()].concat();
    for aire in [
        traen(&["foto.png"]),
        traen(&["a.burbuja", "foto.png"]),
        traen(&["burbuja"]),
        sin_nombre,
        mezcla,
    ] {
        let mut m = Mesa::nueva("casa");
        m.en_el_aire = aire;
        m.pasar(0.5);
        let t = m.i.frases();
        assert!(
            !m.dice(t.sueltala) && !m.dice(t.sueltalas),
            "{:?}",
            m.en_el_aire
        );
    }
    for (escena, hoja) in [
        ("nacer", None),
        ("sala", Some(Hoja::ProgramaCapsula)),
        ("sala", Some(Hoja::BorrarPerfil)),
    ] {
        let mut m = Mesa::nueva(escena);
        m.i.memoria.por_encender = Some(PorEncender {
            id: "fortaleza-polar".into(),
            nombre: "Servidor".into(),
            ruta: "D:/polar/servidor.exe".into(),
            orden: "servidor.exe".into(),
        });
        if let Some(h) = hoja {
            m.i.abrir(&m.ctx.clone(), h);
        }
        m.pasar(0.5);
        m.en_el_aire = traen(&["a.burbuja"]);
        m.pasar(0.5);
        assert!(!m.dice(m.i.frases().sueltala), "{escena} {hoja:?}");
        assert_eq!(m.hoja(), hoja);
    }
}

/// Un nombre puesto con mala fe no se sale de su lugar ni esconde en qué termina.
#[test]
fn un_nombre_larguisimo_cabe_en_la_hoja() {
    let largo = format!("{}.burbuja", "W".repeat(200));
    let volteado = "Isla\u{202e}gpj.burbuja";
    for medida in [vec2(853., 432.), MEDIDAS[0], MEDIDAS[1]] {
        for nombre in [&*largo, volteado] {
            let mut m = Mesa::nueva("casa");
            m.medida = medida;
            m.en_el_aire = traen(&[nombre]);
            m.pasar(0.5);
            let t = m.i.frases();
            let ve = |que: &dyn Fn(&str) -> bool| m.a_la_vista.iter().find(|v| que(&v.0)).unwrap();
            let suyo = ve(&|dice| dice.ends_with(".burbuja"));
            assert!(!suyo.0.contains('\u{202e}'));
            // En la ventana más baja no caben los cuatro renglones de uno larguísimo.
            let cortado = m.pintado.iter().any(|p| p.1);
            assert_eq!(cortado, medida.y < 500. && *nombre == *largo);
            let explica = ve(&|dice| dice.ends_with(t.primero_ves)).1;
            let titulo = ve(&|dice| dice == t.sueltala).1;
            let hoja = Rect::from_min_max(
                pos2(medida.x / 2. - 310., 64.),
                pos2(medida.x / 2. + 310., medida.y - 116.),
            );
            for caja in [titulo, suyo.1, explica] {
                assert!(hoja.contains_rect(caja), "{medida} {caja}");
            }
            assert!(titulo.bottom() < suyo.1.top() && suyo.1.bottom() < explica.top());
        }
    }
}
