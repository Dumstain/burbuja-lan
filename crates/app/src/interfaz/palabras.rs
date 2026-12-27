//! Qué se lee arriba y qué dice el botón del centro, según el estado. Nunca afirma más de lo que el motor sabe.
use super::{escenario::adentro, identidad};
use comun::{
    Id,
    api::{Camino, Conexion, Entrada, Estado, Fase, Miembro, Presencia, Sala},
};
use textos::Frases;

/// La frase del techo.
pub fn frase(e: &Estado, t: &Frases) -> String {
    if !e.yo.nacido {
        return String::new();
    }
    if let Some(s) = &e.sala {
        return de_sala(e, s, t);
    }
    match e.red {
        Conexion::SinInternet => return t.sin_internet.into(),
        Conexion::Buscando => return t.conectando.into(),
        Conexion::Lista => {}
    }
    if e.amigos.is_empty() {
        return t.sin_amigos.into();
    }
    let abierta = |p: &Presencia| matches!(p, Presencia::Anfitrion { .. });
    if let Some(a) = e.amigos.iter().find(|a| abierta(&a.presencia)) {
        return t.burbuja_abierta(&identidad::llamar(e, a.id, t));
    }
    let mut aqui = e
        .amigos
        .iter()
        .filter(|a| a.presencia != Presencia::Dormido);
    match (aqui.next(), aqui.count()) {
        (None, _) => t.nadie_abierto.into(),
        (Some(a), 0) => t.aqui_uno(&identidad::llamar(e, a.id, t)),
        (Some(_), n) => t.aqui_varios(n as u32 + 1),
    }
}

fn de_sala(e: &Estado, s: &Sala, t: &Frases) -> String {
    match s.fase {
        Fase::Preparando => t.inflando.into(),
        Fase::Permiso => t.pidiendo_permiso().into(),
        _ if e.red == Conexion::SinInternet => t.sin_internet.into(),
        Fase::Tocando => t.tocaste(&identidad::en_medio(e, s.anfitrion, t)),
        Fase::Entrando => t.entrando(&identidad::en_medio(e, s.anfitrion, t)),
        Fase::SinTarjeta => t.no_se_ven.into(),
        Fase::Reconectando => t.reconectando.into(),
        Fase::Abierta if s.gente.is_empty() && s.soy_anfitrion => t.sala_lista.into(),
        Fase::Abierta => con_gente(e, s, t),
    }
}

fn con_gente(e: &Estado, s: &Sala, t: &Frases) -> String {
    let perdido = |m: &&Miembro| m.camino == Camino::Perdido;
    let quien = |m: &Miembro| identidad::en_medio(e, m.id, t);
    // Basta uno sin tarjeta, o que se perdió, para que «están en la misma red» sea mentira.
    let (fuera, juntos): (Vec<&Miembro>, Vec<&Miembro>) =
        (s.gente.iter()).partition(|m| !m.con_tarjeta || perdido(m));
    let sin_red = fuera.iter().find(|m| le_falta_red(m));
    match (fuera.as_slice(), sin_red) {
        ([], _) if s.ocultando_ip => t.misma_red_oculta.into(),
        ([], _) => t.misma_red.into(),
        ([_], Some(m)) => t.a_uno_le_falta_red(&quien(m)),
        _ if juntos.is_empty() => t.no_se_ven.into(),
        // Los demás siguen jugando: lo que importa es quién falta.
        ([primero, ..], _) => {
            let mut perdidos = fuera.iter().copied().filter(perdido);
            match (perdidos.next(), perdidos.count()) {
                (Some(m), 0) => t.se_perdio(&quien(m)),
                (Some(_), n) => t.se_perdieron(n as u32 + 1),
                (None, _) => match sin_red {
                    Some(m) => t.a_uno_le_falta_red(&quien(m)),
                    None => t.esperando_a(&quien(primero)),
                },
            }
        }
    }
}

/// Ya le llego, pero no ha activado la red. De quien apenas se conecta, o se perdió, todavía no se sabe.
pub fn le_falta_red(m: &Miembro) -> bool {
    !m.con_tarjeta && !matches!(m.camino, Camino::Buscando | Camino::Perdido)
}

/// Lo dijo, o ya abrió el juego. Quien abrió la burbuja no lo dice nunca.
pub fn esta_listo(m: &Miembro) -> bool {
    m.listo || (m.jugando && !m.anfitrion)
}

/// Lo que dejo si entro a la burbuja de `a`. Volver a la misma, o tocar en otra mientras espero, no es dejar nada.
pub fn lo_que_dejo(e: &Estado, a: Option<Id>, t: &Frases) -> Option<&'static str> {
    let s = e.sala.as_ref().filter(|s| Some(s.anfitrion) != a)?;
    if s.soy_anfitrion {
        Some(t.se_cerrara_tu_burbuja)
    } else {
        adentro(s).then_some(t.saldras_de_la_burbuja)
    }
}

/// Salir cierra mi burbuja, y hay gente adentro.
pub fn deja_a_alguien(e: &Estado) -> bool {
    let sala = e.sala.as_ref();
    sala.is_some_and(|s| s.soy_anfitrion && !s.gente.is_empty())
}

/// Quiénes se quedan sin burbuja si cierro la mía. Hasta tres por su nombre; si son más, dos y cuántos faltan.
pub fn se_quedan_sin_burbuja(e: &Estado, t: &Frases) -> String {
    let gente = e.sala.iter().flat_map(|s| &s.gente);
    let mut nombres: Vec<String> = gente.map(|m| identidad::llamar(e, m.id, t)).collect();
    if let [uno] = nombres.as_slice() {
        return t.se_queda_sin_burbuja(uno);
    }
    let sobran = if nombres.len() > 3 {
        let sobran = nombres.len() - 2;
        nombres.truncate(2);
        format!(" {}", t.y_mas(sobran as u32))
    } else {
        String::new()
    };
    t.se_quedan_sin_burbuja(&(nombres.join(", ") + &sobran))
}

/// El botón del centro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Central {
    AbrirBurbuja,
    ElegirJuego,
    Jugar(String),
    Esperando,
    /// Toqué y espero a que quien abrió la burbuja me deje pasar.
    Tocando,
    /// Voy entrando: todavía no se sabe si ahí hay juego.
    Conectando,
    EstoyListo,
    YaListo,
    Donde(String),
    /// Ya se mandó abrir mi juego y todavía no se ve.
    Abriendo,
    /// Tengo el mío abierto, lo haya abierto quien lo haya abierto.
    Jugando(String),
    /// El anfitrión ya empezó: abrir el mío.
    Abrir {
        juego: String,
        /// Al abrirlo ya se está en su partida.
        directo: bool,
        /// Hay a quién alcanzar.
        late: bool,
    },
    ActivarRed,
}

impl Central {
    pub fn de(e: &Estado) -> Central {
        let Some(s) = &e.sala else {
            return Central::AbrirBurbuja;
        };
        match s.fase {
            Fase::SinTarjeta => return Central::ActivarRed,
            Fase::Tocando => return Central::Tocando,
            Fase::Entrando => return Central::Conectando,
            _ => {}
        }
        match &s.juego {
            None if s.soy_anfitrion => Central::ElegirJuego,
            None => Central::Esperando,
            Some(j) if j.mio.is_none() => Central::Donde(j.nombre.clone()),
            Some(j) if j.abriendo => Central::Abriendo,
            Some(j) if j.abierto => Central::Jugando(j.nombre.clone()),
            Some(j) if s.soy_anfitrion => Central::Jugar(j.nombre.clone()),
            Some(j) if j.en_marcha => Central::Abrir {
                juego: j.nombre.clone(),
                directo: entra_directo(s),
                late: s.fase != Fase::Reconectando,
            },
            Some(_) if s.listo => Central::YaListo,
            Some(_) => Central::EstoyListo,
        }
    }

    /// Solo dice qué pasa: no hay nada que tocar.
    pub fn espera(&self) -> bool {
        matches!(
            self,
            Central::Esperando
                | Central::Tocando
                | Central::Conectando
                | Central::Abriendo
                | Central::Jugando(_)
        )
    }

    pub fn texto(&self, e: &Estado, t: &Frases) -> String {
        match self {
            Central::AbrirBurbuja => t.abrir_burbuja.into(),
            Central::ElegirJuego => t.elegir_juego.into(),
            Central::Jugar(j) => t.jugar(j),
            Central::Esperando => t.esperando_juego.into(),
            Central::Tocando => {
                let quien = e.sala.as_ref().map(|s| s.anfitrion);
                t.esperando_a(&quien.map_or(String::new(), |id| identidad::en_medio(e, id, t)))
            }
            Central::Conectando => t.conectando.into(),
            Central::EstoyListo => t.estoy_listo.into(),
            Central::YaListo => t.listo.into(),
            Central::Donde(j) => t.donde_esta(j),
            Central::Abriendo => t.abriendo.into(),
            Central::Jugando(j) => t.jugando_a(j),
            Central::Abrir { directo: true, .. } => t.entrar_a_la_partida.into(),
            Central::Abrir { juego, .. } => t.abrir_juego(juego),
            Central::ActivarRed => t.activar_red.into(),
        }
    }

    /// Lo mismo sin el nombre del juego, para cuando no cabe: «Jugar Reinos de Arena II: Edi…» no dice más que «Jugar».
    pub fn corto(&self, t: &Frases) -> Option<&'static str> {
        match self {
            Central::Jugar(_) => Some(t.jugar_corto),
            Central::Donde(_) => Some(t.donde_esta_corto),
            Central::Abrir { directo: false, .. } => Some(t.abrir_corto),
            _ => None,
        }
    }
}

/// Las 16 cifras de una persona, de cuatro en cuatro. Nada si no es un número: todavía se calcula, o es otra cosa.
pub fn numero(cifras: &str) -> Option<String> {
    let bueno = cifras.len() == 16 && cifras.bytes().all(|b| b.is_ascii_digit());
    let grupos: Vec<&str> = (0..4)
        .filter_map(|i| cifras.get(4 * i..4 * i + 4))
        .collect();
    bueno.then(|| grupos.join(" "))
}

fn entra_directo(s: &Sala) -> bool {
    let entrada = s.capsula.as_ref().map(|c| c.entrada);
    !s.soy_anfitrion && entrada == Some(Entrada::Directa)
}

/// La nota bajo el botón. Quien va a decir «a jugar» lee cuántos están listos; quien entra directo, que la partida tiene que
/// existir.
pub fn nota(e: &Estado, t: &Frases) -> Option<String> {
    let s = e.sala.as_ref()?;
    match Central::de(e) {
        Central::Abrir { directo: true, .. } => {
            Some(t.cuando_la_cree(&identidad::en_medio(e, s.anfitrion, t)))
        }
        Central::Jugar(_) if !s.gente.is_empty() => {
            let listos = s.gente.iter().filter(|m| esta_listo(m)).count();
            Some(t.listos(listos as u32, s.gente.len() as u32))
        }
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::api::{Idioma, JuegoEnSala, Motor};
    use mentira::Mentira;

    fn estado(escena: &str) -> Estado {
        (*Mentira::escena(escena).unwrap().estado()).clone()
    }
    fn t() -> &'static Frases {
        textos::para(Idioma::Es)
    }

    #[test]
    fn la_frase_de_cada_escena() {
        for (escena, dice) in [
            ("nacer", ""),
            ("casa-sola", "Agrega a un amigo o abre tu burbuja."),
            ("casa", "Valentina tiene su burbuja abierta."),
            ("preparando", "Inflando tu burbuja…"),
            ("sala-sola", "Tu burbuja está lista. Invita a alguien."),
            ("sala", "Están en la misma red."),
            ("sin-tarjeta", "Los juegos todavía no se ven entre sí."),
            ("reconectando", "Se cortó la conexión. Volviendo…"),
        ] {
            assert_eq!(frase(&estado(escena), t()), dice, "{escena}");
        }
        let mut e = estado("casa");
        e.amigos
            .retain(|a| !matches!(a.presencia, Presencia::Anfitrion { .. }));
        assert_eq!(frase(&e, t()), "2 amigos están aquí.");
        e.amigos.remove(0);
        assert_eq!(frase(&e, t()), "Diego está aquí.");
        e.amigos.remove(0);
        assert_eq!(frase(&e, t()), "Nadie más tiene Burbuja abierta.");
        e.red = Conexion::SinInternet;
        assert_eq!(frase(&e, t()), "No hay internet. Revisa tu conexión.");
    }

    #[test]
    fn con_uno_sin_tarjeta_se_dice_quien_y_nunca_que_estan_en_la_misma_red() {
        let no_se_ven = "Los juegos todavía no se ven entre sí.";
        let falta_diego = "A Diego le falta activar la red.";
        let con = |cambia: fn(&mut Vec<Miembro>)| {
            let mut e = estado("sala");
            cambia(&mut e.sala.as_mut().unwrap().gente);
            frase(&e, t())
        };
        let uno = con(|g| g[1].con_tarjeta = false);
        assert_eq!(uno, falta_diego);
        // Mientras otros sigan jugando juntos se dice quién falta, no que nadie se ve.
        let perdido = con(|g| g[1].camino = Camino::Perdido);
        assert_eq!(perdido, "Se perdió Diego. Volviendo…");
        let dos = con(|g| {
            g.iter_mut()
                .take(2)
                .for_each(|m| m.camino = Camino::Perdido)
        });
        assert_eq!(dos, "Se perdieron 2. Volviendo…");
        let y_otro = con(|g| (g[0].con_tarjeta, g[1].camino) = (false, Camino::Perdido));
        assert_eq!(y_otro, "Se perdió Diego. Volviendo…");
        let dos = con(|g| g[1..].iter_mut().for_each(|m| m.con_tarjeta = false));
        assert_eq!(dos, falta_diego);
        let llega = con(|g| (g[1].con_tarjeta, g[1].camino) = (false, Camino::Buscando));
        assert_eq!(llega, "Esperando a Diego…");
        let mut e = estado("sala");
        e.sala.as_mut().unwrap().ocultando_ip = true;
        let oculta = "Están en la misma red. Tu conexión está oculta y va más lenta.";
        assert_eq!(frase(&e, t()), oculta);
        // Y si no queda nadie, sí.
        let todos = con(|g| g.iter_mut().for_each(|m| m.camino = Camino::Perdido));
        assert_eq!(todos, no_se_ven);
        let todos = con(|g| g.iter_mut().for_each(|m| m.con_tarjeta = false));
        assert_eq!(todos, no_se_ven);
    }

    #[test]
    fn sin_internet_tambien_se_dice_dentro_de_la_sala() {
        for escena in ["sala", "sala-sola", "reconectando", "sin-tarjeta"] {
            let mut e = estado(escena);
            e.red = Conexion::SinInternet;
            let dice = "No hay internet. Revisa tu conexión.";
            assert_eq!(frase(&e, t()), dice, "{escena}");
        }
        // Lo que Windows está preguntando va primero.
        let mut e = estado("permiso");
        e.red = Conexion::SinInternet;
        assert_eq!(frase(&e, t()), t().pidiendo_permiso());
    }

    #[test]
    fn solo_entra_directo_el_invitado_que_tiene_la_capsula() {
        let mira = |e: &Estado| (Central::de(e).texto(e, t()), nota(e, t()));
        let directo = estado("entrar-directo");
        let espera = Some("Cuando Valentina ya la haya creado".to_string());
        assert_eq!(mira(&directo), ("Entrar a la partida".into(), espera));
        assert!(matches!(
            Central::de(&directo),
            Central::Abrir { late: true, .. }
        ));
        let abrir = ("Abrir Isla de Cubos".to_string(), None);
        assert_eq!(mira(&estado("falta-capsula")), abrir);

        // Antes de que el anfitrión empiece no hay partida a la que entrar.
        let mut e = directo.clone();
        let s = e.sala.as_mut().unwrap();
        s.juego.as_mut().unwrap().en_marcha = false;
        assert_eq!(mira(&e), ("Listo".into(), None));
        // Con el anfitrión caído el botón no apura a nadie.
        let mut e = directo.clone();
        e.sala.as_mut().unwrap().fase = Fase::Reconectando;
        assert!(matches!(
            Central::de(&e),
            Central::Abrir { late: false, .. }
        ));
        // A quien no ha dicho su nombre se le menciona igual.
        let mut e = directo;
        e.sala.as_mut().unwrap().nombre_anfitrion.clear();
        let anfitrion = e.sala.as_ref().unwrap().anfitrion;
        e.amigos.retain(|a| a.id != anfitrion);
        for m in &mut e.sala.as_mut().unwrap().gente {
            m.nombre.clear();
            m.numero.clear();
        }
        assert_eq!(
            nota(&e, t()).as_deref(),
            Some("Cuando alguien ya la haya creado")
        );
    }

    #[test]
    fn el_numero_se_lee_en_grupos_y_lo_raro_no_se_ensena() {
        let bien = numero("4539148803436467");
        assert_eq!(bien.as_deref(), Some("4539 1488 0343 6467"));
        for malo in [
            "",
            "abcdefgh",
            "453914880343646",
            "éééééééé",
            "45391488034364６7",
        ] {
            assert_eq!(numero(malo), None, "{malo}");
        }
    }

    #[test]
    fn mientras_me_abren_dice_a_quien_espero() {
        use comun::api::Orden;
        let m = Mentira::escena("casa").unwrap();
        let de = m.estado().amigos[2].id;
        m.mandar(Orden::Entrar(de));
        let central = Central::de(&m.estado());
        assert_eq!(central.texto(&m.estado(), t()), "Esperando a Valentina…");
        assert!(central.espera());
        m.avanzar(std::time::Duration::from_secs(3));
        assert_eq!(Central::de(&m.estado()), Central::Conectando);
    }

    /// Quien ya abrió el juego está más que listo, aunque no lo haya dicho.
    #[test]
    fn el_que_ya_juega_cuenta_como_listo() {
        let mut e = estado("juego");
        let gente = &mut e.sala.as_mut().unwrap().gente;
        (gente[0].jugando, gente[2].jugando) = (true, true);
        assert!(gente[0].listo && !gente[2].listo);
        assert_eq!(nota(&e, t()).as_deref(), Some("3 de 3 listos"));
    }

    /// La tabla de geles de la sala, renglón por renglón.
    #[test]
    fn el_gel_de_cada_situacion() {
        let mut e = estado("sala");
        let dice = |e: &Estado| Central::de(e).texto(e, t());
        assert_eq!(dice(&estado("casa")), "Abrir mi burbuja");
        assert_eq!(dice(&e), "Elegir juego");
        assert_eq!(nota(&e, t()), None);
        assert_eq!(dice(&estado("juego")), "Jugar Cometa");
        assert_eq!(
            nota(&estado("juego"), t()).as_deref(),
            Some("2 de 3 listos")
        );

        let s = e.sala.as_mut().unwrap();
        s.soy_anfitrion = false;
        assert_eq!(dice(&e), "Esperando el juego");
        let mut pon = |mio: Option<&str>, en_marcha, abierto, listo| {
            let s = e.sala.as_mut().unwrap();
            s.juego = Some(JuegoEnSala {
                nombre: "Cometa".into(),
                mio: mio.map(Into::into),
                capsula: None,
                en_marcha,
                abriendo: false,
                abierto,
            });
            s.listo = listo;
            (Central::de(&e), dice(&e), nota(&e, t()))
        };
        assert_eq!(pon(None, true, false, false).1, "¿Dónde está Cometa?");
        assert_eq!(pon(Some("b"), false, false, false).1, "Estoy listo");
        let listo = pon(Some("b"), false, false, true);
        assert_eq!((listo.1.as_str(), listo.2), ("Listo", None));
        let abre = pon(Some("b"), true, false, true);
        let abrir = |late| Central::Abrir {
            juego: "Cometa".into(),
            directo: false,
            late,
        };
        assert_eq!(abre.0, abrir(true));
        assert_eq!(abre.1, "Abrir Cometa");
        // Lo abrí por fuera y nadie ha dicho «a jugar»: estoy jugando igual.
        for (anfitrion, listo) in [(true, false), (false, false), (false, true)] {
            let mut e = estado("juego");
            let s = e.sala.as_mut().unwrap();
            (s.soy_anfitrion, s.listo) = (anfitrion, listo);
            let j = s.juego.as_mut().unwrap();
            (j.abierto, j.en_marcha) = (true, false);
            let central = Central::de(&e);
            assert_eq!(central.texto(&e, t()), "Jugando Cometa");
            assert!(central.espera() && nota(&e, t()).is_none());
        }
        // En plena partida y ya abierto no hay nada que tocar, y no se cuenta quién está listo.
        for anfitrion in [false, true] {
            e.sala.as_mut().unwrap().soy_anfitrion = anfitrion;
            for (abriendo, abierto, dice) in
                [(true, false, "Abriendo…"), (false, true, "Jugando Cometa")]
            {
                let j = e.sala.as_mut().unwrap().juego.as_mut().unwrap();
                (j.abriendo, j.abierto) = (abriendo, abierto);
                let central = Central::de(&e);
                assert_eq!(central.texto(&e, t()), dice);
                assert!(central.espera() && nota(&e, t()).is_none(), "{dice}");
            }
        }
        // Sin tarjeta manda sobre todo lo demás.
        assert_eq!(dice(&estado("sin-tarjeta")), "Activar la red");
    }
}
