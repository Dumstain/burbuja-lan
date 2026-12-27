//! Lo que solo falla si dos cosas pasan casi juntas: cambiar de opinión, de ajustes o de cápsula mientras algo sigue en marcha.
use super::{
    intruso::{Intruso, lee, manda},
    *,
};
use crate::mensajes::MsjPuerta;
use comun::api::{Ajustes, Codigo, Conexion, EstadoServidor, PasoEnviada};

fn listo(e: &Estado) -> bool {
    e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
}

#[test]
fn no_se_pide_permiso_para_una_burbuja_que_ya_no_esta() {
    let ana = Nodo::nuevo("Ana");
    ana.pc.permiso_tarda(Duration::from_millis(900));
    for _ in 0..3 {
        ana.bien(Orden::AbrirSala);
        thread::sleep(Duration::from_millis(100));
        ana.bien(Orden::Salir);
    }
    ana.bien(Orden::AbrirSala);
    ana.espera("la última", listo);
    assert_eq!(ana.pc.pedidas().len(), 2, "la primera y la última");
}

#[test]
fn quien_llega_antes_que_el_cable_sabe_que_lo_oyeron() {
    let ana = Nodo::con("Ana", |o| o.cable_tarda = Duration::from_millis(1500));
    let x = Intruso::nuevo();
    let h = x.hacerse_amigo(&ana);
    let toca = || {
        ana.bien(Orden::AbrirSala);
        ana.bien(Orden::Invitar(x.id()));
        let quiero = MsjPuerta::QuieroEntrar {
            pase: None,
            vuelvo: None,
        };
        manda(&h, &quiero);
        lee(&h, |m| match m {
            MsjPuerta::Espera => Some(true),
            MsjPuerta::Pasa(_) => Some(false),
            _ => None,
        })
    };
    assert!(toca(), "primero que espere");
    lee(&h, |m| matches!(m, MsjPuerta::Pasa(_)).then_some(()));
    ana.bien(Orden::Salir);
    // Si la sala termina antes de que haya cable, también se entera.
    assert!(toca());
    ana.bien(Orden::Salir);
    lee(&h, |m| matches!(m, MsjPuerta::NoPasa(_)).then_some(()));
}

#[test]
fn un_solo_cable_por_sala() {
    let ana = Nodo::con("Ana", |o| o.cable_tarda = Duration::from_millis(600));
    ana.pc.fallara(adaptador::Fallo::PermisoNegado);
    ana.bien(Orden::AbrirSala);
    ana.espera("que dijo que no", |e| e.problema.is_some());
    thread::sleep(Duration::from_millis(300));
    // Con la tarjeta puesta se vuelve a pedir cable, y el primero todavía no está.
    ana.bien(Orden::ReintentarTarjeta);
    ana.espera("tener cable", |_| !ana.puertos_del_cable().is_empty());
    let puertos = ana.puertos_del_cable();
    thread::sleep(Duration::from_millis(900));
    assert_eq!(ana.puertos_del_cable(), puertos);
}

#[test]
fn ocultar_la_ip_vale_desde_la_siguiente() {
    let ana = Nodo::nuevo("Ana");
    let oculta = |ocultar_ip| {
        ana.bien(Orden::Ajustar(Ajustes {
            ocultar_ip,
            ..ana.estado().ajustes.clone()
        }))
    };
    abrir(&ana);
    let puertos = ana.puertos_del_cable();
    assert!(!puertos.is_empty());
    oculta(true);
    assert_eq!(ana.puertos_del_cable(), puertos, "la de ahora sigue igual");
    ana.bien(Orden::Salir);
    abrir(&ana);
    assert!(ana.puertos_del_cable().is_empty(), "solo por el puente");
    oculta(false);
    assert!(ana.puertos_del_cable().is_empty(), "y así sigue");
}

/// Beto se va mientras Ana cambia de puente: nadie más va a avisar de que ya no está.
#[test]
fn al_cambiar_de_puente_se_nota_quien_ya_no_contesta() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    amigos(&ana, &beto);
    beto.motor.matar();
    ana.bien(Orden::Ajustar(Ajustes {
        puente: Some("https://puente.ejemplo.org".into()),
        ..Ajustes::default()
    }));
    ana.espera("dormido", |_| {
        ana.presencia(beto.id()) == Some(Presencia::Dormido)
    });
}

#[test]
fn la_misma_capsula_no_reinicia_su_servidor() {
    let _turno = TURNO_DE_SALUDO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let ana = Nodo::nuevo("Ana");
    ana.instalar(SALUDO.as_ref());
    ana.bien(Orden::AbrirSala);
    ana.espera("abierta", listo);
    let usar = || {
        ana.bien(Orden::UsarCapsula {
            id: "saludo".into(),
            programa: None,
        });
    };
    let servidor = |e: &Estado| e.sala.as_ref()?.capsula.as_ref()?.servidor;
    let encendido = || {
        ana.espera("encendido", |e| {
            assert_ne!(servidor(e), Some(EstadoServidor::Cayo), "{:?}", e.problema);
            servidor(e) == Some(EstadoServidor::Listo)
        });
    };
    usar();
    encendido();
    for _ in 0..5 {
        usar();
        assert_eq!(servidor(&ana.estado()), Some(EstadoServidor::Listo));
    }
    // Quitarla y ponerla sin respirar: el nuevo espera a que el anterior suelte sus puertos.
    for _ in 0..4 {
        ana.bien(Orden::SoltarCapsula);
        usar();
    }
    encendido();
    thread::sleep(Duration::from_millis(500));
    encendido();
    ana.bien(Orden::Salir);
}

#[test]
fn elegir_el_mismo_juego_no_quita_los_listos() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.juegos.poner("Otro", "otro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    sala_de(&[&ana, &beto]);
    let elegir = |cual: &str| ana.bien(Orden::ElegirJuego(format!("falso:{cual}")));
    let esta_listo = || ana.miembro(beto.id()).unwrap().listo;
    elegir("Raro");
    beto.espera("el juego", |e| e.sala.as_ref().unwrap().juego.is_some());
    beto.bien(Orden::Listo(true));
    ana.espera("listo", |_| esta_listo());
    elegir("Raro");
    thread::sleep(Duration::from_millis(500));
    assert!(esta_listo() && beto.estado().sala.as_ref().unwrap().listo);
    elegir("Otro");
    assert!(!esta_listo(), "otro juego sí");
}

#[test]
fn si_el_juego_no_abre_se_puede_volver_a_decir_a_jugar() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    sala_de(&[&ana, &beto]);
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    let en_marcha = |n: &Nodo| {
        let e = n.estado();
        let j = e.sala.as_ref().and_then(|s| s.juego.as_ref());
        j.is_some_and(|j| j.en_marcha)
    };
    for (vez, falla) in [&ana.juegos.0.no_abre, &ana.juegos.0.se_muere]
        .into_iter()
        .enumerate()
    {
        *falla.lock().unwrap() = true;
        let _ = ana.pedir(Orden::Jugar);
        beto.espera("oír «a jugar» otra vez", |_| {
            beto.hubo(|s| *s == Suceso::AJugar) == vez + 1
        });
        for n in [&ana, &beto] {
            n.espera("que no arrancó", |_| !en_marcha(n));
        }
    }
    ana.bien(Orden::Jugar);
    beto.espera("ahora sí", |_| en_marcha(&beto));
}

fn juego_de(n: &Nodo) -> Option<comun::api::JuegoEnSala> {
    n.estado().sala.as_ref()?.juego.clone()
}

/// El juego tarda más que la paciencia: cuando por fin se ve, se vuelve a decir «a jugar».
#[test]
fn si_el_juego_abre_tarde_la_partida_se_vuelve_a_anunciar() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.juegos.poner("Otro", "otro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    sala_de(&[&ana, &beto]);
    let en_marcha = |n: &Nodo| juego_de(n).is_some_and(|j| j.en_marcha);
    let avisos = |cuantos| {
        beto.espera("oír «a jugar»", |_| {
            beto.hubo(|s| *s == Suceso::AJugar) == cuantos
        });
    };
    let se_rinde = |cual: &str| {
        ana.bien(Orden::ElegirJuego(format!("falso:{cual}")));
        *ana.juegos.0.se_muere.lock().unwrap() = true;
        ana.bien(Orden::Jugar);
        beto.espera("la partida", |_| en_marcha(&beto));
        beto.espera("que se rindió", |_| !en_marcha(&beto));
        assert!(!juego_de(&ana).unwrap().abriendo);
    };
    se_rinde("Raro");
    avisos(1);
    ana.juegos.aparece("Raro");
    beto.espera("la partida otra vez", |_| en_marcha(&beto));
    avisos(2);

    // Lo cerró: abrirlo por su cuenta ya no es aquella partida.
    let abierto = |si| ana.espera("el juego", |_| juego_de(&ana).unwrap().abierto == si);
    abierto(true);
    ana.juegos.cerrar();
    beto.espera("que terminó", |_| !en_marcha(&beto));
    abierto(false);
    ana.juegos.aparece("Raro");
    abierto(true);
    assert!(!en_marcha(&ana));
    ana.juegos.cerrar();
    abierto(false);

    // Cambió de juego: el de antes ya no cuenta.
    se_rinde("Raro");
    ana.bien(Orden::ElegirJuego("falso:Otro".into()));
    ana.juegos.aparece("Raro");
    thread::sleep(Duration::from_secs(1));
    assert!(!en_marcha(&ana) && !en_marcha(&beto));
    avisos(3);
}

#[test]
fn mientras_se_abre_no_se_lanza_otra_vez() {
    let ana = Nodo::nuevo("Ana");
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    abrir(&ana);
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    let abriendo = || juego_de(&ana).unwrap().abriendo;
    let veces = || ana.juegos.0.historia.lock().unwrap().len();
    // Windows pregunta, y la persona tarda en contestar.
    *ana.juegos.0.pregunta.lock().unwrap() = Duration::from_millis(600);
    assert!(!abriendo());
    let primero = ana.mandar(Orden::Jugar);
    ana.espera("que se abre", |_| abriendo());
    assert_eq!(veces(), 0, "todavía pregunta");
    ana.bien(Orden::Jugar);
    primero.recv_timeout(PACIENCIA).unwrap().unwrap();
    ana.espera("abierto", |_| juego_de(&ana).unwrap().abierto);
    assert!(!abriendo());
    ana.bien(Orden::Jugar);
    assert_eq!(veces(), 1);

    // Si no llega a verse, se puede volver a pedir.
    ana.juegos.cerrar();
    ana.espera("cerrado", |_| !juego_de(&ana).unwrap().abierto);
    *ana.juegos.0.se_muere.lock().unwrap() = true;
    ana.bien(Orden::Jugar);
    assert!(abriendo());
    ana.bien(Orden::Jugar);
    assert_eq!(veces(), 2);
    ana.espera("rendirse", |_| !abriendo());
    ana.bien(Orden::Jugar);
    assert_eq!(veces(), 3);
}

/// Windows pregunta, y el juego se ve antes de que la orden de abrirlo termine.
#[test]
fn el_juego_que_se_ve_antes_de_tiempo_no_se_queda_abriendo() {
    let ana = Nodo::nuevo("Ana");
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    abrir(&ana);
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    *ana.juegos.0.pregunta.lock().unwrap() = Duration::from_secs(2);
    let primero = ana.mandar(Orden::Jugar);
    ana.espera("que se abre", |_| juego_de(&ana).unwrap().abriendo);
    ana.juegos.aparece("Raro");
    ana.espera("verlo abierto", |_| juego_de(&ana).unwrap().abierto);
    assert!(primero.try_recv().is_err(), "todavía pregunta");
    primero.recv_timeout(PACIENCIA).unwrap().unwrap();
    thread::sleep(Duration::from_millis(500));
    let j = juego_de(&ana).unwrap();
    assert!(j.abierto && !j.abriendo, "{j:?}");
}

#[test]
fn decir_que_no_al_permiso_del_juego() {
    let ana = Nodo::nuevo("Ana");
    ana.juegos.poner("Raro", "raro.exe", None);
    ana.bien(Orden::BuscarJuegos);
    abrir(&ana);
    ana.bien(Orden::ElegirJuego("falso:Raro".into()));
    *ana.juegos.0.sin_permiso.lock().unwrap() = true;
    let no = ana.pedir(Orden::Jugar).unwrap_err();
    assert_eq!(no.codigo, Codigo::JuegoSinPermiso);
    assert_eq!(no.dato.as_deref(), Some("Raro"));
    let j = juego_de(&ana).unwrap();
    assert!(!j.abriendo && !j.en_marcha);
    ana.bien(Orden::Jugar);
}

#[test]
fn pedir_el_mismo_numero_no_lo_busca_varias_veces() {
    let ana = Nodo::nuevo("Ana");
    let numero = "4242424242424242";
    ana.espera("con red", |e| e.red == Conexion::Lista);
    let pedidas = [(); 8].map(|()| ana.motor.mandar(Orden::AbrirEnlace(numero.into())));
    for r in pedidas {
        r.recv_timeout(PACIENCIA).unwrap().unwrap();
    }
    // Una a la vez: si la primera acaba con la fila a medias, la que sigue sí vuelve a buscar.
    let buscados = ana.buscados.lock().unwrap().len();
    assert!((1..=2).contains(&buscados), "{buscados}");
    ana.espera("no es de nadie", |e| {
        e.enviadas[0].paso == PasoEnviada::NoEncontrada
    });
}

#[test]
fn si_el_disco_no_acepta_nada_se_dice() {
    let ana = Nodo::nuevo("Ana");
    let estorbo = ana.carpeta.ruta().join("perfil.nuevo");
    ana.espera("lo primero, guardado", |_| {
        std::fs::read_to_string(ana.carpeta.ruta().join("perfil.json"))
            .is_ok_and(|t| t.contains("Ana"))
    });
    std::fs::create_dir(&estorbo).unwrap();
    ana.bien(Orden::PonerNombre("Anita".into()));
    ana.espera("decirlo", |e| {
        e.problema
            .as_ref()
            .is_some_and(|p| p.codigo == Codigo::NoSeGuarda)
    });
    ana.bien(Orden::OlvidarProblema);
    assert!(ana.estado().problema.is_none());
    std::fs::remove_dir(&estorbo).unwrap();
    let carpeta = ana.carpeta.clone();
    ana.apagar();
    assert_eq!(Nodo::en(carpeta, |_| {}).nombre(), "Anita", "no se perdió");
}
