//! Cada orden, buena y mala.
mod ayudas;

use ayudas::{amigo, codigo, coherente, escena, fase, hacer, ms, pedir};
use comun::{
    Id,
    api::{
        Camino, Codigo, EstadoServidor, Fase, Foto, Idioma, Motor, Orden, PasoEnviada, Presencia,
        Respuesta, Suceso,
    },
    enlace::de_burbuja,
};
use mentira::Mentira;
use std::{fs, net::Ipv4Addr, path::PathBuf, sync::mpsc::TryRecvError};

#[test]
fn abrir_la_burbuja_pasa_por_sus_fases() {
    let m = escena("casa");
    hacer(&m, Orden::AbrirSala);
    assert_eq!(fase(&m), Some(Fase::Preparando));
    m.avanzar(ms(699));
    assert_eq!(fase(&m), Some(Fase::Preparando));
    m.avanzar(ms(1));
    assert_eq!(fase(&m), Some(Fase::Permiso));
    m.avanzar(ms(1_200));
    assert_eq!(fase(&m), Some(Fase::Abierta));
    let s = m.estado().sala.clone().unwrap();
    assert!(s.soy_anfitrion && s.mi_ip.is_some() && s.enlace.is_some() && s.gente.is_empty());
    let antes = s.enlace;
    hacer(&m, Orden::RenovarEnlace);
    assert_ne!(m.estado().sala.as_ref().unwrap().enlace, antes);
}

#[test]
fn quien_habla_muy_seguido_espera_un_momento() {
    let m = escena("sala");
    let dice = |m: &Mentira| pedir(m, Orden::Decir("hola".into()));
    for _ in 0..5 {
        assert!(dice(&m).is_ok());
    }
    assert_eq!(dice(&m).map_err(|p| p.codigo), Err(Codigo::EsperaUnPoco));
    assert_eq!(m.sucesos().len(), 5);
    m.avanzar(ms(5_000));
    assert!(dice(&m).is_ok());
}

#[test]
fn invitar_trae_a_la_persona_paso_a_paso() {
    let m = escena("sala-sola");
    let marisol = amigo(&m, "Marisol");
    hacer(&m, Orden::Invitar(marisol));
    hacer(&m, Orden::Invitar(marisol));
    assert_eq!(m.estado().sala.as_ref().unwrap().invitados, [marisol]);
    m.avanzar(ms(3_500));
    let g = m.estado().sala.as_ref().unwrap().gente[0].clone();
    assert_eq!(
        (g.camino, g.ms, g.con_tarjeta),
        (Camino::Buscando, None, false)
    );
    assert_eq!(m.sucesos(), [Suceso::Entro(marisol)]);
    m.avanzar(ms(900));
    let e = m.estado();
    let s = e.sala.as_ref().unwrap();
    assert!(s.invitados.is_empty() && s.gente.len() == 1);
    assert!(
        s.gente[0].camino == Camino::Directo && s.gente[0].ms.is_some() && s.gente[0].con_tarjeta
    );
    assert!(matches!(e.amigos[0].presencia, Presencia::Jugando { .. }));
    // Sacarla la devuelve a la casa; si vuelve, con la misma dirección.
    let ip = s.gente[0].ip;
    hacer(&m, Orden::Sacar(marisol));
    assert_eq!(m.estado().amigos[0].presencia, Presencia::Despierto);
    hacer(&m, Orden::Invitar(amigo(&m, "Diego")));
    hacer(&m, Orden::Invitar(marisol));
    m.avanzar(ms(5_000));
    let s = m.estado().sala.clone().unwrap();
    assert_eq!(s.gente.iter().find(|g| g.id == marisol).unwrap().ip, ip);
    coherente(&m.estado());
}

#[test]
fn tocar_y_dejar_pasar() {
    let m = escena("tocan");
    let ines = amigo(&m, "Inés");
    hacer(
        &m,
        Orden::ContestarToque {
            de: ines,
            pasa: true,
        },
    );
    assert!(m.estado().sala.as_ref().unwrap().tocando.is_empty());
    m.avanzar(ms(2_000));
    assert!(
        m.estado()
            .sala
            .as_ref()
            .unwrap()
            .gente
            .iter()
            .any(|g| g.id == ines && g.con_tarjeta)
    );
    assert_eq!(
        codigo(
            &m,
            Orden::ContestarToque {
                de: ines,
                pasa: true
            }
        ),
        Codigo::Interno
    );
}

#[test]
fn entrar_como_invitado_hasta_jugar() {
    let m = escena("casa");
    let valentina = amigo(&m, "Valentina");
    hacer(&m, Orden::Entrar(valentina));
    assert_eq!(fase(&m), Some(Fase::Tocando));
    m.avanzar(ms(2_500));
    assert_eq!(fase(&m), Some(Fase::Entrando));
    m.avanzar(ms(1_300));
    let s = m.estado().sala.clone().unwrap();
    assert!(!s.soy_anfitrion && s.enlace.is_none() && s.fase == Fase::Abierta);
    assert_eq!(
        s.gente.iter().find(|g| g.anfitrion).unwrap().ip,
        Ipv4Addr::new(192, 168, 77, 1)
    );
    assert_eq!(codigo(&m, Orden::Sacar(valentina)), Codigo::Interno);
    assert_eq!(
        codigo(&m, Orden::Invitar(amigo(&m, "Diego"))),
        Codigo::Interno
    );
    m.avanzar(ms(3_000));
    assert_eq!(
        m.estado()
            .sala
            .as_ref()
            .unwrap()
            .juego
            .as_ref()
            .unwrap()
            .nombre,
        "Isla de Cubos"
    );
    hacer(&m, Orden::Listo(true));
    m.sucesos();
    m.avanzar(ms(2_000));
    assert!(
        m.estado()
            .sala
            .as_ref()
            .unwrap()
            .juego
            .as_ref()
            .unwrap()
            .en_marcha
    );
    assert!(m.sucesos().contains(&Suceso::AJugar));
    hacer(&m, Orden::Jugar);
    let mio = |m: &Mentira| m.estado().sala.clone().unwrap().juego.unwrap();
    assert!(mio(&m).abriendo && !mio(&m).abierto);
    // Tocar otra vez mientras abre no lo lanza dos veces.
    m.avanzar(ms(1_000));
    hacer(&m, Orden::Jugar);
    m.avanzar(ms(300));
    assert!(mio(&m).abierto && !mio(&m).abriendo);
    coherente(&m.estado());
    hacer(&m, Orden::Salir);
    assert!(m.estado().sala.is_none());
    assert_eq!(m.sucesos(), [Suceso::Revento { por: None }]);
}

#[test]
fn los_enlaces_pegados_con_texto_funcionan() {
    let m = escena("casa");
    let valentina = amigo(&m, "Valentina");
    hacer(
        &m,
        Orden::AbrirEnlace(format!(
            "entra: {} ahora",
            de_burbuja(
                &valentina,
                &[7; 16],
                "Valentina",
                &Default::default(),
                Idioma::En
            )
        )),
    );
    // Con el enlace de una sala no hace falta tocar.
    assert_eq!(fase(&m), Some(Fase::Entrando));

    let m = escena("casa");
    let extrano = Id([200; 32]);
    hacer(
        &m,
        Orden::AbrirEnlace(format!("agrégame\nhttps://burbujalan.com/a#{extrano}.Sol")),
    );
    assert_eq!(m.estado().enviadas[0].clave, extrano.corta());
    hacer(&m, Orden::PonerNombre("José Luis".into()));
    assert!(
        m.estado().yo.enlace.ends_with(".Jos%C3%A9%20Luis.tortuga"),
        "{}",
        m.estado().yo.enlace
    );
}

#[test]
fn elegir_juego_pone_su_capsula_y_sacar_cambia_el_enlace() {
    let m = escena("sala");
    hacer(&m, Orden::ElegirJuego("carrera-lunar".into()));
    assert_eq!(
        m.estado()
            .sala
            .as_ref()
            .unwrap()
            .capsula
            .as_ref()
            .unwrap()
            .id,
        "carrera-lunar"
    );
    hacer(&m, Orden::ElegirJuego("fortaleza-polar".into()));
    assert!(m.estado().sala.as_ref().unwrap().capsula.is_none());
    let antes = m.estado().sala.as_ref().unwrap().enlace.clone();
    hacer(&m, Orden::Sacar(amigo(&m, "Diego")));
    assert_ne!(m.estado().sala.as_ref().unwrap().enlace, antes);
    assert_eq!(m.estado().sala.as_ref().unwrap().gente.len(), 2);
}

#[test]
fn salir_cancela_lo_que_estaba_en_camino() {
    let m = escena("casa");
    hacer(&m, Orden::AbrirSala);
    hacer(&m, Orden::Invitar(amigo(&m, "Diego")));
    m.avanzar(ms(500));
    hacer(&m, Orden::Salir);
    m.avanzar(ms(20_000));
    assert!(m.estado().sala.is_none());
    assert!(!m.sucesos().iter().any(|s| matches!(s, Suceso::Entro(_))));
    hacer(&m, Orden::Salir);
}

#[test]
fn agregar_a_alguien_por_su_numero() {
    let m = escena("casa");
    hacer(&m, Orden::AbrirEnlace("1000 0000 0000 0008".into()));
    hacer(&m, Orden::AbrirEnlace("1000-0000-0000-0008".into()));
    let paso = |m: &Mentira| {
        m.estado()
            .enviadas
            .iter()
            .map(|e| e.paso)
            .collect::<Vec<_>>()
    };
    assert_eq!(paso(&m), [PasoEnviada::Buscando]);
    m.avanzar(ms(1_200));
    assert_eq!(paso(&m), [PasoEnviada::Esperando]);
    m.avanzar(ms(1_400));
    assert_eq!(paso(&m), [PasoEnviada::Entregada]);
    m.avanzar(ms(3_400));
    assert!(m.estado().enviadas.is_empty());
    assert_eq!(m.estado().amigos.len(), 6);
    assert!(matches!(m.sucesos()[..], [Suceso::AmigoNuevo(_)]));

    // Pedir otra vez uno que sigue pendiente lo vuelve el más nuevo.
    let m = escena("casa");
    let claves = ["1000000000000008", "0000000000000000"];
    for c in [claves[0], claves[1], claves[0]] {
        hacer(&m, Orden::AbrirEnlace(c.into()));
    }
    let e = m.estado();
    let orden: Vec<_> = e.enviadas.iter().map(|e| e.clave.as_str()).collect();
    assert_eq!(orden, [claves[1], claves[0]]);

    // Uno que nadie usa, y uno que se cancela antes de que conteste.
    let m = escena("casa");
    hacer(&m, Orden::AbrirEnlace("0000000000000018".into()));
    hacer(&m, Orden::AbrirEnlace("1000000000000008".into()));
    hacer(&m, Orden::CancelarEnviada("1000000000000008".into()));
    m.avanzar(ms(10_000));
    assert_eq!(paso(&m), [PasoEnviada::NoEncontrada]);
    assert_eq!(m.estado().amigos.len(), 5);
}

#[test]
fn lo_mal_escrito_se_rechaza_sin_cambiar_nada() {
    let m = escena("casa");
    let antes = m.estado();
    let casos = [
        (
            Orden::PonerNombre("  \u{202e}\n ".into()),
            Codigo::NombreVacio,
        ),
        (Orden::AbrirEnlace(String::new()), Codigo::EnlaceNoSirve),
        (Orden::AbrirEnlace("123".into()), Codigo::NumeroMalEscrito),
        (
            Orden::AbrirEnlace("1000000000000009".into()),
            Codigo::NumeroMalEscrito,
        ),
        (
            Orden::AbrirEnlace("9".repeat(100_000)),
            Codigo::NumeroMalEscrito,
        ),
        (Orden::AbrirEnlace(antes.yo.numero.clone()), Codigo::EresTu),
        (Orden::AbrirEnlace(antes.yo.enlace.clone()), Codigo::EresTu),
        (
            Orden::AbrirEnlace(format!("burbuja://a/{}", antes.amigos[0].id)),
            Codigo::YaSonAmigos,
        ),
        (
            Orden::AbrirEnlace("burbuja://a/ñññ".into()),
            Codigo::EnlaceNoSirve,
        ),
        (
            Orden::AbrirEnlace("burbuja://u/".into()),
            Codigo::EnlaceNoSirve,
        ),
        (
            Orden::AbrirEnlace(de_burbuja(
                &antes.amigos[0].id,
                &[7; 16],
                "",
                &Default::default(),
                Idioma::Es,
            )),
            Codigo::SalaCerrada,
        ),
        (
            Orden::AbrirEnlace("https://ejemplo.invalid".into()),
            Codigo::EnlaceNoSirve,
        ),
        (Orden::Entrar(amigo(&m, "Bruno")), Codigo::AmigoDormido),
        (Orden::Entrar(amigo(&m, "Diego")), Codigo::SalaCerrada),
        (Orden::Entrar(Id([9; 32])), Codigo::Interno),
        (Orden::Invitar(amigo(&m, "Inés")), Codigo::AmigoDormido),
        (Orden::QuitarAmigo(Id([9; 32])), Codigo::Interno),
        (
            Orden::ContestarSolicitud {
                de: Id([9; 32]),
                acepta: true,
            },
            Codigo::Interno,
        ),
        (Orden::Decir("hola".into()), Codigo::SalaCerrada),
        (Orden::Listo(true), Codigo::SalaCerrada),
        (Orden::Jugar, Codigo::SalaCerrada),
        (Orden::ProbarRed, Codigo::SalaCerrada),
        (
            Orden::ElegirJuego("carrera-lunar".into()),
            Codigo::SalaCerrada,
        ),
        (Orden::ElegirJuego("no-existe".into()), Codigo::JuegoNoEsta),
        (
            Orden::PonerFoto("no-existe.png".into()),
            Codigo::FotoNoSirve,
        ),
        (Orden::PonerFoto("Cargo.toml".into()), Codigo::FotoNoSirve),
        (
            Orden::AgregarJuego {
                programa: "no-existe.exe".into(),
                nombre: None,
                linea: None,
            },
            Codigo::JuegoNoEsta,
        ),
        (
            Orden::MirarCapsula("Cargo.toml".into()),
            Codigo::CapsulaNoSirve,
        ),
    ];
    for (orden, esperado) in casos {
        assert_eq!(codigo(&m, orden.clone()), esperado, "{orden:?}");
    }
    assert_eq!(
        pedir(&m, Orden::Entrar(amigo(&m, "Bruno")))
            .unwrap_err()
            .dato
            .as_deref(),
        Some("Bruno")
    );
    assert_eq!(*m.estado(), *antes);
    let mut ajustes = antes.ajustes.clone();
    for mal in ["", "http://ejemplo.invalid", "https://"] {
        ajustes.puente = Some(mal.into());
        assert_eq!(
            codigo(&m, Orden::Ajustar(ajustes.clone())),
            Codigo::PuenteNoSirve,
            "{mal}"
        );
    }
}

#[test]
fn nombre_limpio_y_recortado() {
    let m = escena("nacer");
    hacer(
        &m,
        Orden::PonerNombre(format!("  Ana\u{200f}\tMaría{} ", "a".repeat(100))),
    );
    let yo = m.estado().yo.clone();
    assert!(
        yo.nacido && yo.nombre.starts_with("AnaMaría") && yo.nombre.chars().count() == 24,
        "{:?}",
        yo.nombre
    );
    m.avanzar(ms(1_200));
    assert_eq!(m.estado().red, comun::api::Conexion::Lista);
}

#[test]
fn probar_la_red_y_buscar_juegos_tardan() {
    let m = escena("sala");
    let (oir, buscar) = (m.mandar(Orden::ProbarRed), m.mandar(Orden::BuscarJuegos));
    assert_eq!(oir.try_recv(), Err(TryRecvError::Empty));
    m.avanzar(ms(2_000));
    assert!(matches!(oir.try_recv(), Ok(Ok(Respuesta::Oyeron(v))) if v.len() == 3));
    assert_eq!(buscar.try_recv(), Ok(Ok(Respuesta::Hecho)));
    assert!(
        m.estado()
            .juegos
            .iter()
            .any(|j| j.nombre == "Torneo de Canicas")
    );

    // Si la sala se cierra antes, también contesta.
    let oir = m.mandar(Orden::ProbarRed);
    hacer(&m, Orden::Salir);
    m.avanzar(ms(2_000));
    assert_eq!(
        oir.try_recv().unwrap().unwrap_err().codigo,
        Codigo::SalaCerrada
    );
    // Y al apagar, quien esperaba se entera de que no habrá respuesta.
    let buscar = m.mandar(Orden::BuscarJuegos);
    m.apagar();
    assert_eq!(buscar.try_recv(), Err(TryRecvError::Disconnected));
}

fn archivo(nombre: &str) -> PathBuf {
    let ruta = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(nombre);
    fs::write(&ruta, b"ejemplo").unwrap();
    ruta
}

#[test]
fn foto_juego_y_capsula_desde_archivos() {
    let m = escena("sala-sola");
    let foto = archivo("foto.PNG");
    hacer(&m, Orden::PonerFoto(foto.clone()));
    let mia = m.estado().yo.foto.clone();
    assert!(matches!(mia, Foto::Imagen(_)));
    assert_eq!(m.imagen(&mia), Some(foto));
    assert_eq!(m.imagen(&Foto::default()), None);
    assert_eq!(m.imagen(&Foto::Imagen([0; 32])), None);

    let agregar = Orden::AgregarJuego {
        programa: archivo("Mi Juego 2.exe"),
        nombre: None,
        linea: None,
    };
    let suyo = Respuesta::Agregado("mi-juego-2".into());
    assert_eq!(pedir(&m, agregar), Ok(suyo));
    assert!(
        m.estado()
            .juegos
            .iter()
            .any(|j| j.id == "mi-juego-2" && j.nombre == "Mi Juego 2")
    );

    let paquete = archivo("Granja Feliz.burbuja");
    let mirar = |m: &_| match pedir(m, Orden::MirarCapsula(paquete.clone())) {
        Ok(Respuesta::Capsula {
            capsula,
            ya_la_tengo,
            ..
        }) => (capsula, ya_la_tengo),
        otra => panic!("no enseñó la cápsula: {otra:?}"),
    };
    // Solo se instala lo último que se miró.
    let sin_mirar = Orden::InstalarCapsula(paquete.clone());
    assert_eq!(codigo(&m, sin_mirar.clone()), Codigo::Interno);
    let (vista, ya_la_tengo) = mirar(&m);
    let otra = archivo("Otra Granja.burbuja");
    assert!(pedir(&m, Orden::MirarCapsula(otra)).is_ok());
    assert_eq!(codigo(&m, sin_mirar), Codigo::Interno);
    mirar(&m);
    assert!(!ya_la_tengo);
    assert_eq!(
        (vista.id.as_str(), m.estado().capsulas.len()),
        ("granja-feliz", 3)
    );
    hacer(&m, Orden::InstalarCapsula(paquete.clone()));
    assert!(mirar(&m).1);
    hacer(
        &m,
        Orden::UsarCapsula {
            id: vista.id.clone(),
            programa: None,
        },
    );
    let s = m.estado().sala.clone().unwrap();
    assert_eq!(
        s.capsula.as_ref().unwrap().servidor,
        Some(EstadoServidor::Encendiendo)
    );
    assert_eq!(s.juego.unwrap().capsula.as_deref(), Some("granja-feliz"));
    m.avanzar(ms(1_500));
    assert_eq!(
        m.estado()
            .sala
            .as_ref()
            .unwrap()
            .capsula
            .as_ref()
            .unwrap()
            .servidor,
        Some(EstadoServidor::Listo)
    );
    hacer(&m, Orden::QuitarCapsula(vista.id));
    assert!(m.estado().sala.as_ref().unwrap().capsula.is_none() && m.estado().capsulas.len() == 3);

    assert_eq!(
        codigo(&m, Orden::QuitarCapsula("carrera-lunar".into())),
        Codigo::Interno
    );
    assert_eq!(
        codigo(
            &m,
            Orden::UsarCapsula {
                id: "fortaleza-polar".into(),
                programa: None
            }
        ),
        Codigo::CapsulaNoSirve
    );
    let programa = archivo("servidor.exe");
    let mirar = Orden::MirarPrograma {
        id: "fortaleza-polar".into(),
        programa: programa.clone(),
    };
    let Ok(Respuesta::Programa { orden }) = pedir(&m, mirar) else {
        panic!("no enseñó la orden")
    };
    assert!(orden.ends_with("servidor.exe\" --host 192.168.77.1 --port 27900"));
    // El sí queda recordado: la segunda vez ya no hace falta elegirlo.
    for programa in [Some(programa), None] {
        hacer(
            &m,
            Orden::UsarCapsula {
                id: "fortaleza-polar".into(),
                programa,
            },
        );
    }
    hacer(
        &m,
        Orden::UsarCapsula {
            id: "carrera-lunar".into(),
            programa: None,
        },
    );
    let puesta = m.estado().sala.as_ref().unwrap().capsula.clone().unwrap();
    assert!(
        puesta.servidor.is_none()
            && !puesta.pasos.is_empty()
            && puesta.pasos[0].texto.starts_with("Abre")
    );
}

/// El que puso una cápsula se va con ella; el que eligió la persona, no.
#[test]
fn quitar_la_capsula_se_lleva_el_juego_que_puso() {
    let m = escena("sala");
    let nombre = || {
        let sala = m.estado().sala.clone().unwrap();
        sala.juego.map(|j| j.nombre)
    };
    let usar = || {
        let orden = Orden::UsarCapsula {
            id: "carrera-lunar".into(),
            programa: None,
        };
        hacer(&m, orden);
        assert_eq!(nombre().as_deref(), Some("Carrera Lunar"));
        hacer(&m, Orden::SoltarCapsula);
    };
    usar();
    assert_eq!(nombre(), None);
    hacer(&m, Orden::ElegirJuego("carrera-lunar".into()));
    usar();
    assert_eq!(nombre().as_deref(), Some("Carrera Lunar"));
    // La cápsula de otro juego trae el suyo, aunque la persona haya elegido uno.
    hacer(&m, Orden::ElegirJuego("isla-de-cubos".into()));
    usar();
    assert_eq!(nombre(), None);
}
