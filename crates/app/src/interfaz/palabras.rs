//! Qué se lee arriba y qué dice el botón del centro, según el estado. Nunca afirma más de lo que el motor sabe.
use super::{
    escenario::adentro,
    identidad,
    partida::{self, Chico, Sigue},
};
use comun::{
    Id,
    api::{Camino, Conexion, Emulador, Entrada, Estado, Fase, Juego, Miembro, Presencia, Sala},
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

/// Lo dijo, o ya abrió el juego.
pub fn esta_listo(m: &Miembro) -> bool {
    m.listo || m.jugando
}

pub fn aloja(s: &Sala, id: Id) -> bool {
    s.aloja.is_some_and(|a| a.quien == id)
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

/// Quiénes se quedan sin burbuja si cierro la mía.
pub fn se_quedan_sin_burbuja(e: &Estado, t: &Frases) -> String {
    let gente = e.sala.iter().flat_map(|s| &s.gente);
    let gente: Vec<Id> = gente.map(|m| m.id).collect();
    match gente.as_slice() {
        [uno] => t.se_queda_sin_burbuja(&identidad::llamar(e, *uno, t)),
        varios => t.se_quedan_sin_burbuja(&nombres(e, varios, t)),
    }
}

/// Hasta tres por su nombre; si son más, dos y cuántos faltan.
pub fn nombres(e: &Estado, de: &[Id], t: &Frases) -> String {
    let dichos = if de.len() > 3 { 2 } else { de.len() };
    let nombres: Vec<String> = (de[..dichos].iter())
        .map(|id| identidad::llamar(e, *id, t))
        .collect();
    let nombres = nombres.join(", ");
    match de.len() - dichos {
        0 => nombres,
        sobran => format!("{nombres} {}", t.y_mas(sobran as u32)),
    }
}

/// Lo que el botón del centro recuerda de antes.
#[derive(Clone, Copy, Default)]
pub struct Antes {
    /// Quien aloja lleva un rato sin contestar, y se puede entrar igual.
    pub tarda: bool,
    /// Podía alojar justo antes del corte. Mientras vuelve no se puede, pero el botón no cambia de oficio.
    pub podia: bool,
}

/// El botón del centro.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Central {
    AbrirBurbuja,
    ElegirJuego,
    /// Nadie aloja todavía y puedo hacerlo yo.
    Alojar,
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
    /// Tengo el mío abierto, lo haya abierto quien lo haya abierto, y no puedo alojar.
    Jugando(String),
    /// Esa persona aloja y su juego todavía no contesta.
    Creando(Id),
    /// Ya hay partida: abrir el mío.
    Abrir {
        juego: String,
        /// Quién la aloja.
        de: Id,
        /// Al abrirlo ya se está en su partida.
        directo: bool,
        /// Hay a quién alcanzar. Si se perdió, espera apagado a que vuelva.
        late: bool,
    },
    ActivarRed,
    // --- Con el emulador que maneja Burbuja ---
    AbriendoSala(Emulador),
    /// Burbuja me está metiendo en la sala de esa persona.
    Entrando(Id),
    /// Alojo, y empieza cuando yo toque.
    Empezar {
        /// Ya se jugó.
        otra: bool,
        /// Hay con quién, y a nadie le falta nada.
        ya: bool,
    },
    Empezando,
    /// Estoy en la sala de esa persona.
    EsperoQueEmpiece(Id),
    /// El que tengo no sirve aquí.
    ElegirArchivo(Sigue),
    /// Tropezó, y se vuelve a intentar.
    OtraVez(Sigue),
}

impl Central {
    pub fn de(e: &Estado, antes: Antes) -> Central {
        let Some(s) = &e.sala else {
            return Central::AbrirBurbuja;
        };
        match s.fase {
            Fase::SinTarjeta => return Central::ActivarRed,
            Fase::Tocando => return Central::Tocando,
            Fase::Entrando => return Central::Conectando,
            _ => {}
        }
        let j = match &s.juego {
            None if s.soy_anfitrion => return Central::ElegirJuego,
            None => return Central::Esperando,
            Some(j) if j.mio.is_none() || perdido(e).is_some() => {
                // Lo que se busca es el emulador, no la cápsula ni el juego.
                let suyo = s.piloto.as_ref().map(|p| p.emulador.nombre().into());
                return Central::Donde(suyo.unwrap_or_else(|| j.nombre.clone()));
            }
            Some(j) => j,
        };
        let piloto = s.piloto.as_ref();
        if let Some(suyo) = piloto.and_then(|p| partida::central(e, s, p, j)) {
            return suyo;
        }
        if j.abriendo {
            return Central::Abriendo;
        }
        let podia = antes.podia && s.fase == Fase::Reconectando;
        match s.aloja {
            None if s.puedo_alojar || podia => Central::Alojar,
            _ if j.abierto => Central::Jugando(j.nombre.clone()),
            None if !j.en_marcha && s.listo => Central::YaListo,
            None if !j.en_marcha => Central::EstoyListo,
            // Ya me toca a mí, y mi juego todavía no se ve.
            Some(a) if a.quien == e.yo.id => Central::Abriendo,
            Some(a) if !a.lista && !antes.tarda => Central::Creando(a.quien),
            a => {
                // Si nadie lo dice, es quien abrió la burbuja.
                let de = a.map_or(s.anfitrion, |a| a.quien);
                Central::Abrir {
                    juego: j.nombre.clone(),
                    de,
                    directo: entra_directo(s),
                    late: alcanzo(s, de),
                }
            }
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
                | Central::Creando(_)
                | Central::Abrir { late: false, .. }
                | Central::AbriendoSala(_)
                | Central::Entrando(_)
                | Central::Empezar { ya: false, .. }
                | Central::Empezando
                | Central::EsperoQueEmpiece(_)
        )
    }

    pub fn texto(&self, e: &Estado, t: &Frases) -> String {
        match self {
            Central::AbrirBurbuja => t.abrir_burbuja.into(),
            Central::ElegirJuego => t.elegir_juego.into(),
            Central::Alojar => t.alojar.into(),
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
            Central::Creando(quien) => t.creando(&identidad::llamar(e, *quien, t)),
            Central::Abrir {
                juego,
                directo: false,
                ..
            } => t.abrir_juego(juego),
            Central::Abrir { de, .. } => t.entrar_con(&identidad::en_medio(e, *de, t)),
            Central::ActivarRed => t.activar_red.into(),
            Central::AbriendoSala(emulador) => t.abriendo_la_sala(emulador.nombre()),
            Central::Entrando(quien) => t.entrando_con(&identidad::en_medio(e, *quien, t)),
            Central::Empezar { otra: false, .. } => t.empezar.into(),
            Central::Empezar { .. } => t.empezar_otra_vez.into(),
            Central::Empezando => t.empezando.into(),
            Central::EsperoQueEmpiece(quien) => {
                t.esperando_que_empiece(&identidad::en_medio(e, *quien, t))
            }
            Central::ElegirArchivo(_) => t.elegir_mi_juego.into(),
            Central::OtraVez(_) => t.volver_a_intentar.into(),
        }
    }

    /// Lo mismo sin el nombre, para cuando no cabe: «Abrir Reinos de Arena II: Edi…» no dice más que «Abrir».
    pub fn corto(&self, t: &Frases) -> Option<&'static str> {
        match self {
            Central::Donde(_) => Some(t.donde_esta_corto),
            Central::Jugando(_) => Some(t.jugando_corto),
            Central::Creando(_) => Some(t.creando_corto),
            Central::Abrir { directo: true, .. } => Some(t.entrar_a_la_partida),
            Central::Abrir { .. } => Some(t.abrir_corto),
            Central::Entrando(_) => Some(t.entrando_corto),
            Central::EsperoQueEmpiece(_) => Some(t.esperando_corto),
            _ => None,
        }
    }

    /// Lo que va en el renglón bajo el botón, de lo más a lo menos importante: se lee lo que quepa.
    pub fn notas(&self, e: &Estado, t: &Frases, cabe: bool) -> Vec<String> {
        let nota = self.nota(e, t, cabe);
        match partida::notas(self, e, t) {
            None => nota.into_iter().collect(),
            // Si no cupo de quién es la partida, eso va primero.
            Some(suyas) => {
                let de_quien = nota.filter(|_| *self != Central::Alojar);
                de_quien.into_iter().chain(suyas).collect()
            }
        }
    }

    /// `cabe`: el botón ya dice de quién es la partida.
    fn nota(&self, e: &Estado, t: &Frases, cabe: bool) -> Option<String> {
        let s = e.sala.as_ref()?;
        let dice = |frase: fn(&Frases, &str) -> String, quien| {
            Some(frase(t, &identidad::sin_confundir(e, quien, t)))
        };
        let no_basta = |quien| !cabe || identidad::si_se_confunde(e, quien).is_some();
        match *self {
            // El servidor de la cápsula corre en mi PC: aquí nadie más la puede alojar.
            Central::Alojar if con_servidor(s) => {
                let listos = s.gente.iter().filter(|m| esta_listo(m)).count();
                (!s.gente.is_empty()).then(|| t.listos(listos as u32, s.gente.len() as u32))
            }
            Central::Alojar => Some(t.alojar_explicado.into()),
            Central::Jugando(_) => match s.aloja {
                Some(a) if a.quien != e.yo.id => dice(Frases::la_partida_es_de, a.quien),
                None if s.cierra_para_alojar => Some(t.cierra_para_alojar.into()),
                _ => None,
            },
            // Todavía no contesta: la partida tiene que existir.
            Central::Abrir {
                directo: true, de, ..
            } if !s.aloja.is_some_and(|a| a.lista) => dice(Frases::cuando_la_cree, de),
            Central::Abrir { directo, de, .. } if !directo || no_basta(de) => {
                dice(Frases::la_partida_es_de, de)
            }
            Central::Creando(quien)
            | Central::Entrando(quien)
            | Central::EsperoQueEmpiece(quien)
                if no_basta(quien) =>
            {
                dice(Frases::la_partida_es_de, quien)
            }
            _ => None,
        }
    }

    /// El botón chico junto a la nota.
    pub fn chico(&self, e: &Estado) -> Option<Chico> {
        partida::chico(self, e).or_else(|| self.con_listo(e).then_some(Chico::Listo))
    }

    /// Mientras nadie aloja, decir que estoy listo va aparte. Quien ya abrió su juego no tiene que decirlo, y en un emulador que maneja Burbuja
    /// se ve al entrar.
    fn con_listo(&self, e: &Estado) -> bool {
        let abierto = |s: &Sala| s.juego.as_ref().is_some_and(|j| j.abierto);
        let sala = e.sala.as_ref();
        let sala = sala.filter(|s| !abierto(s) && s.piloto.is_none());
        *self == Central::Alojar && sala.is_some_and(|s| !s.gente.is_empty())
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

/// El de la sala, si es uno de los míos que no se encuentra. Con él abierto no hace falta saber dónde está.
pub fn perdido(e: &Estado) -> Option<&Juego> {
    let puesto = e.sala.as_ref()?.juego.as_ref();
    let mio = puesto.filter(|j| !j.abierto && !j.abriendo)?.mio.as_ref()?;
    e.juegos.iter().find(|j| j.id == *mio && j.falta)
}

/// Esa persona está ahí. Si se perdió, o es quien abrió la burbuja y estoy volviendo, no hay a quién llegar.
pub fn alcanzo(s: &Sala, quien: Id) -> bool {
    let volviendo = s.fase == Fase::Reconectando && quien == s.anfitrion;
    let perdido = |m: &Miembro| m.id == quien && m.camino == Camino::Perdido;
    !volviendo && !s.gente.iter().any(perdido)
}

pub fn entra_directo(s: &Sala) -> bool {
    s.capsula
        .as_ref()
        .is_some_and(|c| c.entrada == Entrada::Directa)
}

fn con_servidor(s: &Sala) -> bool {
    s.capsula.as_ref().is_some_and(|c| c.servidor.is_some())
}

#[cfg(test)]
#[path = "palabras_pruebas.rs"]
mod pruebas;
