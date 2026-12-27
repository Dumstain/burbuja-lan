use super::*;
use comun::api::{Codigo, PasoEnviada};

fn paso(n: &Nodo) -> Option<PasoEnviada> {
    n.estado().enviadas.first().map(|e| e.paso)
}
fn rechazo(n: &Nodo, o: Orden) -> Codigo {
    n.pedir(o).unwrap_err().codigo
}

#[test]
fn por_numero() {
    let (ana, beto) = (
        Nodo::con("Ana", |_| {}),
        Nodo::con("Beto", |o| o.anunciar_numero = true),
    );
    let numero = beto.hasta("tener número", |e| {
        Some(e.yo.numero.clone()).filter(|n| n.len() == 16)
    });
    ana.bien(Orden::AbrirEnlace(numero.clone()));
    // Puede que el directorio todavía no lo tenga: se vuelve a buscar solo.
    ana.espera("encontrarlo", |_| {
        paso(&ana) == Some(PasoEnviada::Entregada)
    });
    assert_eq!(
        ana.estado().enviadas[0].clave,
        numero,
        "la tarjeta conserva su clave"
    );
    beto.suceso("solicitud", |s| *s == Suceso::SolicitudDe(ana.id()));
    assert_eq!(beto.estado().solicitudes[0].nombre, "Ana");
    beto.bien(Orden::ContestarSolicitud {
        de: ana.id(),
        acepta: true,
    });
    ana.suceso("amigo nuevo", |s| *s == Suceso::AmigoNuevo(beto.id()));
    ana.espera("despierto", |e| {
        e.enviadas.is_empty() && e.amigos[0].presencia == Presencia::Despierto
    });
    assert_eq!(ana.estado().amigos[0].nombre, "Beto");
    assert_eq!(beto.id(), ana.estado().amigos[0].id);
}

#[test]
fn por_enlace_cruzado_y_disparates() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    assert_eq!(
        rechazo(&ana, Orden::AbrirEnlace("hola".into())),
        Codigo::EnlaceNoSirve
    );
    assert_eq!(
        rechazo(&ana, Orden::AbrirEnlace("1234123412341234".into())),
        Codigo::NumeroMalEscrito
    );
    assert_eq!(
        rechazo(&ana, Orden::AbrirEnlace(ana.estado().yo.enlace.clone())),
        Codigo::EresTu
    );
    assert_eq!(
        rechazo(&ana, Orden::PonerNombre(" \u{200b} ".into())),
        Codigo::NombreVacio
    );
    // Los dos se piden a la vez: nadie tiene que aceptar nada.
    let (ea, eb) = (
        ana.estado().yo.enlace.clone(),
        beto.estado().yo.enlace.clone(),
    );
    ana.bien(Orden::AbrirEnlace(eb.clone()));
    beto.bien(Orden::AbrirEnlace(ea));
    for (x, y) in [(&ana, &beto), (&beto, &ana)] {
        x.espera("ser amigos", |e| {
            e.amigos
                .iter()
                .any(|a| a.id == y.id() && a.presencia == Presencia::Despierto)
        });
        x.espera("sin pendientes", |e| {
            e.enviadas.is_empty() && e.solicitudes.is_empty()
        });
        assert_eq!(x.hubo(|s| matches!(s, Suceso::AmigoNuevo(_))), 1);
    }
    assert_eq!(rechazo(&ana, Orden::AbrirEnlace(eb)), Codigo::YaSonAmigos);
}

#[test]
fn pedir_otra_vez_lo_que_sigue_pendiente_lo_vuelve_lo_mas_nuevo() {
    let ana = Nodo::nuevo("Ana");
    let mut numeros = (0..).map(|n| format!("45391488034{n:05}"));
    let mut otro = || numeros.find(|n| comun::enlace::luhn(n)).unwrap();
    let (uno, dos) = (otro(), otro());
    let sol = Id([200; 32]);
    let enlace =
        comun::enlace::de_amistad(&sol, "Sol", &Default::default(), comun::api::Idioma::Es);
    let orden = || -> Vec<String> {
        let e = ana.estado();
        e.enviadas.iter().map(|e| e.clave.clone()).collect()
    };
    for x in [&uno, &enlace, &dos] {
        ana.bien(Orden::AbrirEnlace(x.clone()));
    }
    assert_eq!(orden(), [uno.clone(), sol.corta(), dos.clone()]);
    ana.bien(Orden::AbrirEnlace(uno.clone()));
    assert_eq!(orden(), [sol.corta(), dos.clone(), uno.clone()]);
    ana.bien(Orden::AbrirEnlace(enlace));
    assert_eq!(orden(), [dos, uno, sol.corta()]);
}

#[test]
fn rechazar_no_se_nota_y_quitar_tampoco() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    let enlace = beto.estado().yo.enlace.clone();
    ana.bien(Orden::AbrirEnlace(enlace.clone()));
    beto.espera("la solicitud", |e| e.solicitudes.len() == 1);
    ana.espera("entregada", |e| {
        e.enviadas[0].paso == PasoEnviada::Entregada
    });
    beto.bien(Orden::ContestarSolicitud {
        de: ana.id(),
        acepta: false,
    });
    assert!(beto.estado().solicitudes.is_empty() && beto.estado().amigos.is_empty());

    // Insiste: ni a ella le dicen que no, ni a él le vuelve a salir.
    let clave = ana.estado().enviadas[0].clave.clone();
    ana.bien(Orden::CancelarEnviada(clave));
    ana.bien(Orden::AbrirEnlace(enlace));
    ana.espera("entregada otra vez", |e| {
        e.enviadas
            .first()
            .is_some_and(|x| x.paso == PasoEnviada::Entregada)
    });
    thread::sleep(Duration::from_millis(500));
    assert_eq!(paso(&ana), Some(PasoEnviada::Entregada));
    assert!(ana.estado().amigos.is_empty() && beto.estado().solicitudes.is_empty());
    assert_eq!(beto.hubo(|s| matches!(s, Suceso::SolicitudDe(_))), 1);

    // Si él cambia de idea, basta con que la agregue.
    beto.bien(Orden::AbrirEnlace(ana.estado().yo.enlace.clone()));
    ana.espera("amigos", |e| {
        e.amigos.len() == 1 && e.amigos[0].presencia == Presencia::Despierto
    });

    // Beto la quita: para ella es como si él hubiera cerrado Burbuja.
    beto.bien(Orden::QuitarAmigo(ana.id()));
    ana.espera("dormido", |e| e.amigos[0].presencia == Presencia::Dormido);
    beto.bien(Orden::AbrirSala);
    thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        ana.presencia(beto.id()),
        Some(Presencia::Dormido),
        "ni se entera de que abrió una burbuja"
    );
    assert_eq!(
        rechazo(&ana, Orden::Entrar(beto.id())),
        Codigo::AmigoDormido
    );
}

#[test]
fn presencia_al_abrir_cerrar_y_cortar() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    amigos(&ana, &beto);
    let id = beto.id();
    let carpeta = beto.carpeta.clone();
    beto.apagar();
    ana.espera("dormido al cerrar", |e| {
        e.amigos[0].presencia == Presencia::Dormido
    });
    assert!(ana.estado().amigos[0].visto.is_some());

    let beto = Nodo::en(carpeta.clone(), |_| {});
    assert_eq!(beto.id(), id, "la misma persona");
    ana.espera("despierto al abrir", |e| {
        e.amigos[0].presencia == Presencia::Despierto
    });
    beto.espera("él también la ve", |e| {
        e.amigos[0].presencia == Presencia::Despierto
    });
    ana.suceso("despertó", |s| *s == Suceso::Desperto(id));

    let desde = Instant::now();
    beto.matar();
    while ana.presencia(id) != Some(Presencia::Dormido) {
        assert!(
            desde.elapsed() < Duration::from_secs(45),
            "nunca se dio cuenta del corte"
        );
        thread::sleep(Duration::from_millis(50));
    }
    eprintln!("corte sin despedida: dormido a los {:?}", desde.elapsed());
    let beto = Nodo::en(carpeta, |_| {});
    ana.espera("volvió", |e| e.amigos[0].presencia == Presencia::Despierto);
    drop(beto);
}

#[test]
fn nombre_y_foto_llegan() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    amigos(&ana, &beto);
    let archivo = ana.carpeta.ruta().join("cara.png");
    image::RgbImage::from_fn(700, 400, |x, _| image::Rgb([(x % 255) as u8, 40, 90]))
        .save(&archivo)
        .unwrap();
    assert_eq!(
        rechazo(&ana, Orden::PonerFoto(ana.carpeta.ruta().join("nada.png"))),
        Codigo::FotoNoSirve
    );
    ana.bien(Orden::PonerFoto(archivo));
    ana.bien(Orden::PonerNombre("Anita".into()));
    beto.espera("nombre nuevo", |e| e.amigos[0].nombre == "Anita");
    let foto = beto.estado().amigos[0].foto.clone();
    assert_eq!(foto, ana.estado().yo.foto);
    let desde = Instant::now();
    let ruta = loop {
        if let Some(r) = beto.imagen(&foto) {
            break r;
        }
        assert!(desde.elapsed() < PACIENCIA, "la foto no llegó");
        thread::sleep(Duration::from_millis(20));
    };
    let i = image::load_from_memory(&std::fs::read(ruta).unwrap()).unwrap();
    assert_eq!(i.width(), i.height());
}
