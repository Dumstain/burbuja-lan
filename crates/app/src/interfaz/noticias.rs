//! Lo que pasó desde la última vez: qué suena, qué se avisa y a quién hay que ir a ver.
use super::{
    Interfaz, OLVIDA,
    escenario::{Quien, adentro},
    hojas::pedirla,
    identidad::{en_medio, llamar, nombre, numero, se_conoce},
    mandados::Asunto,
    palabras::aloja,
    partida::{self, Llama},
    servicios::Copia,
};
use crate::{
    iconos::Icono,
    piezas::{Clase, Oferta},
};
use comun::{
    Id as Persona,
    api::{
        Ajustes, CapsulaEnSala, Codigo, Entrada, Estado, Idioma, Motivo, Orden, Problema, Suceso,
    },
};
use eframe::egui::Context;
use sonido::Sonido;
use textos::Frases;

/// Un amigo recién agregado suele llegar también como recién despierto: dos cosas de la misma persona tan seguidas suenan
/// una sola vez.
const SEGUIDO: f64 = 1.;

#[derive(Default)]
pub struct Recientes {
    /// De quién sonó algo hace poco, y cuándo.
    de: Vec<(Persona, f64)>,
    /// Quién más empezó a alojar estando yo adentro, y cuándo.
    aloja: Option<(Persona, f64)>,
}

impl Recientes {
    /// Despertar no calla a lo que venga: quien se conecta para invitarme tiene que sonar.
    fn es_nuevo(&mut self, s: &Suceso, ahora: f64) -> bool {
        let hace_poco = |cuando: f64| ahora - cuando < SEGUIDO;
        let Some(de) = de_quien(s) else {
            // «A jugar» llega pegado a quien empieza a alojar.
            return *s != Suceso::AJugar || !self.aloja.is_some_and(|(_, t)| hace_poco(t));
        };
        self.de.retain(|(_, cuando)| hace_poco(*cuando));
        let nuevo = !self.de.iter().any(|(quien, _)| *quien == de);
        if nuevo && !matches!(s, Suceso::Desperto(_)) {
            self.de.push((de, ahora));
        }
        nuevo
    }
    pub fn vi_empezar(&self, quien: Persona) -> bool {
        self.aloja.is_some_and(|(de, _)| de == quien)
    }
}

fn de_quien(s: &Suceso) -> Option<Persona> {
    match s {
        Suceso::SolicitudDe(de)
        | Suceso::InvitacionDe(de)
        | Suceso::Toco(de)
        | Suceso::AmigoNuevo(de)
        | Suceso::Entro(de)
        | Suceso::Salio(de)
        | Suceso::Desperto(de)
        | Suceso::Aloja(de)
        | Suceso::Comparte(de)
        | Suceso::Dijo { de, .. } => Some(*de),
        Suceso::AJugar | Suceso::Revento { .. } => None,
    }
}

/// Lo que un aviso espera que la persona conteste, en el orden en que se atiende.
#[derive(Clone, Debug, PartialEq)]
pub enum Pregunta {
    /// El Escudo calló a un programa que ya corría al entrar: si es el juego, hay que dejarlo pasar.
    Programa(String),
    /// Lo que el emulador que maneja Burbuja le está preguntando a la persona.
    DiceElEmulador(String),
    /// En ese emulador solo se ve el juego de la partida. Se dice una vez en la vida.
    SoloEseJuego,
    /// Esa persona me pide esta cápsula, que es la mía.
    LaPiden(Persona, String),
    /// Con esta cápsula entraría directo, y aquí no está.
    Capsula(String),
    /// Un corte dejó puesta la regla del firewall.
    Restos,
    /// Se publicó una Burbuja más nueva: qué dice depende de cómo va.
    Version,
    /// Va oculto desde la 0.1.0, que no decía que puede ser más lento.
    Oculta,
    /// La copia del menú Inicio es más vieja que esta.
    Copia,
}
impl Pregunta {
    fn de_sala(&self) -> bool {
        matches!(
            self,
            Pregunta::Programa(_)
                | Pregunta::DiceElEmulador(_)
                | Pregunta::LaPiden(..)
                | Pregunta::Capsula(_)
        )
    }
}

/// Puedo compartirle la de mi burbuja, y no la tiene.
fn le_falta(c: &CapsulaEnSala, de: Persona) -> bool {
    let r = c.reparto.as_ref().filter(|r| !r.ofrecida);
    r.is_some_and(|r| !r.tienen.contains(&de) && !r.no_pueden.contains(&de))
}

/// Pedirla es decirlo en la burbuja, y cada Burbuja lo dice en el idioma de su dueño.
fn me_la_pide(e: &Estado, de: Persona, dice: &str) -> Option<Pregunta> {
    let c = e.sala.as_ref()?.capsula.as_ref()?;
    let mut idiomas = [Idioma::Es, Idioma::En].into_iter();
    let pide = idiomas.any(|i| textos::para(i).me_la_compartes(&c.nombre) == dice);
    (pide && le_falta(c, de)).then(|| Pregunta::LaPiden(de, c.id.clone()))
}

impl Interfaz {
    /// Lo que ocurre en un instante: sonidos, globos y avisos.
    pub(super) fn paso(&mut self, ctx: &Context, ahora: f64, s: Suceso, e: &Estado, t: &Frases) {
        // Con una hoja encima las tarjetas no se ven: quien llama se anuncia arriba.
        let tapado = self.hojas.cual().is_some();
        let lado = de_quien(&s).map_or(0., |de| self.mundo.lado(de));
        let suena = self.recientes.es_nuevo(&s, ahora);
        let mut suena = |s: Sonido| {
            if suena {
                self.sonidos.push((s, lado));
            }
        };
        let mut llama = |de: Persona, frase: &dyn Fn(&str) -> String| {
            self.atencion = true;
            if tapado && se_conoce(e, de) {
                self.avisos
                    .decir(ctx, frase(&llamar(e, de, t)), Clase::Normal);
            }
        };
        match s {
            Suceso::SolicitudDe(de) => {
                suena(Sonido::Invitacion);
                llama(de, &|n| t.quiere_agregarte(n));
            }
            Suceso::InvitacionDe(de) => {
                suena(Sonido::Invitacion);
                llama(de, &|n| t.te_invita(n));
            }
            Suceso::Toco(de) => {
                suena(Sonido::Toque);
                llama(de, &|n| t.quiere_entrar(n));
                // Con la ventana guardada nadie los recoge.
                if self.golpes.len() < 16 {
                    self.golpes.push(de);
                }
            }
            Suceso::AmigoNuevo(de) => {
                suena(Sonido::Entrar);
                if se_conoce(e, de) {
                    let dice = t.aqui_uno(&llamar(e, de, t));
                    self.avisos.decir(ctx, dice, Clase::Bien);
                }
            }
            Suceso::Entro(_) => suena(Sonido::Entrar),
            Suceso::Salio(_) => suena(Sonido::Salir),
            Suceso::AJugar => suena(Sonido::Jugar),
            // Cuando alojo yo suena «a jugar».
            Suceso::Aloja(de) if de == e.yo.id => {}
            Suceso::Aloja(de) => {
                suena(Sonido::Invitacion);
                self.recientes.aloja = Some((de, ahora));
            }
            Suceso::Comparte(de) => {
                suena(Sonido::Invitacion);
                let oferta = e.sala.as_ref().and_then(|s| s.oferta.as_ref());
                let capsula = oferta.map_or("", |o| &o.nombre);
                llama(de, &|n| t.comparte(n, capsula));
            }
            Suceso::Desperto(_) => suena(Sonido::Despertar),
            Suceso::Dijo { de, texto } => {
                let (quien, como) = if de == e.yo.id {
                    (Quien::Yo, Sonido::Gota)
                } else {
                    (Quien::Persona(de), Sonido::Mensaje)
                };
                suena(como);
                // Lo dicho se va en unos segundos. Se le llama una vez, aunque insista.
                if let Some(p) = me_la_pide(e, de, &texto).filter(|p| !self.piden.contains(p)) {
                    self.atencion = true;
                    self.piden.push(p);
                }
                self.mundo.dijo(quien, texto, ahora);
            }
            Suceso::Revento { por } => {
                suena(Sonido::Reventar);
                let me_salgo = std::mem::take(&mut self.me_salgo);
                match por {
                    // Si además quedó como problema, se dice una sola vez, abajo.
                    Some(c) if e.problema.as_ref().is_some_and(|p| p.codigo == c) => {}
                    Some(c) => {
                        let e = &self.visto;
                        let dato = e.sala.as_ref().and_then(|s| {
                            let suyo = nombre(e, s.anfitrion).map(str::to_owned);
                            suyo.or_else(|| numero(e, s.anfitrion))
                        });
                        let p = Problema { codigo: c, dato };
                        self.avisos.decir(ctx, t.problema(&p), Clase::Mal);
                    }
                    None if !me_salgo => self.avisos.decir(ctx, t.reventada, Clase::Normal),
                    None => {}
                }
            }
        }
    }

    /// Lo que se nota comparando el estado con el anterior.
    pub(super) fn cambio(&mut self, ctx: &Context, ahora: f64, e: &Estado, t: &Frases) {
        let antes = self.visto.clone();
        let dentro = |e: &Estado| e.sala.as_ref().is_some_and(adentro);
        if dentro(e) && !dentro(&antes) {
            self.sonidos.push((Sonido::Inflar, 0.));
            self.me_salgo = false;
            self.recientes.aloja = None;
        }
        if let (Some(a), Some(b)) = (&antes.sala, &e.sala) {
            // Quien ya estaba listo cuando entré, o llegó así, no acaba de decirlo.
            let esperaba = |id| a.gente.iter().any(|m| m.id == id && !m.listo);
            let nuevo = b.gente.iter().any(|m| m.listo && esperaba(m.id));
            if nuevo || (b.listo && !a.listo) {
                self.sonidos.push((Sonido::Listo, 0.));
            }
            for p in &b.escudo.bloqueados_por_windows {
                if !a.escudo.bloqueados_por_windows.contains(p) {
                    let programa = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
                    let (dice, arregla) = (
                        t.firewall_bloquea(&programa),
                        t.firewall_se_arregla(&programa),
                    );
                    let dice = format!("{dice} {arregla}");
                    self.avisos.decir(ctx, dice, Clase::Mal);
                }
            }
        }
        // Está viendo la ventana del emulador, y aquí hay algo que hacer.
        if let Some(l) = partida::llama(e).filter(|l| partida::llama(&antes) != Some(*l)) {
            self.atencion = true;
            let suena = match l {
                Llama::PuedoEmpezar => Sonido::Listo,
                Llama::MeFalta | Llama::Tropezo => Sonido::Error,
            };
            self.sonidos.push((suena, 0.));
        }
        let pregunta = partida::lo_que_pregunta(e);
        self.contestadas.retain(|p| match p {
            Pregunta::DiceElEmulador(q) => Some(q.as_str()) == pregunta,
            _ => true,
        });
        let donde = |e: &Estado| e.sala.as_ref().map(|s| s.anfitrion);
        if donde(e) != donde(&antes) {
            self.contestadas.retain(|p| !p.de_sala());
            self.piden.clear();
        }
        if !e.restos {
            self.contestadas.retain(|p| *p != Pregunta::Restos);
        }
        if e.problema != antes.problema {
            self.olvidar_problema = None;
            if let Some(p) = &e.problema {
                // Puede estar viendo cómo se actualiza su juego, y no esta ventana.
                self.atencion |= matches!(
                    p.codigo,
                    Codigo::JuegoTarda | Codigo::CerroLaPartida | Codigo::SeCortoLaPartida
                );
                self.quejarse(ctx, &t.problema(p));
                self.olvidar_problema = Some(ahora + OLVIDA);
            }
        }
        if self.olvidar_problema.is_some_and(|h| ahora > h) {
            self.olvidar_problema = None;
            self.mandar(Orden::OlvidarProblema, Asunto::Nada);
        }
        if e.yo.nacido && self.nacer.take().is_some() && self.instalar {
            self.instalar = false;
            self.instalarse(ctx);
        }
    }

    /// La persona está en otra cosa: una hoja, alguien que llama, lo que está diciendo.
    pub(super) fn estorba(&self) -> bool {
        let puestos = &self.mundo.ahora.puestos;
        let hablo = self.mundo.dichos.iter().any(|d| d.de == Quien::Yo);
        self.hojas.cual().is_some()
            || puestos.iter().any(|p| p.llama.is_some())
            || self.decir.abierto()
            || (hablo && self.mundo.ahora.abierta)
    }

    /// Pone el aviso que toca, si lo hay y nada le estorba. Lo que la persona ya contestó no se le vuelve a decir.
    pub(super) fn preguntar_lo_que_toque(&mut self, ctx: &Context) {
        self.pregunta = if self.estorba() {
            None
        } else {
            self.que_preguntar()
        };
        let oferta = self.pregunta.as_ref().map(|p| self.oferta(p));
        self.avisos.preguntar(ctx, oferta);
    }

    fn que_preguntar(&self) -> Option<Pregunta> {
        let e = &self.visto;
        let mut esperan = vec![];
        if let Some(s) = e.sala.as_ref().filter(|s| adentro(s)) {
            let pregunta = partida::lo_que_pregunta(e);
            esperan.extend(pregunta.map(|p| Pregunta::DiceElEmulador(p.into())));
            if !s.juego.as_ref().is_some_and(|j| j.abierto) {
                let calladas = s.escudo.puertas.iter().filter(|p| {
                    p.motivo == Motivo::Antes
                        && p.tocada
                        && !p.abierta
                        && !p.programa.trim().is_empty()
                });
                esperan.extend(calladas.map(|p| Pregunta::Programa(p.programa.clone())));
                // El que se está leyendo no se cambia porque otro programa también haya hablado.
                esperan.sort_by_key(|p| Some(p) != self.pregunta.as_ref());
            }
            let nuevo = partida::abrio_la_sala(e) && !e.ajustes.leyo_piloto;
            esperan.extend(nuevo.then_some(Pregunta::SoloEseJuego));
            let capsula = s.capsula.as_ref();
            let espera = |p: &&Pregunta| match p {
                Pregunta::LaPiden(de, id) => {
                    capsula.is_some_and(|c| c.id == *id && le_falta(c, *de))
                        && s.gente.iter().any(|m| m.id == *de)
                }
                _ => false,
            };
            esperan.extend(self.piden.iter().filter(espera).cloned());
            // Si me la comparten ya lo dice su tarjeta, y quien dijo «Ahora no» ya contestó.
            let capsula = capsula.filter(|_| s.oferta.is_none());
            let falta = capsula.filter(|c| c.entrada == Entrada::FaltaCapsula);
            esperan.extend(falta.map(|c| Pregunta::Capsula(c.id.clone())));
        }
        if e.sala.is_none() {
            esperan.extend(e.restos.then_some(Pregunta::Restos));
            esperan.extend(self.novedad.hay().then_some(Pregunta::Version));
            let sin_saber = e.ajustes.ocultar_ip && !e.ajustes.conoce_oculta;
            esperan.extend(sin_saber.then_some(Pregunta::Oculta));
            esperan.extend((self.copia == Copia::Vieja).then_some(Pregunta::Copia));
        }
        esperan.into_iter().find(|p| !self.contestadas.contains(p))
    }

    fn oferta(&self, p: &Pregunta) -> Oferta {
        let (e, t) = (&self.visto, self.frases());
        let sala = e.sala.as_ref();
        let capsula = sala.and_then(|s| s.capsula.as_ref());
        let capsula = capsula.map_or("", |c| c.nombre.as_str());
        let piloto = sala.and_then(|s| s.piloto.as_ref());
        let emulador = piloto.map_or("", |p| p.emulador.nombre());
        let (texto, boton) = match p {
            Pregunta::Version => return self.novedad.oferta(t),
            Pregunta::Programa(programa) => {
                (t.la_sala_no_ve(programa), t.dejar_pasar_programa.into())
            }
            Pregunta::DiceElEmulador(pregunta) => {
                // Puede traer renglones y sangrías.
                let pregunta: Vec<&str> = pregunta.split_whitespace().collect();
                let dice = t.pregunta_esto(emulador, &pregunta.join(" "));
                (dice, t.entendido.into())
            }
            Pregunta::SoloEseJuego => (t.solo_ese_juego(emulador), t.entendido.into()),
            Pregunta::LaPiden(de, _) => (
                t.te_la_piden(&llamar(e, *de, t), capsula),
                t.compartir_con_todos.into(),
            ),
            Pregunta::Capsula(_) => {
                let de = sala.map_or(String::new(), |s| en_medio(e, s.anfitrion, t));
                let dice = if sala.is_some_and(|s| aloja(s, e.yo.id)) {
                    t.te_falta_para_alojar(capsula)
                } else {
                    t.te_falta_capsula(capsula)
                };
                (dice, t.pedirsela(&de))
            }
            Pregunta::Restos => (t.restos.into(), t.quitar_restos.into()),
            Pregunta::Oculta => (t.vas_oculta.into(), t.pasar_a_rapida.into()),
            Pregunta::Copia => (t.copia_vieja.into(), t.actualizar_copia.into()),
        };
        Oferta {
            icono: Icono::Atencion,
            texto,
            boton: Some(boton),
            cerrar: t.cerrar,
        }
    }

    pub(super) fn contesto_aviso(&mut self, ctx: &Context, si: bool) {
        let Some(p) = self.pregunta.take() else {
            return;
        };
        // Esta se guarda un día, no hasta que se cierre Burbuja.
        if p == Pregunta::Version {
            return self.contesto_novedad(ctx, si);
        }
        self.contestadas.push(p.clone());
        if p == Pregunta::Oculta {
            // Cerrarlo es «ya lo sé»: queda guardado y no se vuelve a preguntar otro día.
            let ajustes = Ajustes {
                ocultar_ip: !si,
                conoce_oculta: true,
                ..self.visto.ajustes.clone()
            };
            return self.mandar(Orden::Ajustar(ajustes), Asunto::Nada);
        }
        if p == Pregunta::SoloEseJuego {
            let ajustes = Ajustes {
                leyo_piloto: true,
                ..self.visto.ajustes.clone()
            };
            return self.mandar(Orden::Ajustar(ajustes), Asunto::Nada);
        }
        if !si {
            return;
        }
        match p {
            Pregunta::Version | Pregunta::SoloEseJuego | Pregunta::DiceElEmulador(_) => {}
            Pregunta::Programa(programa) => {
                self.mandar(Orden::PasarPrograma { programa }, Asunto::Nada)
            }
            Pregunta::LaPiden(..) => self.mandar(Orden::CompartirCapsula, Asunto::Nada),
            Pregunta::Capsula(_) => {
                let (orden, asunto) = pedirla(&self.visto, self.frases());
                self.mandar(orden, asunto);
            }
            Pregunta::Restos => self.mandar(Orden::LimpiarRestos, Asunto::Nada),
            Pregunta::Oculta => {}
            Pregunta::Copia => self.instalarse(ctx),
        }
    }
}
