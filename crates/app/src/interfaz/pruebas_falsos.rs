//! Los servicios de la computadora, de mentira, y un motor con hilos: contestan lo que se les diga y anotan lo que se les pide.
use super::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Mutex,
        mpsc::{Sender, channel},
    },
};

/// Contesta al selector de archivos con lo que se le diga y anota lo demás.
#[derive(Clone, Default)]
pub struct Falsos {
    pub copia: Rc<Cell<Copia>>,
    pub licencias: Rc<Cell<u32>>,
    /// El número que se «calcula», y de quién se pidió.
    pub numero: Rc<RefCell<Option<String>>>,
    /// O el canal por el que va a llegar.
    pub canal: Rc<RefCell<Option<Receiver<String>>>>,
    pub calculo: Rc<RefCell<Vec<Persona>>>,
    pub archivo: Rc<RefCell<Option<PathBuf>>>,
    pub pidio: Rc<RefCell<Vec<QueArchivo>>>,
    pub instalo: Rc<Cell<u32>>,
    /// Lo que quedó pedido para el cierre.
    pub al_cerrar: Rc<RefCell<Vec<AlCerrar>>>,
    pub sin_instalar: Rc<Cell<bool>>,
    /// Quitar Burbuja pediría permiso, y la pregunta del sistema que sigue sin contestar.
    pub con_permiso: Rc<Cell<bool>>,
    pub pregunta: Rc<RefCell<Option<Sender<()>>>>,
    /// Hay una versión nueva de la que avisar, cuántas veces se preguntó y cuántas solo se limpió.
    pub hay_version: Rc<Cell<bool>>,
    pub busco: Rc<Cell<u32>>,
    pub limpio: Rc<Cell<u32>>,
    /// La que no está en el menú Inicio no se cambia.
    pub sin_bajar: Rc<Cell<bool>>,
    /// Por dónde se dice cómo va, y si la que se abrió sigue en camino.
    pub baja: Rc<RefCell<Option<Sender<Avance>>>>,
    pub abre: Rc<RefCell<Option<Sender<()>>>>,
}
impl Servicios for Falsos {
    fn elegir(&self, que: QueArchivo, _: &str) -> Receiver<PathBuf> {
        self.pidio.borrow_mut().push(que);
        let (dice, oye) = channel();
        if let Some(r) = self.archivo.borrow_mut().take() {
            let _ = dice.send(r);
        }
        oye
    }
    fn copia(&self) -> Copia {
        self.copia.get()
    }
    fn instalar(&self) -> anyhow::Result<()> {
        self.instalo.set(self.instalo.get() + 1);
        self.copia.set(Copia::AlDia);
        Ok(())
    }
    fn se_puede_quitar(&self) -> bool {
        !self.sin_instalar.get()
    }
    fn pedira_permiso(&self) -> Receiver<bool> {
        let (dice, oye) = channel();
        let _ = dice.send(self.con_permiso.get());
        oye
    }
    fn quitar_con_permiso(&self) -> Receiver<()> {
        let (dice, oye) = channel();
        if self.con_permiso.get() {
            *self.pregunta.borrow_mut() = Some(dice);
        }
        oye
    }
    fn al_cerrar(&self, que: AlCerrar) {
        self.al_cerrar.borrow_mut().push(que);
    }
    fn abrir_licencias(&self) -> anyhow::Result<()> {
        self.licencias.set(self.licencias.get() + 1);
        Ok(())
    }
    fn numero_de(&self, quien: Persona) -> Receiver<String> {
        self.calculo.borrow_mut().push(quien);
        if let Some(c) = self.canal.borrow_mut().take() {
            return c;
        }
        let (dice, oye) = channel();
        if let Some(n) = self.numero.borrow().clone() {
            let _ = dice.send(n);
        }
        oye
    }
    fn buscar_version(&self, pregunta: bool) -> Receiver<()> {
        let cuenta = if pregunta { &self.busco } else { &self.limpio };
        cuenta.set(cuenta.get() + 1);
        let (dice, oye) = channel();
        if pregunta && self.hay_version.get() {
            let _ = dice.send(());
        }
        oye
    }
    fn dejar_version(&self) {
        self.hay_version.set(false);
    }
    fn bajar_version(&self) -> Option<Receiver<Avance>> {
        if self.sin_bajar.get() {
            return None;
        }
        let (dice, oye) = channel();
        assert!(self.baja.replace(Some(dice)).is_none(), "se bajó dos veces");
        Some(oye)
    }
    fn abrir_version(&self) -> Receiver<()> {
        let (dice, oye) = channel();
        assert!(
            self.abre.replace(Some(dice)).is_none(),
            "se abrió dos veces"
        );
        oye
    }
}

/// La imitación con un estado que ninguna escena trae y sucesos puestos a mano. Apunta lo que se le manda.
pub struct Titere {
    motor: Arc<Mentira>,
    pub estado: Mutex<Arc<Estado>>,
    sucesos: Mutex<Vec<Suceso>>,
    pub ordenes: Mutex<Vec<Orden>>,
}
impl Titere {
    pub fn suceden(&self, v: &[Suceso]) {
        self.sucesos.lock().unwrap().extend_from_slice(v);
    }
}
impl Motor for Titere {
    fn estado(&self) -> Arc<Estado> {
        self.estado.lock().unwrap().clone()
    }
    fn mandar(&self, orden: Orden) -> Receiver<Resultado> {
        self.ordenes.lock().unwrap().push(orden.clone());
        self.motor.mandar(orden)
    }
    fn sucesos(&self) -> Vec<Suceso> {
        let mut v = self.motor.sucesos();
        v.append(&mut self.sucesos.lock().unwrap());
        v
    }
    fn imagen(&self, foto: &comun::api::Foto) -> Option<PathBuf> {
        self.motor.imagen(foto)
    }
    fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
    fn apagar(&self) {}
}

impl Mesa {
    pub fn con_estado(&mut self, e: Estado) -> Arc<Titere> {
        let motor = Arc::new(Titere {
            motor: self.motor.clone(),
            estado: Mutex::new(Arc::new(e)),
            sucesos: Mutex::default(),
            ordenes: Mutex::default(),
        });
        let caras = Caras::inmediatas(&self.ctx);
        self.i = Interfaz::nueva(motor.clone(), Box::new(self.falsos.clone()), caras);
        self.pasar(0.1);
        motor
    }
}
