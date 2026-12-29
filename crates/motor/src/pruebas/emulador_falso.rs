//! Dolphins de mentira. Todos se sientan a la misma mesa: la sala que abre uno la ven los demás.
use super::*;
use crate::{Manejado, Piloto};
use piloto::{Juego as Trae, Parar, Persona, Sala, Tropiezo};

pub(super) const PUERTO: u16 = 2626;

/// La única sala abierta.
#[derive(Clone, Default)]
pub(super) struct Mesa(pub Arc<Mutex<Option<Sala>>>);

/// El Dolphin de una persona, y sus manos.
#[derive(Clone)]
pub(super) struct Falso {
    mesa: Mesa,
    pc: Pc,
    programa: PathBuf,
    juegos: Juegos,
    yo: Arc<Mutex<Yo>>,
}
struct Yo {
    abierto: bool,
    aloja: bool,
    /// La ventana de la sala está abierta, y con qué nombre entró. Que la sala siga es otra cosa.
    sala: Option<String>,
    /// Lo que dice su Dolphin de su juego.
    trae: Trae,
    /// Le pregunta algo a la persona.
    pregunta: Option<String>,
    /// Lo que tarda en salir su ventana.
    tarda: Duration,
    /// No termina de abrir la sala hasta que tocan «Detener».
    se_atora: bool,
    /// Sus ventanas no son las de siempre.
    raro: bool,
    /// Cierra la sala y no suelta su puerto.
    no_suelta: bool,
    /// Se abre, y no se deja tomar.
    no_se_deja: bool,
    /// No deja cambiar el retraso, y el de su sala.
    terco: bool,
    bufer: Option<u32>,
    /// Se le fue el internet.
    se_corto: bool,
}

impl Falso {
    pub fn nuevo(mesa: &Mesa, pc: &Pc, juegos: &Juegos, programa: &Path) -> Self {
        let yo = Yo {
            abierto: false,
            aloja: false,
            sala: None,
            trae: Trae::Bien,
            pregunta: None,
            tarda: Duration::ZERO,
            se_atora: false,
            raro: false,
            no_suelta: false,
            no_se_deja: false,
            terco: false,
            bufer: None,
            se_corto: false,
        };
        Falso {
            mesa: mesa.clone(),
            pc: pc.clone(),
            programa: programa.into(),
            juegos: juegos.clone(),
            yo: Arc::new(Mutex::new(yo)),
        }
    }
    pub fn pregunta(&self, que: Option<&str>) {
        self.yo.lock().unwrap().pregunta = que.map(Into::into);
    }
    pub fn tarda(&self, rato: Duration) {
        self.yo.lock().unwrap().tarda = rato;
    }
    pub fn se_atora(&self, si: bool) {
        self.yo.lock().unwrap().se_atora = si;
    }
    pub fn raro(&self, si: bool) {
        self.yo.lock().unwrap().raro = si;
    }
    pub fn no_suelta(&self, si: bool) {
        self.yo.lock().unwrap().no_suelta = si;
        if !si {
            self.pc.ya_no_escucha(PUERTO);
        }
    }
    pub fn no_se_deja(&self, si: bool) {
        self.yo.lock().unwrap().no_se_deja = si;
    }
    pub fn terco(&self, si: bool) {
        self.yo.lock().unwrap().terco = si;
    }
    /// El que le puso el piloto a su sala.
    pub fn bufer(&self) -> Option<u32> {
        self.yo.lock().unwrap().bufer
    }
    /// Pierde a quien aloja. Los demás siguen.
    pub fn se_corta(&self) {
        let mut yo = self.yo.lock().unwrap();
        yo.se_corto = true;
        let mio = yo.sala.clone();
        let mut mesa = self.mesa.0.lock().unwrap();
        if let Some(s) = mesa.as_mut() {
            s.personas.retain(|p| Some(&p.nombre) != mio.as_ref());
        }
    }
    pub fn trae(&self, que: Trae) {
        let mut yo = self.yo.lock().unwrap();
        yo.trae = que;
        let mio = yo.sala.clone();
        let mut mesa = self.mesa.0.lock().unwrap();
        let personas = mesa.iter_mut().flat_map(|s| &mut s.personas);
        for p in personas.filter(|p| Some(&p.nombre) == mio.as_ref()) {
            p.juego = que;
        }
    }
    /// La persona cierra la ventana de la sala. Si alojaba, se acaba para todos.
    pub fn cerrar_sala(&self) {
        let mut yo = self.yo.lock().unwrap();
        let Some(mio) = yo.sala.take() else { return };
        let mut mesa = self.mesa.0.lock().unwrap();
        if std::mem::take(&mut yo.aloja) {
            *mesa = None;
            if !yo.no_suelta {
                self.pc.ya_no_escucha(PUERTO);
            }
        } else if let Some(s) = mesa.as_mut() {
            s.personas.retain(|p| p.nombre != mio);
        }
    }
    pub fn cerrar(&self) {
        self.cerrar_sala();
        self.yo.lock().unwrap().abierto = false;
        self.juegos.cerrar();
    }
    /// La persona pone la sala con sus manos.
    pub fn a_mano(&self) {
        self.sentarse("Ana a mano", true);
    }
    fn sentarse(&self, nombre: &str, aloja: bool) {
        let mut yo = self.yo.lock().unwrap();
        (yo.sala, yo.aloja) = (Some(nombre.into()), aloja);
        let persona = Persona {
            nombre: nombre.into(),
            juego: yo.trae,
        };
        let mut mesa = self.mesa.0.lock().unwrap();
        if aloja {
            *mesa = Some(Sala::default());
            let ruta = self.programa.to_str().unwrap();
            self.pc.se_abrio(ruta, PUERTO, true);
        }
        mesa.as_mut().unwrap().personas.push(persona);
    }
    /// Lo que se le puso al abrirlo.
    fn apodo(&self) -> String {
        let v = self.juegos.0.historia.lock().unwrap();
        let suyos = &v.last().unwrap().1;
        let apodo = |a: &String| Some(a.strip_prefix("Dolphin.NetPlay.Nickname=")?.to_string());
        suyos.iter().find_map(apodo).unwrap()
    }
    fn antes(&self, parar: &Parar) -> Result<(), Tropiezo> {
        while self.yo.lock().unwrap().se_atora && !parar.pidieron() {
            thread::sleep(Duration::from_millis(5));
        }
        if parar.pidieron() {
            return Err(Tropiezo::Detenido);
        }
        let yo = self.yo.lock().unwrap();
        match &yo.pregunta {
            _ if !yo.abierto => Err(Tropiezo::SeCerro),
            Some(que) => Err(Tropiezo::Pregunta(que.clone())),
            None if yo.raro => Err(Tropiezo::NoSeParece("la ventana".into())),
            None => Ok(()),
        }
    }
}

impl Piloto for Falso {
    fn tomar(&self, proceso: u32, parar: &Parar) -> Result<Box<dyn Manejado>, Tropiezo> {
        assert_eq!(proceso, 4_000_000_000, "solo el que Burbuja acaba de abrir");
        if self.yo.lock().unwrap().no_se_deja {
            return Err(Tropiezo::Tardo("la ventana de Dolphin".into()));
        }
        let tarda = {
            let mut yo = self.yo.lock().unwrap();
            assert!(!yo.abierto, "dos Dolphin de Burbuja a la vez");
            yo.abierto = true;
            yo.tarda
        };
        thread::sleep(tarda);
        if parar.pidieron() {
            return Err(Tropiezo::Detenido);
        }
        Ok(Box::new(self.clone()))
    }
}
impl Manejado for Falso {
    fn alojar(&mut self, _: &str, puerto: u16, parar: &Parar) -> Result<(), Tropiezo> {
        assert_eq!(puerto, PUERTO);
        self.antes(parar)?;
        if self.yo.lock().unwrap().sala.is_none() {
            self.sentarse(&self.apodo(), true);
        }
        Ok(())
    }
    fn entrar(&mut self, parar: &Parar) -> Result<(), Tropiezo> {
        self.antes(parar)?;
        if self.yo.lock().unwrap().sala.is_some() {
            return Err(Tropiezo::SalaDeAntes);
        }
        self.sentarse(&self.apodo(), false);
        Ok(())
    }
    fn sala(&mut self, parar: &Parar) -> Result<Option<Sala>, Tropiezo> {
        self.antes(parar)?;
        let yo = self.yo.lock().unwrap();
        let tengo = yo.sala.is_some() && !yo.se_corto;
        drop(yo);
        Ok(self.mesa.0.lock().unwrap().clone().filter(|_| tengo))
    }
    fn sin_sala(&mut self, parar: &Parar) -> Result<bool, Tropiezo> {
        self.antes(parar)?;
        Ok(self.yo.lock().unwrap().sala.is_none())
    }
    fn se_corto(&mut self, parar: &Parar) -> Result<bool, Tropiezo> {
        self.antes(parar)?;
        Ok(self.yo.lock().unwrap().se_corto)
    }
    fn retraso(&mut self, bufer: u32, parar: &Parar) -> Result<(), Tropiezo> {
        self.antes(parar)?;
        let mut yo = self.yo.lock().unwrap();
        if yo.terco {
            return Err(Tropiezo::NoSeParece("el retraso".into()));
        }
        yo.bufer = Some(bufer);
        Ok(())
    }
    fn empezar(&mut self, cuantos: usize, parar: &Parar) -> Result<(), Tropiezo> {
        self.antes(parar)?;
        let mut mesa = self.mesa.0.lock().unwrap();
        let sala = mesa.as_mut().unwrap();
        if sala.personas.len() < cuantos {
            return Err(Tropiezo::Tardo("que estén todos".into()));
        }
        sala.jugando = true;
        Ok(())
    }
}
