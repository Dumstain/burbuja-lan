//! El servidor de una cápsula visto desde Burbuja: abre los puertos, enciende el proceso encerrado, le pasa lo que
//! llega y decide qué puede salir. El encerrado nunca toca la red: solo pide.
mod comprobar;
mod cuota;
mod hijo;
mod mensajes;
mod red;

pub use comprobar::comprobar_encierro;
pub use hijo::encerrado;

use crate::{
    Clase, Falla, Paquete, Puerto, Resultado,
    encierro::{Fin, Orden, Proceso, carpeta_neutra},
    marcha::{Diario, Marcha, Motivo},
};
use comun::api::EstadoServidor;
use cuota::{Cuota, Espera, Haciendo, Procesador};
use mensajes::{AlHijo, AlPadre, TOPE_AL_PADRE, TOPE_UDP, escribir, leer};
use red::{Llegada, Red};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    io,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{Instant, MissedTickBehavior, interval, sleep, sleep_until, timeout},
};

/// Lo que se le ve y se le hace al proceso encerrado desde afuera. Aparte para probar cómo se le cuida sin depender de la PC.
trait Encerrado {
    fn procesador(&self) -> Option<Duration>;
    fn fin(&mut self) -> &mut oneshot::Receiver<Fin>;
    async fn terminar(self) -> Option<Fin>;
}
impl Encerrado for Proceso {
    fn procesador(&self) -> Option<Duration> {
        self.procesador()
    }
    fn fin(&mut self) -> &mut oneshot::Receiver<Fin> {
        &mut self.fin
    }
    async fn terminar(self) -> Option<Fin> {
        self.terminar().await
    }
}

/// Alguien de la sala, como lo ve el servidor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Persona {
    pub nombre: String,
    pub ip: Ipv4Addr,
    pub anfitrion: bool,
}

/// Lo que ocupa el motor de JavaScript antes de cargar el guion, con holgura. Va aparte de lo que pide la cápsula.
/// En Linux la pila del motor también cuenta para el tope; en Windows, solo lo que se llega a usar de ella.
const MEMORIA_BASE: usize = if cfg!(windows) { 24 << 20 } else { 40 << 20 };
/// Cosas entregadas al hijo sin contestar. Lo que no cabe espera en la red, o se pierde si es UDP.
const EN_VUELO: usize = 64;
const PULSO: Duration = Duration::from_millis(100);
const CAIDAS_SEGUIDAS: u32 = 3;
/// Con este rato andando bien, la cuenta de caídas vuelve a cero.
const RACHA_BUENA: Duration = Duration::from_secs(60);
const RELOJ_MINIMO: Duration = Duration::from_millis(10);
const TOPE_RELOJES: usize = 256;
/// Lo que se espera a leer lo último que dijo un servidor que ya murió.
const ULTIMAS_PALABRAS: Duration = Duration::from_millis(500);
const DEMASIADO: &str = "manda demasiado; se descarta una parte";

/// La red de la burbuja siempre es /24.
fn de_la_burbuja(mia: Ipv4Addr, otra: Ipv4Addr) -> bool {
    otra.is_broadcast() || (mia.octets()[..3] == otra.octets()[..3] && otra.octets()[3] != 0)
}

/// Para todos los de la sala.
fn es_aviso(ip: Ipv4Addr) -> bool {
    ip.octets()[3] == 255
}

struct Obra {
    ejecutable: PathBuf,
    archivo: String,
    guion: String,
    memoria: usize,
    puertos: Vec<Puerto>,
    ip: Ipv4Addr,
    gente: Vec<Persona>,
    red: Red,
    diario: Arc<Diario>,
    estado: watch::Sender<EstadoServidor>,
}

/// Enciende el servidor de una cápsula de clase `servidor`. Se llama dentro de tokio.
///
/// `ejecutable` es el de Burbuja, que con `--capsula` corre [`encerrado`]. `ip` es la de esta PC en la burbuja: los
/// puertos se abren solo ahí. Si alguno está ocupado, la falla dice cuál.
pub async fn encender(
    paquete: &Paquete,
    ejecutable: &Path,
    ip: Ipv4Addr,
    gente: Vec<Persona>,
) -> Resultado<Marcha> {
    let (Clase::Servidor(ficha), Some(guion)) = (&paquete.manifiesto.clase, paquete.guion()) else {
        return Err(Falla::nueva(
            "clase",
            "esta cápsula no trae servidor",
            "this capsule has no server",
        ));
    };
    let mut red = Red::abrir(ip, &ficha.escucha, &paquete.manifiesto.puertos).await?;
    red.poner_gente(&gente);
    let (avisa, estado) = watch::channel(EstadoServidor::Encendiendo);
    let diario = Arc::new(Diario::default());
    let (gente_nueva, cambios) = mpsc::unbounded_channel();
    let obra = Obra {
        ejecutable: ejecutable.into(),
        archivo: ficha.archivo.clone(),
        guion: guion.into(),
        memoria: (ficha.memoria_mb as usize) << 20,
        puertos: ficha.escucha.clone(),
        ip,
        gente,
        red,
        diario: diario.clone(),
        estado: avisa,
    };
    let tarea = tokio::spawn(obra.cuidar(cambios));
    Ok(Marcha {
        estado,
        diario,
        gente: Some(gente_nueva),
        tarea: Some(tarea),
    })
}

impl Obra {
    /// Lo enciende y, si cae, lo vuelve a encender hasta que se rinde.
    async fn cuidar(mut self, mut cambios: mpsc::UnboundedReceiver<Vec<Persona>>) {
        let mut caidas = 0;
        loop {
            let nacio = Instant::now();
            let motivo = match self.una_vez(&mut cambios).await {
                Ok(Some(m)) => m,
                Ok(None) => break,
                Err(e) => {
                    self.diario
                        .anotar(&format!("no se pudo encender: {:?}", e.kind()));
                    Motivo::Cayo
                }
            };
            self.red.colgar_todo();
            self.diario.poner_motivo(motivo);
            caidas = if nacio.elapsed() > RACHA_BUENA {
                1
            } else {
                caidas + 1
            };
            // Un guion con un error volvería a fallar igual.
            if caidas >= CAIDAS_SEGUIDAS || motivo == Motivo::Guion {
                self.estado.send_replace(EstadoServidor::Cayo);
                break;
            }
            self.estado.send_replace(EstadoServidor::Encendiendo);
            sleep(Duration::from_millis(500) * caidas).await;
        }
        self.red.cerrar().await;
    }

    /// Una vida del proceso. Vuelve cuando se cayó o hubo que matarlo, o con `None` si pidieron apagarlo.
    async fn una_vez(
        &mut self,
        cambios: &mut mpsc::UnboundedReceiver<Vec<Persona>>,
    ) -> io::Result<Option<Motivo>> {
        let (entrada_hijo, mut entrada) = io::pipe()?;
        let (mut salida, salida_hijo) = io::pipe()?;
        let proceso = Proceso::crear(Orden {
            programa: self.ejecutable.clone(),
            argumentos: vec!["--capsula".into()],
            carpeta: carpeta_neutra(),
            ambiente: Vec::new(),
            entrada: Some(entrada_hijo),
            salida: salida_hijo,
            encierro: Some(self.memoria + MEMORIA_BASE),
            caja_comun: false,
        })
        .await?;
        // Las tuberías son de las de esperar: cada una en su hilo. Terminan cuando muere el hijo y se rompen.
        let (al_hijo, mut por_mandar) = mpsc::unbounded_channel::<AlHijo>();
        thread::Builder::new()
            .name("capsula-manda".into())
            .spawn(move || {
                while let Some(m) = por_mandar.blocking_recv() {
                    if escribir(&mut entrada, &m).is_err() {
                        break;
                    }
                }
            })?;
        let (llego, del_hijo) = mpsc::channel::<AlPadre>(256);
        thread::Builder::new()
            .name("capsula-oye".into())
            .spawn(move || {
                while let Ok(Some(m)) = leer(&mut salida, TOPE_AL_PADRE) {
                    if llego.blocking_send(m).is_err() {
                        break;
                    }
                }
            })?;
        Ok(self.acompanar(proceso, al_hijo, del_hijo, cambios).await)
    }

    /// Lo atiende hasta que se cae, hay que matarlo o piden apagarlo.
    async fn acompanar(
        &mut self,
        mut proceso: impl Encerrado,
        al_hijo: mpsc::UnboundedSender<AlHijo>,
        mut del_hijo: mpsc::Receiver<AlPadre>,
        cambios: &mut mpsc::UnboundedReceiver<Vec<Persona>>,
    ) -> Option<Motivo> {
        let mut vida = Vida::nueva(al_hijo);
        let mut pulso = interval(PULSO);
        pulso.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let (mut espera, mut encerrado) = (Espera::default(), false);
        // Cómo murió y hasta cuándo se le sigue oyendo.
        let mut muerto: Option<(Option<Fin>, Instant)> = None;
        loop {
            let hay_lugar = encerrado && muerto.is_none() && vida.en_vuelo.len() < EN_VUELO;
            let despertar = vida
                .relojes
                .values()
                .filter(|r| !r.en_vuelo)
                .map(|r| r.toca)
                .min();
            tokio::select! {
                // Primero lo que lo puede apagar: hablando sin parar no debe poder taparlo.
                biased;
                _ = pulso.tick() => {
                    if let Some((fin, hasta)) = muerto {
                        if Instant::now() >= hasta {
                            return Some(self.como_murio(fin));
                        }
                        continue;
                    }
                    let total = proceso.procesador();
                    let (usado, aguanta) = total.map_or((Duration::ZERO, true), |t| vida.procesador.mirar(t));
                    if !aguanta {
                        self.diario.anotar("usa demasiado procesador");
                        return Some(Motivo::Lento);
                    }
                    let haciendo = match (encerrado, vida.en_vuelo.is_empty()) {
                        (false, _) => Haciendo::Arranca,
                        (true, false) => Haciendo::Funcion,
                        (true, true) => Haciendo::Nada,
                    };
                    if !espera.pulso(haciendo, usado) {
                        return Some(Motivo::Lento);
                    }
                }
                g = cambios.recv() => match g {
                    Some(g) => {
                        self.red.poner_gente(&g);
                        self.gente.clone_from(&g);
                        if encerrado {
                            vida.entregar(Tarea::Otra, AlHijo::Gente(g));
                        }
                    }
                    None => {
                        if muerto.is_none() {
                            proceso.terminar().await;
                        }
                        return None;
                    }
                },
                // No basta con que se rompa su tubería: otro programa que nació a la vez pudo quedarse con una copia.
                fin = proceso.fin(), if muerto.is_none() => {
                    muerto = Some((fin.ok(), Instant::now() + ULTIMAS_PALABRAS));
                }
                m = del_hijo.recv() => match m {
                    Some(AlPadre::Encerrado) if !encerrado => {
                        encerrado = true;
                        espera.contesto();
                        vida.entregar(Tarea::Inicio, AlHijo::Inicio {
                            archivo: self.archivo.clone(),
                            guion: self.guion.clone(),
                            ip: self.ip,
                            puertos: self.puertos.iter().map(Puerto::to_string).collect(),
                            memoria: self.memoria as u64,
                            gente: self.gente.clone(),
                        });
                    }
                    Some(AlPadre::Hecho) => {
                        espera.contesto();
                        self.hecho(&mut vida);
                    }
                    Some(AlPadre::NoCarga(e)) => {
                        self.diario.anotar(&e);
                        return Some(Motivo::Guion);
                    }
                    Some(m) => self.atender(&mut vida, m),
                    None => {
                        let fin = match muerto {
                            Some((fin, _)) => fin,
                            None => match timeout(Duration::from_secs(1), proceso.fin()).await {
                                Ok(fin) => fin.ok(),
                                // Pudo callarse o mandar basura y seguir vivo, o tardar en morir porque la PC está llena. Se le mata: su código
                                // ya no dice nada, pero si se acabó la memoria se sigue sabiendo.
                                Err(_) => proceso.terminar().await.filter(|f| f.sin_memoria),
                            },
                        };
                        return Some(self.como_murio(fin));
                    }
                },
                () = sleep_until(despertar.unwrap_or_else(Instant::now)), if hay_lugar && despertar.is_some() => vida.dar_la_hora(),
                l = self.red.llegada(), if hay_lugar => match l {
                    Llegada::Udp { puerto, de, datos } => vida.entregar(Tarea::Otra, AlHijo::Udp { puerto, de, datos }),
                    Llegada::Conecto { conexion, puerto, de } => vida.entregar(Tarea::Otra, AlHijo::Conecto { conexion, puerto, de }),
                    Llegada::Tcp { conexion, datos } => vida.entregar(Tarea::Otra, AlHijo::Tcp { conexion, datos }),
                    Llegada::Cerro { conexion } => vida.entregar(Tarea::Cierre(conexion), AlHijo::Cerro { conexion }),
                },
            }
        }
    }

    fn como_murio(&self, fin: Option<Fin>) -> Motivo {
        let Some(fin) = fin else { return Motivo::Cayo };
        if fin.sin_memoria {
            return Motivo::Memoria;
        }
        // En hexadecimal, que es como se buscan los errores de Windows.
        self.diario.anotar(&fin.codigo.map_or_else(
            || "lo cerró el sistema".into(),
            |c| format!("se cerró con el código {c:#x}"),
        ));
        Motivo::Cayo
    }

    fn hecho(&mut self, vida: &mut Vida) {
        match vida.en_vuelo.pop_front() {
            Some(Tarea::Inicio) => {
                self.estado.send_replace(EstadoServidor::Listo);
            }
            // Hasta aquí: antes de enterarse del cierre pudo contestar lo último que le mandaron.
            Some(Tarea::Cierre(c)) => self.red.colgar(c),
            Some(Tarea::Reloj(id)) => {
                if let Some(r) = vida.relojes.get_mut(&id) {
                    r.en_vuelo = false;
                }
            }
            Some(Tarea::Otra) | None => {}
        }
    }

    /// Lo que pide el hijo. Todo se vuelve a comprobar aquí: sus propias comprobaciones no cuentan.
    fn atender(&mut self, vida: &mut Vida, m: AlPadre) {
        let alcanza = vida.cuota.mensaje()
            && match &m {
                AlPadre::Tcp { datos, .. } => vida.cuota.bytes(datos.len()),
                _ => true,
            };
        if !alcanza {
            vida.avisar_una_vez(&self.diario, DEMASIADO);
            // A una conexión no se le puede quitar un pedazo de en medio: se cuelga.
            if let AlPadre::Tcp { conexion, .. } = m {
                self.red.colgar(conexion);
            }
            if !matches!(m, AlPadre::Cerrar { .. } | AlPadre::Parar { .. }) {
                return;
            }
        }
        match m {
            AlPadre::Udp { puerto, a, datos } => {
                let destinos = self.red.destinos(puerto, a);
                let Some(destinos) = destinos.filter(|_| datos.len() <= TOPE_UDP) else {
                    vida.avisar_una_vez(
                        &self.diario,
                        "quiso mandar a una dirección que no le toca; se descartó",
                    );
                    return;
                };
                let alcanza = (!es_aviso(a.0) || vida.cuota.aviso())
                    && vida.cuota.bytes(datos.len() * destinos.len());
                if alcanza {
                    self.red.mandar_udp(puerto, &destinos, &datos);
                } else {
                    vida.avisar_una_vez(&self.diario, DEMASIADO);
                }
            }
            AlPadre::Tcp { conexion, datos } => self.red.mandar_tcp(conexion, datos),
            AlPadre::Cerrar { conexion } => self.red.colgar(conexion),
            AlPadre::Reloj { reloj, ms, repite } => {
                if vida.relojes.len() < TOPE_RELOJES {
                    let cada = Duration::from_millis(ms.into()).max(RELOJ_MINIMO);
                    vida.relojes.insert(
                        reloj,
                        Reloj {
                            cada,
                            repite,
                            toca: Instant::now() + cada,
                            en_vuelo: false,
                        },
                    );
                }
            }
            AlPadre::Parar { reloj } => {
                vida.relojes.remove(&reloj);
            }
            AlPadre::Registro(s) => self.diario.anotar(&s),
            AlPadre::Encerrado | AlPadre::Hecho | AlPadre::NoCarga(_) | AlPadre::Comprobado(_) => {}
        }
    }
}

/// Qué se le entregó al hijo, para saber qué significa su siguiente «hecho».
enum Tarea {
    Inicio,
    Reloj(u32),
    Cierre(u32),
    Otra,
}

struct Reloj {
    cada: Duration,
    repite: bool,
    toca: Instant,
    /// Se entregó y no ha contestado: no se le acumulan.
    en_vuelo: bool,
}

struct Vida {
    al_hijo: mpsc::UnboundedSender<AlHijo>,
    en_vuelo: VecDeque<Tarea>,
    relojes: HashMap<u32, Reloj>,
    cuota: Cuota,
    procesador: Procesador,
    avisado: Option<&'static str>,
}
impl Vida {
    fn nueva(al_hijo: mpsc::UnboundedSender<AlHijo>) -> Self {
        Vida {
            al_hijo,
            en_vuelo: VecDeque::new(),
            relojes: HashMap::new(),
            cuota: Cuota::nueva(),
            procesador: Procesador::nuevo(),
            avisado: None,
        }
    }
    fn entregar(&mut self, tarea: Tarea, m: AlHijo) {
        self.en_vuelo.push_back(tarea);
        // Si falla es que murió, y de eso se entera quien lee su salida.
        let _ = self.al_hijo.send(m);
    }
    fn dar_la_hora(&mut self) {
        let ahora = Instant::now();
        let mut tocan: Vec<(Instant, u32)> = self
            .relojes
            .iter()
            .filter(|(_, r)| !r.en_vuelo && r.toca <= ahora)
            .map(|(id, r)| (r.toca, *id))
            .collect();
        tocan.sort_unstable();
        for (_, id) in tocan {
            if let Some(r) = self.relojes.get_mut(&id) {
                // Sin recuperar los que se perdieron: un reloj atrasado no debe soltar una ráfaga.
                (r.toca, r.en_vuelo) = ((r.toca + r.cada).max(ahora), true);
                if !r.repite {
                    self.relojes.remove(&id);
                }
            }
            self.entregar(Tarea::Reloj(id), AlHijo::Reloj { reloj: id });
        }
    }
    fn avisar_una_vez(&mut self, diario: &Diario, que: &'static str) {
        if self.avisado != Some(que) {
            self.avisado = Some(que);
            diario.anotar(que);
        }
    }
}

#[cfg(test)]
mod pruebas;
