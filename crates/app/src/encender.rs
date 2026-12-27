//! Encender el motor en otro hilo mientras se abre la ventana. Pase lo que pase, uno que encendió se apaga.
use anyhow::anyhow;
use comun::api::Motor;
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::Duration,
};

/// Un motor encendido. `reloj`: solo el de mentira lo tiene, porque su tiempo pasa cuando se le dice.
pub struct Encendido {
    pub motor: Arc<dyn Motor>,
    pub reloj: Option<Box<dyn Fn(Duration) + Send>>,
}
/// Lo que hace falta para encender uno, en otro hilo.
pub type Encender = Box<dyn FnOnce() -> anyhow::Result<Encendido> + Send>;

/// El motor que se está encendiendo en otro hilo.
pub struct Encendiendo(Receiver<anyhow::Result<Encendido>>);
impl Encendiendo {
    pub fn nuevo(encender: Encender) -> std::io::Result<Self> {
        let (manda, recibe) = channel();
        std::thread::Builder::new()
            .name("encender".into())
            .spawn(move || {
                // Si la ventana no abrió o ya se cerró, nadie más lo va a apagar.
                if let Err(e) = manda.send(encender())
                    && let Ok(m) = e.0
                {
                    m.motor.apagar();
                }
            })?;
        Ok(Encendiendo(recibe))
    }

    /// `None` mientras no termina.
    pub fn listo(&self) -> Option<anyhow::Result<Encendido>> {
        match self.0.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err(anyhow!("el motor no terminó de encender")))
            }
        }
    }
}
impl Drop for Encendiendo {
    /// Se cerró antes de recibirlo: se espera un poco para apagarlo bien, y no más, por si se quedó atorado.
    fn drop(&mut self) {
        if let Ok(Ok(m)) = self.0.recv_timeout(Duration::from_secs(5)) {
            m.motor.apagar();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::api::{Estado, Foto, Orden, Resultado, Suceso};
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
        time::Instant,
    };

    /// Un motor que solo cuenta cuántas veces lo apagan.
    struct Contado(Arc<AtomicUsize>);
    impl Motor for Contado {
        fn estado(&self) -> Arc<Estado> {
            Default::default()
        }
        fn mandar(&self, _: Orden) -> Receiver<Resultado> {
            channel().1
        }
        fn sucesos(&self) -> Vec<Suceso> {
            vec![]
        }
        fn imagen(&self, _: &Foto) -> Option<PathBuf> {
            None
        }
        fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
        fn apagar(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn uno(tarda: u64) -> (Encendiendo, Arc<AtomicUsize>) {
        let apagado = Arc::new(AtomicUsize::new(0));
        let suyo = apagado.clone();
        let e = Encendiendo::nuevo(Box::new(move || {
            std::thread::sleep(Duration::from_millis(tarda));
            Ok(Encendido {
                motor: Arc::new(Contado(suyo)),
                reloj: None,
            })
        }));
        (e.unwrap(), apagado)
    }

    fn espera(e: &Encendiendo) -> anyhow::Result<Encendido> {
        let limite = Instant::now() + Duration::from_secs(5);
        while Instant::now() < limite {
            if let Some(r) = e.listo() {
                return r;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("no llegó");
    }

    #[test]
    fn si_la_ventana_no_abre_el_motor_se_apaga() {
        for tarda in [0, 60] {
            let (e, apagado) = uno(tarda);
            assert!(tarda == 0 || e.listo().is_none(), "todavía no termina");
            drop(e);
            assert_eq!(apagado.load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn el_que_se_recibe_no_se_apaga_solo() {
        let (e, apagado) = uno(0);
        let motor = espera(&e).unwrap().motor;
        drop(e);
        assert_eq!(apagado.load(Ordering::SeqCst), 0);
        motor.apagar();
        assert_eq!(apagado.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn si_encender_falla_o_se_rompe_se_sabe() {
        let falla = Encendiendo::nuevo(Box::new(|| Err(anyhow!("sin disco")))).unwrap();
        assert_eq!(espera(&falla).err().unwrap().to_string(), "sin disco");
        let roto = Encendiendo::nuevo(Box::new(|| panic!("a propósito"))).unwrap();
        assert!(espera(&roto).is_err());
    }
}
