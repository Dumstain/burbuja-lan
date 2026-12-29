//! La gente de la sala: quién está y el enlace con cada quien.
use super::{
    Cerebro,
    alojar::Trato,
    atajo::Atajo,
    caminos::Rodeo,
    espera,
    presencia::Presencia,
    queda_la_nueva,
    sala::{Etapa, SalaViva},
    traen::Trae,
};
use crate::{
    avisos::{Aviso, DeSala},
    cubeta::Cubeta,
    firma::Firma,
    mensajes::{Como, Ficha, Lista, MsjSala},
    reparto,
};
use comun::{
    Id,
    api::{Camino, Codigo, Foto, Suceso},
};
use red::{Enlace, Error, ErrorHilo, EstadoEnlace, Senas};
use std::{
    collections::HashSet,
    net::Ipv4Addr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc,
    task::{AbortHandle, JoinHandle},
    time::timeout,
};

const COLA: usize = 256;
const RITMO: (u32, u32) = (50, 200);
/// Si el otro todavía no me permite, es cosa de un momento.
pub(super) const ENSEGUIDA: Duration = Duration::from_millis(300);
pub(super) const VECES_ENSEGUIDA: u32 = 10;
/// Lo que tiene alguien para leer lo último que se le dijo. Con él se despide la sala y se apaga Burbuja: nadie los detiene
/// dejando de leer.
pub(super) const ULTIMAS_PALABRAS: Duration = Duration::from_millis(1500);
/// Un enlace sano se oye cada segundo. Con este silencio se enseña perdido, pero no se corta: un Wi-Fi que parpadea vuelve solo,
/// y la red lo da por muerto a los 20 s.
const SILENCIO: Duration = Duration::from_millis(3500);
/// Lo que sigue abierto un enlace después de que otro toma su lugar. La biblioteca de red busca el camino directo por una sola de las dos
/// conexiones, a menudo la vieja, y luego se lo pasa a la nueva: cortada antes, la nueva se queda por el puente.
const RELEVO: Duration = Duration::from_secs(3);

/// Otra persona de la sala.
pub(super) struct Persona {
    pub id: Id,
    pub nombre: String,
    pub foto: Foto,
    pub lugar: u8,
    pub turno: u32,
    pub senas: Senas,
    firma: Firma,
    pub como: Como,
    pub enlace: Option<EnlaceVivo>,
    pub atajo: Atajo,
    llamada: Option<(u64, AbortHandle)>,
    fallos: u32,
    cita: u64,
    /// Desde cuándo no hay enlace.
    pub sin_enlace: Instant,
    /// Alguna vez lo hubo.
    hubo: bool,
    pub por_anfitrion: bool,
    pub cambio: Option<Instant>,
    pub rodeo: Rodeo,
    /// Lo que dice, si soy yo quien lo reparte. Uno más de los que manda de golpe: la red junta lo que salió parejo.
    pub dichos: Cubeta,
    /// Lo que el anfitrión dice que dijo. También con holgura.
    pub oidos: Cubeta,
    pub fotos: Cubeta,
    pub presencia: Presencia,
    /// Cómo dice que está y todavía no se les cuenta a los demás, y cada cuánto se puede.
    pub quiere: Option<Como>,
    pub cambios: Cubeta,
    pub trato: Trato,
    pub trae: Trae,
    pub ms: Option<u32>,
    pub trafico: f32,
    /// Las direcciones que dice tener en otras tarjetas.
    pub otras: Vec<Ipv4Addr>,
    /// Su cable ya tuvo tiempo de encontrar por dónde llegar.
    pub asentado: bool,
}

/// Un enlace con sus tareas. Al soltar `salida`, quien escribe termina lo pendiente y cierra.
pub(super) struct EnlaceVivo {
    n: u64,
    pub enlace: Arc<Enlace>,
    pub salida: mpsc::Sender<MsjSala>,
    escribe: JoinHandle<()>,
    pub camino: Camino,
    desde: Instant,
    pub bytes: u64,
    oidos: u64,
    callado: Duration,
}
impl EnlaceVivo {
    /// Cada segundo, con lo que ha llegado hasta ahora. Dice si acaba de callarse o de volver.
    pub fn oir(&mut self, oidos: u64, paso: Duration) -> bool {
        let antes = self.callo();
        if self.oidos == oidos {
            // Si esta PC se durmió o se trabó, el rato de más no es silencio de nadie.
            self.callado += paso.min(Duration::from_millis(1500));
        } else {
            (self.oidos, self.callado) = (oidos, Duration::ZERO);
        }
        antes != self.callo()
    }
    /// Cuánto hace que se abrió.
    pub fn lleva(&self) -> Duration {
        self.desde.elapsed()
    }
    pub fn callo(&self) -> bool {
        self.callado >= SILENCIO
    }
    /// Hay por dónde hablarse, hasta donde se sabe.
    pub fn vivo(&self) -> bool {
        !self.callo() && !matches!(self.camino, Camino::Buscando | Camino::Perdido)
    }
    /// Espera a que salga lo pendiente, con plazo. Lo que quede abierto lo corta el cable.
    pub async fn despedir(mut self) {
        drop(self.salida);
        if timeout(ULTIMAS_PALABRAS, &mut self.escribe).await.is_err() {
            self.escribe.abort();
        }
    }
}

impl Persona {
    fn nueva(f: Ficha, presencia: Presencia) -> Self {
        Persona {
            id: f.id,
            nombre: f.nombre,
            foto: f.foto,
            lugar: f.lugar,
            turno: f.turno,
            senas: f.senas,
            firma: f.firma,
            como: f.como,
            enlace: None,
            atajo: Atajo::default(),
            llamada: None,
            fallos: 0,
            cita: 0,
            sin_enlace: Instant::now(),
            hubo: false,
            por_anfitrion: false,
            cambio: None,
            rodeo: Rodeo::default(),
            dichos: Cubeta::nueva(1, 6),
            oidos: Cubeta::nueva(2, 8),
            fotos: Cubeta::nueva(1, 3),
            presencia,
            quiere: None,
            cambios: Cubeta::nueva(2, 5),
            trato: Trato::default(),
            trae: Trae::default(),
            ms: None,
            trafico: 0.0,
            otras: vec![],
            asentado: false,
        }
    }
    pub fn ficha(&self) -> Ficha {
        Ficha {
            id: self.id,
            nombre: self.nombre.clone(),
            foto: self.foto.clone(),
            lugar: self.lugar,
            turno: self.turno,
            senas: self.senas.clone(),
            firma: self.firma,
            como: self.como,
        }
    }
    /// Lo que se enseña. `limite`: cuánto se busca antes de darlo por perdido.
    pub fn camino(&self, limite: Duration) -> Camino {
        match &self.enlace {
            _ if self.por_anfitrion => Camino::Anfitrion,
            Some(e) if e.callo() => Camino::Perdido,
            Some(_) if self.atajo.si_va().is_some() => Camino::Puente,
            Some(e) => e.camino,
            None if !self.hubo && self.sin_enlace.elapsed() < limite => Camino::Buscando,
            None => Camino::Perdido,
        }
    }
    fn cortar_llamada(&mut self) {
        if let Some((_, l)) = self.llamada.take() {
            l.abort();
        }
    }
}

impl SalaViva {
    fn por_cable(&self, cable: Id) -> Option<&Persona> {
        self.gente.iter().find(|p| p.senas.id() == cable)
    }
    fn por_enlace(&mut self, n: u64) -> Option<&mut Persona> {
        self.gente
            .iter_mut()
            .find(|p| p.enlace.as_ref().is_some_and(|e| e.n == n))
    }
    /// De quién es un enlace: su identidad y su lugar.
    pub fn de_enlace(&self, n: u64) -> Option<(Id, u8)> {
        let p = self
            .gente
            .iter()
            .find(|p| p.enlace.as_ref().is_some_and(|e| e.n == n))?;
        Some((p.id, p.lugar))
    }
    /// La que mandó el anfitrión. Las firmas de quienes ya estaban con ese mismo cable no se vuelven a mirar.
    pub fn comprobar_lista(&self, l: Lista) -> Option<Lista> {
        let ya = |f: &Ficha| {
            self.persona(f.id)
                .is_some_and(|p| p.senas.id() == f.senas.id())
        };
        l.comprobar(self.anfitrion, &self.clave, ya)
    }
    #[cfg(test)]
    pub fn cortar_enlaces(&self) {
        for e in self.gente.iter().filter_map(|p| p.enlace.as_ref()) {
            let e = e.enlace.clone();
            tokio::spawn(async move { e.cerrar().await });
        }
    }
    pub fn por_lugar(&self, lugar: u8) -> Option<&Persona> {
        self.gente.iter().find(|p| p.lugar == lugar)
    }
}

impl Cerebro {
    pub(super) fn gente_de_sala(&self) -> HashSet<Id> {
        let Some(s) = &self.sala else {
            return HashSet::new();
        };
        let mut v: HashSet<Id> = s
            .gente
            .iter()
            .map(|p| p.id)
            .chain(s.lugares.keys().copied())
            .collect();
        v.insert(s.anfitrion);
        v.remove(&self.yo);
        v
    }

    // --- Quién está ---

    /// Pone a alguien en la lista, o al día si ya estaba. Con un cable nuevo, el enlace anterior ya no es de nadie.
    pub(super) fn sentar(&mut self, f: Ficha) {
        let Some(s) = &mut self.sala else { return };
        if let Some(c) = &s.cable {
            c.permitir(&f.senas);
        }
        (s.gente.iter_mut()).for_each(|p| p.no_es_suya(f.senas.id()));
        let id = f.id;
        // Quien abrió la burbuja vio llegar a cada uno por la puerta, y yo lo llamé a él: lo demás es palabra suya.
        let consta = s.soy_anfitrion || id == s.anfitrion;
        let Some(p) = s.gente.iter_mut().find(|p| p.id == id) else {
            let presencia = Presencia::nueva(consta, s.etapa == Etapa::Dentro);
            s.gente.push(Persona::nueva(f, presencia));
            return self.retar(id);
        };
        (p.nombre, p.foto, p.firma) = (f.nombre, f.foto, f.firma);
        let viejas: Vec<Id> = p.llaves().collect();
        let vieja = std::mem::replace(&mut p.senas, f.senas).id();
        if vieja != p.senas.id() {
            p.cortar_llamada();
            (p.enlace, p.atajo, p.asentado) = (None, Atajo::default(), false);
            (p.fallos, p.sin_enlace) = (0, Instant::now());
            // Pudo volver con otra versión de Burbuja.
            p.trato = Trato::default();
            p.presencia.cambio_de_cable(consta);
            if let Some(c) = &s.cable {
                viejas.into_iter().for_each(|l| c.quitar(l));
            }
            self.retar(id);
        }
    }

    /// Le cuelga después de mandarle lo pendiente. Sus paquetes ya no pasan desde que sale de la tabla.
    pub(super) fn soltar_enlace(&mut self, mut p: Persona) {
        p.cortar_llamada();
        let cable = self.sala.as_ref().and_then(|s| s.cable.clone());
        let llaves: Vec<Id> = p.llaves().collect();
        self.despedidas.spawn(async move {
            if let Some(e) = p.enlace {
                e.despedir().await;
            }
            if let Some(c) = cable {
                llaves.into_iter().for_each(|l| c.quitar(l));
            }
        });
    }

    /// Invitado: la sala queda exactamente como dice el anfitrión.
    pub(super) fn aplicar_lista(&mut self, lista: Lista) {
        let yo = self.yo;
        let Some(s) = &mut self.sala else { return };
        s.version = s.version.max(lista.version);
        if let Some(mia) = lista.gente.iter().find(|f| f.id == yo) {
            s.mi_turno = mia.turno;
        }
        let quedan: HashSet<Id> = lista.gente.iter().map(|f| f.id).collect();
        let (siguen, se_van): (Vec<_>, Vec<_>) = std::mem::take(&mut s.gente)
            .into_iter()
            .partition(|p| quedan.contains(&p.id));
        s.gente = siguen;
        for p in se_van {
            if p.presencia.vista() {
                self.suceder(Suceso::Salio(p.id));
            }
            self.soltar_enlace(p);
        }
        for f in lista.gente.into_iter().filter(|f| f.id != yo) {
            let (id, como, turno) = (f.id, f.como, f.turno);
            self.sentar(f);
            if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(id)) {
                (p.como, p.turno) = (como, turno);
            }
            self.pedir_foto_en_sala(id);
            self.revisar_enlace(id);
        }
        if let Some(s) = &mut self.sala {
            s.gente.sort_by_key(|p| p.turno);
            if let Some(c) = &s.cable {
                c.dejar_solo(&s.gente.iter().flat_map(Persona::llaves).collect());
            }
        }
        self.poner_conocidos();
        self.rehacer_rutas();
    }

    // --- Enlaces ---

    /// Llama el que lleva más tiempo en la sala; el otro solo si pasa un buen rato sin que lo llamen.
    fn revisar_enlace(&mut self, id: Id) {
        let cita = self.otro();
        let t = &self.o.tiempos;
        let Some(s) = &mut self.sala else { return };
        let mi_turno = if s.soy_anfitrion { 0 } else { s.mi_turno };
        let Some(p) = s.persona_mut(id) else { return };
        if p.enlace.is_some() || p.llamada.is_some() || p.cita != 0 {
            return;
        }
        p.cita = cita;
        let cuando = match (mi_turno < p.turno, p.fallos) {
            (true, 0) => Duration::ZERO,
            (true, n) => espera(&t.reintentos_enlace, n - 1),
            (false, n) => t.rescate + espera(&t.reintentos_enlace, n),
        };
        self.luego_en_sala(cuando, DeSala::Llamar { a: id, cita });
    }

    /// Ya hay cable: se deja llamar a los que estaban y se les llama.
    pub(super) fn empezar_enlaces(&mut self) {
        let Some(s) = &self.sala else { return };
        let Some(cable) = &s.cable else { return };
        s.gente.iter().for_each(|p| cable.permitir(&p.senas));
        for id in s.gente.iter().map(|p| p.id).collect::<Vec<_>>() {
            self.revisar_enlace(id);
        }
    }

    pub(super) fn enlazar_ya(&mut self, id: Id) {
        if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(id)) {
            (p.fallos, p.cita) = (0, 0);
        }
        self.revisar_enlace(id);
    }

    pub(super) fn toca_enlazar(&mut self, a: Id, cita: u64) {
        let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(a)) else {
            return;
        };
        if p.cita == cita {
            p.cita = 0;
            if p.enlace.is_none() {
                self.marcar(a);
            }
        }
    }

    /// Le llama a su cable. Si ya había enlace, el nuevo toma su lugar cuando esté.
    pub(super) fn marcar(&mut self, a: Id) {
        let n = self.otro();
        #[cfg(test)]
        let vetado = self.o.sin_enlace_con.lock().unwrap().contains(&a);
        let Some(s) = &mut self.sala else { return };
        let (sala, cable) = (s.n, s.cable.clone());
        let Some(p) = s.persona_mut(a).filter(|p| p.llamada.is_none()) else {
            return;
        };
        let Some(cable) = cable else { return }; // al abrirse se vuelve a empezar
        let senas = p.senas.clone();
        let trabajo = self.lanzar(async move {
            #[cfg(test)]
            if vetado {
                return Some(Aviso::Sala(
                    sala,
                    DeSala::Llamada {
                        a,
                        n,
                        r: Err(Error::NoContesta),
                    },
                ));
            }
            Some(Aviso::Sala(
                sala,
                DeSala::Llamada {
                    a,
                    n,
                    r: cable.llamar(&senas).await.map(Arc::new),
                },
            ))
        });
        if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(a)) {
            p.llamada = Some((n, trabajo));
        }
    }

    pub(super) fn termino_llamada_de_sala(&mut self, a: Id, n: u64, r: Result<Arc<Enlace>, Error>) {
        let de_esa = |p: &&mut Persona| p.llamada.as_ref().is_some_and(|l| l.0 == n);
        let Some(p) = self
            .sala
            .as_mut()
            .and_then(|s| s.persona_mut(a))
            .filter(de_esa)
        else {
            return;
        };
        p.llamada = None;
        match r {
            Ok(e) => self.enlazar(e),
            Err(e) => {
                tracing::debug!("sin enlace con {}: {e}", a.corta());
                p.fallos = p.fallos.saturating_add(1);
                if e == Error::NoPermitido && p.fallos <= VECES_ENSEGUIDA && p.enlace.is_none() {
                    let cita = self.otro();
                    if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(a)) {
                        p.cita = cita;
                    }
                    return self.luego_en_sala(ENSEGUIDA, DeSala::Llamar { a, cita });
                }
                self.revisar_enlace(a);
            }
        }
    }

    /// Un enlace recién abierto, lo haya empezado quien lo haya empezado.
    pub(super) fn enlazar(&mut self, enlace: Arc<Enlace>) {
        let n = self.otro();
        let Some(s) = &mut self.sala else { return };
        let (Some(cable), Some(id)) = (
            s.cable.as_ref().map(|c| c.id()),
            s.por_cable(enlace.id()).map(|p| p.id),
        ) else {
            return; // ya no es nadie: al soltarlo se corta
        };
        #[cfg(test)]
        if self.o.sin_enlace_con.lock().unwrap().contains(&id) {
            return;
        }
        let llame_yo = enlace.control().llame_yo();
        let (sala, buzon, reparto) = (s.n, self.buzon.clone(), s.reparto.clone());
        let sin_leer = self.o.tiempos.sin_leer;
        let Some(p) = s.persona_mut(id) else { return };
        if let Some(v) = &p.enlace
            && !queda_la_nueva(
                cable,
                enlace.id(),
                v.desde.elapsed(),
                v.enlace.control().llame_yo(),
                llame_yo,
            )
        {
            tokio::spawn(async move { enlace.cerrar().await });
            return;
        }
        if !llame_yo {
            p.cortar_llamada();
        }
        let (salida, cola) = mpsc::channel(COLA);
        let escribe = tokio::spawn(escribir(enlace.clone(), cola, sin_leer));
        tokio::spawn(leer(enlace.clone(), sala, n, buzon.clone()));
        tokio::spawn(vigilar(enlace.avisos(), sala, n, buzon));
        tokio::spawn(reparto::recibir(enlace.clone(), enlace.id(), reparto));
        let camino = enlace.vista().camino;
        if let Some(viejo) = p.enlace.take() {
            tokio::spawn(async move {
                let _ = timeout(RELEVO, viejo.enlace.terminado()).await;
                drop(viejo);
            });
        }
        p.enlace = Some(EnlaceVivo {
            n,
            enlace,
            salida,
            escribe,
            camino,
            desde: Instant::now(),
            bytes: 0,
            oidos: 0,
            callado: Duration::ZERO,
        });
        (p.hubo, p.fallos, p.cita) = (true, 0, 0);
        self.consta(id);
        self.rehacer_rutas();
        self.al_enlazar(id);
    }

    pub(super) fn cambio_de_camino(&mut self, n: u64, e: EstadoEnlace) {
        let Some(s) = &mut self.sala else { return };
        let mia = s.ocultando_ip == Some(true);
        let Some(p) = s.por_enlace(n) else { return };
        let id = p.id;
        if let Some(c) = e.cierre {
            tracing::info!("se cortó el enlace con {}: {c}", id.corta());
            p.enlace = None;
            (p.sin_enlace, p.ms, p.trafico, p.fallos) = (Instant::now(), None, 0.0, 0);
            self.rehacer_rutas();
            return self.revisar_enlace(id);
        }
        if let Some(v) = &mut p.enlace {
            let va = |oculta| if oculta { "oculta" } else { "rápida" };
            tracing::info!(
                "camino con {}: {:?}; mi conexión, {}; la suya, {}",
                id.corta(),
                e.camino,
                va(mia),
                va(p.senas.sin_ip())
            );
            v.camino = e.camino;
        }
    }

    // --- Mandar ---

    /// Falso si no hay enlace con esa persona.
    pub(super) fn decir_en_sala(&mut self, id: Id, m: MsjSala) -> bool {
        let Some(e) = self
            .sala
            .as_mut()
            .and_then(|s| s.persona_mut(id))
            .and_then(|p| p.enlace.as_ref())
        else {
            return false;
        };
        let salio = e.salida.try_send(m).is_ok();
        if !salio {
            // Lleva cientos de mensajes sin leer. Se corta: al volver se le cuenta todo de nuevo.
            tracing::info!("{} no lee lo que se le manda: se corta", id.corta());
            let e = e.enlace.clone();
            tokio::spawn(async move { e.cerrar().await });
        }
        salio
    }

    pub(super) fn a_todos(&mut self, m: &MsjSala, menos: Option<Id>) {
        let Some(s) = &self.sala else { return };
        let quienes: Vec<Id> = s
            .gente
            .iter()
            .filter(|p| p.enlace.is_some())
            .map(|p| p.id)
            .collect();
        for id in quienes.into_iter().filter(|id| Some(*id) != menos) {
            self.decir_en_sala(id, m.clone());
        }
    }

    /// Me sacaron de la lista sin despedirse.
    pub(super) fn ya_no_estoy(&mut self) {
        self.salir(Some(Codigo::TeSacaron));
    }
}

async fn leer(enlace: Arc<Enlace>, sala: u64, n: u64, buzon: mpsc::UnboundedSender<Aviso>) {
    let mut tope = Cubeta::nueva(RITMO.0, RITMO.1);
    loop {
        while !tope.cabe(Instant::now()) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        match enlace.control().recibir().await {
            Ok(m) => {
                if buzon
                    .send(Aviso::Sala(sala, DeSala::De { enlace: n, m }))
                    .is_err()
                {
                    return;
                }
            }
            Err(ErrorHilo::Cerrado(_)) => return, // lo cuenta `vigilar`
            Err(e) => tracing::debug!("un mensaje de la sala que no se entiende: {e}"),
        }
    }
}

async fn escribir(enlace: Arc<Enlace>, mut cola: mpsc::Receiver<MsjSala>, sin_leer: Duration) {
    while let Some(m) = cola.recv().await {
        match timeout(sin_leer, enlace.control().mandar(&m)).await {
            Ok(Ok(())) => {}
            Ok(Err(ErrorHilo::Cerrado(_))) => return,
            Ok(Err(e)) => tracing::warn!("un mensaje de la sala no se pudo mandar: {e}"),
            Err(_) => break,
        }
    }
    enlace.cerrar().await;
}

async fn vigilar(
    mut avisos: tokio::sync::watch::Receiver<EstadoEnlace>,
    sala: u64,
    n: u64,
    buzon: mpsc::UnboundedSender<Aviso>,
) {
    loop {
        let estado = *avisos.borrow_and_update();
        if buzon
            .send(Aviso::Sala(sala, DeSala::Camino { enlace: n, estado }))
            .is_err()
            || estado.cierre.is_some()
        {
            return;
        }
        if avisos.changed().await.is_err() {
            return;
        }
    }
}
