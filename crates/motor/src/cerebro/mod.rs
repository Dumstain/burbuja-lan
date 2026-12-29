//! La tarea dueña de todo el estado. Nunca espera: lo que tarda se lanza con [`Cerebro::lanzar`] y vuelve como aviso.
mod alojar;
mod amigos;
mod anfitrion;
mod aparatos;
mod atajo;
mod caminos;
mod capsulas;
mod compartir;
mod dentro;
mod direcciones;
mod emulador;
mod entrada;
mod estado;
mod fotos;
mod gente;
mod juegos;
mod mudanza;
mod numeros;
mod ordenes;
mod partida;
mod presencia;
mod puerta;
mod reconocer;
mod sala;
mod tienda;
mod traen;

use crate::{
    Opciones,
    avisos::{Aviso, DeSala, Responde},
    cubeta::Cubeta,
    guardado::{AmigoGuardado, Escritor, JuegosGuardados, Pendientes, Perfil, Recuerdos},
    hilos::Hilos,
    imagenes::Album,
    motor::Ventana,
};
use ::capsulas::{Paquete, Tienda};
use comun::{
    Id,
    api::{Ajustes, Codigo, Conexion, Hora, Invitacion, Problema, Resultado, Suceso},
};
use red::{Llave, Puentes, Puerta};
use sala::SalaViva;
use std::{
    collections::{HashMap, HashSet},
    mem::Discriminant,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    sync::{
        Mutex, RwLock,
        mpsc::{UnboundedReceiver, UnboundedSender},
    },
    task::JoinSet,
};

const PULSO_EN_SALA: Duration = Duration::from_secs(1);
const PULSO_EN_CASA: Duration = Duration::from_secs(10);
/// Si entre dos pulsos el reloj avanza esto de más, la computadora estuvo dormida.
const SALTO: Duration = Duration::from_secs(20);
/// Avisos que se atienden antes de publicar.
const TANDA: usize = 64;
/// Cada cuánto suena lo mismo por la misma persona, y cuántas veces de golpe.
const ENTRE_SUCESOS: (Duration, u32) = (Duration::from_secs(30), 3);
/// Personas de las que se recuerda cuánto han sonado.
const TOPE_SONADOS: usize = 500;

pub(crate) const HECHO: Resultado = Ok(comun::api::Respuesta::Hecho);
pub(crate) fn falla(codigo: Codigo) -> Resultado {
    Err(Problema::nuevo(codigo))
}
pub(crate) fn interno(detalle: &str) -> Resultado {
    Err(Problema::con(Codigo::Interno, detalle))
}
/// Quien todavía no dice su nombre no deja un hueco en la frase.
pub(crate) fn sobre_alguien(codigo: Codigo, nombre: String) -> Problema {
    let dato = Some(nombre).filter(|n| !n.is_empty());
    Problema { codigo, dato }
}

pub(crate) struct Cerebro {
    o: Arc<Opciones>,
    ventana: Arc<Ventana>,
    buzon: UnboundedSender<Aviso>,
    escritor: Escritor,
    album: Arc<Album>,
    hilos: Hilos,

    llave: Llave,
    yo: Id,
    perfil: Perfil,
    amigos: Vec<AmigoGuardado>,
    pendientes: Pendientes,
    juegos: JuegosGuardados,
    /// Los míos que no estaban en su sitio la última vez que se miró.
    faltan: HashSet<String>,
    /// La cita de la revisión que va en camino.
    revisando: Option<u64>,
    ajustes: Ajustes,
    tienda: Arc<Tienda>,
    /// Instalar y quitar cápsulas, de una en una.
    turno_tienda: Arc<Mutex<()>>,
    /// La última cápsula que se enseñó, y de dónde salió: es la única que se puede instalar.
    mirada: Option<(PathBuf, Box<Paquete>)>,
    numeros: numeros::Numeros,
    /// Si un corte dejó algo puesto. `None`: todavía no se sabe.
    restos: Option<bool>,
    quitando_restos: bool,

    puerta: Option<Arc<Puerta>>,
    /// Cuál puerta es la buena: al cambiar de puente se abre otra.
    n_puerta: u64,
    red: Conexion,
    contactos: HashMap<Id, puerta::Contacto>,
    /// Los números que se están buscando y cómo le fue a la última búsqueda.
    busquedas: HashMap<String, amigos::Busqueda>,
    invitaciones: Vec<Invitacion>,
    /// Las que rechacé: no vuelven a aparecer hasta que esa persona invite de nuevo.
    sin_ganas: HashMap<Id, amigos::SinGanas>,
    /// Solicitudes de desconocidos que caben.
    solicitudes: Cubeta,
    pedidas: fotos::Pedidas,

    sala: Option<SalaViva>,
    emulador: emulador::Manejo,
    /// Solo una tarjeta a la vez: la sala nueva espera a que la anterior termine de quitar la suya.
    turno_tarjeta: Arc<Mutex<()>>,
    /// Lo lee cada cable mientras está abierto. Quien quita una tarjeta espera antes a poder escribirlo.
    cables: Arc<RwLock<()>>,
    /// Y un solo servidor de cápsula: el siguiente puede querer los mismos puertos.
    turno_servidor: Arc<Mutex<()>>,
    /// Salas que se están despidiendo.
    despedidas: JoinSet<()>,

    problema: Option<Problema>,
    /// El disco no acepta lo que se quiere recordar.
    sin_guardar: bool,
    /// Lo que se le va a contestar a la pantalla en cuanto la foto lo enseñe.
    contestadas: Vec<(Responde, Resultado)>,
    sucesos: Vec<Suceso>,
    /// Cuánto puede sonar cada cosa por cada quien.
    sonados: HashMap<(Discriminant<Suceso>, Option<Id>), Cubeta>,
    /// Cambió algo que no está en la foto, como una imagen que ya llegó.
    despertar: bool,
    ultimo: u64,
    version: u64,
    publicada: comun::api::Estado,
    reloj: SystemTime,
}

impl Cerebro {
    pub fn nuevo(
        o: Opciones,
        r: Recuerdos,
        escritor: Escritor,
        album: Arc<Album>,
        ventana: Arc<Ventana>,
        hilos: Hilos,
        buzon: UnboundedSender<Aviso>,
    ) -> Self {
        let yo = r.llave.id();
        let tienda = Arc::new(Tienda::abrir(o.datos.join("capsulas")));
        let mut c = Cerebro {
            o: Arc::new(o),
            ventana,
            buzon,
            escritor,
            album,
            hilos,
            llave: r.llave,
            yo,
            perfil: r.perfil,
            amigos: r.amigos,
            pendientes: r.pendientes,
            juegos: r.juegos,
            faltan: HashSet::new(),
            revisando: None,
            ajustes: r.ajustes,
            tienda,
            turno_tienda: Arc::default(),
            mirada: None,
            numeros: numeros::Numeros::recordar(r.numeros),
            restos: None,
            quitando_restos: false,
            puerta: None,
            n_puerta: 0,
            red: Conexion::Buscando,
            contactos: HashMap::new(),
            busquedas: HashMap::new(),
            invitaciones: vec![],
            sin_ganas: HashMap::new(),
            solicitudes: Cubeta::cada(amigos::ENTRE_SOLICITUDES.0, amigos::ENTRE_SOLICITUDES.1),
            pedidas: fotos::Pedidas::default(),
            sala: None,
            emulador: emulador::Manejo::default(),
            turno_tarjeta: Arc::default(),
            cables: Arc::default(),
            turno_servidor: Arc::default(),
            despedidas: JoinSet::new(),
            problema: None,
            sin_guardar: false,
            contestadas: vec![],
            sucesos: vec![],
            sonados: HashMap::new(),
            despertar: false,
            ultimo: 0,
            version: 0,
            publicada: Default::default(),
            reloj: SystemTime::now(),
        };
        c.caducar_pendientes();
        c.publicar();
        c
    }

    pub async fn vivir(mut self, mut cartas: UnboundedReceiver<Aviso>) {
        tracing::info!(
            "Burbuja {} encendida, soy {}",
            env!("CARGO_PKG_VERSION"),
            self.yo.corta()
        );
        self.limpiar_album();
        self.averiguar_mi_numero();
        self.abrir_puerta();
        self.buscar_juegos(None);
        self.revisar_juegos();
        self.mirar_restos();
        let mut toca = tokio::time::Instant::now() + PULSO_EN_CASA;
        loop {
            let primera = tokio::select! {
                a = cartas.recv() => a,
                () = tokio::time::sleep_until(toca) => None,
            };
            let (mut siguiente, mut quedan) = (primera, TANDA);
            while let Some(a) = siguiente {
                if let Aviso::Apagar(avisa) = a {
                    self.apagar().await;
                    let _ = avisa.send(());
                    return;
                }
                self.atender(a);
                quedan -= 1;
                siguiente = if quedan > 0 {
                    cartas.try_recv().ok()
                } else {
                    None
                };
            }
            let ahora = tokio::time::Instant::now();
            let cada = if self.sala.is_some() {
                PULSO_EN_SALA
            } else {
                PULSO_EN_CASA
            };
            if ahora >= toca {
                self.pulso(cada);
                toca = ahora + cada;
            }
            toca = toca.min(ahora + cada);
            while self.despedidas.try_join_next().is_some() {}
            self.pedir_numeros();
            self.publicar();
        }
    }

    fn atender(&mut self, a: Aviso) {
        match a {
            Aviso::Orden(o, responde) => self.obedecer(o, responde),
            Aviso::Apagar(_) => {}
            Aviso::MiNumero(n) => {
                self.perfil.numero = Some((self.yo, n));
                self.guardar_perfil();
            }
            Aviso::Numero(id, n, tardo) => self.numero_listo(id, n, tardo),
            Aviso::OtroNumero => {} // al terminar la tanda se pide el que falte
            Aviso::Restos(hay) => {
                self.restos.get_or_insert(hay);
            }
            Aviso::RestosQuitados(r, responde) => {
                let r = self.restos_quitados(r);
                self.contestar(responde, r);
            }
            Aviso::PuertaAbierta(n, r) if n == self.n_puerta => self.puerta_abierta(r),
            Aviso::AbrirPuerta(n) if n == self.n_puerta && self.puerta.is_none() => {
                self.abrir_puerta()
            }
            Aviso::Conexion(n, c) if n == self.n_puerta => self.cambio_la_red(c),
            Aviso::Toca(n, h) if n == self.n_puerta => self.adoptar(h),
            Aviso::PuertaAbierta(..)
            | Aviso::AbrirPuerta(_)
            | Aviso::Conexion(..)
            | Aviso::Toca(..) => {}
            Aviso::Llamada { a, n, r } => self.termino_llamada(a, n, r),
            Aviso::Llamar { a, cita } => self.toca_llamar(a, cita),
            Aviso::De { de, m } => self.por_la_puerta(de, m),
            Aviso::Colgo { de, n, cierre } => self.colgo(de, n, cierre),
            Aviso::Dormir(a) => self.dormir(a),
            #[cfg(test)]
            Aviso::Dormida(rato) => self.reloj -= rato,
            #[cfg(test)]
            Aviso::CortarEnlaces => self.sala.iter().for_each(SalaViva::cortar_enlaces),
            #[cfg(test)]
            Aviso::PuertosDelCable(r) => {
                let cable = self.sala.as_ref().and_then(|s| s.cable.as_ref());
                let _ = r.send(cable.map(|c| c.puertos()).unwrap_or_default());
            }
            #[cfg(test)]
            Aviso::DondeEspera(r) => {
                let senas = self.sala.as_ref().and_then(|s| s.senas.as_ref());
                let _ = r.send(senas.and_then(|s| s.donde_espera()));
            }
            #[cfg(test)]
            Aviso::Reenviados(r) => {
                let s = self.sala.as_ref();
                let _ = r.send(s.map_or(0, |s| s.reparto.cuenta(crate::reparto::Fin::Reenviado)));
            }
            Aviso::BuscarNumero(clave, cita) => {
                if self.busquedas.get(&clave).is_some_and(|b| b.cita == cita) {
                    self.buscar_numero(clave);
                }
            }
            Aviso::NumeroBuscado(clave, cita, r) => self.numero_buscado(clave, cita, r),
            Aviso::Guardado(bien) => self.sin_guardar = !bien,
            Aviso::MiFoto(r, responde) => {
                let r = self.mi_foto_lista(r);
                self.contestar(responde, r);
            }
            Aviso::ImagenRecibida(h, bien) => self.imagen_recibida(h, bien),
            Aviso::Encontrados(v, responde) => {
                self.juegos_encontrados(v);
                if let Some(r) = responde {
                    self.contestar(r, HECHO);
                }
            }
            Aviso::Agregado(r, responde) => {
                let r = self.juego_agregado(r);
                self.contestar(responde, r);
            }
            Aviso::Revisados(cita, v) => self.juegos_revisados(cita, &v),
            Aviso::Mirada(ruta, r, responde) => {
                let r = self.capsula_mirada(ruta, r);
                self.contestar(responde, r);
            }
            Aviso::TiendaCambio(r, responde) => {
                let r = self.tienda_cambio(r);
                self.contestar(responde, r);
            }
            Aviso::Emulador(n, d) => self.dice_el_emulador(n, d),
            Aviso::ArchivoElegido(de, ruta, responde) => {
                let r = self.archivo_elegido(de, ruta);
                self.contestar(responde, r);
            }
            Aviso::LoMio(mio) => self.vi_lo_mio(mio),
            Aviso::Sala(n, a) => {
                if self.sala.as_ref().is_some_and(|s| s.n == n) {
                    self.de_la_sala(a);
                } else {
                    // Se reintentaba la tarjeta y la sala terminó: pudo quedar lo de la anterior.
                    if self.sala.is_none() && matches!(a, DeSala::Tarjeta { r: Err(_), .. }) {
                        self.mirar_restos();
                    }
                    self.despedidas
                        .spawn(sala::llego_tarde(a, self.cables.clone()));
                }
            }
        }
    }

    fn pulso(&mut self, cada: Duration) {
        let ahora = SystemTime::now();
        let paso = ahora.duration_since(self.reloj).unwrap_or_default();
        self.reloj = ahora;
        if paso > cada.max(PULSO_EN_CASA) + SALTO {
            tracing::info!("la computadora estuvo dormida: se vuelve a llamar a todos");
            self.llamar_a_todos();
        }
        self.caducar_pendientes();
        self.atender_tarjetas();
        self.pedir_las_que_faltan();
        self.pulso_de_sala();
    }

    async fn apagar(&mut self) {
        self.salir(None);
        self.publicar();
        self.contactos.clear();
        let puerta = self.puerta.take();
        let mut despedidas = std::mem::take(&mut self.despedidas);
        tokio::join!(
            async {
                if let Some(p) = puerta {
                    p.cerrar().await;
                }
            },
            // No `join_all`: si una se cayó o se agotó el plazo de apagar, revienta aquí.
            async { while despedidas.join_next().await.is_some() {} },
        );
    }

    // --- Herramientas ---

    /// Un número que no se ha usado, para distinguir llamadas, citas y salas.
    fn otro(&mut self) -> u64 {
        self.ultimo += 1;
        self.ultimo
    }

    /// Hace algo que tarda y entrega lo que resulte.
    fn lanzar(
        &self,
        trabajo: impl Future<Output = Option<Aviso>> + Send + 'static,
    ) -> tokio::task::AbortHandle {
        let buzon = self.buzon.clone();
        tokio::spawn(async move {
            if let Some(a) = trabajo.await {
                let _ = buzon.send(a);
            }
        })
        .abort_handle()
    }
    /// Lo mismo para lo que ocupa el disco o el procesador.
    fn lanzar_pesado(&self, trabajo: impl FnOnce() -> Option<Aviso> + Send + 'static) {
        let buzon = self.buzon.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(a) = trabajo() {
                let _ = buzon.send(a);
            }
        });
    }
    fn luego(&self, cuando: Duration, a: Aviso) {
        self.lanzar(async move {
            tokio::time::sleep(cuando).await;
            Some(a)
        });
    }
    fn luego_en_sala(&self, cuando: Duration, a: DeSala) {
        if let Some(s) = &self.sala {
            self.luego(cuando, Aviso::Sala(s.n, a));
        }
    }

    /// Quien recibe la respuesta ya puede ver el resultado en el estado.
    fn contestar(&mut self, responde: Responde, r: Resultado) {
        self.contestadas.push((responde, r));
    }
    /// Lo que suena o se anima. Alguien puede entrar y salir, o invitar y arrepentirse, sin parar: cada quien tiene su tope.
    fn suceder(&mut self, s: Suceso) {
        let quien = match &s {
            Suceso::Desperto(id)
            | Suceso::SolicitudDe(id)
            | Suceso::AmigoNuevo(id)
            | Suceso::InvitacionDe(id)
            | Suceso::Toco(id)
            | Suceso::Entro(id)
            | Suceso::Salio(id)
            | Suceso::Aloja(id)
            | Suceso::Comparte(id) => Some(*id),
            Suceso::AJugar => None,
            // Los dichos ya tienen el suyo, y una sala solo termina una vez.
            Suceso::Dijo { .. } | Suceso::Revento { .. } => return self.sucesos.push(s),
        };
        if self.sonados.len() >= TOPE_SONADOS {
            self.sonados.clear();
        }
        let tope = self
            .sonados
            .entry((std::mem::discriminant(&s), quien))
            .or_insert_with(|| Cubeta::cada(ENTRE_SUCESOS.0, ENTRE_SUCESOS.1));
        if tope.cabe(Instant::now()) {
            self.sucesos.push(s);
        }
    }
    fn poner_problema(&mut self, p: Problema) {
        tracing::warn!("problema: {:?}", p.codigo);
        self.problema = Some(p);
    }
    /// Ya no pasa ninguno de estos.
    fn resuelto(&mut self, codigos: &[Codigo]) {
        if self
            .problema
            .as_ref()
            .is_some_and(|p| codigos.contains(&p.codigo))
        {
            self.problema = None;
        }
    }

    fn puentes(&self) -> Puentes {
        self.o.puentes.clone().unwrap_or_else(|| {
            Puentes::de_ajuste(self.ajustes.puente.as_deref()).unwrap_or_default()
        })
    }

    fn guardar_perfil(&self) {
        self.escritor.guardar("perfil", &self.perfil);
    }
    fn guardar_amigos(&self) {
        self.escritor.guardar("amigos", &self.amigos);
    }
    fn guardar_pendientes(&self) {
        self.escritor.guardar("pendientes", &self.pendientes);
    }
    fn guardar_juegos(&self) {
        self.escritor.guardar("juegos", &self.juegos);
    }
}

pub(crate) fn hora() -> Hora {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Bytes que nadie puede adivinar: una llave nueva es exactamente eso.
pub(crate) fn azar() -> [u8; 32] {
    Llave::nueva().secreto()
}
pub(crate) fn azar_u64() -> u64 {
    let [a, b, c, d, e, f, g, h, ..] = azar();
    u64::from_le_bytes([a, b, c, d, e, f, g, h])
}

/// La espera que toca después de `fallos` intentos, con hasta 20 % de más para que no llamen todos a la vez.
pub(crate) fn espera(tabla: &[Duration], fallos: u32) -> Duration {
    let base = tabla
        .get(fallos as usize)
        .or(tabla.last())
        .copied()
        .unwrap_or(Duration::from_secs(5));
    base + base.mul_f64((azar_u64() % 1000) as f64 / 5000.0)
}

/// Si dos personas se llamaron a la vez quedan dos conexiones y los dos lados tienen que quedarse con la misma. Una que
/// llega cuando la otra ya llevaba un rato no es un cruce: el otro perdió la vieja y volvió a llamar.
pub(crate) fn queda_la_nueva(
    yo: Id,
    otro: Id,
    edad: Duration,
    llame_yo_la_vieja: bool,
    llame_yo_la_nueva: bool,
) -> bool {
    llame_yo_la_vieja == llame_yo_la_nueva
        || edad > Duration::from_secs(10)
        || llame_yo_la_nueva == red::gana_mi_llamada(yo, otro)
}
