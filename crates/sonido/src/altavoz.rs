//! La tarjeta de sonido. Abrirla tarda unas cuatro décimas, así que un hilo propio la tiene lista mientras la ventana está al
//! frente; si no, la abre con lo primero que haya que tocar y la suelta cuando lleva rato en silencio.
use crate::{
    Ambiente, Sonido,
    ambiente::SALE,
    mezcla::{Mezclador, Onda},
    repertorio::Repertorio,
};
use cpal::{
    ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError, TryRecvError},
    },
    time::{Duration, Instant, SystemTime},
};

/// Silencio tras el cual se suelta el dispositivo, si la ventana no está al frente.
pub(crate) const REPOSO: Duration = Duration::from_secs(30);
/// Lo que se espera para soltarlo al apagar «Sonidos»: da tiempo a bajar el volumen y a arrepentirse.
pub(crate) const APAGA: Duration = Duration::from_millis(300);
/// El mismo sonido no se repite antes de esto: varios iguales a la vez se suman y asustan.
pub(crate) const ENCIMADOS: Duration = Duration::from_millis(90);
/// Si no se pudo abrir, no se insiste antes de esto.
pub(crate) const REINTENTO: Duration = Duration::from_secs(5);
/// Cada cuánto se mira si el dispositivo sigue ahí.
const VISTAZO: Duration = Duration::from_millis(500);

pub(crate) enum Mensaje {
    /// Cuándo se pidió: mientras se abre la tarjeta, los demás esperan en la cola.
    Tocar(Sonido, f32, Instant),
    Ambiente(Option<Ambiente>),
    AlFrente(bool),
    Encender(bool),
}

/// Con qué se toca. No bloquea nunca; clonarlo comparte el mismo dispositivo.
#[derive(Clone)]
pub struct Altavoz {
    envia: mpsc::Sender<Mensaje>,
}

impl Altavoz {
    /// No abre nada todavía.
    pub fn nuevo() -> Altavoz {
        let (envia, recibe) = mpsc::channel();
        // Si el sistema no da un hilo, el canal queda sin lector y todo calla.
        if let Err(e) = std::thread::Builder::new()
            .name("sonido".into())
            .spawn(move || atender(recibe))
        {
            tracing::warn!("sin sonido: {e}");
        }
        Altavoz { envia }
    }

    pub fn tocar(&self, sonido: Sonido) {
        self.tocar_en(sonido, 0.0);
    }

    /// De qué lado viene: -1 izquierda, 0 en medio, 1 derecha.
    pub fn tocar_en(&self, sonido: Sonido, lado: f32) {
        let _ = self
            .envia
            .send(Mensaje::Tocar(sonido, lado, Instant::now()));
    }

    /// El mar de fondo. Entra en tres segundos y con `None` sale en uno. Se puede llamar cuando cambie la luz: va detrás.
    pub fn ambiente(&self, donde: Option<Ambiente>) {
        let _ = self.envia.send(Mensaje::Ambiente(donde));
    }

    /// Si la ventana está al frente. Mientras lo esté, el dispositivo se queda abierto y cada toque suena con el dedo.
    pub fn al_frente(&self, si: bool) {
        let _ = self.envia.send(Mensaje::AlFrente(si));
    }

    /// El ajuste «Sonidos». Apagado, baja el volumen, suelta el dispositivo y no lo vuelve a abrir.
    pub fn encender(&self, si: bool) {
        let _ = self.envia.send(Mensaje::Encender(si));
    }
}

impl Default for Altavoz {
    fn default() -> Self {
        Altavoz::nuevo()
    }
}

/// Acaba cuando se suelta el último [`Altavoz`].
fn atender(recibe: mpsc::Receiver<Mensaje>) {
    let mut control = Control::nuevo(Tarjeta::abrir);
    loop {
        // Con la tarjeta abierta se van haciendo los demás sonidos, de uno en uno para no retrasar al que se pida.
        let mensaje = match recibe.try_recv() {
            Ok(m) => Some(m),
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) if control.adelantar() => None,
            Err(TryRecvError::Empty) if control.atenta() => match recibe.recv_timeout(VISTAZO) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            Err(TryRecvError::Empty) => match recibe.recv() {
                Ok(m) => Some(m),
                Err(_) => return,
            },
        };
        // Lo que se haya juntado, de una vez: lo que cuenta es cómo quedó.
        for m in mensaje.into_iter().chain(recibe.try_iter()) {
            control.recibir(m, Instant::now());
        }
        control.revisar(Instant::now());
    }
}

/// Lo que se le pide a un dispositivo abierto; separado para poder probar [`Control`] sin tarjeta de sonido.
pub(crate) trait Salida {
    fn frecuencia(&self) -> u32;
    fn pedir(&self, onda: Onda, lado: f32);
    fn ambiente(&self, donde: Option<Ambiente>);
    /// Baja todo a cero sin cortar nada, o lo devuelve.
    fn callar(&self, si: bool);
    /// El dispositivo se desenchufó o el flujo murió.
    fn rota(&self) -> bool;
}

/// Cuándo abrir y cuándo soltar.
pub(crate) struct Control<S, A> {
    abrir: A,
    salida: Option<S>,
    /// Se queda aunque se suelte la tarjeta, para no volver a hacer los sonidos; solo se va al apagar «Sonidos».
    repertorio: Option<Repertorio>,
    /// Desde cuándo está apagado «Sonidos».
    apagado: Option<Instant>,
    al_frente: bool,
    ambiente: Option<Ambiente>,
    /// Cuándo se tocó cada uno por última vez.
    ultimos: [Option<Instant>; Sonido::TODOS.len()],
    /// Hasta cuándo hay algo sonando.
    suena_hasta: Instant,
    no_antes_de: Option<Instant>,
}

impl<S: Salida, A: FnMut() -> Option<S>> Control<S, A> {
    pub(crate) fn nuevo(abrir: A) -> Self {
        Control {
            abrir,
            salida: None,
            repertorio: None,
            apagado: None,
            al_frente: false,
            ambiente: None,
            ultimos: [None; Sonido::TODOS.len()],
            suena_hasta: Instant::now(),
            no_antes_de: None,
        }
    }

    /// Si hay que volver a mirar aunque nadie pida nada.
    pub(crate) fn atenta(&self) -> bool {
        self.salida.is_some() || self.hace_falta()
    }

    /// Si la tarjeta tiene que estar abierta aunque no suene nada.
    fn hace_falta(&self) -> bool {
        self.apagado.is_none() && (self.al_frente || self.ambiente.is_some())
    }

    pub(crate) fn adelantar(&mut self) -> bool {
        self.salida.is_some()
            && self.apagado.is_none()
            && self.repertorio.as_mut().is_some_and(Repertorio::adelantar)
    }

    pub(crate) fn recibir(&mut self, mensaje: Mensaje, ahora: Instant) {
        match mensaje {
            Mensaje::Encender(si) => {
                self.apagado = (!si).then(|| self.apagado.unwrap_or(ahora));
                if let Some(salida) = &self.salida {
                    salida.callar(!si);
                }
            }
            Mensaje::AlFrente(si) => {
                self.al_frente = si;
                self.suena_hasta = self.suena_hasta.max(ahora);
            }
            Mensaje::Ambiente(donde) => {
                if self.ambiente.is_some() && donde.is_none() {
                    self.suena_hasta = self.suena_hasta.max(ahora + Duration::from_secs_f32(SALE));
                }
                self.ambiente = donde;
                if let Some(salida) = &self.salida {
                    salida.ambiente(donde);
                }
            }
            Mensaje::Tocar(sonido, lado, pedido) if self.apagado.is_none() => {
                let ultimo = &mut self.ultimos[sonido.indice()];
                let encimado =
                    ultimo.is_some_and(|t| pedido.saturating_duration_since(t) < ENCIMADOS);
                // Los toques de quien usa la interfaz siempre contestan.
                if encimado && sonido != Sonido::Gota {
                    return;
                }
                *ultimo = Some(pedido);
                self.abierta(ahora);
                if let (Some(salida), Some(repertorio)) = (&self.salida, &mut self.repertorio) {
                    salida.pedir(repertorio.tomar(sonido, pedido), lado);
                    let dura = Duration::from_secs_f32(sonido.segundos());
                    self.suena_hasta = self.suena_hasta.max(ahora + dura);
                }
            }
            Mensaje::Tocar(..) => {}
        }
    }

    /// Deja la tarjeta abierta si se puede.
    fn abierta(&mut self, ahora: Instant) {
        if self.salida.as_ref().is_some_and(S::rota) {
            self.salida = None;
        }
        if self.salida.is_none() && self.no_antes_de.is_none_or(|t| ahora >= t) {
            self.salida = (self.abrir)();
            if let Some(salida) = &self.salida {
                salida.ambiente(self.ambiente);
                let f = salida.frecuencia();
                if self.repertorio.as_ref().is_none_or(|r| r.frecuencia() != f) {
                    self.repertorio = Some(Repertorio::nuevo(f));
                }
            }
            self.no_antes_de = self.salida.is_none().then(|| ahora + REINTENTO);
        }
    }

    pub(crate) fn revisar(&mut self, ahora: Instant) {
        if self.hace_falta() {
            self.abierta(ahora);
            return;
        }
        let sobra = match self.apagado {
            Some(t) => ahora.saturating_duration_since(t) >= APAGA,
            None => ahora.saturating_duration_since(self.suena_hasta) >= REPOSO,
        };
        if self.salida.as_ref().is_some_and(|s| sobra || s.rota()) {
            self.salida = None;
            if self.apagado.is_some() {
                self.repertorio = None;
            }
        }
    }
}

enum Orden {
    Sonar(Onda, f32),
    Ambiente(Option<Ambiente>),
    Callar(bool),
}

struct Tarjeta {
    frecuencia: u32,
    /// Los dos canales tienen su sitio ya apartado: el hilo de audio nunca reserva, ni suelta, ni espera.
    ordenes: mpsc::SyncSender<Orden>,
    acabadas: mpsc::Receiver<Onda>,
    rota: Arc<AtomicBool>,
    _flujo: cpal::Stream,
}

impl Salida for Tarjeta {
    fn frecuencia(&self) -> u32 {
        self.frecuencia
    }

    fn pedir(&self, onda: Onda, lado: f32) {
        self.acabadas.try_iter().for_each(drop);
        let _ = self.ordenes.try_send(Orden::Sonar(onda, lado));
    }

    fn ambiente(&self, donde: Option<Ambiente>) {
        let _ = self.ordenes.try_send(Orden::Ambiente(donde));
    }

    fn callar(&self, si: bool) {
        let _ = self.ordenes.try_send(Orden::Callar(si));
    }

    fn rota(&self) -> bool {
        self.rota.load(Relaxed)
    }
}

impl Tarjeta {
    fn abrir() -> Option<Tarjeta> {
        let dispositivo = cpal::default_host().default_output_device()?;
        let config = dispositivo
            .default_output_config()
            .inspect_err(|e| tracing::debug!("sin sonido: {e}"))
            .ok()?;
        let formato = config.sample_format();
        let config: StreamConfig = config.into();
        match formato {
            SampleFormat::F32 => Tarjeta::con::<f32>(&dispositivo, config),
            SampleFormat::F64 => Tarjeta::con::<f64>(&dispositivo, config),
            SampleFormat::I16 => Tarjeta::con::<i16>(&dispositivo, config),
            SampleFormat::I24 => Tarjeta::con::<cpal::I24>(&dispositivo, config),
            SampleFormat::I32 => Tarjeta::con::<i32>(&dispositivo, config),
            SampleFormat::U8 => Tarjeta::con::<u8>(&dispositivo, config),
            SampleFormat::U16 => Tarjeta::con::<u16>(&dispositivo, config),
            otro => {
                tracing::debug!("sin sonido: formato {otro} no previsto");
                None
            }
        }
    }

    fn con<T: SizedSample + FromSample<f32>>(
        dispositivo: &cpal::Device,
        config: StreamConfig,
    ) -> Option<Tarjeta> {
        let canales = usize::from(config.channels).max(1);
        let frecuencia = config.sample_rate;
        let (ordenes, recoge) = mpsc::sync_channel(32);
        let (devuelve, acabadas) = mpsc::sync_channel(64);
        let rota = Arc::new(AtomicBool::new(false));
        let avisa = rota.clone();
        // Cada vez que se abre, otro mar.
        let semilla = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos());
        let mut mezclador = Mezclador::nuevo(frecuencia, semilla);
        let mut empieza = true;
        let flujo = dispositivo
            .build_output_stream(
                config,
                move |datos: &mut [T], _: &cpal::OutputCallbackInfo| {
                    if std::mem::take(&mut empieza) {
                        urgente();
                    }
                    for orden in recoge.try_iter() {
                        match orden {
                            Orden::Sonar(onda, lado) => {
                                if let Err(sobra) = mezclador.pedir(onda, lado) {
                                    let _ = devuelve.try_send(sobra);
                                }
                            }
                            Orden::Ambiente(donde) => mezclador.ambiente(donde),
                            Orden::Callar(si) => mezclador.callar(si),
                        }
                    }
                    let mut trozo = [[0.0f32; 2]; 128];
                    for parte in datos.chunks_mut(trozo.len() * canales) {
                        let cuadros = parte.len() / canales;
                        mezclador.llenar(&mut trozo[..cuadros], |onda| {
                            let _ = devuelve.try_send(onda);
                        });
                        for (cuadro, v) in parte.chunks_mut(canales).zip(&trozo) {
                            repartir(cuadro, *v);
                        }
                    }
                },
                move |e: cpal::Error| {
                    // Estos tres no detienen el flujo.
                    if !matches!(
                        e.kind(),
                        ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
                    ) {
                        tracing::debug!("se perdió el sonido: {e}");
                        avisa.store(true, Relaxed);
                    }
                },
                None,
            )
            .inspect_err(|e| tracing::debug!("sin sonido: {e}"))
            .ok()?;
        flujo
            .play()
            .inspect_err(|e| tracing::debug!("sin sonido: {e}"))
            .ok()?;
        Some(Tarjeta {
            frecuencia,
            ordenes,
            acabadas,
            rota,
            _flujo: flujo,
        })
    }
}

/// El hilo que llama pasa delante de los demás. Con prioridad normal, un juego cargando deja al audio sin su turno y se corta.
fn urgente() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
        };
        // SAFETY: el asa es la del propio hilo; no hay que cerrarla y vale mientras corre.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    }
}

/// Los dos lados a sus bocinas; con una sola, juntos. En un equipo de 5.1 solo suenan las dos de delante.
fn repartir<T: SizedSample + FromSample<f32>>(cuadro: &mut [T], [izq, der]: [f32; 2]) {
    if let [uno] = cuadro {
        *uno = T::from_sample((izq + der) * 0.5);
        return;
    }
    for (m, v) in cuadro.iter_mut().zip(
        [izq, der]
            .into_iter()
            .map(Some)
            .chain(std::iter::repeat(None)),
    ) {
        *m = v.map_or(T::EQUILIBRIUM, T::from_sample);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Abre el dispositivo de verdad sin pedir ningún sonido (sale silencio). A mano: `-- --ignored`.
    #[test]
    #[ignore = "necesita una tarjeta de sonido"]
    fn abre_el_dispositivo_de_verdad_en_silencio() {
        let tarjeta = Tarjeta::abrir().expect("no se pudo abrir la salida de audio");
        std::thread::sleep(Duration::from_millis(300));
        assert!(!tarjeta.rota());
    }
}
