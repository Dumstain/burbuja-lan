//! Lo que pasó desde la última vez: qué suena, qué se avisa y a quién hay que ir a ver.
use super::{
    Interfaz, OLVIDA,
    escenario::{Quien, adentro},
    hojas::Hoja,
    identidad::{llamar, nombre, numero, se_conoce},
    mandados::Asunto,
    servicios::Copia,
};
use crate::{
    iconos::Icono,
    piezas::{Clase, Oferta},
};
use comun::{
    Id as Persona,
    api::{Ajustes, Entrada, Estado, Motivo, Orden, Problema, Suceso},
};
use eframe::egui::Context;
use sonido::Sonido;
use textos::Frases;

/// Un amigo recién agregado suele llegar también como recién despierto: dos cosas de la misma persona tan seguidas suenan
/// una sola vez.
const SEGUIDO: f64 = 1.;

/// De quién sonó algo hace poco, y cuándo.
#[derive(Default)]
pub struct Recientes(Vec<(Persona, f64)>);

impl Recientes {
    /// Despertar no calla a lo que venga: quien se conecta para invitarme tiene que sonar.
    fn es_nuevo(&mut self, s: &Suceso, ahora: f64) -> bool {
        let Some(de) = de_quien(s) else { return true };
        self.0.retain(|(_, cuando)| ahora - cuando < SEGUIDO);
        let nuevo = !self.0.iter().any(|(quien, _)| *quien == de);
        if nuevo && !matches!(s, Suceso::Desperto(_)) {
            self.0.push((de, ahora));
        }
        nuevo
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
        | Suceso::Dijo { de, .. } => Some(*de),
        Suceso::AJugar | Suceso::Revento { .. } => None,
    }
}

/// Lo que un aviso espera que la persona conteste, en el orden en que se atiende.
#[derive(Clone, Debug, PartialEq)]
pub enum Pregunta {
    /// El Escudo calló a un programa que ya corría al entrar: si es el juego, hay que dejarlo pasar.
    Programa(String),
    /// Con esta cápsula entraría directo, y aquí no está.
    Capsula(String),
    /// Un corte dejó puesta la regla del firewall.
    Restos,
    /// Se publicó una Burbuja más nueva: qué dice depende de cómo va.
    Version,
    /// Va oculto desde la 0.1.0, que no decía que es más lento.
    Oculta,
    /// La copia del menú Inicio es más vieja que esta.
    Copia,
}
impl Pregunta {
    fn de_sala(&self) -> bool {
        matches!(self, Pregunta::Programa(_) | Pregunta::Capsula(_))
    }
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
            Suceso::Desperto(_) => suena(Sonido::Despertar),
            Suceso::Dijo { de, texto } => {
                let (quien, como) = if de == e.yo.id {
                    (Quien::Yo, Sonido::Gota)
                } else {
                    (Quien::Persona(de), Sonido::Mensaje)
                };
                suena(como);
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
                    let dice = t.firewall_bloquea(&programa);
                    self.avisos.decir(ctx, dice, Clase::Mal);
                }
            }
        }
        let donde = |e: &Estado| e.sala.as_ref().map(|s| s.anfitrion);
        if donde(e) != donde(&antes) {
            self.contestadas.retain(|p| !p.de_sala());
        }
        if !e.restos {
            self.contestadas.retain(|p| *p != Pregunta::Restos);
        }
        if e.problema != antes.problema {
            self.olvidar_problema = None;
            if let Some(p) = &e.problema {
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
            let capsula = s.capsula.as_ref();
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
        let t = self.frases();
        let (texto, boton) = match p {
            Pregunta::Version => return self.novedad.oferta(t),
            Pregunta::Programa(programa) => (t.la_sala_no_ve(programa), t.dejar_pasar_programa),
            Pregunta::Capsula(_) => {
                let capsula = self.visto.sala.as_ref().and_then(|s| s.capsula.as_ref());
                let nombre = capsula.map_or("", |c| c.nombre.as_str());
                (t.te_falta_capsula(nombre), t.ver_pasos)
            }
            Pregunta::Restos => (t.restos.into(), t.quitar_restos),
            Pregunta::Oculta => (t.vas_oculta.into(), t.pasar_a_rapida),
            Pregunta::Copia => (t.copia_vieja.into(), t.actualizar_copia),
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
        if !si {
            return;
        }
        match p {
            Pregunta::Version => {}
            Pregunta::Programa(programa) => {
                self.mandar(Orden::PasarPrograma { programa }, Asunto::Nada)
            }
            Pregunta::Capsula(_) => self.abrir(ctx, Hoja::ComoJugar),
            Pregunta::Restos => self.mandar(Orden::LimpiarRestos, Asunto::Nada),
            Pregunta::Oculta => {}
            Pregunta::Copia => self.instalarse(ctx),
        }
    }
}
