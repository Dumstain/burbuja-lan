//! La sala en la que estoy, sea mía o de otra persona: qué se sabe de ella, cómo empieza y cómo termina.
use super::{
    Cerebro, HECHO,
    alojar::Partida,
    aparatos::Puesta,
    azar,
    capsulas::CapsulaPuesta,
    compartir::Compartida,
    direcciones::Direcciones,
    gente::{EnlaceVivo, Persona, ULTIMAS_PALABRAS},
    juegos::{JuegoPuesto, SinElegir},
    traen::EnSala,
};
use crate::{
    Oreja,
    avisos::{DeSala, Responde},
    cubeta::Cubeta,
    mensajes::{ANFITRION, ClaveSala, Como, MsjPuerta, MsjSala, Negativa, Tramo},
    reparto::Reparto,
    vida::Vida,
};
use adaptador::Tarjeta;
use comun::{
    Id,
    api::{Codigo, Fase, Problema, Resultado, Solicitud, Suceso},
    enlace::Pase,
};
use escudo::Escudo;
use red::{Cable, Distancias, Senas};
use std::{
    collections::{HashMap, VecDeque},
    net::Ipv4Addr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::{OwnedMutexGuard, RwLock, oneshot},
    task::{JoinHandle, JoinSet},
    time::timeout,
};

/// Lo que se espera a que el cable termine de cerrarse antes de quitar la tarjeta. Con alguien caído en la sala se le está llamando,
/// y la red tarda unos 3 s en cerrar una llamada que nadie contesta.
const CIERRE: Duration = Duration::from_millis(3500);

/// Cuántos de los que saqué se recuerdan, y cuántos programas esperan a que el Escudo los atienda.
const TOPE_VETADOS: usize = 500;
const TOPE_PASAN: usize = 64;

/// Por dónde va mi entrada. Quien abre la burbuja siempre está dentro.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Etapa {
    Tocando,
    Entrando,
    Dentro,
}

pub(super) struct SaludoEnCurso {
    pub numero: u64,
    pub oyeron: Vec<Id>,
    pub responde: Responde,
}

pub(super) struct SalaViva {
    pub n: u64,
    /// Se suelta al salir, aunque la despedida siga.
    pub vida: Vida,
    pub clave: ClaveSala,
    pub anfitrion: Id,
    pub nombre_anfitrion: String,
    pub soy_anfitrion: bool,
    pub etapa: Etapa,
    /// La red es `192.168.<red>.0/24`.
    pub red: Option<u8>,
    pub lugar: u8,
    /// Los demás, por orden de llegada.
    pub gente: Vec<Persona>,
    pub version: u32,
    pub mi_turno: u32,
    pub como: Como,
    pub juego: Option<JuegoPuesto>,
    pub sin_elegir: SinElegir,
    pub partida: Partida,
    pub emulador: EnSala,
    pub capsula: Option<CapsulaPuesta>,
    pub compartida: Compartida,

    pub puesta: Puesta,
    pub intento: u64,
    pub descartadas: Vec<u8>,
    pub turno_tarjeta: Option<OwnedMutexGuard<()>>,
    pub cable: Option<Arc<Cable>>,
    /// Mientras lo tenga hay un cable, abierto o abriéndose. Al soltarlo, se cierra.
    pub fin_del_cable: Option<oneshot::Sender<()>>,
    /// Así nació el cable. El ajuste se puede cambiar después: vale desde la siguiente burbuja.
    pub ocultando_ip: Option<bool>,
    pub senas: Option<Senas>,
    /// A cuánto le queda cada puente público a quien abrió la burbuja. Quien entra la usa una vez, al abrir su cable.
    pub distancias: Distancias,
    /// Lo que mide quien entra desde que llama a la puerta, para lo mismo.
    pub medida: Option<JoinHandle<Distancias>>,
    pub reparto: Arc<Reparto>,
    pub direcciones: Direcciones,
    pub oreja: Option<Arc<dyn Oreja>>,
    pub saludo: Option<SaludoEnCurso>,
    pub oidos: Cubeta,
    pub dichos: Cubeta,
    /// Lo que escribí más rápido de lo que se puede decir, o mientras entraba.
    pub por_decir: VecDeque<String>,
    pub ultimo_pulso: Instant,
    pub pulsos: u64,

    pub escudo: Option<Arc<Escudo>>,
    pub vista_escudo: comun::api::Escudo,
    pub escudo_ocupado: bool,
    pub escudo_pendiente: bool,
    pub a_mano: Vec<(u16, bool, bool)>,
    /// Programas que la persona dejó pasar y el Escudo todavía no sabe.
    pub pasan: Vec<String>,
    /// El Escudo ya sabe cuáles son mis juegos.
    pub sabe_mis_juegos: bool,

    // --- Solo quien abre ---
    pub pase: Pase,
    pub turnos: u32,
    pub invitados: Vec<Id>,
    pub tocando: Vec<Solicitud>,
    /// Admitidos que todavía no traen sus señas, y gente que se cayó: su lugar y desde cuándo se guarda.
    pub lugares: HashMap<Id, (u8, Instant)>,
    /// A quienes saqué: ver [`SalaViva::vetar`].
    pub vetados: Vec<Id>,
    /// Llegaron antes de que el cable estuviera listo.
    pub por_pasar: Vec<Id>,

    // --- Solo quien entra ---
    pub mi_pase: Option<Pase>,
    /// Desde cuándo espero algo del anfitrión: que conteste, o que vuelva.
    pub espero_desde: Option<Instant>,
    /// Desde cuándo tengo internet mientras espero a que vuelva.
    pub con_red_desde: Option<Instant>,
    pub ultimo_toque: Instant,
    /// Llamadas a su puerta que no contestó.
    pub intentos: u32,
    pub tramos: HashMap<u8, Tramo>,
}

impl SalaViva {
    fn nueva(
        n: u64,
        anfitrion: Id,
        nombre_anfitrion: String,
        soy_anfitrion: bool,
        etapa: Etapa,
    ) -> Self {
        let azar = azar();
        let (mut clave, mut pase) = ([0; 16], [0; 16]);
        clave.copy_from_slice(&azar[..16]);
        pase.copy_from_slice(&azar[16..]);
        SalaViva {
            n,
            vida: Vida::default(),
            clave,
            anfitrion,
            nombre_anfitrion,
            soy_anfitrion,
            etapa,
            red: None,
            lugar: ANFITRION,
            gente: vec![],
            version: 0,
            mi_turno: 0,
            como: Como::default(),
            juego: None,
            sin_elegir: SinElegir::default(),
            partida: Partida::nueva(soy_anfitrion),
            emulador: EnSala::default(),
            capsula: None,
            compartida: Compartida::default(),
            puesta: Puesta::Falta,
            intento: 0,
            descartadas: vec![],
            turno_tarjeta: None,
            cable: None,
            fin_del_cable: None,
            ocultando_ip: None,
            senas: None,
            distancias: vec![],
            medida: None,
            reparto: Arc::new(Reparto::nuevo()),
            direcciones: Direcciones::default(),
            oreja: None,
            saludo: None,
            oidos: Cubeta::nueva(5, 10),
            dichos: Cubeta::nueva(1, 5),
            por_decir: VecDeque::new(),
            ultimo_pulso: Instant::now(),
            pulsos: 0,
            escudo: None,
            vista_escudo: Default::default(),
            escudo_ocupado: false,
            escudo_pendiente: false,
            a_mano: vec![],
            pasan: vec![],
            sabe_mis_juegos: false,
            pase,
            turnos: 0,
            invitados: vec![],
            tocando: vec![],
            lugares: HashMap::new(),
            vetados: vec![],
            por_pasar: vec![],
            mi_pase: None,
            espero_desde: None,
            con_red_desde: None,
            ultimo_toque: Instant::now(),
            intentos: 0,
            tramos: HashMap::new(),
        }
    }

    /// No vuelve a entrar mientras dure esta sala. Si ya son muchos se olvida al primero.
    pub fn vetar(&mut self, id: Id) {
        al_final(&mut self.vetados, id, TOPE_VETADOS, |x| *x == id);
    }
    /// Para cuando el Escudo se desocupe.
    pub fn dejar_pasar(&mut self, programa: String) {
        let este = programa.clone();
        al_final(&mut self.pasan, programa, TOPE_PASAN, |x| *x == este);
    }
    /// También. De cada puerto solo importa lo último, así que nunca son más que los puertos que hay.
    pub fn puerta(&mut self, puerto: u16, udp: bool, abierta: bool) {
        self.a_mano.retain(|x| (x.0, x.1) != (puerto, udp));
        self.a_mano.push((puerto, udp, abierta));
    }

    pub fn mi_ip(&self) -> Option<Ipv4Addr> {
        self.ip(self.lugar)
    }
    pub fn ip(&self, lugar: u8) -> Option<Ipv4Addr> {
        Some(Ipv4Addr::new(192, 168, self.red?, lugar))
    }
    pub fn persona(&self, id: Id) -> Option<&Persona> {
        self.gente.iter().find(|p| p.id == id)
    }
    pub fn persona_mut(&mut self, id: Id) -> Option<&mut Persona> {
        self.gente.iter_mut().find(|p| p.id == id)
    }
    pub fn tarjeta(&self) -> Option<&Arc<dyn Tarjeta>> {
        match &self.puesta {
            Puesta::Lista(t) => Some(t),
            _ => None,
        }
    }
    /// El camino al anfitrión sigue vivo.
    pub fn veo_al_anfitrion(&self) -> bool {
        self.persona(self.anfitrion)
            .and_then(|p| p.enlace.as_ref())
            .is_some_and(EnlaceVivo::vivo)
    }

    pub fn fase(&self) -> Fase {
        if self.etapa == Etapa::Tocando {
            return Fase::Tocando;
        }
        if matches!(self.puesta, Puesta::Abriendo { preguntando: true }) {
            return Fase::Permiso;
        }
        if self.soy_anfitrion && self.senas.is_none() {
            return Fase::Preparando;
        }
        if self.etapa == Etapa::Entrando {
            return Fase::Entrando;
        }
        if !self.soy_anfitrion && !self.veo_al_anfitrion() {
            return Fase::Reconectando;
        }
        match self.puesta {
            Puesta::Lista(_) => Fase::Abierta,
            Puesta::No => Fase::SinTarjeta,
            Puesta::Falta | Puesta::Abriendo { .. } if self.soy_anfitrion => Fase::Preparando,
            Puesta::Falta | Puesta::Abriendo { .. } => Fase::Entrando,
        }
    }
}

/// Lo pone al final, sin repetirlo y sin pasar de `tope`: salen los más viejos.
pub(super) fn al_final<T>(v: &mut Vec<T>, nuevo: T, tope: usize, es_el: impl Fn(&T) -> bool) {
    v.retain(|x| !es_el(x));
    v.push(nuevo);
    let sobran = v.len().saturating_sub(tope);
    v.drain(..sobran);
}

impl Cerebro {
    // --- Abrir y salir ---

    pub(super) fn abrir_sala(&mut self) -> Resultado {
        if self.sala.as_ref().is_some_and(|s| s.soy_anfitrion) {
            return HECHO;
        }
        self.salir(None);
        let (yo, nombre) = (self.yo, self.perfil.nombre.clone());
        self.estrenar_sala(yo, nombre, true, Etapa::Dentro);
        self.mirar_redes();
        self.vigilar_juego();
        HECHO
    }

    pub(super) fn estrenar_sala(&mut self, anfitrion: Id, nombre: String, mia: bool, etapa: Etapa) {
        let n = self.otro();
        self.problema = None;
        self.sala = Some(SalaViva::nueva(n, anfitrion, nombre, mia, etapa));
        self.hilos.con_prisa(true);
        tracing::info!("sala nueva de {}", anfitrion.corta());
    }

    /// Termina la sala para mí; si es mía, para todos. Todo lo que haya abierto se cierra aparte.
    pub(super) fn salir(&mut self, por: Option<Codigo>) {
        self.salir_del_emulador();
        let Some(mut s) = self.sala.take() else {
            return;
        };
        self.hilos.con_prisa(false);
        drop(std::mem::take(&mut s.vida));
        let tocando = std::mem::take(&mut s.tocando);
        let esperan = std::mem::take(&mut s.por_pasar);
        for id in tocando.into_iter().map(|t| t.de).chain(esperan) {
            self.decir(id, MsjPuerta::NoPasa(Negativa::Cerrada));
        }
        if !s.soy_anfitrion && !(s.etapa == Etapa::Dentro && s.veo_al_anfitrion()) {
            self.decir(s.anfitrion, MsjPuerta::YaNoQuiero);
        }
        let saludo = s.saludo.take().map(|x| x.responde);
        let esperan = s.partida.esperan().into_iter();
        for responde in esperan.chain(s.compartida.esperan()).chain(saludo) {
            self.contestar(responde, super::falla(Codigo::SalaCerrada));
        }
        self.problema = por.map(|c| match c {
            Codigo::SalaCerrada
            | Codigo::SalaLlena
            | Codigo::EnlaceNoSirve
            | Codigo::RedChoca
            | Codigo::SinInternet => Problema::nuevo(c),
            c => super::sobre_alguien(c, s.nombre_anfitrion.clone()),
        });
        tracing::info!(
            "fuera de la sala ({por:?}); paquetes: {}",
            s.reparto.resumen()
        );
        self.suceder(Suceso::Revento { por });
        if matches!(s.puesta, Puesta::No) {
            // Si se murió el ayudante, nadie quitó lo que había puesto.
            self.mirar_restos();
        }
        self.despedidas.spawn(despedir(s, self.cables.clone()));
        self.poner_conocidos();
        self.limpiar_album();
        self.olvidar_contactos_sueltos();
    }

    // --- Lo que llega ---

    pub(super) fn de_la_sala(&mut self, a: DeSala) {
        match a {
            DeSala::Redes(v) => self.elegir_red(&v),
            DeSala::Direcciones(v) => self.mis_direcciones(&v),
            DeSala::AvisoTarjeta(intento, a) => self.aviso_de_tarjeta(intento, a),
            DeSala::Tarjeta {
                intento,
                escudo,
                turno,
                r,
            } => {
                let Some(s) = &mut self.sala else { return };
                s.escudo = Some(escudo);
                s.turno_tarjeta = Some(turno);
                if s.intento == intento {
                    self.tarjeta_lista(r);
                }
            }
            DeSala::Cable(r) => self.cable_listo(r),
            DeSala::AbrirCable => self.abrir_cable(),
            DeSala::Senas(s) => self.dar_senas(s),
            DeSala::Llamada { a, n, r } => self.termino_llamada_de_sala(a, n, r),
            DeSala::Contesto(e) => {
                if !self.llego_un_atajo(&e) {
                    self.enlazar(e);
                }
            }
            DeSala::Atajo { a, cable, enlace } => self.atajo_abierto(a, cable, enlace),
            DeSala::Llamar { a, cita } => self.toca_enlazar(a, cita),
            DeSala::De { enlace, m } => self.por_el_control(enlace, m),
            DeSala::Camino { enlace, estado } => self.cambio_de_camino(enlace, estado),
            DeSala::EscudoListo(v) => self.escudo_listo(v),
            DeSala::Oreja(o) => self.oreja_lista(o),
            DeSala::Oido(de, datos) => self.se_oyo(de, &datos),
            DeSala::FinDelSaludo(n) => self.fin_del_saludo(n),
            DeSala::Abierto { juego, abierto } => self.juego_abierto(&juego, abierto),
            DeSala::Mirados(v) => self.mis_juegos_mirados(v),
            DeSala::Abrio {
                juego,
                r,
                hora,
                responde,
            } => {
                let r = self.juego_abrio(&juego, r, hora);
                self.contestar(responde, r);
            }
            DeSala::Marcha { n, r, turno } => self.servidor_encendio(n, r, turno),
            DeSala::Servidor {
                n,
                estado,
                registro,
            } => self.servidor_dijo(n, estado, registro),
            DeSala::ParaCompartir(h, zip, responde) => {
                let r = self.lista_para_compartir(h, zip);
                self.contestar(responde, r);
            }
            DeSala::CompartidaRevisada(h, r) => self.compartida_revisada(h, r),
        }
    }
}

/// Algo que se terminó de abrir cuando la sala ya no estaba: se cierra con el mismo cuidado que si hubiera llegado a usarse.
pub(super) async fn llego_tarde(a: DeSala, cables: Arc<RwLock<()>>) {
    match a {
        DeSala::Tarjeta {
            r: Ok(t), turno, ..
        } => {
            // Puede que la sala todavía se esté despidiendo.
            sin_cables(&cables, ULTIMAS_PALABRAS + CIERRE).await;
            t.cerrar().await;
            drop(turno);
        }
        DeSala::Marcha {
            r: Ok(m), turno, ..
        } => {
            m.apagar().await;
            drop(turno);
        }
        _ => {}
    }
}

/// Con la tarjeta se va el permiso del firewall. Un cable que siga abierto lo toma por cambio de red, vuelve a abrir sus puertos ya
/// sin él, y Windows pregunta: por eso la tarjeta se quita después. Con plazo, porque su turno se tiene que soltar siempre.
async fn sin_cables(cables: &RwLock<()>, plazo: Duration) {
    if timeout(plazo, cables.write()).await.is_err() {
        tracing::warn!("el cable no termina de cerrarse");
    }
}

/// Se despide de todos y espera a que cada cosa termine de cerrarse, en este orden: los enlaces, el cable y la tarjeta.
async fn despedir(mut s: SalaViva, cables: Arc<RwLock<()>>) {
    s.reparto.poner(None);
    // Quien la oye tarda un segundo en soltar el puerto, y en la burbuja siguiente hace falta en cuanto se entra.
    s.oreja = None;
    let adios = if s.soy_anfitrion {
        MsjSala::Revento
    } else {
        MsjSala::Adios
    };
    let mut adioses = JoinSet::new();
    for e in s.gente.into_iter().filter_map(|p| p.enlace) {
        let _ = e.salida.try_send(adios.clone());
        adioses.spawn(e.despedir());
    }
    let red = async {
        while adioses.join_next().await.is_some() {}
        drop((s.cable.take(), s.fin_del_cable.take()));
        sin_cables(&cables, CIERRE).await;
        if let Puesta::Lista(t) = s.puesta {
            t.cerrar().await;
        }
        drop(s.turno_tarjeta.take());
    };
    let servidor = async {
        if let Some(c) = s.capsula.take() {
            c.apagar().await;
        }
    };
    tokio::join!(red, servidor);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_una_sala_de_muchas_horas_nada_crece_sin_tope() {
        let mut s = SalaViva::nueva(1, Id([1; 32]), "Ana".into(), true, Etapa::Dentro);
        let quien = |n: u32| {
            let mut id = [0; 32];
            id[..4].copy_from_slice(&n.to_le_bytes());
            Id(id)
        };
        for n in 0..5_000 {
            s.vetar(quien(n));
            s.vetar(quien(4_999));
            s.dejar_pasar(format!("juego-{n}.exe"));
            s.puerta((n % 9) as u16 + 5_000, n % 2 == 0, n % 5 == 0);
        }
        assert_eq!(s.vetados.len(), TOPE_VETADOS);
        // Se olvida a los primeros, no a los últimos.
        assert!(s.vetados.contains(&quien(4_999)) && !s.vetados.contains(&quien(0)));
        assert_eq!(s.pasan.len(), TOPE_PASAN);
        assert_eq!(s.pasan.last().unwrap(), "juego-4999.exe");
        assert_eq!(s.a_mano.len(), 18);
        // De un puerto vale lo último que se pidió.
        s.puerta(5_000, true, true);
        s.puerta(5_000, true, false);
        let suyas: Vec<_> = s.a_mano.iter().filter(|x| x.0 == 5_000 && x.1).collect();
        assert_eq!(suyas, [&(5_000, true, false)]);
    }
}
