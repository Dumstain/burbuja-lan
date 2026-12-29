//! La partida cuando algo no va derecho: el juego ya estaba abierto, a quien aloja le falta la cápsula, su juego tarda, o se pierde quien
//! abrió la burbuja.
use super::{
    alojar::{RARO, abrio, aloja, con_raro, listos, puedo, ven},
    directo::{capsula, espera_entrada, instalar},
    intruso::{Intruso, manda_en_sala},
    *,
};
use crate::mensajes::{Alojar, MsjSala};
use comun::api::{Camino, Codigo, Entrada, EstadoServidor, Problema};

const ENTRA: &str = "[\"+entra\", \"{host_ip}\"]";

fn aparece(n: &Nodo) {
    n.juegos.0.abiertos.lock().unwrap().insert(RARO.into());
}
/// Si puede alojar, y si antes tiene que cerrar su juego.
#[track_caller]
fn espera_poder(n: &Nodo, puede: bool, cierra: bool) {
    n.espera(&format!("puede {puede}, cierra {cierra}"), |e| {
        let s = e.sala.as_ref().unwrap();
        (s.puedo_alojar, s.cierra_para_alojar) == (puede, cierra)
    });
}

/// Con algunas cápsulas se es anfitrión desde que se abre el juego: al que ya está abierto no hay cómo decírselo.
#[test]
fn con_mi_juego_ya_abierto() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    for n in todos {
        instalar(n, "1.0.0", "[\"+pantalla\"]");
    }
    listos(&todos);
    aparece(&beto);
    espera_poder(&beto, false, true);
    beto.juegos.cerrar();
    espera_poder(&beto, true, false);

    // Sin la cápsula se aloja con el que ya está abierto.
    beto.bien(Orden::QuitarCapsula("raro".into()));
    aparece(&beto);
    ana.espera("a Beto jugando", |_| {
        ana.miembro(beto.id()).unwrap().jugando
    });
    espera_poder(&beto, true, false);
    beto.bien(Orden::Alojar);
    ven(&todos, Some((&beto, true)));
    espera_poder(&beto, false, false);
    assert_eq!(abrio(&beto), 0);
}

/// Su juego se abrió sin nada de más: a los demás los llevaría a una partida que quizá todavía no crea.
#[test]
fn si_a_quien_aloja_le_falta_la_capsula_no_se_da_por_creada() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    instalar(&ana, "1.0.0", ENTRA);
    listos(&todos);
    beto.bien(Orden::Alojar);
    ana.espera("a Beto jugando", |_| {
        ana.miembro(beto.id()).unwrap().jugando
    });
    thread::sleep(Duration::from_secs(1));
    ven(&todos, Some((&beto, false)));
    espera_entrada(&beto, Entrada::FaltaCapsula);
    // La consigue a media partida.
    instalar(&beto, "1.0.0", ENTRA);
    ven(&todos, Some((&beto, true)));
    espera_entrada(&beto, Entrada::PorPasos);
}

/// En el puerto de la cápsula de Minecraft escucha quien busca mundos, no quien abre el suyo.
#[test]
fn si_se_entra_a_mano_basta_con_que_su_juego_este_abierto() {
    let nodos = ["Ana", "Beto"].map(Nodo::nuevo);
    let todos = nodos.each_ref();
    for n in todos {
        n.juegos.poner("Minecraft", "MinecraftLauncher.exe", None);
        n.bien(Orden::BuscarJuegos);
    }
    sala_de(&todos);
    let [ana, beto] = todos;
    ana.bien(Orden::ElegirJuego("falso:Minecraft".into()));
    beto.espera("poder alojar", |_| puedo(beto));
    assert_eq!(capsula(beto).unwrap().id, "minecraft-java");
    beto.bien(Orden::Alojar);
    ven(&todos, Some((beto, true)));
}

#[test]
fn un_servidor_puesto_a_media_partida_todavia_no_contesta() {
    let _turno = TURNO_DE_SALUDO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    let ficha = std::fs::read_to_string(Path::new(SALUDO).join("capsule.toml")).unwrap();
    let roto = Carpeta::nueva("roto");
    let ficha = ficha.replace("\"hello\"", "\"roto\"");
    std::fs::write(roto.ruta().join("capsule.toml"), ficha).unwrap();
    std::fs::write(roto.ruta().join("server.js"), "throw new Error('no');").unwrap();
    ana.instalar(roto.ruta());
    listos(&todos);
    ana.bien(Orden::Alojar);
    ven(&todos, Some((&ana, true)));
    ana.bien(Orden::UsarCapsula {
        id: "roto".into(),
        programa: None,
    });
    beto.espera("que se cayó", |_| {
        capsula(&beto).is_some_and(|c| c.servidor == Some(EstadoServidor::Cayo))
    });
    ven(&todos, Some((&ana, false)));
    ana.bien(Orden::SoltarCapsula);
    ven(&todos, Some((&ana, true)));
}

#[test]
fn si_su_juego_tarda_se_le_dice_que_ya_puede_alojar_otro() {
    let (ana, beto) = (con_raro("Ana"), con_raro("Beto"));
    let todos = [&ana, &beto];
    listos(&todos);
    *beto.juegos.0.se_muere.lock().unwrap() = true;
    beto.bien(Orden::Alojar);
    beto.espera("que se lo digan", |e| {
        e.problema.as_ref() == Some(&Problema::con(Codigo::JuegoTarda, "Raro"))
    });
    ven(&todos, None);
    assert_eq!(ana.estado().problema, None);
    ana.bien(Orden::Alojar);
    ven(&todos, Some((&ana, true)));
    aparece(&beto);
    beto.espera("que ya abrió", |e| e.problema.is_none());
}

/// Un programa cambiado dice que la aloja y que ya se puede entrar, y no abre nada.
#[test]
fn quien_no_abre_su_juego_no_se_queda_con_el_turno() {
    let ana = con_raro("Ana");
    let enlace = listos(&[&ana]);
    let x = Intruso::nuevo();
    let zoe = x.entrar(&ana, &enlace);
    for dice in [Alojar::Quiero, Alojar::Lista] {
        manda_en_sala(&zoe.enlace, &MsjSala::Alojo(dice));
    }
    ana.espera("que aloja Zoe", |_| aloja(&ana).is_some_and(|a| a.lista));
    ven(&[&ana], None);
    ana.bien(Orden::Alojar);
}

/// Los que juegan se siguen viendo entre ellos. La burbuja termina cuando termina esa partida.
#[test]
fn si_se_pierde_quien_abrio_la_partida_de_otro_sigue() {
    let (ana, beto, caro) = (con_raro("Ana"), con_raro("Beto"), con_raro("Caro"));
    let todos = [&ana, &beto, &caro];
    amigos(&beto, &ana);
    listos(&todos);
    beto.bien(Orden::Alojar);
    ven(&todos, Some((&beto, true)));
    caro.bien(Orden::Jugar);
    ana.matar();
    let juegan = [(&beto, &caro), (&caro, &beto)];
    for (n, _) in juegan {
        n.espera("perder a Ana", |_| n.fase() == Some(Fase::Reconectando));
    }
    // Vuelve sin su burbuja: a quien le pregunta le dice que está cerrada.
    let ana = Nodo::en(ana.carpeta.clone(), |_| {});
    let despierta = Some(Presencia::Despierto);
    beto.espera("a Ana de vuelta", |_| beto.presencia(ana.id()) == despierta);
    thread::sleep(tiempos().sin_anfitrion * 2);
    for (n, otro) in juegan {
        assert_eq!(n.fase(), Some(Fase::Reconectando), "{}", n.nombre());
        let camino = n.miembro(otro.id()).unwrap().camino;
        assert_eq!(camino, Camino::Directo);
    }
    beto.juegos.cerrar();
    for (n, _) in juegan {
        n.suceso("que se acabó", |s| matches!(s, Suceso::Revento { .. }));
    }
}
