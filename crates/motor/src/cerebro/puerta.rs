//! Las conversaciones por la puerta: a quién se llama, cuándo, y con cuál conexión quedarse.
use super::{Cerebro, espera, queda_la_nueva};
use crate::{
    avisos::Aviso,
    cubeta::Cubeta,
    mensajes::{EstoyEn, MsjPuerta, PROTOCOLO, Tarjeta},
};
use comun::{
    Id,
    api::{Codigo, Conexion, Presencia, Problema},
};
use red::{Cierre, Error, ErrorHilo, Hilo, OpcionesPuerta, Puentes, Puerta};
use std::{
    collections::HashSet,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, task::AbortHandle, time::timeout};

/// Mensajes que esperan a que la otra persona lea. Quien se atrasa más que esto, se corta: al volver se le cuenta todo.
const COLA: usize = 128;
/// Mensajes que se le atienden a cada quien, por segundo y de golpe. Lo que sobra espera en la red, no en la memoria.
const RITMO: (u32, u32) = (20, 60);
/// Nombres o fotos distintos a los que se les hace caso de golpe.
const TARJETAS: u32 = 3;

/// Una conversación abierta. Al soltarla se despide sola, después de mandar lo pendiente.
pub(super) struct Conversa {
    pub n: u64,
    llame_yo: bool,
    desde: Instant,
    salida: mpsc::Sender<MsjPuerta>,
    /// Lo último que le conté de mí y de mi sala.
    pub dicho: Option<EstoyEn>,
    pub invitacion: Option<(Option<String>, u8)>,
    /// Me contó dónde está: somos amigos en los dos lados.
    pub mutua: bool,
}

/// Lo que se sabe ahora mismo de alguien con quien se habla o se quiere hablar.
pub(super) struct Contacto {
    /// La última que dio.
    pub tarjeta: Option<Tarjeta>,
    /// La que ya se guardó y se repartió.
    pub contada: Option<Tarjeta>,
    /// Vacía hasta que se presenta.
    pub tarjetas: Option<Cubeta>,
    pub conversa: Option<Conversa>,
    llamada: Option<(u64, AbortHandle)>,
    fallos: u32,
    /// La única cita que vale; las anteriores ya no.
    cita: u64,
    pub presencia: Presencia,
    /// Cuándo se quedó sin conversación.
    corte: Instant,
    /// Para no repartir mi foto sin parar.
    pub fotos: Cubeta,
}
impl Default for Contacto {
    fn default() -> Self {
        Contacto {
            tarjeta: None,
            contada: None,
            tarjetas: None,
            conversa: None,
            llamada: None,
            fallos: 0,
            cita: 0,
            presencia: Presencia::Dormido,
            corte: Instant::now(),
            fotos: Cubeta::nueva(1, 3),
        }
    }
}

impl Contacto {
    /// Cabe otro nombre u otra foto suya.
    pub fn otra_tarjeta(&mut self, cada: Duration) -> bool {
        self.tarjetas
            .get_or_insert_with(|| Cubeta::cada(cada, TARJETAS))
            .cabe(Instant::now())
    }
}

impl Cerebro {
    pub(super) fn abrir_puerta(&mut self) {
        let n = self.otro();
        self.n_puerta = n;
        let mut o = OpcionesPuerta::nuevas(self.llave.clone(), self.puentes(), self.conocidos());
        o.anunciar_numero = self.o.anunciar_numero;
        self.lanzar(async move {
            Some(Aviso::PuertaAbierta(
                n,
                Puerta::abrir(o).await.map(Arc::new),
            ))
        });
    }

    /// Con otro puente hace falta otra puerta. Las conversaciones se vuelven a abrir solas.
    pub(super) fn cambiar_de_puerta(&mut self) {
        let mut colgados = vec![];
        for (id, c) in &mut self.contactos {
            if let Some((_, llamada)) = c.llamada.take() {
                llamada.abort();
            }
            if c.conversa.take().is_some() {
                c.corte = Instant::now();
                colgados.push(*id);
            }
        }
        // Si con la puerta nueva no contestan, se ven dormidos como en cualquier otro corte.
        for id in colgados {
            self.dejo_de_tocar(id);
            self.luego(self.o.tiempos.parpadeo, Aviso::Dormir(id));
        }
        if let Some(vieja) = self.puerta.take() {
            self.despedidas.spawn(async move { vieja.cerrar().await });
        }
        self.red = Conexion::Buscando;
        self.resuelto(&[Codigo::PuenteNoSirve]);
        self.abrir_puerta();
    }

    pub(super) fn puerta_abierta(&mut self, r: Result<Arc<Puerta>, Error>) {
        let n = self.n_puerta;
        let puerta = match r {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("la puerta no abrió: {e}");
                self.red = Conexion::SinInternet;
                return self.luego(Duration::from_secs(5), Aviso::AbrirPuerta(n));
            }
        };
        let (buzon, p) = (self.buzon.clone(), puerta.clone());
        tokio::spawn(async move {
            while let Some(h) = p.contestar().await {
                if buzon.send(Aviso::Toca(n, Arc::new(h))).is_err() {
                    return;
                }
            }
        });
        let (buzon, mut conexion) = (self.buzon.clone(), puerta.conexion());
        tokio::spawn(async move {
            loop {
                let c = *conexion.borrow_and_update();
                if buzon.send(Aviso::Conexion(n, c)).is_err() || conexion.changed().await.is_err() {
                    return;
                }
            }
        });
        self.puerta = Some(puerta);
        // Mientras se abría pudo cambiar la lista.
        self.poner_conocidos();
        self.llamar_a_todos();
    }

    pub(super) fn cambio_la_red(&mut self, c: Conexion) {
        let volvio = c == Conexion::Lista && self.red != Conexion::Lista;
        self.red = c;
        match c {
            Conexion::Lista => self.resuelto(&[Codigo::PuenteNoSirve, Codigo::SinInternet]),
            // Con un puente propio, no conectar suele ser culpa de su dirección y no de internet.
            Conexion::SinInternet if matches!(self.puentes(), Puentes::Propio(_)) => {
                self.poner_problema(Problema::nuevo(Codigo::PuenteNoSirve))
            }
            _ => {}
        }
        if volvio {
            self.llamar_a_todos();
        }
    }

    /// Con quién se habla sin los límites de los desconocidos: amigos y gente de mi sala.
    fn conocidos(&self) -> HashSet<Id> {
        self.amigos
            .iter()
            .map(|a| a.id)
            .chain(self.gente_de_sala())
            .collect()
    }
    pub(super) fn poner_conocidos(&self) {
        if let Some(p) = &self.puerta {
            p.poner_amigos(self.conocidos());
        }
    }

    fn me_interesa(&self, id: Id) -> bool {
        self.es_amigo(id)
            || self.pendientes.enviadas.iter().any(|e| e.de == Some(id))
            || self.busco_al_anfitrion(id)
    }

    /// Olvida las esperas y llama ya: volvió la red o la computadora despertó.
    pub(super) fn llamar_a_todos(&mut self) {
        let de_enviadas = self.pendientes.enviadas.iter().filter_map(|e| e.de);
        let quienes: HashSet<Id> = self
            .amigos
            .iter()
            .map(|a| a.id)
            .chain(de_enviadas)
            .collect();
        for id in quienes {
            self.llamar_ya(id);
        }
        let sin_dueno = self.pendientes.enviadas.iter().filter(|e| e.de.is_none());
        for clave in sin_dueno.map(|e| e.clave.clone()).collect::<Vec<_>>() {
            self.buscar_numero(clave);
        }
        self.buscar_al_anfitrion();
    }

    pub(super) fn llamar_ya(&mut self, id: Id) {
        self.contactos.entry(id).or_default().fallos = 0;
        self.llamar(id);
    }

    fn llamar(&mut self, id: Id) {
        let n = self.otro();
        let Some(puerta) = self.puerta.clone().filter(|_| id != self.yo) else {
            return;
        };
        let c = self.contactos.entry(id).or_default();
        if c.conversa.is_some() || c.llamada.is_some() {
            return;
        }
        let trabajo = async move {
            Some(Aviso::Llamada {
                a: id,
                n,
                r: puerta.llamar(id).await.map(Arc::new),
            })
        };
        c.cita = n;
        let trabajo = self.lanzar(trabajo);
        if let Some(c) = self.contactos.get_mut(&id) {
            c.llamada = Some((n, trabajo));
        }
    }

    pub(super) fn toca_llamar(&mut self, a: Id, cita: u64) {
        if self.contactos.get(&a).is_some_and(|c| c.cita == cita) && self.me_interesa(a) {
            self.llamar(a);
        }
    }

    fn citar(&mut self, a: Id) {
        if !self.me_interesa(a) {
            return;
        }
        let cita = self.otro();
        let Some(c) = self.contactos.get_mut(&a) else {
            return;
        };
        c.cita = cita;
        let cuando = espera(&self.o.tiempos.reintentos_amigo, c.fallos);
        self.luego(cuando, Aviso::Llamar { a, cita });
    }

    pub(super) fn termino_llamada(&mut self, a: Id, n: u64, r: Result<Arc<Hilo>, Error>) {
        let Some(c) = self
            .contactos
            .get_mut(&a)
            .filter(|c| c.llamada.as_ref().is_some_and(|l| l.0 == n))
        else {
            return;
        };
        c.llamada = None;
        match r {
            Ok(h) => self.adoptar(h),
            Err(e) => {
                tracing::debug!("{} no contesta: {e}", a.corta());
                if c.conversa.is_some() {
                    return;
                }
                c.fallos = c.fallos.saturating_add(1);
                self.citar(a);
                self.anfitrion_no_contesta(a, e == Error::NoEsta);
            }
        }
    }

    /// Una conversación recién abierta, la haya empezado quien la haya empezado.
    pub(super) fn adoptar(&mut self, hilo: Arc<Hilo>) {
        let (id, n, yo) = (hilo.id(), self.otro(), self.yo);
        // También se lee la que no se va a quedar: lo que ya venía en camino por ella no se pierde.
        tokio::spawn(leer(hilo.clone(), id, n, self.buzon.clone()));
        let c = self.contactos.entry(id).or_default();
        let llame_yo = hilo.llame_yo();
        if let Some(v) = &c.conversa
            && !queda_la_nueva(yo, id, v.desde.elapsed(), v.llame_yo, llame_yo)
        {
            tokio::spawn(async move { hilo.cerrar().await });
            return;
        }
        if !llame_yo
            && !red::gana_mi_llamada(yo, id)
            && let Some((_, mia)) = c.llamada.take()
        {
            mia.abort();
        }
        let (salida, cola) = mpsc::channel(COLA);
        tokio::spawn(escribir(hilo, cola, self.o.tiempos.sin_leer));
        c.conversa = Some(Conversa {
            n,
            llame_yo,
            desde: Instant::now(),
            salida,
            dicho: None,
            invitacion: None,
            mutua: false,
        });
        self.saludar(id);
    }

    /// Todo lo que esa persona debe saber de mí. Se repite entero en cada conversación: así ningún corte pierde nada.
    fn saludar(&mut self, id: Id) {
        self.decir(
            id,
            MsjPuerta::Hola {
                protocolo: PROTOCOLO,
                tarjeta: self.mi_tarjeta(),
            },
        );
        if self.es_amigo(id) {
            self.decir(id, MsjPuerta::Acepto);
        } else if self.pendientes.enviadas.iter().any(|e| e.de == Some(id)) {
            self.decir(id, MsjPuerta::QuieroAgregarte);
        }
        if self.busco_al_anfitrion(id) {
            self.pedir_entrar();
        }
        // Dónde estoy y las invitaciones salen solas al publicar.
    }

    pub(super) fn mi_tarjeta(&self) -> Tarjeta {
        Tarjeta {
            nombre: self.perfil.nombre.clone(),
            foto: self.perfil.foto.clone(),
            edicion: self.perfil.edicion,
        }
    }

    /// Falso si ahora no hay conversación con esa persona.
    pub(super) fn decir(&mut self, id: Id, m: MsjPuerta) -> bool {
        let Some(c) = self.contactos.get_mut(&id) else {
            return false;
        };
        let Some(v) = &c.conversa else { return false };
        let salio = v.salida.try_send(m).is_ok();
        if !salio {
            tracing::info!("{} no lee lo que se le manda: se corta", id.corta());
            c.conversa = None;
            c.corte = Instant::now();
            self.citar(id);
            self.luego(self.o.tiempos.parpadeo, Aviso::Dormir(id));
        }
        salio
    }
    /// Para mandar algo desde un trabajo aparte.
    pub(super) fn salida_a(&self, id: Id) -> Option<mpsc::Sender<MsjPuerta>> {
        Some(self.contactos.get(&id)?.conversa.as_ref()?.salida.clone())
    }

    pub(super) fn colgo(&mut self, de: Id, n: u64, cierre: Cierre) {
        let Some(c) = self.contactos.get_mut(&de) else {
            return;
        };
        let Some(v) = c.conversa.take_if(|v| v.n == n) else {
            return;
        };
        tracing::debug!("se cortó con {}: {cierre}", de.corta());
        c.fallos = if v.mutua {
            0
        } else {
            c.fallos.saturating_add(1)
        };
        c.corte = Instant::now();
        let despierto = c.presencia != Presencia::Dormido;
        self.dejo_de_tocar(de);
        self.citar(de);
        self.olvidar_contactos_sueltos();
        if despierto {
            self.luego(self.o.tiempos.parpadeo, Aviso::Dormir(de));
        }
    }

    /// De los desconocidos con quienes ya no se habla no se guarda nada. De la gente de mi sala sí: volver a llamar no
    /// estrena sus topes.
    pub(super) fn olvidar_contactos_sueltos(&mut self) {
        let mut contactos = std::mem::take(&mut self.contactos);
        let de_sala = self.gente_de_sala();
        contactos.retain(|id, c| {
            c.conversa.is_some()
                || c.llamada.is_some()
                || self.me_interesa(*id)
                || de_sala.contains(id)
        });
        self.contactos = contactos;
    }

    /// Pasó el rato de gracia. Si nadie contesta, o contesta pero no me cuenta dónde está, se ve dormido: quien me quitó de
    /// sus amigos no se distingue de quien cerró Burbuja.
    pub(super) fn dormir(&mut self, a: Id) {
        if let Some(c) = self.contactos.get_mut(&a)
            && c.conversa.as_ref().is_none_or(|v| !v.mutua)
            && c.corte.elapsed() + Duration::from_millis(50) >= self.o.tiempos.parpadeo
        {
            c.presencia = Presencia::Dormido;
            self.retiro_la_invitacion(a);
        }
    }
}

async fn leer(hilo: Arc<Hilo>, de: Id, n: u64, buzon: mpsc::UnboundedSender<Aviso>) {
    let mut tope = Cubeta::nueva(RITMO.0, RITMO.1);
    loop {
        while !tope.cabe(Instant::now()) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let aviso = match hilo.recibir().await {
            Ok(m) => Aviso::De { de, m },
            Err(ErrorHilo::Cerrado(cierre)) => {
                let _ = buzon.send(Aviso::Colgo { de, n, cierre });
                return;
            }
            // De una versión más nueva: se salta.
            Err(e) => {
                tracing::debug!("{} dijo algo que no se entiende: {e}", de.corta());
                continue;
            }
        };
        if buzon.send(aviso).is_err() {
            return;
        }
    }
}

async fn escribir(hilo: Arc<Hilo>, mut cola: mpsc::Receiver<MsjPuerta>, sin_leer: Duration) {
    while let Some(m) = cola.recv().await {
        match timeout(sin_leer, hilo.mandar(&m)).await {
            Ok(Ok(())) => {}
            Ok(Err(ErrorHilo::Cerrado(_))) => return,
            Ok(Err(e)) => tracing::warn!("un mensaje no se pudo mandar: {e}"),
            Err(_) => break,
        }
    }
    hilo.cerrar().await;
}
