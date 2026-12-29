//! Quién aloja la partida: lo que se ve, lo que se toca y lo que se pide.
use super::*;
use comun::api::{Aloja, EstadoServidor, Fase, ParaJuego, Sala};
use lienzo::Lienzo;

const MARISOL: &str = "Marisol está creando la partida…";

impl Titere {
    /// Lo que se le pidió, y lo olvida.
    pub fn pidieron(&self) -> Vec<Orden> {
        std::mem::take(&mut *self.ordenes.lock().unwrap())
    }
    pub fn cambia(&self, f: impl FnOnce(&mut Sala)) {
        let mut e = self.estado.lock().unwrap();
        f(Arc::make_mut(&mut e).sala.as_mut().unwrap());
    }
    fn juega(&self, quien: Persona, si: bool) {
        self.cambia(|s| {
            let suyo = s.gente.iter_mut().filter(|m| m.id == quien);
            suyo.for_each(|m| m.jugando = si);
        });
    }
}

impl Mesa {
    /// El botón que se llama así contesta.
    pub fn activo(&self, nombre: &str) -> bool {
        let suyo = self.leido.iter().find(|n| n.1 == nombre);
        suyo.unwrap_or_else(|| panic!("no hay «{nombre}» en {:?}", self.nombres()))
            .3
    }
    pub fn como_jugar(&mut self) {
        self.i.abrir(&self.ctx.clone(), Hoja::ComoJugar);
        self.pasar(0.8);
    }
}

/// Cualquiera aloja, haya abierto la burbuja o no.
#[test]
fn alojar_abre_mi_juego() {
    for escena in ["alojar", "alojar-mia"] {
        let mut m = Mesa::nueva(escena);
        assert!(m.dice("Quien aloja crea la partida y los demás entran."));
        m.tocar("Alojar");
        assert!(!m.activo("Abriendo…"));
        // Ya no se pregunta quién la aloja, ni si estoy listo.
        assert!(!m.dice("Quien aloja") && !m.dice("Estoy listo"));
        m.pasar(1.5);
        assert!(!m.activo("Jugando Torneo de Canicas"));
        let e = m.motor.estado();
        assert_eq!(e.sala.as_ref().unwrap().aloja.unwrap().quien, e.yo.id);
    }
}

#[test]
fn estoy_listo_va_aparte_y_se_puede_arrepentir_con_el_teclado() {
    for escena in ["alojar", "alojar-mia"] {
        let mut m = Mesa::nueva(escena);
        let listo = |m: &Mesa| m.motor.estado().sala.as_ref().unwrap().listo;
        m.enfocar("Estoy listo");
        let antes = m.caja("Estoy listo");
        for si in [true, false] {
            m.tecla(Key::Enter);
            assert_eq!(listo(&m), si, "{escena}");
            // Dice lo mismo y no se mueve: lo que cambia es su palomita.
            assert_eq!(m.caja("Estoy listo"), antes);
        }
        m.enfocar("Alojar");
        m.tecla(Key::Enter);
        assert!(m.dice("Abriendo…"));
    }
    // En una burbuja de una versión vieja sigue siendo el grande.
    let mut m = Mesa::nueva("alojar");
    let mut e = (*m.motor.estado()).clone();
    e.sala.as_mut().unwrap().puedo_alojar = false;
    let motor = m.con_estado(e);
    assert!(!m.dice("Alojar") && !m.dice("Quien aloja"));
    m.tocar("Estoy listo");
    assert_eq!(motor.pidieron(), [Orden::Listo(true)]);
}

/// Terminó la partida de otra persona y mi juego sigue abierto: la siguiente la puedo alojar yo.
#[test]
fn con_mi_juego_abierto_tambien_se_aloja() {
    let (mut m, motor) = Mesa::con_titere("creada");
    motor.cambia(|s| s.juego.as_mut().unwrap().abierto = true);
    m.pasar(0.8);
    assert!(!m.activo("Jugando Torneo de Canicas") && m.dice("La partida es de Mateo."));
    motor.cambia(|s| (s.aloja, s.puedo_alojar) = (None, true));
    m.pasar(0.8);
    assert!(!m.dice("Estoy listo"));
    m.tocar("Alojar");
    assert_eq!(motor.pidieron(), [Orden::Alojar]);
}

/// Quien empezó no contesta: a los 60 segundos se puede entrar igual, y si cambia quién aloja se cuenta otra vez.
#[test]
fn si_quien_aloja_tarda_se_puede_entrar_igual() {
    let (mut m, motor) = Mesa::con_titere("creando");
    let pone = |m: &mut Mesa, quien, lista| {
        if !lista {
            motor.suceden(&[Suceso::Aloja(quien)]);
        }
        motor.cambia(|s| s.aloja = Some(Aloja { quien, lista }));
        m.pasar(0.8);
    };
    let (marisol, diego) = (m.amigo("Marisol"), m.amigo("Diego"));
    assert!(!m.activo(MARISOL));
    m.reloj += 62.;
    m.pasar(0.8);
    // Si a los 60 ni se ve abierto, su Burbuja va a soltar el turno: el botón no dice otra cosa un instante antes.
    assert!(!m.activo(MARISOL));
    motor.juega(marisol, true);
    m.pasar(0.8);
    assert!(m.dice("Cuando Marisol ya la haya creado"));
    m.tocar("Entrar a la partida de Marisol");
    assert_eq!(motor.pidieron(), [Orden::Jugar]);

    pone(&mut m, diego, false);
    assert!(!m.activo("Diego está creando la partida…"));
    // En cuanto contesta ya no hay nada que esperar.
    pone(&mut m, diego, true);
    assert!(m.activo("Entrar a la partida de Diego") && !m.dice("ya la haya creado"));
    pone(&mut m, marisol, false);
    m.reloj += 55.;
    m.pasar(0.8);
    assert!(!m.activo(MARISOL));
}

/// Su juego nunca contesta, y los demás ya entraron: quien llega después no espera otra vez el minuto que ya esperaron.
#[test]
fn quien_llega_con_la_partida_empezada_no_espera_otro_minuto() {
    let (mut m, motor) = Mesa::con_titere("creando");
    let (marisol, diego) = (m.amigo("Marisol"), m.amigo("Diego"));
    motor.juega(marisol, true);
    m.pasar(0.8);
    assert!(!m.activo(MARISOL));
    motor.juega(diego, true);
    m.pasar(0.8);
    assert!(m.activo("Entrar a la partida de Marisol"));
    assert!(m.dice("Cuando Marisol ya la haya creado"));
    // Si la vi empezar, que Diego tenga abierto su juego no dice que ya haya partida.
    motor.suceden(&[Suceso::Aloja(marisol)]);
    m.pasar(0.8);
    assert!(!m.activo(MARISOL));
}

/// Puede estar viendo cómo se actualiza su juego, y no Burbuja.
#[test]
fn a_quien_se_le_va_el_turno_se_le_llama() {
    let (mut m, motor) = Mesa::con_titere("alojar");
    m.i.atencion();
    let p = Problema::con(Codigo::JuegoTarda, "Torneo de Canicas");
    Arc::make_mut(&mut motor.estado.lock().unwrap()).problema = Some(p);
    m.pasar(0.5);
    let dice = "Torneo de Canicas tarda en abrir. Mientras tanto, puede alojar otra persona.";
    assert!(m.dice(dice) && m.i.atencion());
}

/// En un corte no hay a quién pedírselo. El botón espera apagado, sin volverse otro y luego regresar.
#[test]
fn en_un_corte_alojar_se_apaga_y_vuelve() {
    let (mut m, motor) = Mesa::con_titere("alojar");
    let pone = |m: &mut Mesa, fase, puedo| {
        motor.cambia(|s| (s.fase, s.puedo_alojar) = (fase, puedo));
        m.pasar(0.8);
    };
    pone(&mut m, Fase::Reconectando, false);
    assert!(!m.activo("Alojar") && m.activo("Estoy listo"));
    pone(&mut m, Fase::Abierta, true);
    assert!(m.activo("Alojar"));
    // En una burbuja de una versión vieja no aparece por un corte.
    pone(&mut m, Fase::Abierta, false);
    pone(&mut m, Fase::Reconectando, false);
    assert!(!m.dice("Alojar") && m.activo("Estoy listo"));
}

/// Un toque que iba para lo que el botón decía hace un instante no hace lo que dice ahora.
#[test]
fn el_boton_que_acaba_de_cambiar_no_contesta() {
    let mut m = Mesa::nueva("alojar");
    let motor = m.con_estado((*m.motor.estado()).clone());
    m.pasar(1.);
    let p = m.caja("Alojar").center();
    let quien = m.amigo("Valentina");
    motor.cambia(|s| (s.aloja, s.puedo_alojar) = (Some(Aloja { quien, lista: true }), false));
    m.cuadro(vec![]);
    m.clic(p);
    assert!(motor.pidieron().is_empty());
    m.pasar(0.8);
    m.clic(p);
    assert_eq!(motor.pidieron(), [Orden::Jugar]);
}

/// Los dos tocaron «Alojar» a la vez: ganó Marisol. No es un error, y no suena como tal.
#[test]
fn si_alguien_llego_primero_se_dice_sin_alarma() {
    let mut m = Mesa::nueva("creando");
    let mut e = (*m.motor.estado()).clone();
    let s = e.sala.as_mut().unwrap();
    (s.aloja, s.puedo_alojar) = (None, true);
    s.juego.as_mut().unwrap().en_marcha = false;
    m.con_estado(e);
    m.tocar("Alojar");
    assert!(m.dice("Marisol llegó primero"), "{:?}", m.nombres());
    assert!(!m.sonidos.contains(&Sonido::Error), "{:?}", m.sonidos);
}

/// La marca se lee en su burbuja, sea quien sea, y solo en la suya.
#[test]
fn quien_aloja_lleva_su_marca() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for (escena, quien) in [("alojar", ""), ("creada", "Mateo"), ("alojo", "Camila")] {
        for (idioma, marca) in [
            (Idioma::Es, "Aloja la partida"),
            (Idioma::En, "Hosting the match"),
        ] {
            let mut m = Mesa::ante(escena, idioma, Copia::AlDia, Fondo::nuevo(l.gl()));
            m.pasar(2.);
            let mut nombres = m.nombres();
            nombres.retain(|n| n.contains(marca));
            let suya = format!("{quien}, {marca}");
            let espera = if quien.is_empty() {
                vec![]
            } else {
                vec![&*suya]
            };
            assert_eq!(nombres, espera, "{escena}");
        }
    }
}

#[test]
fn quien_aloja_se_lee_en_su_hoja() {
    let mut m = Mesa::nueva("creada");
    for g in &m.motor.estado().sala.as_ref().unwrap().gente {
        m.i.abrir(&m.ctx.clone(), Hoja::Persona(g.id));
        m.pasar(0.8);
        assert_eq!(m.dice("Aloja la partida"), g.nombre == "Mateo", "{g:?}");
    }
}

/// Mientras nadie aloje, los pasos son los de quien abrió la burbuja: se dice, o parecería que ya hay partida.
#[test]
fn como_jugar_dice_de_quien_son_los_pasos() {
    for (escena, dice) in [
        ("alojar", "Si aloja Valentina, se hace así:"),
        ("alojar-mia", "Si alojas tú, se hace así:"),
    ] {
        let (mut m, motor) = Mesa::con_titere(escena);
        m.como_jugar();
        let dice = format!("Todavía nadie aloja. {dice}");
        assert!(m.dice(&dice), "{:?}", m.nombres());
        let (quien, lista) = (m.amigo("Marisol"), true);
        motor.cambia(|s| (s.aloja, s.puedo_alojar) = (Some(Aloja { quien, lista }), false));
        m.pasar(0.5);
        assert!(!m.dice("Todavía nadie aloja"));
        // Con el servidor de la cápsula no hay de quién dudar.
        motor.cambia(|s| {
            (s.aloja, s.puedo_alojar) = (None, true);
            s.capsula.as_mut().unwrap().servidor = Some(EstadoServidor::Listo);
        });
        m.pasar(0.5);
        assert!(!m.dice("Todavía nadie aloja"));
    }
}

/// El nombre más largo de alguien, y el de un juego con su cápsula.
pub const PERSONA: &str = "Maximiliano Alejandro R.";
pub const LARGO: &str = "Reinos de Arena II: Edición Completa del Décimo Aniversario";

/// Con el botón chico el gel sube, y en una ventana baja arriba ya está la pastilla del juego.
#[test]
fn en_una_ventana_baja_el_gel_no_tapa_el_juego() {
    for idioma in [Idioma::Es, Idioma::En] {
        for medida in [(853., 432.), (911., 464.), (960., 492.), (900., 600.)] {
            let mut m = Mesa::con("alojar", idioma, Copia::AlDia);
            m.medida = medida.into();
            m.pasar(1.);
            let t = textos::para(idioma);
            let (gel, juego) = (m.caja(t.alojar), m.caja("Torneo de Canicas"));
            // Su vidrio es más bajo que lo que se toca.
            let abajo = juego.center().y + medida.1 * 0.037;
            assert!(gel.top() > abajo, "{medida:?}: {gel} {juego}");
        }
    }
}

/// En los dos idiomas y en la ventana más chica.
#[test]
fn nada_sale_cortado_aunque_todo_se_llame_largo() {
    let casos: [(&str, &[Hoja]); 9] = [
        ("alojar", &[]),
        ("alojar-mia", &[Hoja::ComoJugar]),
        ("creando", &[]),
        ("creada", &[Hoja::ComoJugar]),
        ("creada-por-pasos", &[Hoja::ComoJugar]),
        ("alojo", &[]),
        ("oferta", &[Hoja::ComoJugar, Hoja::InstalarCapsula]),
        ("comparto-vieja", &[Hoja::ComoJugar]),
        ("falta-capsula", &[Hoja::ComoJugar]),
    ];
    let mut mal = vec![];
    for (escena, hojas) in casos {
        for idioma in [Idioma::Es, Idioma::En] {
            for medida in [vec2(853., 432.), vec2(900., 600.), vec2(1180., 760.)] {
                let mut m = Mesa::con(escena, idioma, Copia::AlDia);
                m.medida = medida;
                let mut e = (*m.motor.estado()).clone();
                let s = e.sala.as_mut().unwrap();
                s.nombre_anfitrion = PERSONA.into();
                (s.gente.iter_mut()).for_each(|g| g.nombre = PERSONA.into());
                (e.amigos.iter_mut()).for_each(|a| a.nombre = PERSONA.into());
                s.juego.as_mut().unwrap().nombre = LARGO.into();
                s.capsula.iter_mut().for_each(|c| c.nombre = LARGO.into());
                s.oferta.iter_mut().for_each(|o| o.nombre = LARGO.into());
                let mut capsula = e.capsulas[0].clone();
                if let Some(o) = &s.oferta {
                    (capsula.id, capsula.version) = (o.id.clone(), o.version.clone());
                }
                let de = hojas::Origen::Amigo(s.anfitrion);
                m.con_estado(e);
                m.i.memoria.por_instalar = Some(PorInstalar {
                    de,
                    capsula,
                    reemplaza: None,
                    juegos: vec![ParaJuego {
                        juego: LARGO.into(),
                        quita: Some(LARGO.into()),
                    }],
                });
                m.pasar(1.);
                // El puro nombre del juego sí se corta, en la pastilla y en el título de una hoja: ahí se sabe qué es. Y en «Cómo
                // jugar», el de cada quien bajo su cara.
                let mut mira = |m: &Mesa, donde: &str| {
                    let cara = donde.ends_with("ComoJugar");
                    let sabe = |p: &str| p == LARGO || cara && p == PERSONA;
                    let cortados = m.pintado.iter().filter(|p| p.1 && !sabe(&p.0));
                    let cortados = cortados.map(|p| &p.0);
                    mal.extend(cortados.map(|p| format!("{donde}, {idioma:?} {medida:?}: {p}")));
                };
                mira(&m, escena);
                for h in hojas {
                    m.i.abrir(&m.ctx.clone(), *h);
                    m.pasar(0.8);
                    assert_eq!(m.hoja(), Some(*h));
                    mira(&m, &format!("{escena} {h:?}"));
                }
            }
        }
    }
    assert!(mal.is_empty(), "{mal:#?}");
}
