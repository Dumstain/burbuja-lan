//! Una computadora de mentira: su tarjeta de red, quién escucha en ella y sus juegos.
use crate::{Equipo, Ludoteca, Oreja, Red, sistema::PUERTO_SALUDO};
use ::juegos::{Abrir, ErrorAbrir, ErrorAgregar, Juego, Origen, Sitio};
use adaptador::{Avisos, Config, Fallo, Futuro, Programas, Tarjeta, de_mentira};
use bytes::Bytes;
use comun::paquete::{TCP, UDP, Vista, arreglar_sumas, es_difusion, nuevo_udp};
use escudo::{Dueno, Escucha, Escudo, Programa};
use std::{
    collections::{HashSet, VecDeque},
    io,
    net::{Ipv4Addr, SocketAddrV4},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};
use tokio::sync::{
    Mutex as MutexLento,
    mpsc::{UnboundedReceiver, UnboundedSender},
};

type Oido = (Ipv4Addr, Vec<u8>);

pub(crate) const PUERTO_JUEGO: u16 = 27015;

struct Dentro {
    programas: Mutex<Option<Arc<Programas>>>,
    /// Lo que le llegó a los programas de esta PC, con su hora.
    llega: Mutex<Receiver<(Instant, Bytes)>>,
    llegando: Sender<(Instant, Bytes)>,
    saludos: Mutex<Option<UnboundedSender<Oido>>>,
    escuchas: Arc<Mutex<Vec<Escucha>>>,
    /// Los programas que el Firewall de Windows no deja pasar.
    bloqueados: Arc<Mutex<Vec<PathBuf>>>,
    /// Lo que falla al abrir la tarjeta, en orden.
    fallos: Mutex<VecDeque<Fallo>>,
    ocupadas: Mutex<Vec<Red>>,
    direcciones: Mutex<Vec<Red>>,
    /// Lo que tarda la persona en contestar la ventana de permiso.
    permiso: Mutex<Duration>,
    pedidas: Mutex<Vec<Config>>,
    muere_al_nacer: Mutex<bool>,
    /// Un corte dejó algo puesto.
    restos: Mutex<bool>,
    /// Lo que contesta la persona, en orden, cuando se le pide permiso para quitarlo. Sin nada, dice que sí.
    al_quitar: Mutex<VecDeque<Fallo>>,
    quitados: Mutex<u32>,
    /// Lo que se mira en cuanto se quita la tarjeta.
    al_irse: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

/// Avisa que la tarjeta se quitó. También si el motor se apaga antes de que la tarea que la mira alcance a verlo.
struct SeFue(Arc<Dentro>);
impl Drop for SeFue {
    fn drop(&mut self) {
        let mira = self.0.al_irse.lock().ok().and_then(|mut m| m.take());
        if let Some(mira) = mira {
            mira();
        }
    }
}

#[derive(Clone)]
pub(crate) struct Pc(Arc<Dentro>);
impl Default for Pc {
    /// Con un juego abierto que escucha en [`PUERTO_JUEGO`], por UDP y por TCP.
    fn default() -> Self {
        let (llegando, llega) = channel();
        let pc = Pc(Arc::new(Dentro {
            programas: Mutex::default(),
            llega: Mutex::new(llega),
            llegando,
            saludos: Mutex::default(),
            escuchas: Arc::default(),
            bloqueados: Arc::default(),
            fallos: Mutex::default(),
            ocupadas: Mutex::default(),
            direcciones: Mutex::default(),
            permiso: Mutex::default(),
            pedidas: Mutex::default(),
            muere_al_nacer: Mutex::default(),
            restos: Mutex::default(),
            al_quitar: Mutex::default(),
            quitados: Mutex::default(),
            al_irse: Mutex::default(),
        }));
        pc.escucha("juego.exe", PUERTO_JUEGO, true);
        pc.escucha("juego.exe", PUERTO_JUEGO, false);
        pc
    }
}

/// Los que nacieron a la hora 0 ya corrían al entrar a la sala; los demás se abrieron después.
struct Lista(Arc<Mutex<Vec<Escucha>>>, Arc<Mutex<Vec<PathBuf>>>);
impl escudo::Origen for Lista {
    fn leer(&mut self) -> Option<Vec<Escucha>> {
        Some(self.0.lock().unwrap().clone())
    }
    fn ahora(&mut self) -> Option<u64> {
        Some(0)
    }
    fn corriendo(&mut self) -> Vec<(Arc<Programa>, Option<u64>)> {
        let v = self.0.lock().unwrap();
        v.iter()
            .filter(|e| e.nacio == Some(0))
            .map(|e| (e.programa.clone(), e.nacio))
            .collect()
    }
    fn bloqueados(&mut self) -> Vec<PathBuf> {
        self.1.lock().unwrap().clone()
    }
}

impl Pc {
    /// Abierto estando en la sala, con el número de proceso que da [`Juegos`] al abrir uno.
    pub fn escucha(&self, programa: &str, puerto: u16, udp: bool) {
        let ruta = Path::new("C:/juegos").join(programa);
        self.poner_escucha(4_000_000_000, &ruta, puerto, udp, 1);
    }
    /// Otro programa que ya estaba abierto antes de entrar a la sala.
    pub fn ya_escuchaba(&self, ruta: &str, puerto: u16, udp: bool) {
        self.poner_escucha(u32::from(puerto), Path::new(ruta), puerto, udp, 0);
    }
    /// Otro programa que se abrió estando en la sala.
    pub fn se_abrio(&self, ruta: &str, puerto: u16, udp: bool) {
        self.poner_escucha(u32::from(puerto), Path::new(ruta), puerto, udp, 1);
    }
    pub fn ya_no_escucha(&self, puerto: u16) {
        let mut v = self.0.escuchas.lock().unwrap();
        v.retain(|e| e.puerto != puerto);
    }
    pub fn lo_bloquea_windows(&self, ruta: &Path) {
        self.0.bloqueados.lock().unwrap().push(ruta.into());
    }
    fn poner_escucha(&self, pid: u32, ruta: &Path, puerto: u16, udp: bool, nacio: u64) {
        let nombre = ruta.file_name().unwrap().to_str().unwrap();
        let p = Programa::con_nombre(pid, Some(ruta.into()), nombre, Dueno::Persona);
        let e = Escucha {
            udp,
            ip: Ipv4Addr::UNSPECIFIED.into(),
            puerto,
            programa: Arc::new(p),
            nacio: Some(nacio),
        };
        self.0.escuchas.lock().unwrap().push(e);
    }
    pub fn escudo_de(&self, ip: Ipv4Addr) -> Escudo {
        Escudo::con_origen(
            ip,
            Box::new(Lista(self.0.escuchas.clone(), self.0.bloqueados.clone())),
            Instant::now(),
        )
    }
    pub fn fallara(&self, f: Fallo) {
        self.0.fallos.lock().unwrap().push_back(f);
    }
    /// La siguiente tarjeta avisa que se murió antes de que el motor sepa que ya estaba puesta.
    pub fn muere_al_nacer(&self) {
        *self.0.muere_al_nacer.lock().unwrap() = true;
    }
    pub fn con_restos(&self) {
        *self.0.restos.lock().unwrap() = true;
    }
    pub fn al_quitar(&self, f: Fallo) {
        self.0.al_quitar.lock().unwrap().push_back(f);
    }
    /// Cuántas veces se pidió permiso para quitar los restos.
    pub fn quitados(&self) -> u32 {
        *self.0.quitados.lock().unwrap()
    }
    /// El puerto del saludo está ocupado.
    pub fn oye_saludos(&self) -> bool {
        let saludos = self.0.saludos.lock().unwrap();
        saludos.as_ref().is_some_and(|s| !s.is_closed())
    }
    pub fn al_irse(&self, mira: impl FnOnce() + Send + 'static) {
        *self.0.al_irse.lock().unwrap() = Some(Box::new(mira));
    }
    pub fn ocupar(&self, r: Red) {
        self.0.ocupadas.lock().unwrap().push(r);
    }
    /// Le pone otra tarjeta con esa dirección.
    pub fn con_direccion(&self, ip: &str, prefijo: u8) {
        let ip = ip.parse().unwrap();
        self.0.direcciones.lock().unwrap().push((ip, prefijo));
    }
    /// Un programa manda algo sin elegir tarjeta. Falso si el sistema lo saca por otra: a la burbuja solo va lo que es para ella, para
    /// todos o para una de las direcciones que pidió el motor.
    pub fn mandar(&self, p: Vec<u8>) -> bool {
        let v = Vista::leer(&p).unwrap();
        let programas = self.programas();
        let es_suyo = v.para.octets()[..3] == v.de.octets()[..3]
            || es_difusion(v.para)
            || programas.otras().contains(&v.para);
        es_suyo && programas.mandar(p)
    }
    pub fn permiso_tarda(&self, d: Duration) {
        *self.0.permiso.lock().unwrap() = d;
    }
    pub fn pedidas(&self) -> Vec<Config> {
        self.0.pedidas.lock().unwrap().clone()
    }
    pub fn programas(&self) -> Arc<Programas> {
        self.0
            .programas
            .lock()
            .unwrap()
            .clone()
            .expect("no hay tarjeta")
    }
    /// Algo llegó a algún programa.
    pub fn recibir(&self, plazo: Duration) -> Option<(Instant, Bytes)> {
        self.0.llega.lock().unwrap().recv_timeout(plazo).ok()
    }
    /// Todo lo que llegue en ese rato.
    pub fn todo(&self, rato: Duration) -> Vec<Bytes> {
        let hasta = Instant::now() + rato;
        let mut v = vec![];
        while let Some((_, p)) = self.recibir(hasta.saturating_duration_since(Instant::now())) {
            v.push(p);
        }
        v
    }
}

impl Equipo for Pc {
    fn abrir_tarjeta(
        &self,
        config: Config,
        avisos: Avisos,
    ) -> Futuro<'_, Result<Arc<dyn Tarjeta>, Fallo>> {
        Box::pin(async move {
            let _ = avisos.send(adaptador::Aviso::PidiendoPermiso);
            let tarda = *self.0.permiso.lock().unwrap();
            tokio::time::sleep(tarda).await;
            self.0.pedidas.lock().unwrap().push(config.clone());
            if let Some(f) = self.0.fallos.lock().unwrap().pop_front() {
                return Err(f);
            }
            // Como la de verdad: dos a la vez, no.
            if self.0.programas.lock().unwrap().is_some() {
                return Err(Fallo::YaHayOtra);
            }
            let _ = avisos.send(adaptador::Aviso::Preparando);
            let (t, programas) = de_mentira(config.ip);
            t.poner_grupos(config.grupos)?;
            let programas = Arc::new(programas);
            *self.0.programas.lock().unwrap() = Some(programas.clone());
            let murio = || adaptador::Aviso::Murio(Fallo::Sistema("se fue".into()));
            let ya_murio = std::mem::take(&mut *self.0.muere_al_nacer.lock().unwrap());
            if ya_murio {
                programas.matar();
                let _ = avisos.send(murio());
            }
            let pc = self.0.clone();
            tokio::spawn(async move {
                let se_fue = SeFue(pc.clone());
                while let Some(p) = programas.recibir().await {
                    let v = Vista::leer(&p).unwrap();
                    let saludo = v.datos_udp().filter(|_| v.puerto_para == PUERTO_SALUDO);
                    match (saludo, &*pc.saludos.lock().unwrap()) {
                        (Some(d), Some(oye)) => drop(oye.send((v.de, d.to_vec()))),
                        _ => drop(pc.llegando.send((Instant::now(), p.clone()))),
                    }
                }
                drop(se_fue);
                *pc.programas.lock().unwrap() = None;
                if !ya_murio {
                    let _ = avisos.send(murio());
                }
            });
            Ok(t)
        })
    }
    fn redes(&self) -> Vec<Red> {
        self.0.ocupadas.lock().unwrap().clone()
    }
    fn direcciones(&self) -> Vec<Red> {
        self.0.direcciones.lock().unwrap().clone()
    }
    fn escudo(&self, ip: Ipv4Addr) -> Escudo {
        self.escudo_de(ip)
    }
    fn oreja(&self, ip: Ipv4Addr) -> Futuro<'_, io::Result<Arc<dyn Oreja>>> {
        let (manda, oye) = tokio::sync::mpsc::unbounded_channel();
        *self.0.saludos.lock().unwrap() = Some(manda);
        // La del propio proceso es, para el Escudo, Burbuja misma.
        let yo = std::process::id();
        self.poner_escucha(yo, "burbuja-pruebas".as_ref(), PUERTO_SALUDO, true, 1);
        let o = OrejaFalsa {
            pc: self.clone(),
            ip,
            oye: MutexLento::new(oye),
        };
        Box::pin(async move { Ok(Arc::new(o) as Arc<dyn Oreja>) })
    }
    fn ip_de_servidores(&self, _: Ipv4Addr) -> Ipv4Addr {
        Ipv4Addr::LOCALHOST
    }
    fn hay_restos(&self) -> bool {
        *self.0.restos.lock().unwrap()
    }
    fn quitar_restos(&self) -> Futuro<'_, Result<(), Fallo>> {
        Box::pin(async {
            assert!(
                self.0.programas.lock().unwrap().is_none(),
                "con la tarjeta puesta no se puede"
            );
            *self.0.quitados.lock().unwrap() += 1;
            tokio::time::sleep(Duration::from_millis(200)).await;
            match self.0.al_quitar.lock().unwrap().pop_front() {
                Some(f) => Err(f),
                None => {
                    *self.0.restos.lock().unwrap() = false;
                    Ok(())
                }
            }
        })
    }
}

struct OrejaFalsa {
    pc: Pc,
    ip: Ipv4Addr,
    oye: MutexLento<UnboundedReceiver<Oido>>,
}
impl Oreja for OrejaFalsa {
    fn gritar<'a>(&'a self, datos: &'a [u8]) -> Futuro<'a, io::Result<()>> {
        let todos = crate::reparto::ip_en(self.ip, 255);
        self.pc
            .programas()
            .mandar(udp(self.ip, PUERTO_SALUDO, todos, PUERTO_SALUDO, datos));
        Box::pin(async { Ok(()) })
    }
    fn oir(&self) -> Futuro<'_, io::Result<(Ipv4Addr, Vec<u8>)>> {
        Box::pin(async {
            self.oye
                .lock()
                .await
                .recv()
                .await
                .ok_or(io::ErrorKind::UnexpectedEof.into())
        })
    }
}

pub(crate) fn udp(
    de: Ipv4Addr,
    puerto: u16,
    para: Ipv4Addr,
    su_puerto: u16,
    datos: &[u8],
) -> Vec<u8> {
    nuevo_udp(
        SocketAddrV4::new(de, puerto),
        SocketAddrV4::new(para, su_puerto),
        datos,
    )
}
/// Un segmento TCP suelto, con sus sumas bien.
pub(crate) fn tcp(
    de: Ipv4Addr,
    puerto: u16,
    para: Ipv4Addr,
    su_puerto: u16,
    banderas: u8,
    datos: &[u8],
) -> Vec<u8> {
    let largo = 40 + datos.len();
    let mut p = vec![0u8; largo];
    p[0] = 0x45;
    p[2..4].copy_from_slice(&(largo as u16).to_be_bytes());
    (p[8], p[9]) = (64, TCP);
    p[12..16].copy_from_slice(&de.octets());
    p[16..20].copy_from_slice(&para.octets());
    p[20..22].copy_from_slice(&puerto.to_be_bytes());
    p[22..24].copy_from_slice(&su_puerto.to_be_bytes());
    (p[32], p[33], p[35]) = (0x50, banderas, 200);
    p[40..].copy_from_slice(datos);
    arreglar_sumas(&mut p);
    p
}
/// Lo que lleva un paquete por dentro, sin cabeceras.
pub(crate) fn carga(p: &[u8]) -> &[u8] {
    let v = Vista::leer(p).unwrap();
    if v.proto == UDP {
        v.datos_udp().unwrap()
    } else {
        &p[40..]
    }
}

/// Los juegos de mentira y lo que se hizo con ellos.
#[derive(Clone, Default)]
pub(crate) struct Juegos(pub Arc<EstanteFalso>);
#[derive(Default)]
pub(crate) struct EstanteFalso {
    pub hay: Mutex<Vec<Juego>>,
    pub abiertos: Mutex<HashSet<String>>,
    /// Qué se abrió, y con qué de más.
    pub historia: Mutex<Vec<(String, Vec<String>)>>,
    /// El extractor de iconos encuentra algo.
    pub con_iconos: Mutex<bool>,
    /// Los argumentos que trae el siguiente acceso directo.
    pub ajenos: Mutex<String>,
    /// El siguiente no abre.
    pub no_abre: Mutex<bool>,
    /// Al siguiente la persona le dice que no.
    pub sin_permiso: Mutex<bool>,
    /// Lo que se queda abierta la pregunta del permiso.
    pub pregunta: Mutex<Duration>,
    /// Cuántas veces se preguntó si uno está abierto.
    pub miradas: Mutex<usize>,
    /// El siguiente que se abra se muere en el acto.
    pub se_muere: Mutex<bool>,
    /// Los que se agregan son archivos de verdad, y si no están no abren. Abrirlos sigue siendo de mentira.
    pub con_disco: Mutex<bool>,
}
impl Juegos {
    pub fn poner(&self, nombre: &str, programa: &str, steam: Option<u32>) {
        self.0.hay.lock().unwrap().push(Juego {
            id: format!("falso:{nombre}"),
            nombre: nombre.into(),
            origen: if steam.is_some() {
                Origen::Steam
            } else {
                Origen::Epic
            },
            abrir: Abrir::Enlace(match steam {
                Some(n) => format!("steam://rungameid/{n}"),
                None => "com.epicgames.launcher://apps/Uno?action=launch&silent=true".into(),
            }),
            carpeta: None,
            programa: Some(PathBuf::from("C:/juegos").join(programa)),
            steam,
            portada: None,
            icono: None,
        });
    }
    /// Se ve abierto, lo haya abierto quien lo haya abierto.
    pub fn aparece(&self, nombre: &str) {
        let id = format!("falso:{nombre}");
        self.0.abiertos.lock().unwrap().insert(id);
    }
    pub fn cerrar(&self) {
        self.0.abiertos.lock().unwrap().clear();
    }
}
impl Ludoteca for Juegos {
    fn buscar(&self) -> Vec<Juego> {
        self.0.hay.lock().unwrap().clone()
    }
    fn agregar(&self, archivo: &Path, nombre: Option<&str>) -> Result<Juego, ErrorAgregar> {
        if *self.0.con_disco.lock().unwrap() {
            return ::juegos::agregar(archivo, nombre);
        }
        Ok(Juego {
            id: format!("mano:{}", archivo.display()),
            nombre: nombre.unwrap_or("Sin nombre").into(),
            origen: Origen::Mano,
            abrir: Abrir::Programa {
                argumentos: self.0.ajenos.lock().unwrap().clone(),
                trabajo: None,
            },
            carpeta: None,
            programa: Some(archivo.into()),
            steam: None,
            portada: None,
            icono: None,
        })
    }
    fn sitio(&self, juego: &Juego) -> Sitio {
        let programa = juego.programa.as_deref();
        let programa = programa.filter(|_| *self.0.con_disco.lock().unwrap());
        programa.map_or(Sitio::Esta, ::juegos::sitio)
    }
    fn abrir(&self, juego: &Juego, extra: &[String]) -> Result<Option<u32>, ErrorAbrir> {
        if self.sitio(juego) != Sitio::Esta {
            return Err(ErrorAbrir::NoEsta);
        }
        if !extra.is_empty() && !juego.admite_argumentos() {
            return Err(ErrorAbrir::SinArgumentos);
        }
        if std::mem::take(&mut *self.0.no_abre.lock().unwrap()) {
            return Err(ErrorAbrir::NoSirve);
        }
        std::thread::sleep(*self.0.pregunta.lock().unwrap());
        if std::mem::take(&mut *self.0.sin_permiso.lock().unwrap()) {
            return Err(ErrorAbrir::Cancelado);
        }
        self.0
            .historia
            .lock()
            .unwrap()
            .push((juego.nombre.clone(), extra.to_vec()));
        if !std::mem::take(&mut *self.0.se_muere.lock().unwrap()) {
            self.0.abiertos.lock().unwrap().insert(juego.id.clone());
        }
        Ok(Some(4_000_000_000))
    }
    fn abierto(&self, juego: &Juego) -> bool {
        *self.0.miradas.lock().unwrap() += 1;
        self.0.abiertos.lock().unwrap().contains(&juego.id)
    }
    fn icono(&self, _: &Path, destino: &Path) -> bool {
        let hay = *self.0.con_iconos.lock().unwrap();
        if hay {
            std::fs::create_dir_all(destino.parent().unwrap()).unwrap();
            std::fs::write(destino, "un icono").unwrap();
        }
        hay
    }
}
