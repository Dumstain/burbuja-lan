//! La cara del motor hacia quien lo usa: recibe órdenes, guarda la última foto y despierta a la pantalla.
use crate::{
    Opciones,
    avisos::Aviso,
    cerebro::Cerebro,
    guardado::{Escritor, Recuerdos, crear_carpeta},
    hilos::Hilos,
    imagenes::Album,
};
use anyhow::Context;
use comun::api::{Codigo, Estado, Foto, Motor, Orden, Problema, Resultado, Suceso};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, RwLock, mpsc},
    time::Duration,
};
use tokio::{runtime::Runtime, sync::mpsc::UnboundedSender};

/// Más sucesos sin leer que estos no le sirven a nadie: se tiran los viejos.
const TOPE_SUCESOS: usize = 500;
/// Para despedirse de la red, entre los dos menos de 3 s.
const DESPEDIDA: Duration = Duration::from_millis(2500);
const ULTIMO_PLAZO: Duration = Duration::from_millis(300);
/// Y después, para que lo último que cambió llegue al disco aunque esté muy ocupado. La ventana ya no está a la vista: esperar no le estorba a nadie.
const GUARDAR: Duration = Duration::from_secs(10);
const _: () = assert!(DESPEDIDA.as_millis() + ULTIMO_PLAZO.as_millis() < 3000);

/// Lo que comparten el cerebro, que escribe, y la pantalla, que lee.
#[derive(Default)]
pub(crate) struct Ventana {
    foto: RwLock<Arc<Estado>>,
    sucesos: Mutex<Vec<Suceso>>,
    aviso: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}
impl Ventana {
    pub fn poner(&self, foto: Option<Estado>, sucesos: Vec<Suceso>) {
        if let Some(f) = foto {
            *self.foto.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(f);
        }
        {
            let mut v = self.sucesos.lock().unwrap_or_else(PoisonError::into_inner);
            v.extend(sucesos);
            let sobran = v.len().saturating_sub(TOPE_SUCESOS);
            v.drain(..sobran);
        }
        // Se llama ya sin candados: quien despierta puede preguntar en el acto.
        let aviso = self
            .aviso
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(a) = aviso {
            a();
        }
    }
    fn foto(&self) -> Arc<Estado> {
        self.foto
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub(crate) struct MotorReal {
    ventana: Arc<Ventana>,
    album: Arc<Album>,
    buzon: UnboundedSender<Aviso>,
    escritor: Escritor,
    /// `None` cuando ya se apagó.
    motor: Mutex<Option<Runtime>>,
    /// Lo tiene quien está apagando: si además lo pide el sistema, espera a que termine de verdad.
    cierre: Mutex<()>,
}

impl MotorReal {
    pub fn encender(o: Opciones) -> anyhow::Result<Arc<MotorReal>> {
        crear_carpeta(&o.datos).context("no se pudo crear la carpeta de datos")?;
        #[cfg(windows)]
        crate::hilos::com_para_siempre();
        let recuerdos = Recuerdos::leer(&o.datos)?;
        let (buzon, cartas) = tokio::sync::mpsc::unbounded_channel();
        let b = buzon.clone();
        #[cfg(test)]
        let tarda = o.disco_tarda;
        #[cfg(not(test))]
        let tarda = Duration::ZERO;
        let escritor = Escritor::nuevo(o.datos.clone(), tarda, move |bien| {
            let _ = b.send(Aviso::Guardado(bien));
        })?;
        let cuantos = std::thread::available_parallelism()
            .map_or(2, |n| n.get() / 2)
            .clamp(2, 4);
        let hilos = Hilos::default();
        let nacen = hilos.clone();
        let motor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(cuantos)
            .max_blocking_threads(16)
            .thread_name("motor")
            .on_thread_start(move || nacen.nace(cuantos))
            .enable_all()
            .build()?;
        let (ventana, album) = (Arc::<Ventana>::default(), Arc::new(Album::abrir(&o.datos)));
        let cerebro = Cerebro::nuevo(
            o,
            recuerdos,
            escritor.clone(),
            album.clone(),
            ventana.clone(),
            hilos,
            buzon.clone(),
        );
        let vive = motor.spawn(cerebro.vivir(cartas));
        motor.spawn(async move {
            if let Err(e) = vive.await
                && e.is_panic()
            {
                tracing::error!("el cerebro se cayó");
            }
        });
        Ok(Arc::new(MotorReal {
            ventana,
            album,
            buzon,
            escritor,
            motor: Mutex::new(Some(motor)),
            cierre: Mutex::default(),
        }))
    }

    /// Se despide de la red y suelta el motor, en menos de 3 s. `false` si ya se había apagado.
    pub fn despedirse(&self) -> bool {
        let Some(motor) = self
            .motor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        else {
            return false;
        };
        let (avisa, espera) = mpsc::channel();
        if self.buzon.send(Aviso::Apagar(avisa)).is_ok() {
            let _ = espera.recv_timeout(DESPEDIDA);
        }
        motor.shutdown_timeout(ULTIMO_PLAZO);
        true
    }
    /// Espera a que lo último esté en el disco, hasta [`GUARDAR`].
    pub fn terminar_de_guardar(&self) {
        let faltan = self.escritor.esperar(GUARDAR);
        if faltan.is_empty() {
            tracing::info!("Burbuja apagada");
        } else {
            tracing::error!("al cerrar no se alcanzó a guardar: {}", faltan.join(", "));
        }
    }

    /// Como si se fuera la luz: nadie se despide de nadie.
    #[cfg(test)]
    pub fn matar(&self) {
        if let Some(m) = self.motor.lock().unwrap().take() {
            m.shutdown_background();
        }
    }
    /// La computadora no hace nada durante ese rato: ni contesta, ni se despide.
    #[cfg(test)]
    pub fn congelar(&self, rato: Duration) {
        let motor = self.motor.lock().unwrap();
        let motor = motor.as_ref().unwrap();
        for _ in 0..motor.metrics().num_workers() {
            motor.spawn(async move { std::thread::sleep(rato) });
        }
    }
    /// Los enlaces de la sala se caen, como al cambiar de Wi-Fi.
    #[cfg(test)]
    pub fn cortar_enlaces(&self) {
        let _ = self.buzon.send(Aviso::CortarEnlaces);
    }
    /// La computadora durmió ese rato.
    #[cfg(test)]
    pub fn dormir(&self, rato: Duration) {
        let _ = self.buzon.send(Aviso::Dormida(rato));
    }
    #[cfg(test)]
    pub fn puertos_del_cable(&self) -> Vec<u16> {
        let (responde, espera) = mpsc::channel();
        let _ = self.buzon.send(Aviso::PuertosDelCable(responde));
        espera.recv_timeout(DESPEDIDA).unwrap_or_default()
    }
    #[cfg(test)]
    pub fn donde_espera(&self) -> Option<String> {
        let (responde, espera) = mpsc::channel();
        let _ = self.buzon.send(Aviso::DondeEspera(responde));
        espera.recv_timeout(DESPEDIDA).ok().flatten()
    }
    #[cfg(test)]
    pub fn reenviados(&self) -> u64 {
        let (responde, espera) = mpsc::channel();
        let _ = self.buzon.send(Aviso::Reenviados(responde));
        espera.recv_timeout(DESPEDIDA).unwrap_or_default()
    }
}

impl Motor for MotorReal {
    fn estado(&self) -> Arc<Estado> {
        self.ventana.foto()
    }
    fn mandar(&self, orden: Orden) -> mpsc::Receiver<Resultado> {
        let (responde, espera) = mpsc::channel();
        // Si se agotó el plazo de apagar, el buzón puede seguir abierto sin nadie que lo lea.
        let apagado = self
            .motor
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_none();
        if apagado
            || self
                .buzon
                .send(Aviso::Orden(orden, responde.clone()))
                .is_err()
        {
            let _ = responde.send(Err(Problema::con(Codigo::Interno, "el motor está apagado")));
        }
        espera
    }
    fn sucesos(&self) -> Vec<Suceso> {
        std::mem::take(
            &mut *self
                .ventana
                .sucesos
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }
    fn imagen(&self, foto: &Foto) -> Option<PathBuf> {
        match foto {
            Foto::Imagen(h) => self.album.dar(h),
            Foto::Figura(_) => None,
        }
    }
    fn al_cambiar(&self, aviso: Arc<dyn Fn() + Send + Sync>) {
        *self
            .ventana
            .aviso
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(aviso);
    }
    fn apagar(&self) {
        let _cierre = self.cierre.lock().unwrap_or_else(PoisonError::into_inner);
        if self.despedirse() {
            self.terminar_de_guardar();
        }
    }
}
impl Drop for MotorReal {
    fn drop(&mut self) {
        self.apagar();
    }
}
