//! Lo que se suelta en la ventana y las cápsulas que piden un programa.
use super::*;

#[test]
fn soltar_archivos_hace_lo_que_toca() {
    let mut m = Mesa::nueva("casa");
    let ctx = m.ctx.clone();
    let (_a, capsula) = Carpeta::con("capsula", "Rally de Arena.burbuja");
    m.i.soltar(&ctx, capsula);
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
    let antes = m.motor.estado().capsulas.len();
    m.tocar("Instalar");
    assert_eq!(m.motor.estado().capsulas.len(), antes + 1);
    // Usarla queda a un toque, y debajo están las demás.
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    m.tecla(Key::Escape);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));

    m.i.soltar(&ctx, "no existe.png".into());
    m.pasar(0.3);
    assert_eq!(m.hoja(), Some(Hoja::Tu));
    assert!(m.dice("Esa imagen no se pudo leer"), "{:?}", m.nombres());

    let cuantos = m.motor.estado().juegos.len();
    m.i.soltar(&ctx, "algo.rarisimo".into());
    m.i.soltar(&ctx, "sin-extension".into());
    m.pasar(0.3);
    assert_eq!(m.motor.estado().juegos.len(), cuantos);
}

#[test]
fn un_juego_suelto_en_mi_sala_queda_elegido() {
    let mut m = Mesa::nueva("sala");
    let (_c, programa) = Carpeta::con("juego", "Pista Nueva.exe");
    m.i.soltar(&m.ctx.clone(), programa);
    m.pasar(1.);
    let sala = m.motor.estado().sala.clone().unwrap();
    assert_eq!(sala.juego.unwrap().nombre, "Pista Nueva");
    assert_eq!(m.hoja(), None);
    assert!(m.dice("Alojar") && m.dice("Pista Nueva"));
}

#[test]
fn una_capsula_de_programa_ensena_la_orden_antes_de_encender() {
    let mut m = Mesa::nueva("sala");
    m.ver_capsulas();
    *m.falsos.archivo.borrow_mut() = Some("D:/polar/servidor.exe".into());
    m.de_cerca("Fortaleza Polar");
    m.tocar("Usar en mi burbuja");
    let busca = QueArchivo::Llamado(vec!["servidor.exe".into()]);
    assert_eq!(*m.falsos.pidio.borrow(), [busca]);
    assert_eq!(m.hoja(), Some(Hoja::ProgramaCapsula));
    assert!(m.dice("servidor.exe\" --host"), "{:?}", m.nombres());
    assert!(m.motor.estado().sala.as_ref().unwrap().capsula.is_none());
    m.tocar("Encender");
    m.pasar(1.);
    let e = m.motor.estado();
    assert!(e.sala.as_ref().unwrap().capsula.is_some());
    // Ya sabe cuál es: la segunda vez no vuelve a preguntar.
    m.motor.mandar(Orden::SoltarCapsula);
    m.ver_capsulas();
    m.de_cerca("Fortaleza Polar");
    m.tocar("Usar en mi burbuja");
    assert_eq!(m.falsos.pidio.borrow().len(), 1);
    assert!(m.motor.estado().sala.as_ref().unwrap().capsula.is_some());
}

/// Lo que llega con una pregunta puesta espera a que se conteste, sin repetirse, y sale en el orden en que llegó.
#[test]
fn lo_que_se_suelta_hace_fila() {
    let mut m = Mesa::nueva("casa");
    let ctx = m.ctx.clone();
    let atajo = format!("Rally Nocturno.{ACCESO}");
    let nombres = [
        "Una.burbuja",
        &atajo,
        "Otra.burbuja",
        "Pista.exe",
        "Tercera.burbuja",
    ];
    let archivos = nombres.map(|n| Carpeta::con(&format!("fila-{n}"), n));
    let rutas = archivos.each_ref().map(|a| a.1.clone());
    let puesta = |m: &Mesa| {
        let r = &m.i.memoria;
        match m.hoja() {
            Some(Hoja::InstalarCapsula) => r.por_instalar.as_ref().and_then(|p| p.ruta().cloned()),
            Some(Hoja::Atajo) => r.por_agregar.as_ref().map(|p| p.ruta.clone()),
            _ => None,
        }
    };
    m.i.soltar(&ctx, rutas[0].clone());
    m.pasar(1.);
    for _ in 0..2 {
        m.i.soltar_todo(&ctx, rutas.clone());
        m.pasar(0.3);
        assert_eq!(puesta(&m).as_ref(), Some(&rutas[0]));
    }
    m.tocar("Instalar");
    m.pasar(1.);
    assert_eq!(puesta(&m).as_ref(), Some(&rutas[1]), "{:?}", m.hoja());
    m.tocar("Agregar");
    m.pasar(1.);
    assert_eq!(puesta(&m).as_ref(), Some(&rutas[2]));
    m.tocar("Ahora no");
    m.pasar(1.);
    // El programa no pregunta nada: entra y sigue la última.
    assert_eq!(puesta(&m).as_ref(), Some(&rutas[4]));
    m.tocar("Instalar");
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    let e = m.motor.estado();
    let juegos = ["Rally Nocturno", "Pista"].map(|n| e.juegos.iter().any(|j| j.nombre == n));
    let capsulas = ["Una", "Otra", "Tercera"].map(|n| e.capsulas.iter().any(|c| c.nombre == n));
    assert_eq!((juegos, capsulas), ([true; 2], [true, false, true]));
}
