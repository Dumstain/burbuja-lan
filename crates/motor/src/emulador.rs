//! El hilo que maneja el emulador de la persona. Todo lo que hace el piloto espera a otro programa: se espera aquí, y al cerebro solo le
//! llega cómo va.
//!
//! Nunca hay más de un emulador de los que abre Burbuja. Si el de antes no sirve para lo que se pide, se espera a que la persona lo cierre.
use crate::{Ludoteca, avisos::Aviso, mensajes::Disco};
use juegos::{ErrorAbrir, Juego};
use piloto::{
    Parar, Sala, Tropiezo,
    dolphin::{self, Dolphin, Juegos},
};
use std::{
    fs, io,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::{Duration, SystemTime},
};
use tokio::sync::mpsc::UnboundedSender;

/// Las manos que tocan el emulador. Es un rasgo para poder probar el motor sin uno.
pub trait Piloto: Send + Sync {
    /// Toma el proceso que Burbuja acaba de abrir, cuando sale su ventana.
    fn tomar(&self, proceso: u32, parar: &Parar) -> Result<Box<dyn Manejado>, Tropiezo>;
}

/// Un emulador ya tomado. Es la misma cara de [`Dolphin`], y todo puede tardar.
pub trait Manejado: Send {
    fn alojar(&mut self, juego: &str, puerto: u16, parar: &Parar) -> Result<(), Tropiezo>;
    fn entrar(&mut self, parar: &Parar) -> Result<(), Tropiezo>;
    fn sala(&mut self, parar: &Parar) -> Result<Option<Sala>, Tropiezo>;
    fn sin_sala(&mut self, parar: &Parar) -> Result<bool, Tropiezo>;
    fn se_corto(&mut self, parar: &Parar) -> Result<bool, Tropiezo>;
    fn retraso(&mut self, bufer: u32, parar: &Parar) -> Result<(), Tropiezo>;
    fn empezar(&mut self, cuantos: usize, parar: &Parar) -> Result<(), Tropiezo>;
}

pub(crate) struct DeVerdad;
impl Piloto for DeVerdad {
    fn tomar(&self, proceso: u32, parar: &Parar) -> Result<Box<dyn Manejado>, Tropiezo> {
        Ok(Box::new(Dolphin::tomar(proceso, parar)?))
    }
}
impl Manejado for Dolphin {
    fn alojar(&mut self, juego: &str, puerto: u16, parar: &Parar) -> Result<(), Tropiezo> {
        Dolphin::alojar(self, juego, puerto, parar)
    }
    fn entrar(&mut self, parar: &Parar) -> Result<(), Tropiezo> {
        Dolphin::entrar(self, parar)
    }
    fn sala(&mut self, parar: &Parar) -> Result<Option<Sala>, Tropiezo> {
        Dolphin::sala(self, parar)
    }
    fn sin_sala(&mut self, parar: &Parar) -> Result<bool, Tropiezo> {
        Dolphin::sin_sala(self, parar)
    }
    fn se_corto(&mut self, parar: &Parar) -> Result<bool, Tropiezo> {
        Dolphin::se_corto(self, parar)
    }
    fn retraso(&mut self, bufer: u32, parar: &Parar) -> Result<(), Tropiezo> {
        Dolphin::retraso(self, bufer, parar)
    }
    fn empezar(&mut self, cuantos: usize, parar: &Parar) -> Result<(), Tropiezo> {
        Dolphin::empezar(self, cuantos, parar)
    }
}

/// Lo que se le pide.
#[derive(Clone)]
pub(crate) struct Encargo {
    pub n: u64,
    pub parar: Parar,
    /// El emulador, de los juegos de la persona.
    pub programa: Juego,
    /// Cómo se llama ahí la persona.
    pub apodo: String,
    /// El archivo de su juego. Quien entra puede no haberlo elegido.
    pub archivo: Option<PathBuf>,
    /// Con quién se entra. `None`: aloja la persona.
    pub anfitrion: Option<Ipv4Addr>,
    pub puerto: u16,
    /// El retraso que hace falta, si aloja.
    pub bufer: u32,
}
enum Pedido {
    Abrir(Box<Encargo>),
    /// Cuántos vio la persona. Con un retraso, primero se cambia el de la sala.
    Empezar(usize, Option<u32>, Parar),
    Retraso(u32),
}

/// Lo que va pasando con un encargo.
pub(crate) enum Dicho {
    /// El archivo no está, o no es de los suyos: no se abrió nada.
    ArchivoNoSirve,
    /// Se abrió, o no, y con qué retraso.
    Abrio(Result<Option<u32>, ErrorAbrir>, u32),
    /// Sigue en el que ya estaba abierto.
    YaEstaba(u32),
    Tropezo(Tropiezo),
    /// No se deja tomar. Sigue abierto, y la persona lo tiene que cerrar.
    NoSeDejo(Tropiezo),
    /// Se le pidió ese retraso a la sala, y si quedó.
    Retraso(u32, bool),
    /// Quién está en la sala.
    Sala(Sala),
    /// Ya no hay sala. `cerrada`: la persona cerró su ventana. `cortada`: se perdió la conexión con quien aloja.
    SeAcabo {
        cerrada: bool,
        cortada: bool,
    },
    /// La persona contestó lo que preguntaba.
    Contesto,
    /// Se cerró el emulador.
    SeCerro,
    Empezo(Result<(), Tropiezo>),
}

/// El hilo. Al soltarlo termina, sin cerrar el emulador.
pub(crate) struct Hilo(Sender<Pedido>);
impl Hilo {
    /// `carpeta`: donde se le deja a Dolphin la lista con el juego. `cada`: cada cuánto se mira la sala.
    pub fn nuevo(
        ludoteca: Arc<dyn Ludoteca>,
        piloto: Arc<dyn Piloto>,
        carpeta: PathBuf,
        cada: Duration,
        buzon: UnboundedSender<Aviso>,
    ) -> io::Result<Self> {
        let (manda, pedidos) = channel();
        let mut taller = Taller {
            ludoteca,
            piloto,
            carpeta,
            cada,
            buzon,
            pedidos,
            abierto: None,
            indomable: None,
        };
        let hilo = thread::Builder::new().name("emulador".into());
        hilo.spawn(move || taller.trabajar())?;
        Ok(Hilo(manda))
    }
    /// Lo de antes tiene que haberse detenido con su [`Parar`].
    pub fn abrir(&self, e: Encargo) {
        let _ = self.0.send(Pedido::Abrir(Box::new(e)));
    }
    pub fn empezar(&self, cuantos: usize, retraso: Option<u32>, parar: Parar) {
        let _ = self.0.send(Pedido::Empezar(cuantos, retraso, parar));
    }
    pub fn retraso(&self, bufer: u32) {
        let _ = self.0.send(Pedido::Retraso(bufer));
    }
}

/// Con qué se abrió. Lo lleva en sus argumentos: para otra cosa hace falta otro.
#[derive(Clone, PartialEq)]
struct Con {
    programa: Juego,
    apodo: String,
    juegos: Option<Juegos>,
    anfitrion: Option<Ipv4Addr>,
}
struct Abierto {
    con: Con,
    /// El retraso con que se abrió, que es el de cada sala nueva, y el de la sala de ahora.
    de_fabrica: u32,
    bufer: u32,
    manos: Box<dyn Manejado>,
}
/// Uno que se abrió y no se dejó tomar.
struct Indomable {
    con: Con,
    bufer: u32,
    /// `None`: el sistema lo abrió como administrador, y no dijo cuál es.
    proceso: Option<u32>,
}

struct Taller {
    ludoteca: Arc<dyn Ludoteca>,
    piloto: Arc<dyn Piloto>,
    carpeta: PathBuf,
    cada: Duration,
    buzon: UnboundedSender<Aviso>,
    pedidos: Receiver<Pedido>,
    /// El que abrió Burbuja, hasta que se sepa que se cerró.
    abierto: Option<Abierto>,
    /// Con este abierto no se abre otro: la siguiente vez se prueba con él.
    indomable: Option<Indomable>,
}

impl Taller {
    fn trabajar(&mut self) {
        let mut sigue = None;
        while let Some(e) = sigue.take().or_else(|| self.siguiente()) {
            sigue = self.atender(&e);
        }
    }
    fn siguiente(&self) -> Option<Box<Encargo>> {
        // Sin sala no hay nada que empezar.
        self.pedidos.iter().find_map(|p| match p {
            Pedido::Abrir(e) => Some(e),
            Pedido::Empezar(..) | Pedido::Retraso(_) => None,
        })
    }
    fn dice(&self, e: &Encargo, d: Dicho) {
        let _ = self.buzon.send(Aviso::Emulador(e.n, d));
    }
    /// Espera un rato. Falso si ya no hay que seguir.
    fn descansar(&self, parar: &Parar) -> bool {
        thread::sleep(self.cada);
        !parar.pidieron()
    }

    /// Todo un encargo, hasta que la sala se acaba o lo detienen. Da el que sigue, si ya llegó.
    fn atender(&mut self, e: &Encargo) -> Option<Box<Encargo>> {
        let juegos = match e.archivo.as_deref() {
            None => None,
            Some(a) => match dolphin::apuntar(a, &self.carpeta) {
                Ok(j) => Some(j),
                Err(f) => {
                    // Sin decir cuál.
                    tracing::warn!("el archivo del juego no sirve: {:?}", f.kind());
                    self.dice(e, Dicho::ArchivoNoSirve);
                    return None;
                }
            },
        };
        let con = Con {
            programa: e.programa.clone(),
            apodo: e.apodo.clone(),
            juegos,
            anfitrion: e.anfitrion,
        };
        // Ya se le dijo a la persona que está abierto, y se abrió para esto.
        let (mut avisado, mut nuevo) = (false, false);
        loop {
            if e.parar.pidieron() {
                return None;
            }
            if self.abierto.is_none() {
                self.abierto = Some(self.estrenar(e, &con)?);
                (avisado, nuevo) = (true, true);
            }
            let a = self.abierto.as_mut()?;
            let salio = match a.con == con {
                true => {
                    let bufer = a.bufer;
                    if !std::mem::replace(&mut avisado, true) {
                        self.dice(e, Dicho::YaEstaba(bufer));
                    }
                    match maniobrar(self.abierto.as_mut()?, e) {
                        // Ya lo habían cerrado: se abre otro.
                        Err(Tropiezo::SeCerro) if !nuevo => {
                            (self.abierto, avisado) = (None, false);
                            continue;
                        }
                        salio => salio,
                    }
                }
                false => match a.manos.sin_sala(&e.parar) {
                    Err(Tropiezo::SeCerro) => {
                        self.abierto = None;
                        continue;
                    }
                    Err(Tropiezo::Detenido) => return None,
                    _ => Err(Tropiezo::SalaDeAntes),
                },
            };
            match salio {
                Ok(()) => {
                    self.emparejar(e);
                    return self.cuidar(e, None);
                }
                Err(Tropiezo::Detenido) => return None,
                Err(Tropiezo::SeCerro) => {
                    self.abierto = None;
                    self.dice(e, Dicho::SeCerro);
                    return None;
                }
                Err(Tropiezo::SalaDeAntes) => {
                    self.dice(e, Dicho::Tropezo(Tropiezo::SalaDeAntes));
                    (avisado, nuevo) = (false, false);
                    if !self.que_lo_cierren(e, &con) {
                        return None;
                    }
                }
                Err(t) => return self.cuidar(e, Some(t)),
            }
        }
    }

    /// Una sala nueva sale con el retraso con que se abrió ese Dolphin, y para esta puede hacer falta otro.
    fn emparejar(&mut self, e: &Encargo) {
        let Some(a) = &mut self.abierto else { return };
        if e.anfitrion.is_none() && (a.de_fabrica, a.bufer) != (e.bufer, e.bufer) {
            a.bufer = a.de_fabrica;
            let hay = a.bufer;
            self.dice(e, Dicho::YaEstaba(hay));
            self.poner_retraso(e, e.bufer);
        }
    }
    /// Falso si Dolphin no se dejó.
    fn poner_retraso(&mut self, e: &Encargo, bufer: u32) -> bool {
        let Some(a) = &mut self.abierto else {
            return false;
        };
        let salio = a.manos.retraso(bufer, &e.parar);
        match &salio {
            Ok(()) => a.bufer = bufer,
            Err(t) => anotar(t),
        }
        self.dice(e, Dicho::Retraso(bufer, salio.is_ok()));
        salio.is_ok()
    }

    /// Lo abre con lo que le toca y lo toma. `None`: no se pudo, y ya se dijo.
    fn estrenar(&mut self, e: &Encargo, con: &Con) -> Option<Abierto> {
        if let Some(i) = self.indomable.take() {
            let sigue = i.proceso.is_some() || self.ludoteca.abierto(&i.con.programa);
            if sigue {
                self.dice(e, Dicho::YaEstaba(i.bufer));
                match self.tomar(e, i, true) {
                    // Ya lo cerraron.
                    Err(Tropiezo::SeCerro) => {}
                    salio => return salio.ok(),
                }
            }
        }
        let (yo, juegos) = (e.apodo.as_str(), con.juegos.as_ref());
        let argumentos = match (e.anfitrion, juegos) {
            (Some(ip), _) => dolphin::para_entrar(yo, ip, e.puerto, juegos),
            (None, Some(j)) => dolphin::para_alojar(yo, e.puerto, e.bufer, j),
            (None, None) => {
                self.dice(e, Dicho::ArchivoNoSirve);
                return None;
            }
        };
        let del_juego = e.archivo.as_deref().and_then(Path::parent);
        let ve = juegos.map(|j| j.carpeta.as_path());
        let ve: Vec<&Path> = ve.into_iter().chain(del_juego).collect();
        let r = self.ludoteca.abrir_emulador(&e.programa, &argumentos, &ve);
        let proceso = r.as_ref().map_or(Some(0), |p| *p);
        let abrio = r.is_ok();
        self.dice(e, Dicho::Abrio(r, e.bufer));
        if !abrio {
            return None;
        }
        let nuevo = Indomable {
            con: con.clone(),
            bufer: e.bufer,
            proceso,
        };
        self.tomar(e, nuevo, false).ok()
    }

    /// Lo que salió mal ya se dijo, salvo que uno `de_antes` ya esté cerrado.
    fn tomar(&mut self, e: &Encargo, i: Indomable, de_antes: bool) -> Result<Abierto, Tropiezo> {
        // Sin su número es que el sistema lo abrió como administrador, y a ese no se le toca.
        let tomado = i.proceso.ok_or(Tropiezo::SinPermiso);
        let tomado = tomado.and_then(|p| {
            loop {
                // Tomarlo no toca nada: se termina aunque la detengan, para no perderlo de vista y abrir otro después.
                match self.piloto.tomar(p, &Parar::default()) {
                    // Lo primero que hace es preguntar algo: se sigue cuando la persona conteste.
                    Err(t @ Tropiezo::Pregunta(_)) => {
                        self.dice(e, Dicho::Tropezo(t));
                        if !self.descansar(&e.parar) {
                            break Err(Tropiezo::Detenido);
                        }
                    }
                    salio => break salio,
                }
            }
        });
        let tropiezo = match tomado {
            Ok(manos) => {
                return Ok(Abierto {
                    con: i.con,
                    de_fabrica: i.bufer,
                    bufer: i.bufer,
                    manos,
                });
            }
            Err(Tropiezo::SeCerro) => {
                if !de_antes {
                    self.dice(e, Dicho::SeCerro);
                }
                return Err(Tropiezo::SeCerro);
            }
            Err(t) => t,
        };
        self.indomable = Some(i);
        if tropiezo != Tropiezo::Detenido {
            anotar(&tropiezo);
            self.dice(e, Dicho::NoSeDejo(tropiezo.clone()));
        }
        Err(tropiezo)
    }

    /// Espera a que la persona quite de en medio el de antes. Falso si lo detuvieron.
    fn que_lo_cierren(&mut self, e: &Encargo, con: &Con) -> bool {
        while let Some(a) = &mut self.abierto {
            let sirve = a.con == *con;
            match a.manos.sin_sala(&e.parar) {
                Ok(true) if sirve => return true,
                Err(Tropiezo::SeCerro) => self.abierto = None,
                _ => {}
            }
            if !self.descansar(&e.parar) {
                return false;
            }
        }
        true
    }

    /// Mira la sala cada segundo y dice cómo va. `tropiezo`: todavía no la hay, porque algo lo detuvo.
    fn cuidar(&mut self, e: &Encargo, mut tropiezo: Option<Tropiezo>) -> Option<Box<Encargo>> {
        if let Some(t) = &tropiezo {
            anotar(t);
            self.dice(e, Dicho::Tropezo(t.clone()));
        }
        let (mut fallos, mut antes) = (0, None);
        let mut espera = match tropiezo {
            Some(_) => self.cada,
            None => Duration::ZERO,
        };
        loop {
            let pedido = self.pedidos.recv_timeout(espera);
            espera = self.cada;
            if e.parar.pidieron() {
                return match pedido {
                    Ok(Pedido::Abrir(otro)) => Some(otro),
                    _ => None,
                };
            }
            let mut empezo = None;
            match pedido {
                Ok(Pedido::Abrir(otro)) => return Some(otro),
                Ok(Pedido::Retraso(bufer)) => {
                    self.poner_retraso(e, bufer);
                }
                Ok(Pedido::Empezar(cuantos, retraso, parar)) => {
                    // Con uno corto iría a tirones: si no se deja, primero lo pone la persona.
                    if retraso.is_none_or(|b| self.poner_retraso(e, b)) {
                        empezo = Some(self.abierto.as_mut()?.manos.empezar(cuantos, &parar));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
            let manos = &mut self.abierto.as_mut()?.manos;
            let sala = manos.sala(&e.parar);
            let ya_no = sala == Ok(None);
            let cerrada = ya_no && manos.sin_sala(&e.parar) == Ok(true);
            let cortada = ya_no && manos.se_corto(&e.parar) == Ok(true);
            // Primero quién está: con eso se sabe quién faltó.
            let sala = match sala {
                Ok(Some(s)) => {
                    if tropiezo.take().is_some() || antes.as_ref() != Some(&s) {
                        self.dice(e, Dicho::Sala(s.clone()));
                    }
                    (fallos, antes) = (0, Some(s));
                    Ok(())
                }
                Ok(None) if antes.is_some() || tropiezo.is_none() => {
                    self.dice(e, Dicho::SeAcabo { cerrada, cortada });
                    return None;
                }
                Ok(None) => {
                    if matches!(tropiezo, Some(Tropiezo::Pregunta(_))) {
                        self.dice(e, Dicho::Contesto);
                        return None;
                    }
                    Ok(())
                }
                Err(t) => Err(t),
            };
            if let Some(r) = empezo {
                if let Err(t) = &r {
                    anotar(t);
                    // En cuanto conteste se vuelve a decir quién está.
                    tropiezo = Some(t.clone()).filter(|t| matches!(t, Tropiezo::Pregunta(_)));
                }
                self.dice(e, Dicho::Empezo(r));
            }
            match sala {
                Ok(()) => {}
                Err(Tropiezo::Detenido) => {}
                Err(Tropiezo::SeCerro) => {
                    self.abierto = None;
                    self.dice(e, Dicho::SeCerro);
                    return None;
                }
                Err(t) => {
                    // Mientras carga un juego no contesta, y lo que pregunta casi siempre lo acaba de pedir la persona.
                    fallos += 1;
                    let tope = match t {
                        Tropiezo::Pregunta(_) => 3,
                        _ => 10,
                    };
                    if fallos >= tope && tropiezo.as_ref() != Some(&t) {
                        anotar(&t);
                        self.dice(e, Dicho::Tropezo(t.clone()));
                        tropiezo = Some(t);
                    }
                }
            }
        }
    }
}

fn maniobrar(a: &mut Abierto, e: &Encargo) -> Result<(), Tropiezo> {
    match (&e.anfitrion, &a.con.juegos) {
        (None, Some(j)) => a.manos.alojar(&j.nombre, e.puerto, &e.parar),
        _ => a.manos.entrar(&e.parar),
    }
}

/// Por qué no se pudo. Lo que pregunta el emulador nunca va al registro: puede llevar nombres y rutas.
fn anotar(t: &Tropiezo) {
    match t {
        Tropiezo::Pregunta(_) => tracing::warn!("el emulador le pregunta algo a la persona"),
        t => tracing::warn!("el piloto no pudo: {t:?}"),
    }
}

/// Lo que se sabe de mi emulador y del archivo de mi juego.
#[derive(Default)]
pub(crate) struct Mio {
    /// De qué archivos salió: el del emulador y el del juego.
    pub de: Vec<Huella>,
    /// El archivo del juego está en su sitio. `None`: todavía no se mira.
    pub hay: Option<bool>,
    pub version: Option<String>,
    pub disco: Option<Disco>,
    pub mirando: bool,
}
/// Si algo de esto cambia, el archivo es otro.
pub(crate) type Huella = (PathBuf, Option<(u64, Option<SystemTime>)>);

/// `None`: son los mismos de `antes`. Lee el emulador entero: puede tardar.
pub(crate) fn mirar(programa: &Juego, archivo: Option<&Path>, antes: &[Huella]) -> Option<Mio> {
    let huella = |ruta: PathBuf| {
        let ficha = fs::metadata(&ruta).ok().filter(fs::Metadata::is_file);
        (ruta, ficha.map(|f| (f.len(), f.modified().ok())))
    };
    let ejecutable = programa.ejecutable_en_disco().unwrap_or_default();
    let archivo = archivo.unwrap_or(Path::new(""));
    let de = vec![huella(ejecutable.clone()), huella(archivo.into())];
    if de == antes {
        return None;
    }
    Some(Mio {
        hay: de.last().map(|(_, ficha)| ficha.is_some()),
        version: dolphin::version(&ejecutable),
        disco: que_disco(archivo),
        mirando: false,
        de,
    })
}
/// `None`: no se puede saber.
pub(crate) fn que_disco(archivo: &Path) -> Option<Disco> {
    let d = dolphin::disco(archivo)?;
    Disco {
        id: d.id,
        numero: d.numero,
        revision: d.revision,
        titulo: d.titulo.unwrap_or_default(),
    }
    .comprobar()
}
