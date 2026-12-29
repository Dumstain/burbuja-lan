//! La computadora de mentira de cada quien: tarjeta en memoria, un programa que escucha y juegos que no existen.
use adaptador::{Avisos, Config, Fallo, Futuro, Programas, Tarjeta, de_mentira};
use comun::paquete::{PUERTO_SALUDO, Vista, nuevo_udp};
use escudo::{Dueno, Escucha, Escudo, Programa};
use juegos::{Abrir, ErrorAbrir, ErrorAgregar, Juego, Origen};
use motor::{Equipo, Ludoteca, Oreja, Red};
use std::{
    collections::HashSet,
    io,
    net::{Ipv4Addr, SocketAddrV4},
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};
use tokio::sync::{
    Mutex as MutexLento,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};

type Oido = (Ipv4Addr, Vec<u8>);

/// Cada juego tiene ahí su carpeta: por ella sabe el Escudo que un programa que ya estaba abierto es un juego mío.
const JUEGOS: &str = "C:/juegos";
/// Donde escucha «Rally de Arena» cuando la partida ya está creada.
pub const PUERTO_PARTIDA: u16 = 27016;

#[derive(Default)]
struct Dentro {
    tarjeta: Mutex<Option<Arc<Programas>>>,
    oye: Mutex<Option<UnboundedSender<Oido>>>,
    juegos: Mutex<Vec<Juego>>,
    abiertos: Mutex<HashSet<String>>,
    /// Con qué abrió Burbuja un juego, cada vez.
    argumentos: Mutex<Vec<Vec<String>>>,
    /// La persona ya creó la partida en su juego.
    con_partida: Mutex<bool>,
    /// A la siguiente ventana de permiso se le dice que no.
    dira_que_no: Mutex<bool>,
}

#[derive(Clone, Default)]
pub struct Pc(Arc<Dentro>);

struct Escuchas(Pc);
impl escudo::Origen for Escuchas {
    fn leer(&mut self) -> Option<Vec<Escucha>> {
        let uno = |pid, carpeta: &str, programa: &str, puerto| {
            let ruta = Path::new(JUEGOS).join(carpeta).join(programa);
            let p = Programa::con_nombre(pid, Some(ruta), programa, Dueno::Persona);
            Escucha {
                udp: true,
                ip: Ipv4Addr::UNSPECIFIED.into(),
                puerto,
                programa: Arc::new(p),
                nacio: Some(1),
            }
        };
        // La del propio proceso es, para el Escudo, Burbuja misma.
        let yo = std::process::id();
        let oreja = uno(yo, comun::NOMBRE, "burbuja-pruebas.exe", PUERTO_SALUDO);
        let juego = |puerto| uno(4_000_000_000, "Rally de Arena", "Rally.exe", puerto);
        let mut v = vec![juego(27015), oreja];
        let con_partida = *self.0.0.con_partida.lock().unwrap();
        v.extend(con_partida.then(|| juego(PUERTO_PARTIDA)));
        Some(v)
    }
}

impl Pc {
    pub fn con_juegos(juegos: &[(&str, u32)]) -> Pc {
        let juego = |(nombre, steam): &(&str, u32)| Juego {
            id: format!("steam:{steam}"),
            nombre: (*nombre).into(),
            origen: Origen::Steam,
            abrir: Abrir::Enlace(format!("steam://rungameid/{steam}")),
            carpeta: Some(Path::new(JUEGOS).join(nombre)),
            programa: None,
            steam: Some(*steam),
            portada: None,
            icono: None,
        };
        let pc = Pc::default();
        *pc.0.juegos.lock().unwrap() = juegos.iter().map(juego).collect();
        pc
    }
    pub fn abiertos(&self) -> usize {
        self.0.abiertos.lock().unwrap().len()
    }
    pub fn argumentos(&self) -> Vec<Vec<String>> {
        self.0.argumentos.lock().unwrap().clone()
    }
    /// En el menú de su juego, la persona crea la partida.
    pub fn crear_partida(&self) {
        *self.0.con_partida.lock().unwrap() = true;
    }
    /// Lo abre desde su tienda, sin pasar por Burbuja.
    pub fn abrir_por_fuera(&self, steam: u32) {
        let id = format!("steam:{steam}");
        self.0.abiertos.lock().unwrap().insert(id);
    }
    pub fn cerrar_juegos(&self) {
        self.0.abiertos.lock().unwrap().clear();
        *self.0.con_partida.lock().unwrap() = false;
    }
    pub fn negar_permiso(&self) {
        *self.0.dira_que_no.lock().unwrap() = true;
    }
    pub fn con_tarjeta(&self) -> bool {
        self.0.tarjeta.lock().unwrap().is_some()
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
            if std::mem::take(&mut *self.0.dira_que_no.lock().unwrap()) {
                return Err(Fallo::PermisoNegado);
            }
            let mut puesta = self.0.tarjeta.lock().unwrap();
            if puesta.is_some() {
                return Err(Fallo::YaHayOtra);
            }
            let (t, programas) = de_mentira(config.ip);
            let programas = Arc::new(programas);
            *puesta = Some(programas.clone());
            let pc = self.0.clone();
            tokio::spawn(async move {
                while let Some(p) = programas.recibir().await {
                    let Some(v) = Vista::leer(&p).filter(|v| v.puerto_para == PUERTO_SALUDO) else {
                        continue;
                    };
                    if let (Some(d), Some(o)) = (v.datos_udp(), &*pc.oye.lock().unwrap()) {
                        let _ = o.send((v.de, d.to_vec()));
                    }
                }
                *pc.tarjeta.lock().unwrap() = None;
            });
            Ok(t)
        })
    }
    fn redes(&self) -> Vec<Red> {
        vec![]
    }
    fn escudo(&self, ip: Ipv4Addr) -> Escudo {
        Escudo::con_origen(ip, Box::new(Escuchas(self.clone())), Instant::now())
    }
    fn oreja(&self, ip: Ipv4Addr) -> Futuro<'_, io::Result<Arc<dyn Oreja>>> {
        let (manda, oye) = unbounded_channel();
        *self.0.oye.lock().unwrap() = Some(manda);
        let pc = self.clone();
        let oye = MutexLento::new(oye);
        Box::pin(async move { Ok(Arc::new(OrejaFalsa { pc, ip, oye }) as Arc<dyn Oreja>) })
    }
    fn hay_restos(&self) -> bool {
        false
    }
    fn quitar_restos(&self) -> Futuro<'_, Result<(), Fallo>> {
        Box::pin(async { Ok(()) })
    }
}

struct OrejaFalsa {
    pc: Pc,
    ip: Ipv4Addr,
    oye: MutexLento<UnboundedReceiver<Oido>>,
}
impl Oreja for OrejaFalsa {
    fn gritar<'a>(&'a self, datos: &'a [u8]) -> Futuro<'a, io::Result<()>> {
        let [a, b, c, _] = self.ip.octets();
        let en = |ip| SocketAddrV4::new(ip, PUERTO_SALUDO);
        let todos = en(Ipv4Addr::new(a, b, c, 255));
        if let Some(t) = &*self.pc.0.tarjeta.lock().unwrap() {
            t.mandar(nuevo_udp(en(self.ip), todos, datos));
        }
        Box::pin(async { Ok(()) })
    }
    fn oir(&self) -> Futuro<'_, io::Result<Oido>> {
        Box::pin(async {
            let mut oye = self.oye.lock().await;
            oye.recv().await.ok_or(io::ErrorKind::UnexpectedEof.into())
        })
    }
}

impl Ludoteca for Pc {
    fn buscar(&self) -> Vec<Juego> {
        self.0.juegos.lock().unwrap().clone()
    }
    fn agregar(&self, _: &Path, _: Option<&str>) -> Result<Juego, ErrorAgregar> {
        Err(ErrorAgregar::NoSirve)
    }
    fn abrir(&self, juego: &Juego, extra: &[String]) -> Result<Option<u32>, ErrorAbrir> {
        self.0.argumentos.lock().unwrap().push(extra.to_vec());
        self.0.abiertos.lock().unwrap().insert(juego.id.clone());
        Ok(None)
    }
    fn abierto(&self, juego: &Juego) -> bool {
        self.0.abiertos.lock().unwrap().contains(&juego.id)
    }
    fn icono(&self, _: &Path, _: &Path) -> bool {
        false
    }
}
