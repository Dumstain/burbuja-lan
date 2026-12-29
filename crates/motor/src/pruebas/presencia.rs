//! Quién está de verdad: lo que diga la lista del anfitrión no basta.
use super::{
    intruso::{Dentro, Intruso, SalaFalsa, a_tiempo, lee, manda, manda_en_sala},
    *,
};
use crate::{
    firma::{Firma, Lugar, Reto},
    mensajes::{Como, Ficha, Lista, MsjPuerta, MsjSala},
};
use comun::api::Codigo;
use red::Enlace;

/// Lo que llegue por el enlace durante ese rato y dé algo.
pub(super) fn llega<T>(e: &Enlace, rato: Duration, busca: impl Fn(MsjSala) -> Option<T>) -> Vec<T> {
    let mut v = vec![];
    let hasta = Instant::now() + rato;
    while let Some(queda) = hasta.checked_duration_since(Instant::now()) {
        match a_tiempo(queda, e.control().recibir()) {
            Some(Ok(m)) => v.extend(busca(m)),
            Some(Err(red::ErrorHilo::Cerrado(c))) => panic!("se cerró: {c}"),
            _ => {}
        }
    }
    v
}

pub(super) const UN_RATO: Duration = Duration::from_millis(700);

/// Llega todo eso, tarde lo que tarde, y en un rato nada más.
#[track_caller]
pub(super) fn llegan<T: PartialEq + std::fmt::Debug>(
    e: &Enlace,
    espero: &[T],
    busca: impl Fn(MsjSala) -> Option<T>,
) {
    let hasta = Instant::now() + PACIENCIA;
    let mut v = vec![];
    while v.len() < espero.len() {
        let queda = hasta.saturating_duration_since(Instant::now());
        match a_tiempo(queda, e.control().recibir()) {
            Some(Ok(m)) => v.extend(busca(m)),
            Some(Err(red::ErrorHilo::Cerrado(c))) => panic!("se cerró: {c}"),
            Some(Err(_)) => {}
            None => break,
        }
    }
    v.extend(llega(e, UN_RATO, busca));
    assert_eq!(v, espero);
}

/// Beto entra a la burbuja del intruso, donde también están los `demas`. El enlace, y la ficha de cada uno de los dos.
pub(super) fn entra_beto(
    x: &Intruso,
    s: &SalaFalsa,
    beto: &Nodo,
    demas: &[Ficha],
) -> (Enlace, Ficha, Ficha) {
    let yo = x.ficha(&x.llave, x.id(), 1, &s.clave, s.senas.clone());
    let con = |v: &[&Ficha]| -> Vec<Ficha> { v.iter().copied().chain(demas).cloned().collect() };
    manda(&s.hilo, &s.pasa(con(&[&yo])));
    let (senas, firma) = lee(&s.hilo, |m| match m {
        MsjPuerta::Aqui { senas, firma, .. } => Some((senas, firma)),
        _ => None,
    });
    s.cable.permitir(&senas);
    let enlace = MUNDO.0.block_on(s.cable.llamar(&senas)).unwrap();
    let mut el = x.ficha(&x.llave, beto.id(), 2, &s.clave, senas);
    el.firma = firma;
    let gente = con(&[&yo, &el]);
    manda_en_sala(&enlace, &MsjSala::Lista(Lista { version: 2, gente }));
    beto.espera("dentro", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
    (enlace, yo, el)
}

/// El anfitrión guardó la ficha de Caro, bien firmada por ella, y la enseña un día que ella no vino.
#[test]
fn la_ficha_vieja_de_alguien_no_lo_sienta() {
    let beto = Nodo::nuevo("Beto");
    let (x, caro) = (Intruso::nuevo(), Intruso::nuevo());
    let s = SalaFalsa::con_invitado(&x, &beto);
    let (_su_cable, senas) = caro.cable();
    let cable = senas.id();
    let vieja = x.ficha(&caro.llave, caro.id(), 3, &s.clave, senas);
    let (enlace, ..) = entra_beto(&x, &s, &beto, &[vieja]);
    let dijo = |texto: &str| MsjSala::Dijo {
        lugar: 3,
        texto: texto.into(),
    };
    manda_en_sala(&enlace, &dijo("soy Caro"));

    // El anfitrión recibe el reto que era para ella, y contesta lo que puede.
    let retos = |rato| -> Vec<Reto> {
        llega(&enlace, rato, |m| match m {
            MsjSala::Reto {
                de: 2,
                para: 3,
                reto,
            } => Some(reto),
            _ => None,
        })
    };
    let reto = *retos(Duration::from_millis(1500)).first().expect("el reto");
    let lugar = Lugar {
        sala: &s.clave,
        anfitrion: x.id(),
        cable,
    };
    let contesta = |llave, para, reto: &Reto| MsjSala::SigoAqui {
        de: 3,
        para: 2,
        firma: Firma::sigo_aqui(llave, lugar, para, reto),
    };
    for mala in [
        contesta(&x.llave, beto.id(), &reto),
        contesta(&caro.llave, beto.id(), &[0; 16]),
        contesta(&caro.llave, x.id(), &reto),
        MsjSala::SigoAqui {
            de: 3,
            para: 2,
            firma: Firma::nueva(&caro.llave, &s.clave, x.id(), cable),
        },
    ] {
        manda_en_sala(&enlace, &mala);
    }
    let de_caro =
        |s: &Suceso| matches!(s, Suceso::Dijo { de, .. } | Suceso::Entro(de) if *de == caro.id());
    let otros = retos(Duration::from_millis(2500));
    assert!((1..=4).contains(&otros.len()), "insiste sin apurarse");
    assert!(otros.iter().all(|r| *r == reto));
    assert!(beto.miembro(x.id()).is_some() && beto.miembro(caro.id()).is_none());
    assert_eq!(beto.hubo(de_caro), 0);
    let registro = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
    let queja = format!("{} no contestó", caro.id().corta());
    assert!(!registro.contains(&queja), "así se le llenaría a Beto");

    // Si de verdad estaba y solo tardó, aparece al contestar, y se oye lo que había dicho.
    manda_en_sala(&enlace, &contesta(&caro.llave, beto.id(), &reto));
    beto.espera("verla", |_| beto.miembro(caro.id()).is_some());
    beto.suceso("oírla", |s| {
        *s == Suceso::Dijo {
            de: caro.id(),
            texto: "soy Caro".into(),
        }
    });
    // Alguno pudo salir antes de que llegara la respuesta.
    retos(Duration::from_millis(300));
    assert!(retos(Duration::from_millis(1500)).is_empty());
}

/// Una burbuja que se cae y vuelve trae otro cable. Quien suena al llegar suena al irse, y quien no, no.
#[test]
fn cambiar_de_cable_no_descuadra_quien_entro_y_quien_salio() {
    let beto = Nodo::nuevo("Beto");
    let (x, caro) = (Intruso::nuevo(), Intruso::nuevo());
    let s = SalaFalsa::con_invitado(&x, &beto);
    let (enlace, yo, el) = entra_beto(&x, &s, &beto, &[]);
    let cables = [caro.cable(), caro.cable()];
    let mut version = 2;
    // La lista nueva, con Caro en ese cable o sin ella. Devuelve lo que le preguntan.
    let mut lista = |cable: Option<usize>| {
        version += 1;
        let ella = cable.map(|i| {
            let senas = cables[i].1.clone();
            x.ficha(&caro.llave, caro.id(), 3, &s.clave, senas)
        });
        let gente = [&yo, &el].into_iter().cloned().chain(ella).collect();
        manda_en_sala(&enlace, &MsjSala::Lista(Lista { version, gente }));
        let retos = llega(&enlace, Duration::from_millis(400), |m| match m {
            MsjSala::Reto { para: 3, reto, .. } => Some(reto),
            _ => None,
        });
        retos.last().copied()
    };
    let contesta = |cable: usize, reto: Option<Reto>| {
        let lugar = Lugar {
            sala: &s.clave,
            anfitrion: x.id(),
            cable: cables[cable].1.id(),
        };
        let firma = Firma::sigo_aqui(&caro.llave, lugar, beto.id(), &reto.expect("el reto"));
        let (de, para) = (3, 2);
        manda_en_sala(&enlace, &MsjSala::SigoAqui { de, para, firma });
        beto.espera("verla", |_| beto.miembro(caro.id()).is_some());
    };
    let suenan = |veces| {
        thread::sleep(Duration::from_millis(300));
        let entro = beto.hubo(|s| *s == Suceso::Entro(caro.id()));
        let salio = beto.hubo(|s| *s == Suceso::Salio(caro.id()));
        assert_eq!((entro, salio), veces);
    };

    // Vuelve con otro cable y se va antes de contestar.
    contesta(0, lista(Some(0)));
    suenan((1, 0));
    lista(Some(1));
    assert!(beto.miembro(caro.id()).is_none(), "otra vez por demostrar");
    lista(None);
    suenan((1, 1));
    // Cambia de cable antes de contestar.
    lista(Some(0));
    contesta(1, lista(Some(1)));
    suenan((2, 1));
    contesta(0, lista(Some(0)));
    suenan((2, 1));
    lista(None);
    suenan((2, 2));
    // Nunca contestó.
    lista(Some(0));
    lista(Some(1));
    lista(None);
    suenan((2, 2));
}

/// Ni un enlace propio ni nadie más: la pregunta y la respuesta pasan por quien abrió la burbuja.
#[test]
fn dos_que_solo_se_alcanzan_por_el_anfitrion_se_ven() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    for (a, b) in [(&beto, &caro), (&caro, &beto)] {
        a.sin_enlace_con.lock().unwrap().insert(b.id());
    }
    let enlace = sala_de(&[&ana, &beto]);
    caro.bien(Orden::AbrirEnlace(enlace));
    beto.suceso("que entró", |s| *s == Suceso::Entro(caro.id()));
    caro.espera("ver a Beto", |_| caro.miembro(beto.id()).is_some());
    assert_eq!(
        caro.hubo(|s| *s == Suceso::Entro(beto.id())),
        0,
        "ya estaba"
    );
    caro.bien(Orden::Decir("hola".into()));
    beto.suceso(
        "oírla",
        |s| matches!(s, Suceso::Dijo { de, .. } if *de == caro.id()),
    );
}

fn mira_lista(m: MsjSala) -> Option<Vec<(Id, Como)>> {
    match m {
        MsjSala::Lista(l) => Some(l.gente.iter().map(|f| (f.id, f.como)).collect()),
        _ => None,
    }
}

/// Uno no contesta. Los demás le preguntan una vez por segundo cada uno, cambie lo que cambie la lista.
#[test]
fn con_dieciseis_no_hay_avalancha_de_retos() {
    let ana = Nodo::nuevo("Ana");
    let enlace = abrir(&ana);
    let x = Intruso::nuevo();
    let Dentro { enlace: suyo, .. } = &x.entrar(&ana, &enlace);
    let gente: Vec<Nodo> = (0..14).map(|i| Nodo::nuevo(&format!("P{i}"))).collect();
    for n in &gente {
        n.bien(Orden::AbrirEnlace(enlace.clone()));
    }
    for n in &gente {
        n.espera("ver a los demás, menos al que no contesta", |e| {
            e.sala.as_ref().is_some_and(|s| s.gente.len() == 14)
        });
        assert!(n.miembro(x.id()).is_none());
    }
    let es_reto = |m| matches!(m, MsjSala::Reto { .. }).then_some(());
    llega(suyo, Duration::from_millis(500), es_reto);
    let desde = Instant::now();
    for i in 0..30 {
        ana.bien(Orden::Listo(i % 2 == 0));
    }
    let retos = llega(suyo, Duration::from_secs(4), es_reto).len();
    let caben = 14 * (desde.elapsed().as_secs() as usize + 2);
    assert!((14..=caben).contains(&retos), "{retos}, y caben {caben}");
}

/// Quien cambia sin parar no hace repartir la lista cada vez, y al final todos saben cómo quedó.
#[test]
fn cambiar_de_listo_sin_parar_no_inunda_a_nadie() {
    let ana = Nodo::nuevo("Ana");
    let enlace = abrir(&ana);
    let (x, y) = (Intruso::nuevo(), Intruso::nuevo());
    let (de_x, de_y) = (x.entrar(&ana, &enlace), y.entrar(&ana, &enlace));
    llega(&de_y.enlace, Duration::from_millis(500), mira_lista);
    for i in 0..60 {
        let como = Como {
            listo: i % 2 == 1,
            jugando: i >= 58,
            ..Como::default()
        };
        manda_en_sala(&de_x.enlace, &MsjSala::Yo(como));
    }
    let listas = llega(&de_y.enlace, Duration::from_secs(4), mira_lista);
    assert!((2..=15).contains(&listas.len()), "{}", listas.len());
    let ultima = listas.last().unwrap().iter().find(|g| g.0 == x.id());
    let como = ultima.unwrap().1;
    assert!(como.listo && como.jugando, "{como:?}");
    let m = ana.miembro(x.id()).unwrap();
    assert!(m.listo && m.jugando);
}

#[test]
fn hablar_rapido_no_pierde_nada() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    sala_de(&[&ana, &beto, &caro]);
    let dice = |n: &Nodo, i: usize| n.pedir(Orden::Decir(format!("{}-{i}", n.nombre())));
    for i in 0..9 {
        dice(&beto, i).unwrap();
        dice(&ana, i).unwrap();
    }
    // Ya no cabe ni en la fila: se dice, y no se pierde lo que sí se aceptó.
    let mas: Vec<_> = (9..30).map(|i| dice(&beto, i)).collect();
    let aceptados = 9 + mas.iter().take_while(|r| r.is_ok()).count();
    assert!(aceptados < 20, "{aceptados}");
    for r in &mas[aceptados - 9..aceptados - 7] {
        assert_eq!(r.as_ref().unwrap_err().codigo, Codigo::EsperaUnPoco);
    }
    let ultimo = format!("Beto-{}", aceptados - 1);
    for n in [&caro, &ana, &beto] {
        n.suceso(
            "lo último",
            |s| matches!(s, Suceso::Dijo { texto, .. } if *texto == ultimo),
        );
        for (de, cuantos) in [(&beto, aceptados), (&ana, 9)] {
            let mut oidos = vec![];
            n.hubo(|_| false);
            for s in &*n.sucesos.lock().unwrap() {
                match s {
                    Suceso::Dijo { de: d, texto } if *d == de.id() => oidos.push(texto.clone()),
                    _ => {}
                }
            }
            let nombre = de.nombre();
            let todos: Vec<_> = (0..cuantos).map(|i| format!("{nombre}-{i}")).collect();
            assert!(oidos.starts_with(&todos), "{}: {oidos:?}", n.nombre());
        }
    }
}

/// Quien falla soy yo, no la burbuja: se insiste mientras me guarden el lugar, y al rendirse se dice lo que pasó.
#[test]
fn sin_internet_no_se_dice_que_la_burbuja_se_cerro() {
    let mundo = MUNDO.0.block_on(Escenario::nuevo());
    let (guarda, cansa) = (Duration::from_secs(6), Duration::from_secs(1));
    let en_ese = |o: &mut Opciones| {
        o.puentes = Some(mundo.puentes());
        (o.tiempos.lugar, o.tiempos.sin_anfitrion) = (guarda, cansa);
    };
    let (ana, beto) = (Nodo::con("Ana", en_ese), Nodo::con("Beto", en_ese));
    sala_de(&[&ana, &beto]);
    MUNDO.0.block_on(mundo.apagar());
    beto.espera("sin red", |e| e.red != comun::api::Conexion::Lista);
    ana.matar();
    beto.espera("reconectando", |_| beto.fase() == Some(Fase::Reconectando));
    let desde = Instant::now();
    beto.suceso("rendirse", |s| matches!(s, Suceso::Revento { .. }));
    assert!(desde.elapsed() > guarda - Duration::from_secs(2));
    let por = Some(Codigo::SinInternet);
    assert_eq!(beto.hubo(|s| *s == Suceso::Revento { por }), 1);
}
