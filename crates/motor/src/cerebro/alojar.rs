//! Quién aloja la partida. Lo decide la PC de quien abrió la burbuja, para que nunca haya dos: aloja el primero que lo pide, y los demás
//! entran con esa persona.
use super::{
    Cerebro,
    capsulas::CapsulaPuesta,
    gente::{EnlaceVivo, Persona},
    juegos::JuegoPuesto,
    sala::SalaViva,
    sobre_alguien,
};
use crate::{
    avisos::Responde,
    cubeta::Cubeta,
    imagenes::Huella,
    mensajes::{ANFITRION, Alojando, Alojar, MsjSala},
};
use ::{
    capsulas::{Paquete, Puerto},
    juegos::Juego,
};
use comun::{
    Id,
    api::{Aloja, Codigo, EstadoServidor, Fase, Problema, Suceso},
};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

/// Quién aloja en mi sala, y mi parte en ello.
#[derive(Default)]
pub(super) struct Partida {
    /// En mi burbuja lo decido yo; en otra, lo último que me contaron.
    aloja: Option<Alojando>,
    /// Aquí puede cualquiera. Una burbuja de una versión vieja no lo dice, y ahí aloja siempre quien la abrió.
    pub cualquiera: bool,
    /// Invitado: en este enlace ya dije cómo voy.
    saludado: bool,
    /// Invitado: la pedí y todavía no me dicen si me toca.
    pido: Option<(Instant, Vec<Responde>)>,
    /// En mi burbuja: desde cuándo la aloja alguien sin que se le vea el juego abierto.
    sin_abrir: Option<Instant>,
}
impl Partida {
    pub fn nueva(mia: bool) -> Self {
        Partida {
            cualquiera: mia,
            ..Partida::default()
        }
    }
    /// Quien abrió la burbuja me va a contar todo otra vez.
    pub fn otro_enlace(&mut self) {
        self.saludado = false;
    }
    /// Los que esperaban mi turno. Ya no lo pido.
    pub fn esperan(&mut self) -> Vec<Responde> {
        self.pido.take().map_or(vec![], |(_, esperan)| esperan)
    }
}

/// Lo que sabe quien abrió la burbuja de cada quien, para repartir los turnos y las cápsulas.
pub(super) struct Trato {
    /// Contestó a `Aloja`: su Burbuja sabe de turnos y de cápsulas compartidas.
    pub entiende: bool,
    /// Lo último que dijo de alojar, si todavía no se atiende, y cada cuánto se puede.
    dice: Option<Alojar>,
    turnos: Cubeta,
    /// La última cápsula que dijo tener.
    pub tiene: Option<Huella>,
    /// Cuántas veces puede pedir la que comparto.
    pub pide: Cubeta,
}
impl Default for Trato {
    fn default() -> Self {
        Trato {
            entiende: false,
            dice: None,
            turnos: Cubeta::nueva(1, 5),
            tiene: None,
            pide: Cubeta::cada(Duration::from_secs(10), 3),
        }
    }
}

impl SalaViva {
    /// Quién aloja. Un lugar en el que no hay nadie no aloja nada.
    pub fn aloja(&self) -> Option<Alojando> {
        let hay = |a: &Alojando| a.lugar == self.lugar || self.por_lugar(a.lugar).is_some();
        self.partida.aloja.filter(hay)
    }
    pub fn alojo(&self) -> bool {
        self.partida.aloja.is_some_and(|a| a.lugar == self.lugar)
    }
    /// Alguien la aloja, y ya se puede entrar.
    pub fn partida_lista(&self) -> bool {
        self.partida.aloja.is_some_and(|a| a.lista)
    }
    /// Con quién se entra a la partida. Mientras nadie la aloje, con quien abrió la burbuja.
    pub fn lugar_que_aloja(&self) -> u8 {
        self.aloja().map_or(ANFITRION, |a| a.lugar)
    }
    /// Cómo se llama quien está en ese lugar, que no es el mío.
    pub fn nombre_del_lugar(&self, lugar: u8) -> Option<&String> {
        if lugar == ANFITRION {
            Some(&self.nombre_anfitrion)
        } else {
            self.por_lugar(lugar).map(|p| &p.nombre)
        }
    }
    /// La partida es un servidor o un programa de la cápsula. Corre en la PC de quien abrió la burbuja: nadie más la puede alojar.
    fn es_de_un_servidor(&self) -> bool {
        self.capsula.as_ref().is_some_and(|c| c.trae_servidor())
    }
    /// Se juega sin quien abrió la burbuja: la aloja un invitado al que veo, o yo para alguien.
    pub fn se_juega_sin_quien_abrio(&self) -> bool {
        let lo_veo = |p: &Persona| p.enlace.as_ref().is_some_and(EnlaceVivo::vivo);
        match self.aloja() {
            Some(a) if a.lugar == self.lugar => self.gente.iter().any(lo_veo),
            Some(a) => a.lugar != ANFITRION && self.por_lugar(a.lugar).is_some_and(lo_veo),
            None => false,
        }
    }
    /// En mi burbuja: hace todo ese rato que la aloja un invitado al que no se le ve el juego abierto. De quien se perdió no se sabe.
    fn no_la_abrio(&mut self, rato: Duration) -> bool {
        let aloja = self.aloja().filter(|_| self.soy_anfitrion);
        let suyo = aloja.and_then(|a| self.por_lugar(a.lugar));
        if !suyo.is_some_and(|p| p.enlace.is_some() && !p.como.jugando) {
            self.partida.sin_abrir = None;
            return false;
        }
        let desde = *self.partida.sin_abrir.get_or_insert_with(Instant::now);
        desde.elapsed() >= rato
    }
}

impl Cerebro {
    // --- Lo que se ve ---

    pub(super) fn quien_aloja(&self, s: &SalaViva) -> Option<Aloja> {
        let a = s.aloja()?;
        let (quien, jugando) = if a.lugar == s.lugar {
            (self.yo, false)
        } else {
            // De quien solo tengo la palabra de otro no se enseña nada.
            let p = s.presentes().find(|p| p.lugar == a.lugar)?;
            (p.id, p.como.jugando)
        };
        // Una versión vieja no dice cuándo contesta su juego: basta con que esté abierto.
        let lista = a.lista || (!s.partida.cualquiera && jugando);
        Some(Aloja { quien, lista })
    }

    /// Si la puedo alojar, y si antes hay que cerrar mi juego: con algunas cápsulas se es anfitrión desde que se abre, y al que ya está
    /// abierto no hay cómo decírselo. Al emulador que maneja Burbuja no le estorba: abre otro.
    pub(super) fn puedo_alojar(&self, s: &SalaViva) -> (bool, bool) {
        let me_dejan = s.partida.cualquiera && !s.es_de_un_servidor() && s.fase() == Fase::Abierta;
        let mio = self.mio_en_sala();
        let puedo = s.aloja().is_none() && mio.is_some() && (s.soy_anfitrion || me_dejan);
        let abierto = s.juego.as_ref().is_some_and(|j| j.abierto);
        let se_le_dice = abierto && mio.is_some_and(Juego::admite_argumentos);
        let al_abrir = |p: Arc<Paquete>| p.manifiesto.aloja_al_abrir();
        let cierra = puedo
            && se_le_dice
            && !self.lleva_piloto()
            && self.capsula_que_vale().is_some_and(al_abrir);
        (puedo && !cierra, cierra)
    }

    // --- Lo que pide la persona ---

    /// Entrar a la partida de quien aloja. Si nadie la aloja y yo abrí la burbuja, es alojarla.
    pub(super) fn jugar(&mut self, responde: Responde) {
        let sin_nadie = |s: &SalaViva| s.soy_anfitrion && s.aloja().is_none();
        if self.sala.as_ref().is_some_and(sin_nadie) {
            self.alojar(responde);
        } else {
            self.abrir_el_mio(responde);
        }
    }

    /// En mi burbuja decido yo. En otra se le pide a quien la abrió, y hasta que diga que me toca no se abre nada.
    pub(super) fn alojar(&mut self, responde: Responde) {
        if let Err(p) = self.se_puede_alojar() {
            return self.contestar(responde, Err(p));
        }
        let Some(s) = &self.sala else { return };
        match (s.alojo(), s.soy_anfitrion) {
            (true, _) => self.abrir_el_mio(responde),
            (false, true) => {
                // Se avisa primero: así abre con lo que le toca a quien aloja.
                self.le_toca(ANFITRION);
                self.abrir_el_mio(responde);
            }
            (false, false) => self.pedir_turno(Some(responde)),
        }
    }

    /// `Ok` también si ya la alojo yo.
    fn se_puede_alojar(&self) -> Result<(), Problema> {
        let Some(s) = &self.sala else {
            return Err(Problema::nuevo(Codigo::SalaCerrada));
        };
        if let Some(a) = s.aloja().filter(|_| !s.alojo()) {
            return Err(llego_antes(s, a));
        }
        self.el_mio()?;
        if let Some(p) = self.falta_para_alojar() {
            return Err(p);
        }
        if s.soy_anfitrion || s.alojo() {
            return Ok(());
        }
        if !s.partida.cualquiera || s.es_de_un_servidor() {
            let porque = "esta partida solo la aloja quien abrió la burbuja";
            return Err(Problema::con(Codigo::Interno, porque));
        }
        if !s.veo_al_anfitrion() {
            return Err(no_contesta(s));
        }
        if s.tarjeta().is_none() {
            return Err(Problema::nuevo(Codigo::TarjetaFallo));
        }
        Ok(())
    }

    fn pedir_turno(&mut self, responde: Option<Responde>) {
        let Some(s) = &mut self.sala else { return };
        if let Some((_, esperan)) = &mut s.partida.pido {
            return esperan.extend(responde);
        }
        s.partida.pido = Some((Instant::now(), responde.into_iter().collect()));
        self.decir_como_voy();
    }

    // --- En los dos lados ---

    /// Alguien empieza a alojarla, y se anuncia.
    fn empieza(&mut self, a: Alojando) {
        let Some(s) = &mut self.sala else { return };
        (s.partida.aloja, s.partida.sin_abrir) = (Some(a), None);
        let quien = self.sala.as_ref().and_then(|s| self.quien_aloja(s));
        if let Some(Aloja { quien, .. }) = quien {
            tracing::info!("aloja la partida {}", quien.corta());
            self.suceder(Suceso::Aloja(quien));
        }
        self.suceder(Suceso::AJugar);
    }

    /// Mi juego se acaba de ver, lo haya abierto Burbuja, la tienda o la persona.
    pub(super) fn se_vio_abierto(&mut self) {
        if self.lleva_piloto() {
            return self.mirar_si_contesta();
        }
        let Some(s) = &mut self.sala else { return };
        let sigue = s.juego.as_mut().is_some_and(JuegoPuesto::sigue);
        if s.soy_anfitrion && s.partida.aloja.is_none() {
            self.le_toca(ANFITRION);
        } else if sigue && !s.alojo() && self.se_puede_alojar().is_ok() {
            self.pedir_turno(None);
        }
        self.mirar_si_contesta();
    }

    /// La alojo mientras mi juego esté abierto o abriéndose. Si se cerró, no abrió o ya no lo tengo, que pueda otra persona.
    pub(super) fn revisar_si_alojo(&mut self) {
        let lo_tengo = self.mio_en_sala().is_some();
        let Some(s) = self.sala.as_ref().filter(|s| s.alojo()) else {
            return;
        };
        let en_curso = match self.lleva_piloto() {
            true => self.sigo_alojando(),
            false => s.juego.as_ref().is_some_and(JuegoPuesto::en_curso),
        };
        if !lo_tengo || !en_curso {
            self.dejar_de_alojar();
        }
    }

    pub(super) fn dejar_de_alojar(&mut self) {
        let Some(s) = self.sala.as_mut().filter(|s| s.alojo()) else {
            return;
        };
        if s.soy_anfitrion {
            return self.queda_libre();
        }
        s.partida.aloja = None;
        self.decir_como_voy();
    }

    /// La persona puso la sala del emulador a mano: también es alojar.
    pub(super) fn si_la_abri_a_mano(&mut self) {
        if !self.la_abri_a_mano() {
            return;
        }
        if self.sala.as_ref().is_some_and(|s| s.soy_anfitrion) {
            self.le_toca(ANFITRION);
        } else if self.se_puede_alojar().is_ok() {
            self.pedir_turno(None);
        }
    }

    /// Ya se puede entrar a la que alojo cuando su servidor está listo o, si la cápsula mete directo, cuando mi juego escucha en algún puerto
    /// de ella, según lo que ya ve el Escudo. No se prueba conectándose: hay juegos que lo contarían como un jugador. Si se entra a mano basta
    /// con que esté abierto: esos puertos pueden ser donde se buscan las partidas y no donde se atienden.
    pub(super) fn mirar_si_contesta(&mut self) {
        let Some(s) = self.sala.as_ref().filter(|s| s.alojo()) else {
            return;
        };
        let Some(a) = s.partida.aloja else { return };
        let abierto = s.juego.as_ref().is_some_and(|j| j.abierto);
        // Lo que Windows bloquea no le contesta a nadie, aunque aquí se vea bien.
        let bloqueado = self.lo_bloquea_windows(s);
        let puertas = &s.vista_escudo.puertas;
        let escucha = |p: &Puerto| {
            let suya = puertas
                .iter()
                .find(|x| (x.puerto, x.udp) == (p.numero, p.udp));
            suya.is_some_and(|x| x.abierta && !x.programa.is_empty())
        };
        let (puesta, con_servidor) = (s.capsula.as_ref(), s.es_de_un_servidor());
        let capsula = self.capsula_que_vale();
        let contesta = match capsula.as_ref().map(|p| &p.manifiesto) {
            _ if con_servidor => puesta.and_then(|c| c.servidor) == Some(EstadoServidor::Listo),
            Some(_) if self.lleva_piloto() => {
                !bloqueado && (self.en_la_sala() || abierto && self.escucha_la_sala())
            }
            Some(m) if m.entra_directo() && !m.puertos.is_empty() => {
                abierto && m.puertos.iter().any(escucha) && !bloqueado
            }
            // Me falta la que lleva directo a los demás: cuándo creo la partida no se sabe.
            None if puesta.is_some_and(CapsulaPuesta::mete_directo) => false,
            _ => abierto,
        };
        // Con la partida andando, solo un servidor deja de contestar, o Windows no deja pasar a nadie.
        if contesta == a.lista || (a.lista && !con_servidor && !bloqueado) {
            return;
        }
        tracing::info!("la partida que alojo ya contesta: {contesta}");
        let a = Alojando {
            lista: contesta,
            ..a
        };
        let soy = s.soy_anfitrion;
        if soy {
            return self.sigue_alojando(a);
        }
        if let Some(s) = &mut self.sala {
            s.partida.aloja = Some(a);
        }
        self.decir_como_voy();
    }

    pub(super) fn lo_bloquea_windows(&self, s: &SalaViva) -> bool {
        let mio = self.mio_en_sala().and_then(|j| j.programa.as_deref());
        let igual = |a: &Path, b: &Path| {
            let [a, b] = [a, b].map(|r| r.to_string_lossy().to_lowercase());
            a == b
        };
        let mut bloqueados = s.vista_escudo.bloqueados_por_windows.iter();
        mio.is_some_and(|mio| bloqueados.any(|b| igual(b, mio)))
    }

    pub(super) fn pulso_de_partida(&mut self) {
        let t = &self.o.tiempos;
        // Lo más que tarda una Burbuja en soltar el turno sola: lo que se espera al permiso, al juego y a que se sepa.
        let (paciencia, abren) = (t.respuesta / 2, t.arranque * 2 + t.respuesta);
        self.atender_turnos();
        self.revisar_si_alojo();
        if self.sala.as_mut().is_some_and(|s| s.no_la_abrio(abren)) {
            self.queda_libre();
        }
        let Some(s) = &self.sala else { return };
        let pido = s.partida.pido.as_ref();
        if pido.is_some_and(|(desde, _)| desde.elapsed() >= paciencia) {
            self.dejar_de_pedir(no_contesta(s));
        }
    }

    // --- En mi burbuja ---

    /// Le toca a ese lugar, y se enteran todos. Quien trae una versión vieja solo entiende «a jugar».
    fn le_toca(&mut self, lugar: u8) {
        let a = Alojando {
            lugar,
            lista: false,
        };
        self.a_todos(&MsjSala::Aloja(Some(a)), None);
        self.a_todos(&MsjSala::AJugar, None);
        self.empieza(a);
        if lugar != ANFITRION {
            self.contar_capsula();
        }
        self.mirar_si_contesta();
    }

    fn sigue_alojando(&mut self, a: Alojando) {
        if let Some(s) = &mut self.sala {
            s.partida.aloja = Some(a);
            self.a_todos(&MsjSala::Aloja(Some(a)), None);
        }
    }

    /// Ya nadie la aloja: puede cualquiera.
    pub(super) fn queda_libre(&mut self) {
        let mia = self.sala.as_mut().filter(|s| s.soy_anfitrion);
        let Some(antes) = mia.and_then(|s| s.partida.aloja.take()) else {
            return;
        };
        tracing::info!("ya nadie aloja la partida");
        self.a_todos(&MsjSala::Aloja(None), None);
        // Para quien trae una versión vieja: el juego ya no está en marcha.
        let juego = self.juego_para_contar();
        self.a_todos(&MsjSala::Juego(juego), None);
        if antes.lugar != ANFITRION {
            self.contar_capsula();
        }
        self.cambio_quien_aloja();
    }

    /// Salió alguien de mi burbuja: si la alojaba, que pueda otra persona.
    pub(super) fn salio_quien_alojaba(&mut self) {
        let vacio = |s: &SalaViva| s.partida.aloja.is_some() && s.aloja().is_none();
        if self.sala.as_ref().is_some_and(vacio) {
            self.queda_libre();
        }
    }

    /// Lo que dice alguien de alojar. Vale lo último: a quien cambia sin parar se le atiende cuando le toca.
    pub(super) fn dice_de_alojar(&mut self, de: Id, dice: Alojar) {
        if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(de)) {
            p.trato.dice = Some(dice);
            self.atender_turnos();
        }
    }

    fn atender_turnos(&mut self) {
        let ahora = Instant::now();
        let gente = self.sala.iter_mut().flat_map(|s| &mut s.gente);
        let toca = gente.filter_map(|p| {
            let t = &mut p.trato;
            let dice = t.dice.filter(|_| t.turnos.cabe(ahora))?;
            t.dice = None;
            Some((p.id, dice))
        });
        for (id, dice) in toca.collect::<Vec<_>>() {
            self.atender_turno(id, dice);
        }
    }

    fn atender_turno(&mut self, id: Id, dice: Alojar) {
        let Some(s) = &mut self.sala else { return };
        let (aloja, hay_que_alojar) =
            (s.partida.aloja, s.juego.is_some() && !s.es_de_un_servidor());
        let Some(p) = s.persona_mut(id) else { return };
        let lugar = p.lugar;
        let nuevo = !std::mem::replace(&mut p.trato.entiende, true);
        let suya = aloja.is_some_and(|a| a.lugar == lugar);
        match dice {
            Alojar::No if suya => self.queda_libre(),
            Alojar::Quiero if aloja.is_none() && hay_que_alojar => self.le_toca(lugar),
            // Volvió de un corte, su juego ya contesta, o lo cerró y lo abre otra vez.
            Alojar::Quiero | Alojar::Lista if suya => {
                let lista = dice == Alojar::Lista;
                self.sigue_alojando(Alojando { lugar, lista });
            }
            Alojar::Quiero => {
                self.decir_en_sala(id, MsjSala::Aloja(aloja));
            }
            Alojar::No | Alojar::Lista => {}
        }
        if nuevo {
            // Hasta aquí se le contó como a una versión vieja.
            let capsula = self.capsula_para(id);
            self.decir_en_sala(id, MsjSala::Capsula(capsula));
            self.ofrecer_a(id);
        }
    }

    // --- En la burbuja de otra persona ---

    /// Lo que quien la abrió dice de quién aloja.
    pub(super) fn dicen_quien_aloja(&mut self, dicho: Option<Alojando>) {
        let Some(s) = &mut self.sala else { return };
        let (alojaba, yo, antes) = (s.alojo(), s.lugar, s.partida.aloja);
        let primero = !std::mem::replace(&mut s.partida.saludado, true);
        s.partida.cualquiera = true;
        let mut digo = primero;
        match dicho {
            // De mi juego sé más yo.
            Some(a) if a.lugar == yo && alojaba => {}
            Some(a) if a.lugar == yo => {
                // Una que ya contesta no es la que acabo de pedir.
                match s.partida.pido.take_if(|_| !a.lista) {
                    Some((_, esperan)) => self.me_toca(a, esperan),
                    None => digo = true,
                }
            }
            None => {
                s.partida.aloja = None;
                if antes.is_some() {
                    tracing::info!("ya nadie aloja la partida");
                }
            }
            Some(a) => {
                s.partida.aloja = dicho;
                if antes.is_none() && !primero {
                    self.empieza(a);
                }
                self.llego_otro(a);
            }
        }
        if digo {
            self.decir_como_voy();
        }
        self.cambio_quien_aloja();
    }

    /// Ahora sí se abre mi juego.
    fn me_toca(&mut self, a: Alojando, esperan: Vec<Responde>) {
        self.empieza(a);
        for responde in esperan {
            self.abrir_el_mio(responde);
        }
        self.revisar_si_alojo();
        self.mirar_si_contesta();
    }

    fn llego_otro(&mut self, a: Alojando) {
        let Some(s) = &mut self.sala else { return };
        let (esperan, porque) = (s.partida.esperan(), llego_antes(s, a));
        for responde in esperan {
            self.contestar(responde, Err(porque.clone()));
        }
    }

    /// Ya no espero mi turno: a la persona se le dice por qué, y a quien reparte, que no me lo guarde.
    pub(super) fn dejar_de_pedir(&mut self, porque: Problema) {
        let Some(s) = self.sala.as_mut().filter(|s| s.partida.pido.is_some()) else {
            return;
        };
        for responde in s.partida.esperan() {
            self.contestar(responde, Err(porque.clone()));
        }
        self.decir_como_voy();
    }

    /// A quien abrió la burbuja, cómo estoy yo. Es siempre la verdad de este momento: se puede repetir.
    fn decir_como_voy(&mut self) {
        let Some(s) = &self.sala else { return };
        let dice = match s.partida.aloja.filter(|_| s.alojo()) {
            Some(a) if a.lista => Alojar::Lista,
            Some(_) => Alojar::Quiero,
            None if s.partida.pido.is_some() => Alojar::Quiero,
            None => Alojar::No,
        };
        self.decir_en_sala(s.anfitrion, MsjSala::Alojo(dice));
    }

    /// El juego de una burbuja vieja está en marcha, o ya no: ahí la aloja quien la abrió. Las de ahora lo dicen con `Aloja`.
    pub(super) fn dicen_en_marcha(&mut self, en_marcha: bool) {
        if let Some(s) = self.sala.as_mut().filter(|s| !s.partida.cualquiera) {
            s.partida.aloja = en_marcha.then_some(DE_QUIEN_ABRIO);
        }
    }
    pub(super) fn dicen_a_jugar(&mut self) {
        let empieza =
            |s: &SalaViva| !s.partida.cualquiera && s.partida.aloja.is_none() && s.juego.is_some();
        if self.sala.as_ref().is_some_and(empieza) {
            self.empieza(DE_QUIEN_ABRIO);
        }
    }
}

const DE_QUIEN_ABRIO: Alojando = Alojando {
    lugar: ANFITRION,
    lista: false,
};

fn llego_antes(s: &SalaViva, a: Alojando) -> Problema {
    let nombre = s.nombre_del_lugar(a.lugar).cloned().unwrap_or_default();
    sobre_alguien(Codigo::YaAlojan, nombre)
}
fn no_contesta(s: &SalaViva) -> Problema {
    sobre_alguien(Codigo::NoHayCamino, s.nombre_anfitrion.clone())
}
