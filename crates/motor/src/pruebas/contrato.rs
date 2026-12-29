//! Lo que pide el contrato y no es de amigos, salas ni paquetes: números, restos, argumentos y cápsulas miradas.
use super::*;
use adaptador::Fallo;
use comun::api::{Codigo, Emulador, Motivo, PasoEnviada, Respuesta};

/// Está bien escrito y no es de nadie.
const DE_NADIE: &str = "4242424242424242";

fn numero_de(id: Id) -> String {
    MUNDO.0.block_on(red::Numero::de(&id)).to_string()
}

#[test]
fn cada_quien_con_su_numero() {
    let todos = ["Ana", "Beto", "Beto"].map(Nodo::nuevo);
    let [ana, beto, otro] = &todos;
    amigos(ana, beto);
    otro.bien(Orden::AbrirEnlace(ana.estado().yo.enlace.clone()));
    let del_amigo = ana.hasta("el número de Beto", |e| {
        Some(e.amigos[0].numero.clone()).filter(|n| !n.is_empty())
    });
    assert_eq!(del_amigo, numero_de(beto.id()));
    // Se llama igual que un amigo, pero no es él.
    let del_otro = ana.hasta("el número de quien pide amistad", |e| {
        let s = e.solicitudes.first()?;
        Some(s.numero.clone()).filter(|n| !n.is_empty())
    });
    assert_eq!(del_otro, numero_de(otro.id()));
    assert_ne!(del_otro, del_amigo);

    sala_de(&[ana, otro]);
    otro.espera("el número del anfitrión", |e| {
        e.sala.as_ref().unwrap().gente[0].numero == numero_de(ana.id())
    });
    assert_eq!(ana.miembro(otro.id()).unwrap().numero, del_otro);

    // Al volver a abrir ya se saben, sin calcular nada.
    let carpeta = ana.carpeta.clone();
    ana.apagar();
    let ana = Nodo::en(carpeta.clone(), |_| {});
    let e = ana.estado();
    assert_eq!(
        (&e.amigos[0].numero, &e.solicitudes[0].numero),
        (&del_amigo, &del_otro)
    );
    ana.apagar();

    // Lo guardado va con su llave: el de otra persona no se le cree a esta, y lo que no es un número se calcula otra vez.
    let guardado = serde_json::json!({"version": 1, "datos": {
        beto.id().to_string(): "4242424242424243",
        Id([9; 32]).to_string(): del_amigo,
    }});
    std::fs::write(carpeta.ruta().join("numeros.json"), guardado.to_string()).unwrap();
    let ana = Nodo::en(carpeta, |_| {});
    assert_eq!(ana.estado().amigos[0].numero, "");
    ana.espera("calcularlo otra vez", |e| e.amigos[0].numero == del_amigo);
}

#[test]
fn los_desconocidos_no_ponen_a_trabajar_a_la_pc() {
    let descansa = || {
        let ana = Nodo::nuevo("Ana");
        let extranos = ["X", "Y", "Z"].map(Nodo::nuevo);
        for x in &extranos {
            x.bien(Orden::AbrirEnlace(ana.estado().yo.enlace.clone()));
        }
        ana.espera("las solicitudes", |e| e.solicitudes.len() == 3);
        let hasta = |n| {
            ana.espera("otro número", |e| {
                let con = e.solicitudes.iter().filter(|s| !s.numero.is_empty());
                con.count() >= n
            });
            Instant::now()
        };
        let uno = hasta(1);
        hasta(3) - uno > Duration::from_millis(400)
    };
    // Ninguna computadora hace la cuenta en menos de 40 ms, y se descansa nueve veces lo que tardó. En una máquina ocupada los números se notan
    // tarde y el descanso parece más corto: con verlo entero una vez basta.
    assert!((0..3).any(|_| descansa()));
}

#[test]
fn restos_de_un_corte() {
    let con_restos = |nombre: &str| {
        let pc = Pc::default();
        pc.con_restos();
        Nodo::en_pc(pc, Arc::new(Carpeta::nueva(nombre)), |_| {})
    };
    let ana = con_restos("Ana");
    ana.espera("notarlos", |e| e.restos);
    ana.pc.al_quitar(Fallo::PermisoNegado);
    let no = ana.pedir(Orden::LimpiarRestos).unwrap_err();
    assert_eq!(no.codigo, Codigo::RestosSeQuedan);
    assert!(ana.estado().restos, "dijo que no: ahí siguen");
    ana.pc.al_quitar(Fallo::Sistema("algo".into()));
    let mal = ana.pedir(Orden::LimpiarRestos).unwrap_err();
    assert_eq!(mal.codigo, Codigo::Interno);
    assert!(ana.estado().restos);

    // Dos toques seguidos no preguntan dos veces, y una burbuja que se abra mientras tanto espera su turno.
    let (uno, dos) = (
        ana.mandar(Orden::LimpiarRestos),
        ana.mandar(Orden::LimpiarRestos),
    );
    ana.bien(Orden::AbrirSala);
    assert!(dos.recv_timeout(PACIENCIA).unwrap().is_err());
    assert!(uno.recv_timeout(PACIENCIA).unwrap().is_ok());
    assert!(!ana.estado().restos && ana.pc.quitados() == 3);
    ana.espera("abierta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::Abierta
    });

    // Abrir una burbuja también los quita; con una abierta no se pide nada.
    let beto = con_restos("Beto");
    beto.espera("notarlos", |e| e.restos);
    beto.pc.permiso_tarda(Duration::from_millis(300));
    beto.bien(Orden::AbrirSala);
    assert_eq!(
        beto.pedir(Orden::LimpiarRestos).unwrap_err().codigo,
        Codigo::Interno
    );
    beto.espera("limpio", |e| {
        !e.restos && e.sala.as_ref().unwrap().fase == Fase::Abierta
    });
    beto.bien(Orden::Salir);
    beto.bien(Orden::LimpiarRestos);
    assert_eq!(
        beto.pc.quitados(),
        0,
        "sin restos no se molesta a la persona"
    );
}

#[test]
fn un_numero_estorbado_se_dice() {
    let ana = Nodo::nuevo("Ana");
    ana.pisados.lock().unwrap().insert(DE_NADIE.into());
    let paso = |que| {
        ana.espera("ese paso", |e| {
            e.enviadas.len() == 1 && e.enviadas[0].paso == que
        });
    };
    ana.bien(Orden::AbrirEnlace(DE_NADIE.into()));
    paso(PasoEnviada::Estorbada);
    // Se deja de estorbar: al pedirlo otra vez se busca otra vez.
    ana.pisados.lock().unwrap().clear();
    ana.bien(Orden::AbrirEnlace(DE_NADIE.into()));
    paso(PasoEnviada::NoEncontrada);
    ana.bien(Orden::CancelarEnviada(DE_NADIE.into()));
    assert!(ana.estado().enviadas.is_empty());
}

#[test]
fn los_argumentos_ajenos_se_ensenan_antes() {
    let ana = Nodo::nuevo("Ana");
    let agregar = |linea: Option<&str>| {
        ana.pedir(Orden::AgregarJuego {
            programa: "C:/y/raro.lnk".into(),
            nombre: None,
            linea: linea.map(Into::into),
        })
        .unwrap()
    };
    let trae = |linea: &str| Respuesta::Argumentos {
        linea: linea.into(),
    };
    let poner = |a: &str| *ana.juegos.0.ajenos.lock().unwrap() = a.into();
    poner(" -connect malo.example ");
    assert_eq!(agregar(None), trae("-connect malo.example"));
    assert_eq!(agregar(Some("")), trae("-connect malo.example"));
    assert!(ana.estado().juegos.is_empty(), "no se guardó nada");
    // El archivo cambió mientras la persona leía: hay que enseñar lo nuevo.
    poner("-exec otra");
    assert_eq!(agregar(Some("-connect malo.example")), trae("-exec otra"));
    assert!(ana.estado().juegos.is_empty());
    let quedo = agregar(Some("-exec otra"));
    assert_eq!(ana.estado().juegos.len(), 1);
    let agregado = Respuesta::Agregado(ana.estado().juegos[0].id.clone());
    assert_eq!(quedo, agregado);

    poner("  ");
    ana.bien(Orden::OlvidarJuego(ana.estado().juegos[0].id.clone()));
    assert_eq!(agregar(None), agregado, "sin argumentos no se pregunta");
}

#[test]
fn se_instala_la_capsula_que_se_miro() {
    let ana = Nodo::nuevo("Ana");
    let carpeta = ana.carpeta.ruta().join("hello");
    let ficha = std::fs::read_to_string(Path::new(SALUDO).join("capsule.toml")).unwrap();
    let guion = std::fs::read(Path::new(SALUDO).join("server.js")).unwrap();
    let escribir = |ficha: &str| {
        std::fs::create_dir_all(&carpeta).unwrap();
        std::fs::write(carpeta.join("capsule.toml"), ficha).unwrap();
        std::fs::write(carpeta.join("server.js"), &guion).unwrap();
    };
    let instalada = || {
        let e = ana.estado();
        let c = e.capsulas.iter().find(|c| c.id == "hello");
        c.map(|c| c.version.clone())
    };
    let mirar = || {
        let Ok(Respuesta::Capsula {
            capsula,
            ya_la_tengo,
            ..
        }) = ana.pedir(Orden::MirarCapsula(carpeta.clone()))
        else {
            panic!("no se dejó mirar")
        };
        (capsula.version, ya_la_tengo)
    };
    let instalar = || ana.pedir(Orden::InstalarCapsula(carpeta.clone()));

    escribir(&ficha);
    assert_eq!(instalar().unwrap_err().codigo, Codigo::Interno);
    assert_eq!(instalada(), None, "sin mirarla no se instala");
    let (vista, ya_la_tengo) = mirar();
    assert!(!ya_la_tengo);
    let version = vista.clone();
    escribir(&ficha.replace(&format!("\"{version}\""), "\"9.9.9\""));
    instalar().unwrap();
    assert_eq!(instalada(), Some(vista), "la que vio, no la nueva");

    assert_eq!(mirar(), ("9.9.9".into(), false), "la misma, cambiada");
    std::fs::remove_dir_all(&carpeta).unwrap();
    // Mirar algo que no sirve no cambia lo que está en la pantalla.
    assert!(ana.pedir(Orden::MirarCapsula("C:/no/esta".into())).is_err());
    instalar().unwrap();
    assert_eq!(instalada().as_deref(), Some("9.9.9"));
    escribir(&ficha.replace(&format!("\"{version}\""), "\"9.9.9\""));
    assert_eq!(mirar(), ("9.9.9".into(), true), "archivo por archivo");
    // Con la misma versión y el mismo nombre, pero con otro guion, no es la que tengo.
    std::fs::write(carpeta.join("server.js"), "// otro").unwrap();
    assert_eq!(mirar(), ("9.9.9".into(), false));

    // Con otra a la vista, la primera ya no.
    let otra = ana.carpeta.ruta().join("otra");
    std::fs::create_dir_all(&otra).unwrap();
    std::fs::write(
        otra.join("capsule.toml"),
        ficha.replace("\"hello\"", "\"otra\""),
    )
    .unwrap();
    std::fs::write(otra.join("server.js"), &guion).unwrap();
    assert!(ana.pedir(Orden::MirarCapsula(otra)).is_ok());
    assert!(instalar().is_err());
}

/// Un programa de trabajo solo se abre por ser el juego de la sala: cuando se cierra, vuelve a quedar cerrado.
#[test]
fn las_marcas_mueren_con_el_juego() {
    const PUERTO: u16 = 40123;
    let ana = Nodo::nuevo("Ana");
    ana.juegos.poner("Raro", "node.exe", None);
    ana.pc.escucha("node.exe", PUERTO, false);
    ana.bien(Orden::BuscarJuegos);
    ana.bien(Orden::AbrirSala);
    let puerta = |que, abierta, motivo| {
        ana.espera(que, |e| {
            let v = &e.sala.as_ref().unwrap().escudo.puertas;
            v.iter()
                .any(|p| p.puerto == PUERTO && (p.abierta, p.motivo) == (abierta, motivo))
        });
    };
    puerta("de trabajo", false, Motivo::Trabajo);
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    ana.bien(Orden::Jugar);
    puerta("el juego", true, Motivo::Sala);
    ana.espera("verlo abierto", |e| {
        e.sala.as_ref().unwrap().juego.as_ref().unwrap().abierto
    });
    ana.juegos.cerrar();
    puerta("cerrado al terminar", false, Motivo::Trabajo);
    ana.bien(Orden::Jugar);
    puerta("otra vez el juego", true, Motivo::Sala);
    ana.juegos.cerrar();
    puerta("y otra vez cerrado", false, Motivo::Trabajo);

    // Se muere antes de que nadie lo vea.
    *ana.juegos.0.se_muere.lock().unwrap() = true;
    ana.bien(Orden::Jugar);
    puerta("mientras arranca", true, Motivo::Sala);
    puerta("ya no arrancó", false, Motivo::Trabajo);
}

/// La ventana para elegir el archivo ofrece los mismos que toma Dolphin.
#[test]
fn se_ofrecen_los_archivos_que_abre_el_emulador() {
    let suyas = Emulador::Dolphin.extensiones();
    assert_eq!(suyas, piloto::dolphin::EXTENSIONES);
}
