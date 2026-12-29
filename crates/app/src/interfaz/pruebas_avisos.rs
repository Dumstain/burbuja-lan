//! Lo que espera respuesta sobre el agua: en qué orden, cuándo se guarda y qué hace. Y la gente sin nombre, en toda la
//! pantalla.
use super::*;
use comun::api::{Fase, Motivo};

const NUBES: &str = "La sala no ve Fábrica de Nubes, que ya tenías abierto.";
const HANGAR: &str = "La sala no ve Hangar 9, que ya tenías abierto.";
const CAPSULA: &str = "Te falta la cápsula Isla de Cubos: el juego se abre sin conectarte.";

fn pasan(m: &Mesa, programa: &str) -> bool {
    let e = m.motor.estado();
    let puertas = &e.sala.as_ref().unwrap().escudo.puertas;
    let mut suyas = puertas.iter().filter(|p| p.programa == programa);
    suyas.all(|p| p.abierta && p.motivo == Motivo::Mano)
}

#[test]
fn un_programa_callado_se_deja_pasar_desde_el_aviso() {
    let mut m = Mesa::nueva("escudo-pregunta");
    m.pasar(1.);
    // De uno en uno, y con dos puertos del mismo programa se pregunta una vez.
    assert!(m.dice(NUBES) && !m.dice(HANGAR), "{:?}", m.nombres());
    m.tocar("Dejarlo pasar");
    m.pasar(0.5);
    assert!(pasan(&m, "Fábrica de Nubes") && !m.dice(NUBES));
    assert!(m.dice(HANGAR));
    // Cerrarlo es contestar: en esta sala no se repite.
    m.tocar("Cerrar");
    m.pasar(3.);
    assert!(!m.dice(HANGAR) && !pasan(&m, "Hangar 9"));
    // En otra sala, sí.
    for escena in ["casa", "escudo-pregunta"] {
        m.motor.poner_escena(escena);
        // Cada escena nace en el idioma del sistema.
        hablar(&m.motor, Idioma::Es);
        m.pasar(1.);
    }
    assert!(m.dice(NUBES), "{:?}", m.nombres());
}

#[test]
fn con_el_juego_de_la_sala_abierto_no_se_pregunta_por_programas() {
    let mut m = Mesa::nueva("escudo-pregunta");
    m.pasar(1.);
    assert!(m.dice(NUBES));
    // Lo que nadie ha tocado tampoco se pregunta.
    let mut e = (*m.motor.estado()).clone();
    let puertas = &mut e.sala.as_mut().unwrap().escudo.puertas;
    puertas.iter_mut().for_each(|p| p.tocada = false);
    let sin_tocar = que_pregunta(&mut m, e.clone());
    assert_eq!(sin_tocar, None);
    let puertas = &mut e.sala.as_mut().unwrap().escudo.puertas;
    puertas.iter_mut().for_each(|p| p.tocada = true);
    let puesto = Some(noticias::Pregunta::Programa("Fábrica de Nubes".into()));
    assert_eq!(que_pregunta(&mut m, e.clone()), puesto);
    let de_cometa = Mentira::escena("juego").unwrap().estado();
    let mut juego = de_cometa.sala.as_ref().unwrap().juego.clone().unwrap();
    juego.abierto = true;
    e.sala.as_mut().unwrap().juego = Some(juego);
    assert_eq!(que_pregunta(&mut m, e), None);
}

/// Lo que dice el rótulo de esa persona, y su detalle.
fn rotulo(m: &Mesa, de: Persona) -> (String, Option<String>) {
    let mut puestos = m.i.mundo.ahora.puestos.iter();
    let suyo = puestos.find(|p| p.quien == escenario::Quien::Persona(de));
    let suyo = suyo.expect("no está en la pantalla");
    (suyo.nombre.clone(), suyo.detalle.clone())
}

/// Qué se preguntaría con ese estado.
fn que_pregunta(m: &mut Mesa, e: Estado) -> Option<noticias::Pregunta> {
    let antes = std::mem::replace(&mut m.i.visto, Arc::new(e));
    m.i.preguntar_lo_que_toque(&m.ctx.clone());
    m.i.visto = antes;
    m.i.pregunta.clone()
}

#[test]
fn el_orden_es_escudo_capsula_restos_y_copia() {
    let mut m = Mesa::con("falta-capsula", Idioma::Es, Copia::Vieja);
    let mut e = (*m.motor.estado()).clone();
    e.restos = true;
    let escudo = Mentira::escena("escudo-pregunta").unwrap().estado();
    e.sala.as_mut().unwrap().escudo = escudo.sala.as_ref().unwrap().escudo.clone();
    // Hay una versión nueva desde antes de entrar.
    m.falsos.hay_version.set(true);
    m.pasar(21.);
    let mut vistas = vec![];
    for _ in 0..4 {
        vistas.extend(que_pregunta(&mut m, e.clone()));
        m.i.contesto_aviso(&m.ctx.clone(), false);
    }
    // Lo de la casa espera a que esté en casa.
    e.sala = None;
    for _ in 0..4 {
        vistas.extend(que_pregunta(&mut m, e.clone()));
        m.i.contesto_aviso(&m.ctx.clone(), false);
    }
    use noticias::Pregunta::{Capsula, Copia as Vieja, Programa, Restos, Version};
    let orden = [
        Programa("Fábrica de Nubes".into()),
        Programa("Hangar 9".into()),
        Capsula("isla-de-cubos".into()),
        Restos,
        Version,
        Vieja,
    ];
    assert_eq!(vistas, orden);
}

#[test]
fn se_guarda_con_una_hoja_o_si_alguien_llama_y_vuelve() {
    let dice = "Burbuja se cerró de golpe y dejó su regla en el firewall.";
    let mut m = Mesa::nueva("restos");
    m.pasar(1.);
    assert!(m.dice(dice));
    let de = Persona([77; 32]);
    let mut e = (*m.motor.estado()).clone();
    let otra = Mentira::escena("solicitud").unwrap().estado();
    e.solicitudes = otra.solicitudes.clone();
    e.solicitudes[0].de = de;
    // La tarjeta de quien llama sale del reparto: se arma con ese estado.
    let t = textos::para(Idioma::Es);
    let mut reparto = escenario::Reparto::default();
    m.i.mundo.ahora = reparto.acomodar(&e, t, 1180. / 760.);
    assert!(m.i.mundo.ahora.puestos.iter().any(|p| p.llama.is_some()));
    assert_eq!(que_pregunta(&mut m, e), None);
    m.pasar(1.);
    assert!(m.dice(dice), "se fue quien llamaba");
    m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
    m.pasar(0.6);
    assert!(!m.dice(dice));
    m.tecla(Key::Escape);
    m.pasar(0.6);
    assert!(m.dice(dice));
}

#[test]
fn si_falta_la_capsula_se_dice_una_vez_y_se_pide_desde_ahi() {
    let pidio = |m: &Mesa| {
        let dichos = m.i.mundo.dichos.iter();
        let mios = dichos.filter(|d| d.de == escenario::Quien::Yo);
        mios.map(|d| d.texto.clone()).collect::<Vec<_>>()
    };
    let mut m = Mesa::nueva("falta-capsula");
    m.pasar(1.);
    assert!(m.dice(CAPSULA), "{:?}", m.nombres());
    m.tocar("Pedírsela a Valentina");
    m.pasar(0.6);
    // Lo oye toda la burbuja, y nada se abrió.
    assert_eq!(pidio(&m), ["¿Me compartes la cápsula Isla de Cubos?"]);
    assert_eq!(m.hoja(), None);
    m.pasar(9.);
    assert!(!m.dice(CAPSULA));
    // Sigue a la mano en «Cómo jugar», junto a los pasos.
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(0.6);
    let directo = "Con la cápsula Isla de Cubos entrarías directo.";
    assert!(m.dice(directo), "{:?}", m.nombres());
    // Los dos pasos copian la misma dirección, y son dos botones.
    let choca = |p: &(String, bool)| p.0.contains("use of widget ID");
    assert!(!m.pintado.iter().any(choca), "{:?}", m.pintado);
    m.tocar("Pedírsela a Valentina");
    assert_eq!((m.hoja(), pidio(&m).len()), (None, 1));

    // Con la cápsula puesta no hay nada que decir.
    let mut m = Mesa::nueva("entrar-directo");
    m.pasar(1.);
    assert!(!m.dice("Te falta la cápsula"));
    m.i.abrir(&m.ctx.clone(), Hoja::ComoJugar);
    m.pasar(0.6);
    assert!(!m.dice("entrarías directo") && !m.dice("Pedírsela"));
}

#[test]
fn entrar_a_la_partida_abre_el_juego() {
    let mut m = Mesa::nueva("entrar-directo");
    m.pasar(1.);
    m.tocar("Entrar a la partida de Valentina");
    m.pasar(1.);
    let e = m.motor.estado();
    assert!(e.sala.as_ref().unwrap().juego.as_ref().unwrap().abierto);
}

#[test]
fn la_pastilla_del_juego_le_deja_su_lugar_al_aviso() {
    let pastilla = |m: &Mesa| {
        let suyo = m.leido.iter().find(|n| n.1.starts_with("Isla de Cubos"));
        suyo.map(|n| n.2)
    };
    let mut m = Mesa::nueva("falta-capsula");
    m.pasar(2.);
    let aviso = m.i.avisos.ocupa().expect("falta la cápsula");
    let arriba = pastilla(&m).expect("a este tamaño caben los dos");
    assert!(aviso.top() - arriba.bottom() > 7.5, "{arriba:?} {aviso:?}");
    m.tocar("Cerrar");
    m.pasar(1.);
    assert!(pastilla(&m).unwrap().bottom() > arriba.bottom() + 5.);

    // En la ventana más chica se va, y vuelve cuando la persona contesta.
    let mut m = Mesa::nueva("falta-capsula");
    m.medida = vec2(900., 600.);
    m.pasar(2.);
    assert!(m.i.avisos.ocupa().is_some() && pastilla(&m).is_none());
    m.tocar("Cerrar");
    m.pasar(1.);
    assert!(pastilla(&m).is_some());
}

#[test]
fn nadie_se_queda_sin_como_llamarlo() {
    let raro = |s: &str| {
        s.trim().is_empty()
            || s.contains("  ")
            || s.contains("De ,")
            || [" quiere", " te invita", " te abrió", ", "]
                .iter()
                .any(|x| s.starts_with(x))
            || s.ends_with(" a.")
    };
    for (escena, idioma) in [
        ("sin-nombre", Idioma::Es),
        ("sin-nombre", Idioma::En),
        ("sala-sin-nombre", Idioma::Es),
        ("sala-sin-nombre", Idioma::En),
    ] {
        let mut hojas = vec![None, Some(Hoja::Invitar), Some(Hoja::Lista)];
        let e = Mentira::escena(escena).unwrap().estado();
        hojas.extend(e.amigos.iter().map(|a| Some(Hoja::Persona(a.id))));
        for hoja in hojas {
            let mut m = Mesa::con(escena, idioma, Copia::AlDia);
            if let Some(h) = hoja {
                m.i.abrir(&m.ctx.clone(), h);
            }
            m.pasar(1.);
            let tocables = m.leido.iter().filter(|n| {
                [
                    accesskit::Role::Button,
                    accesskit::Role::Heading,
                    accesskit::Role::Label,
                ]
                .contains(&n.0)
            });
            let malos: Vec<_> = tocables.filter(|n| raro(&n.1)).collect();
            assert!(malos.is_empty(), "{escena} {hoja:?}: {malos:?}");
        }
    }
    // Dos personas sin nombre se distinguen, y de la que no se sabe nada se dice «Alguien».
    let mut m = Mesa::nueva("sin-nombre");
    m.pasar(1.5);
    let e = m.motor.estado();
    for a in e.amigos.iter().filter(|a| a.nombre.is_empty()) {
        let suyo = palabras::numero(&a.numero);
        let (dice, _) = rotulo(&m, a.id);
        let dice = dice.replace('\u{a0}', " ");
        assert_eq!(dice, suyo.unwrap_or("Alguien".into()));
    }
    // En la tarjeta de quien llama el número ya es el nombre: no se repite debajo.
    let de = e.solicitudes[0].de;
    let llama = palabras::numero(&e.solicitudes[0].numero).unwrap();
    assert_eq!(rotulo(&m, de).0.replace('\u{a0}', " "), llama);
    let puestos = &m.i.mundo.ahora.puestos;
    let suyo = puestos.iter().find(|p| p.llama.is_some()).unwrap();
    assert!(suyo.quien == escenario::Quien::Persona(de) && suyo.numero.is_none());
}

#[test]
fn quien_me_oyo_se_cuenta_aunque_no_tenga_nombre() {
    let mut m = Mesa::nueva("sala-sin-nombre");
    m.i.abrir(&m.ctx.clone(), Hoja::Escudo);
    m.i.memoria.escudo.oyeron = Some(vec![Persona([250; 32])]);
    m.pasar(0.6);
    assert!(m.dice("Alguien"), "{:?}", m.nombres());
    assert!(!m.dice(textos::para(Idioma::Es).nadie_oyo));
}

/// La respuesta de la red se desvanece con el Escudo, sin que la hoja se encoja de golpe, y la siguiente vez ya no está.
#[test]
fn quien_me_oyo_se_va_con_la_hoja() {
    let dice = textos::para(Idioma::Es).nadie_oyo;
    let mut m = Mesa::nueva("sala");
    let ctx = m.ctx.clone();
    m.i.abrir(&ctx, Hoja::Escudo);
    m.i.memoria.escudo.oyeron = Some(vec![]);
    m.pasar(0.6);
    m.i.hojas.cerrar(&ctx);
    for _ in 0..3 {
        m.cuadro(vec![]);
        assert!(m.i.hojas.se_va() && m.dice(dice), "{:?}", m.nombres());
    }
    m.pasar(0.5);
    m.i.abrir(&ctx, Hoja::Escudo);
    m.pasar(0.6);
    assert!(m.dice(textos::para(Idioma::Es).probar_red) && !m.dice(dice));
}

#[test]
fn quien_ya_corria_se_explica_en_la_hoja_del_escudo() {
    let explica = textos::para(Idioma::Es).cerrado_al_entrar;
    let mut m = Mesa::nueva("escudo-pregunta");
    m.i.abrir(&m.ctx.clone(), Hoja::Escudo);
    m.pasar(0.8);
    assert!(!m.dice(explica));
    m.i.memoria.escudo.cerradas = true;
    m.pasar(0.8);
    let arriba = |que: &str| {
        let suyos = m.leido.iter().filter(|n| n.1.starts_with(que));
        // La explicación es texto; los programas, sus interruptores.
        let suyos = suyos.filter(|n| que == explica || n.0 == accesskit::Role::Switch);
        suyos.map(|n| n.2.top()).collect::<Vec<_>>()
    };
    let (antes, dice, otras) = (
        arriba("Hangar 9, "),
        arriba(explica),
        arriba("Impresora de la casa, "),
    );
    assert_eq!((antes.len(), dice.len(), otras.len()), (1, 1, 1));
    assert!(antes[0] < dice[0] && dice[0] < otras[0]);
}

const OCULTA: &str = "Oculta, a veces más lenta";
const AVISO_OCULTA: &str =
    "Tu conexión está oculta. Si el juego se siente lento, prueba con Rápida.";

/// Como quien la encendió con la 0.1.0, que no guardaba si leyó el costo.
fn poner_oculta(m: &Mesa, conoce_oculta: bool) {
    m.motor.mandar(Orden::Ajustar(Ajustes {
        ocultar_ip: true,
        conoce_oculta,
        ..m.motor.estado().ajustes.clone()
    }));
}

/// El costo está en la opción misma, antes de elegirla, y lo que significa cada una, debajo.
#[test]
fn la_conexion_se_elige_y_oculta_dice_que_a_veces_es_mas_lenta() {
    let (directa, faro) = (
        "directo entre ustedes o por un faro",
        "Todo pasa por un faro",
    );
    let mut m = Mesa::nueva("casa");
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.8);
    assert!(!m.motor.estado().ajustes.ocultar_ip);
    assert!(m.dice(directa) && !m.dice(faro) && !m.dice("Ocultar mi IP"));
    m.tocar(OCULTA);
    let a = m.motor.estado().ajustes.clone();
    assert!(a.ocultar_ip && a.conoce_oculta);
    assert!(m.dice(faro) && !m.dice(directa), "{:?}", m.nombres());
    // Con las flechas, igual.
    m.tecla(Key::Tab);
    m.ctx
        .memory_mut(|x| x.request_focus(Id::unique(("elige", "Conexión")).with(1usize)));
    m.pasar(0.1);
    m.tecla(Key::ArrowLeft);
    assert!(!m.motor.estado().ajustes.ocultar_ip && m.dice(directa));
}

/// Con las letras al doble en la ventana de siempre, o a la mitad más en la más chica, tampoco se corta.
#[test]
fn las_dos_conexiones_se_leen_enteras() {
    for idioma in [Idioma::Es, Idioma::En] {
        let t = textos::para(idioma);
        for medida in [(1180., 760.), (900., 600.), (590., 380.), (600., 400.)] {
            for (oculta, explica) in [(false, t.rapida_explicada), (true, t.oculta_explicada)] {
                let mut m = Mesa::con("casa", idioma, Copia::AlDia);
                m.medida = medida.into();
                poner_oculta(&m, true);
                if !oculta {
                    m.motor.mandar(Orden::Ajustar(Ajustes::default()));
                    hablar(&m.motor, idioma);
                }
                m.i.abrir(&m.ctx.clone(), Hoja::Tu);
                m.pasar(1.2);
                let caja = |dice: &str| {
                    let suya = |f: &Shape| match f {
                        Shape::Text(g) if g.galley.text() == dice && !g.galley.elided => {
                            Some(g.visual_bounding_rect())
                        }
                        _ => None,
                    };
                    let hay = m.formas.iter().find_map(suya);
                    hay.unwrap_or_else(|| panic!("«{dice}» no se lee entero en {medida:?}"))
                };
                let renglon = [t.conexion, t.rapida, t.oculta].map(caja);
                assert!(
                    renglon.is_sorted_by(|a, b| a.right() + 8. < b.left()),
                    "{renglon:?}"
                );
                let (explica, sigue) = (caja(explica), caja(t.avisar_versiones));
                assert!(renglon.iter().all(|r| r.bottom() < explica.top()));
                assert!(
                    explica.bottom() < sigue.top() && explica.right() <= renglon[2].right() + 24.
                );
            }
        }
    }
}

/// La sala ya nació de una forma: cambiarla vale para la que sigue, y se dice en los dos sentidos.
#[test]
fn cambiar_la_conexion_a_media_sala_dice_que_vale_para_la_que_sigue() {
    let t = textos::para(Idioma::Es);
    let (a_oculta, a_rapida) = (t.ocultar_ip_despues, t.rapida_despues);
    for nacio_oculta in [false, true] {
        for oculta in [false, true] {
            let mut m = Mesa::nueva("sala");
            let mut e = (*m.motor.estado()).clone();
            e.sala.as_mut().unwrap().ocultando_ip = nacio_oculta;
            e.ajustes.ocultar_ip = oculta;
            m.con_estado(e);
            m.i.abrir(&m.ctx.clone(), Hoja::Tu);
            m.pasar(0.8);
            assert_eq!(m.dice(a_oculta), oculta && !nacio_oculta);
            assert_eq!(m.dice(a_rapida), !oculta && nacio_oculta);
        }
    }
    let mut m = Mesa::nueva("casa");
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.8);
    m.tocar(OCULTA);
    assert!(!m.dice(a_oculta) && !m.dice(a_rapida));
}

/// Lo que importa va al final de la frase de arriba: en la ventana más chica cabe entera.
#[test]
fn en_una_sala_oculta_la_frase_de_arriba_lo_dice_y_cabe() {
    for idioma in [Idioma::Es, Idioma::En] {
        let mut m = Mesa::con("sala", idioma, Copia::AlDia);
        (m.medida, m.con_techo) = (vec2(900., 600.), true);
        let mut e = (*m.motor.estado()).clone();
        e.sala.as_mut().unwrap().ocultando_ip = true;
        m.con_estado(e);
        m.pasar(0.5);
        let dice = textos::para(idioma).misma_red_oculta;
        assert!(m.pintado.contains(&(dice.into(), false)), "{:?}", m.pintado);
    }
}

#[test]
fn a_quien_ya_iba_oculto_sin_saberlo_se_le_pregunta_una_vez() {
    for (boton, sigue_oculta) in [("Pasar a rápida", false), ("Cerrar", true)] {
        let mut m = Mesa::nueva("casa");
        m.pasar(1.);
        assert!(!m.dice(AVISO_OCULTA));
        poner_oculta(&m, false);
        m.pasar(1.);
        assert!(m.dice(AVISO_OCULTA), "{:?}", m.nombres());
        m.tocar(boton);
        m.pasar(3.);
        assert!(!m.dice(AVISO_OCULTA));
        let a = m.motor.estado().ajustes.clone();
        assert_eq!(a.ocultar_ip, sigue_oculta);
        // Otro día: lo que se contestó quedó guardado, no solo en esta ventana.
        m.i.contestadas.clear();
        m.pasar(1.);
        assert!(!m.dice(AVISO_OCULTA), "{boton}");
    }
    // Quien la eligió leyendo el costo, y quien está en una burbuja, no lo ven.
    for (escena, conoce) in [("casa", true), ("sala", false)] {
        let mut m = Mesa::nueva(escena);
        poner_oculta(&m, conoce);
        m.pasar(1.);
        assert!(!m.dice(AVISO_OCULTA), "{escena}");
    }
}

#[test]
fn la_hoja_de_una_persona_dice_por_que_va_por_un_faro() {
    let por_mi = "Porque en esta burbuja tu conexión está en Oculta.";
    let por_su = "Porque su conexión está en Oculta.";
    let por_los_dos = "Porque tu conexión y la suya están en Oculta.";
    let por_modem = "No se pudo ir directo: suele ser por un módem.";
    let por_rapido = "Por el faro llegan más rápido.";
    for (yo, suya, rapido, dice) in [
        (true, false, false, por_mi),
        (false, true, false, por_su),
        (true, true, false, por_los_dos),
        (false, false, false, por_modem),
        (false, false, true, por_rapido),
    ] {
        let mut m = Mesa::nueva("sala");
        m.medida = vec2(900., 600.);
        let mut e = (*m.motor.estado()).clone();
        let s = e.sala.as_mut().unwrap();
        s.ocultando_ip = yo;
        (s.gente[0].camino, s.gente[0].oculta) = (comun::api::Camino::Puente, suya);
        s.gente[0].puente_mas_rapido = rapido;
        (s.gente[1].camino, s.gente[1].oculta) = (comun::api::Camino::Directo, false);
        let (por_faro, directo) = (s.gente[0].id, s.gente[1].id);
        m.con_estado(e);
        m.i.abrir(&m.ctx.clone(), Hoja::Persona(por_faro));
        m.pasar(0.8);
        let leido = dice.trim_end_matches('.');
        assert!(
            m.dice("Por un faro, ") && m.dice(leido),
            "{:?}",
            m.nombres()
        );
        assert!(m.pintado.contains(&(dice.into(), false)), "se corta");
        m.i.abrir(&m.ctx.clone(), Hoja::Persona(directo));
        m.pasar(0.8);
        assert!(m.dice("Directo, ") && !m.dice(leido), "{:?}", m.nombres());
    }
}

#[test]
fn cuando_el_anfitrion_se_cae_se_entiende_y_nada_cubre_la_sala() {
    let mut m = Mesa::nueva("reconectando");
    m.pasar(1.5);
    let s = m.motor.estado().sala.clone().unwrap();
    assert_eq!(s.fase, Fase::Reconectando);
    for g in &s.gente {
        let sin_conexion = rotulo(&m, g.id).1.as_deref() == Some("Sin conexión");
        assert_eq!(sin_conexion, g.anfitrion, "{g:?}");
    }
    assert!(m.hoja().is_none() && m.i.avisos.ocupa().is_none() && m.dice("Salir"));
    // El botón del centro no apura mientras no hay a quién alcanzar.
    assert!(!m.dice("Entrar a la partida"));
}

/// Llegó con la ventana guardada: cuenta desde que se ve, no desde que nació.
#[test]
fn un_aviso_que_nacio_guardado_se_alcanza_a_leer_al_volver() {
    let dice = "No hay internet.";
    let mut m = Mesa::nueva("casa");
    m.pasar(1.);
    m.i.avisos.decir(&m.ctx.clone(), dice, piezas::Clase::Mal);
    m.reloj += 600.;
    m.pasar(3.);
    assert!(m.dice(dice), "{:?}", m.nombres());
    m.pasar(5.);
    assert!(!m.dice(dice));
}

/// Al abrirse o cerrarse una hoja cambian de lado: se van de uno y entran en el otro, sin pasar por en medio.
#[test]
fn un_aviso_no_cruza_la_ventana_al_cambiar_de_lado() {
    let dichos = ["Ese archivo no es una imagen.", "Ese enlace no sirve."];
    for medida in [vec2(900., 600.), vec2(1180., 760.), vec2(1920., 1080.)] {
        let mut m = Mesa::nueva("casa");
        m.medida = medida;
        m.pasar(0.5);
        let ctx = m.ctx.clone();
        for d in dichos {
            m.i.avisos.decir(&ctx, d, piezas::Clase::Mal);
        }
        m.pasar(1.);
        for abre in [true, false] {
            if abre {
                m.i.abrir(&ctx, Hoja::Tu);
            } else {
                m.i.hojas.cerrar(&ctx);
            }
            let mut pasos = vec![];
            for _ in 0..30 {
                m.cuadro(vec![]);
                pasos.push(dichos.map(|d| m.caja(d)));
            }
            for (n, d) in dichos.iter().enumerate() {
                let abajo = |c: &Rect| {
                    let (arriba, abajo) = (c.bottom() < 200., c.top() >= medida.y - 146.);
                    assert!(arriba != abajo, "{medida:?}: «{d}» a media ventana, {c:?}");
                    abajo
                };
                let suyos: Vec<Rect> = pasos.iter().map(|p| p[n]).collect();
                let llega = suyos.iter().position(|c| abajo(c) == abre).unwrap();
                assert!(llega > 3 && suyos[llega..].iter().all(|c| abajo(c) == abre));
                // Y ahí entra como cualquiera: desde la orilla de la ventana.
                let falta = suyos[llega].top() - suyos[29].top();
                let falta = if abre { falta } else { -falta };
                assert!(falta > 5., "{medida:?} «{d}»: {falta}");
            }
        }
    }
}

/// Con una hoja abierta van en la franja de abajo: ni tapan su título ni se salen de la ventana.
#[test]
fn los_avisos_no_tapan_la_hoja_abierta() {
    let dichos = ["Ese archivo no es una imagen.", "Ese enlace no sirve."];
    for medida in [vec2(900., 600.), vec2(1180., 760.), vec2(1920., 1080.)] {
        let mut m = Mesa::nueva("casa");
        m.medida = medida;
        let cajas = |m: &mut Mesa| {
            for d in dichos {
                m.i.avisos.decir(&m.ctx.clone(), d, piezas::Clase::Mal);
            }
            m.pasar(1.);
            dichos.map(|d| m.caja(d))
        };
        assert!(cajas(&mut m).iter().all(|c| c.bottom() < medida.y / 3.));
        m.i.abrir(&m.ctx.clone(), Hoja::Tu);
        m.pasar(1.);
        let (a, b) = cajas(&mut m).into();
        let orilla = medida.y - 146.;
        for c in [a, b] {
            assert!(
                c.top() >= orilla && c.bottom() <= medida.y,
                "{medida:?}: {c:?}"
            );
        }
        assert!(!a.intersects(b));
    }
}
