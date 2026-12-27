use crate::{
    Marca, Origen,
    flujos::{Clave, Empezo, Ms, Partido, Partidos, Vecinas},
    programa::llave,
    puertas::{Reglas, Respuesta, Tabla, en_la_red, es_aviso, es_ruido, siempre_cerrado},
};
use comun::{
    api::Motivo,
    paquete::{ICMP, TCP, UDP, Vista, bandera},
};
use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Veredicto {
    Pasa,
    Detenido(Causa),
}

/// Por qué se detuvo un paquete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Causa {
    /// Dice venir de donde no puede: de esta misma PC o de fuera de la burbuja.
    Origen,
    /// No va para esta PC ni para toda la sala; o, al salir, no va para la sala.
    Destino,
    /// Ni TCP, ni UDP, ni un ICMP de los permitidos.
    Protocolo,
    /// Mal formado a propósito: opciones raras o banderas que no pueden ir juntas.
    Raro,
    /// Puerto de la lista de siempre cerrados.
    Cerrado,
    /// Ahí escucha algo que no es para la sala.
    Programa(Motivo),
    /// Es un puerto de Burbuja misma.
    Tunel,
    Nadie,
    /// Sigue una conversación que esta PC no conoce.
    SinFlujo,
    /// Trozo de un paquete cuyo principio no se aceptó.
    Trozo,
    /// Demasiados ecos o errores seguidos.
    Tope,
    /// Aviso que contaría a la sala cosas de esta PC.
    Ruido,
}

use Causa::*;
type Juicio = Result<(), Causa>;

/// Mínimo entre dos lecturas de la tabla de puertos pedidas por un paquete.
const ENTRE_LECTURAS: Ms = 250;
/// Las reglas del Firewall casi nunca cambian y son muchas.
const ENTRE_REGLAS: Ms = 15_000;

/// Filtro de una sala. Todo se puede llamar desde varios hilos a la vez.
pub struct Escudo {
    mi_ip: Ipv4Addr,
    inicio: Instant,
    /// Se cambia entera: quien mira paquetes nunca espera a que el sistema conteste, salvo ante un puerto desconocido.
    tabla: RwLock<Arc<Tabla>>,
    lector: Mutex<Lector>,
    /// Antes de esta hora no se vuelve a leer por un paquete que entra.
    lee_entrada: AtomicU64,
    /// Lo mismo para los que salen. Va aparte para que nadie de la sala pueda gastarle a esta PC sus lecturas.
    lee_salida: AtomicU64,
    vecinas: Mutex<Vecinas>,
    /// Paquetes partidos que esta PC está mandando.
    salen: Mutex<Partidos>,
    detenidos: AtomicU64,
}

struct Lector {
    origen: Box<dyn Origen>,
    reglas: Reglas,
    proximo_firewall: Ms,
}

/// Ningún candado protege algo que un pánico a medias pueda dejar roto.
fn tomar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Escudo {
    /// `mi_ip` es la dirección de esta PC en la burbuja, que siempre es una red /24. Lee ya quién escucha. Lo que se abra
    /// desde este momento cuenta como abierto estando en la burbuja: es uno por sala, y dura lo que ella.
    pub fn nuevo(mi_ip: Ipv4Addr) -> Self {
        Self::con_origen(mi_ip, crate::del_sistema(), Instant::now())
    }

    pub fn con_origen(mi_ip: Ipv4Addr, mut origen: Box<dyn Origen>, ahora: Instant) -> Self {
        // En este orden: uno que nazca entre las dos preguntas cuenta como que ya corría.
        let inicio = origen.ahora();
        let corriendo = origen.corriendo();
        let reglas = Reglas {
            inicio,
            adelantados: corriendo
                .iter()
                .filter(|(_, nacio)| *nacio > inicio)
                .map(|(p, nacio)| (p.pid, *nacio))
                .collect(),
            corrian: corriendo.into_iter().map(|(p, _)| p).collect(),
            ..Reglas::default()
        };
        let e = Escudo {
            mi_ip,
            inicio: ahora,
            tabla: RwLock::default(),
            lector: Mutex::new(Lector {
                origen,
                reglas,
                proximo_firewall: 0,
            }),
            lee_entrada: AtomicU64::new(0),
            lee_salida: AtomicU64::new(0),
            vecinas: Mutex::new(Vecinas::nuevas()),
            salen: Mutex::default(),
            detenidos: AtomicU64::new(0),
        };
        e.refrescar(ahora);
        e
    }

    /// Un paquete de la sala hacia esta PC. El motor ya comprobó que viene por el enlace de esa persona.
    pub fn entra(&self, v: &Vista, ahora: Instant) -> Veredicto {
        let t = self.ms(ahora);
        let juicio = self.juzgar_entrada(v, t);
        // Con un origen falso, `de` no dice de quién es la casilla.
        if v.primer_trozo && juicio != Err(Origen) {
            let mut vecinas = tomar(&self.vecinas);
            let entran = &mut vecinas.de(v.de).entran;
            if juicio.is_ok() {
                entran.aceptar(partido(v), t)
            } else {
                entran.olvidar(partido(v))
            }
        }
        match juicio {
            Ok(()) => Veredicto::Pasa,
            Err(c) => {
                self.detenidos.fetch_add(1, Relaxed);
                if c == Programa(Motivo::Antes) {
                    self.tabla().tocar(v.puerto_para, v.proto == UDP);
                }
                Veredicto::Detenido(c)
            }
        }
    }

    /// Un paquete de esta PC hacia la sala.
    pub fn sale(&self, v: &Vista, ahora: Instant) -> Veredicto {
        let t = self.ms(ahora);
        let juicio = self.juzgar_salida(v, t);
        if v.primer_trozo && juicio.is_ok() {
            tomar(&self.salen).aceptar(partido(v), t);
        }
        juicio.map_or_else(Veredicto::Detenido, |()| Veredicto::Pasa)
    }

    fn juzgar_entrada(&self, v: &Vista, t: Ms) -> Juicio {
        // Ni el principio (.0) ni el final (.255) de la red son de nadie.
        if v.de == self.mi_ip || !en_la_red(v.de, self.mi_ip) || matches!(v.de.octets()[3], 0 | 255)
        {
            return Err(Origen);
        }
        let aviso = es_aviso(v.para, self.mi_ip);
        if v.para != self.mi_ip && !aviso {
            return Err(Destino);
        }
        if v.cabeza != 20 {
            return Err(Raro); // las opciones IP solo sirven para desviar paquetes
        }
        match v.proto {
            // Un TCP sano no se parte: negocia el tamaño. Partido solo sirve para esconder las banderas.
            TCP if v.trozo => Err(Trozo),
            TCP | UDP | ICMP if v.trozo && !v.primer_trozo => {
                let aceptado = tomar(&self.vecinas).de(v.de).entran.aceptado(partido(v), t);
                aceptado.then_some(()).ok_or(Trozo)
            }
            TCP if !aviso => self.entra_tcp(v, t),
            UDP => self.entra_udp(v, aviso, t),
            ICMP if !aviso => self.entra_icmp(v, t),
            _ => Err(Protocolo),
        }
    }

    fn entra_tcp(&self, v: &Vista, t: Ms) -> Juicio {
        let puerto = self.mirar_puerto(v.puerto_para, false)?;
        let c = clave(v.proto, v.puerto_de, v.puerto_para);
        if v.banderas & bandera::SYN != 0 && v.banderas & (bandera::FIN | bandera::RST) != 0 {
            return Err(Raro);
        }
        if v.banderas & (bandera::SYN | bandera::ACK) == bandera::SYN {
            self.permitido(puerto, v.puerto_para, false, t)?;
            tomar(&self.vecinas).de(v.de).abrir_suyo(c, t);
            return Ok(());
        }
        match tomar(&self.vecinas).de(v.de).seguir_tcp(c, v.banderas, t) {
            Some(Empezo::Yo) => Ok(()),
            // El puerto pudo cambiar de manos o cerrarse a mano desde que se aceptó. Que ya nadie escuche es normal:
            // muchos juegos dejan de aceptar gente cuando empieza la partida.
            Some(Empezo::Ella) if puerto == Respuesta::Nadie => Ok(()),
            Some(Empezo::Ella) => veredicto(puerto),
            None => Err(SinFlujo),
        }
    }

    fn entra_udp(&self, v: &Vista, aviso: bool, t: Ms) -> Juicio {
        let puerto = self.mirar_puerto(v.puerto_para, true)?;
        let c = clave(UDP, v.puerto_de, v.puerto_para);
        if puerto != Respuesta::Abierta && !aviso && tomar(&self.vecinas).de(v.de).espero(c, t) {
            return Ok(());
        }
        self.permitido(puerto, v.puerto_para, true, t)?;
        tomar(&self.vecinas).de(v.de).oir_udp(c, t);
        Ok(())
    }

    fn entra_icmp(&self, v: &Vista, t: Ms) -> Juicio {
        let [tipo, _, _, _, id_alto, id_bajo, _, _, dentro @ ..] = v.cuerpo else {
            return Err(Protocolo);
        };
        let id = u16::from_be_bytes([*id_alto, *id_bajo]);
        let mut vecinas = tomar(&self.vecinas);
        let ella = vecinas.de(v.de);
        match *tipo {
            icmp::PIDE_ECO => ella.cabe_eco(t).then_some(()).ok_or(Tope),
            icmp::ECO => ella
                .espero(clave(ICMP, 0, id), t)
                .then_some(())
                .ok_or(SinFlujo),
            icmp::NO_LLEGA | icmp::CADUCO => {
                let c = citado(dentro, self.mi_ip, v.de).ok_or(SinFlujo)?;
                if !ella.conocido(c, t) {
                    Err(SinFlujo)
                } else {
                    ella.cabe_error(t).then_some(()).ok_or(Tope)
                }
            }
            // Desvíos, anuncios de router, hora, máscara: nada de eso hace falta aquí y todo sirve para atacar.
            _ => Err(Protocolo),
        }
    }

    fn juzgar_salida(&self, v: &Vista, t: Ms) -> Juicio {
        if v.de != self.mi_ip {
            return Err(Origen);
        }
        let aviso = es_aviso(v.para, self.mi_ip);
        if !aviso
            && (!en_la_red(v.para, self.mi_ip) || v.para == self.mi_ip || v.para.octets()[3] == 0)
        {
            return Err(Destino);
        }
        match v.proto {
            TCP if v.trozo => Err(Trozo),
            TCP | UDP | ICMP if v.trozo && !v.primer_trozo => tomar(&self.salen)
                .aceptado(partido(v), t)
                .then_some(())
                .ok_or(Trozo),
            TCP if !aviso => self.sale_tcp(v, t),
            UDP => self.sale_udp(v, aviso, t),
            ICMP if !aviso => self.sale_icmp(v, t),
            // IGMP y otros avisos del sistema.
            _ => Err(Ruido),
        }
    }

    fn sale_tcp(&self, v: &Vista, t: Ms) -> Juicio {
        let c = clave(TCP, v.puerto_para, v.puerto_de);
        let mut vecinas = tomar(&self.vecinas);
        let ella = vecinas.de(v.para);
        if v.banderas & (bandera::SYN | bandera::ACK) == bandera::SYN {
            if siempre_cerrado(v.puerto_para) {
                return Err(Cerrado);
            }
            ella.abrir_mio(c, t);
            return Ok(());
        }
        ella.seguir_tcp(c, v.banderas, t).map(drop).ok_or(SinFlujo)
    }

    fn sale_udp(&self, v: &Vista, aviso: bool, t: Ms) -> Juicio {
        if es_ruido(v.puerto_para) || es_ruido(v.puerto_de) {
            return Err(Ruido);
        }
        if siempre_cerrado(v.puerto_para) {
            return Err(Cerrado);
        }
        let mut quien = self.tabla().buscar(v.puerto_de, true);
        if quien == Respuesta::Nuestra {
            return Err(Tunel);
        }
        if !aviso {
            tomar(&self.vecinas)
                .de(v.para)
                .abrir_mio(clave(UDP, v.puerto_para, v.puerto_de), t);
            return Ok(());
        }
        // Dropbox, Steam o Spotify se anuncian a toda la red. La respuesta no podría entrar, y el anuncio ya cuenta
        // qué hay en esta PC. Un juego recién abierto no está aún en la tabla: se mira antes de decidir, y si no se
        // puede mirar se calla, porque los juegos repiten su anuncio.
        if quien == Respuesta::Nadie {
            quien = self
                .leer_y_buscar(&self.lee_salida, v.puerto_de, true, t)
                .ok_or(Ruido)?;
        }
        match quien {
            Respuesta::Abierta | Respuesta::Nadie => Ok(()),
            Respuesta::Cerrada(m) => {
                if m == Motivo::Antes {
                    self.tabla().quiso_avisar(v.puerto_de);
                }
                Err(Ruido)
            }
            Respuesta::Nuestra => Err(Tunel),
        }
    }

    fn sale_icmp(&self, v: &Vista, t: Ms) -> Juicio {
        let [tipo, _, _, _, id_alto, id_bajo, ..] = v.cuerpo else {
            return Err(Protocolo);
        };
        match *tipo {
            icmp::PIDE_ECO => {
                let c = clave(ICMP, 0, u16::from_be_bytes([*id_alto, *id_bajo]));
                tomar(&self.vecinas).de(v.para).abrir_mio(c, t);
                Ok(())
            }
            icmp::ECO | icmp::NO_LLEGA | icmp::CADUCO => Ok(()),
            _ => Err(Ruido),
        }
    }

    /// Lo que se sabe del puerto, sin preguntar al sistema. Falla si no hay nada que pueda abrirlo: ni siquiera una
    /// respuesta pasa por un puerto de la lista o que la persona cerró.
    fn mirar_puerto(&self, puerto: u16, udp: bool) -> Result<Respuesta, Causa> {
        if siempre_cerrado(puerto) {
            return Err(Cerrado);
        }
        match self.tabla().buscar(puerto, udp) {
            Respuesta::Cerrada(Motivo::Mano) => Err(Programa(Motivo::Mano)),
            Respuesta::Nuestra => Err(Tunel),
            r => Ok(r),
        }
    }

    /// Si algo nuevo puede entrar por ese puerto. Un juego abre el suyo después de arrancar: si no se conoce, se vuelve
    /// a mirar en el momento.
    fn permitido(&self, sabido: Respuesta, puerto: u16, udp: bool, t: Ms) -> Juicio {
        let r = if sabido == Respuesta::Nadie {
            self.leer_y_buscar(&self.lee_entrada, puerto, udp, t)
                .unwrap_or(Respuesta::Nadie)
        } else {
            sabido
        };
        veredicto(r)
    }

    /// `None`: no se pudo mirar, porque se acaba de hacer o porque otro hilo está en ello. Un paquete no espera.
    fn leer_y_buscar(
        &self,
        proxima: &AtomicU64,
        puerto: u16,
        udp: bool,
        t: Ms,
    ) -> Option<Respuesta> {
        if puerto == 0 || t < proxima.load(Relaxed) {
            return None;
        }
        let mut l = self.lector.try_lock().ok()?;
        // Mientras se tomaba el candado pudo terminar de leer otro.
        if t >= proxima.load(Relaxed) {
            proxima.store(t.saturating_add(ENTRE_LECTURAS), Relaxed);
            self.leer(&mut l);
        }
        drop(l);
        Some(self.tabla().buscar(puerto, udp))
    }

    /// Vuelve a mirar quién escucha. El motor la llama cada segundo, desde un hilo que pueda esperar unos milisegundos.
    pub fn refrescar(&self, ahora: Instant) {
        let t = self.ms(ahora);
        let mut l = tomar(&self.lector);
        self.lee_entrada
            .store(t.saturating_add(ENTRE_LECTURAS), Relaxed);
        if t >= l.proximo_firewall {
            l.proximo_firewall = t.saturating_add(ENTRE_REGLAS);
            l.reglas.bloqueados = l.origen.bloqueados().iter().map(|r| llave(r)).collect();
        }
        self.leer(&mut l);
    }

    fn leer(&self, l: &mut Lector) {
        if let Some(escuchas) = l.origen.leer() {
            l.reglas.escuchas = escuchas;
        }
        // Después de leer: si el proceso sigue siendo el mismo ahora, lo era cuando se hizo la lista.
        for (pid, nacio) in &mut l.reglas.nacidos {
            if nacio.is_some() && l.origen.nacio(*pid) != *nacio {
                *nacio = None;
            }
        }
        self.publicar(&l.reglas);
    }

    fn publicar(&self, reglas: &Reglas) {
        let nueva = Arc::new(reglas.tabla(self.mi_ip));
        let vieja = {
            let mut tabla = self.tabla.write().unwrap_or_else(PoisonError::into_inner);
            nueva.heredar(&tabla);
            std::mem::replace(&mut *tabla, nueva.clone())
        };
        let cerrados = vieja.udp_cerrados_en(&nueva);
        for ella in tomar(&self.vecinas).todas() {
            ella.cambiaron(&cerrados, |p| nueva.buscar(p, true) != Respuesta::Nadie);
        }
    }

    fn tabla(&self) -> Arc<Tabla> {
        self.tabla
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// La persona abre o cierra un puerto. Falso si no se puede hacer lo que pide.
    pub fn a_mano(&self, puerto: u16, udp: bool, abierta: bool) -> bool {
        if puerto == 0 || siempre_cerrado(puerto) {
            return !abierta;
        }
        let mut l = tomar(&self.lector);
        l.reglas.a_mano.insert((puerto, udp), abierta);
        self.publicar(&l.reglas);
        true
    }

    /// La sala alcanza a ese programa, que ya corría, en todos sus puertos y también en los que abra después. Falso si con
    /// ese nombre no hay ninguna puerta cerrada por [`Motivo::Antes`]. Lo que la persona cerró a mano sigue cerrado.
    pub fn dejar_pasar(&self, programa: &str) -> bool {
        let mut l = tomar(&self.lector);
        let hay = l.reglas.dejar_pasar(programa, &self.tabla());
        if hay {
            self.publicar(&l.reglas);
        }
        hay
    }

    /// Lo que es de la sala en este momento. Sustituye a lo anterior.
    pub fn marcar(&self, marcas: Vec<Marca>) {
        let mut l = tomar(&self.lector);
        let Lector { origen, reglas, .. } = &mut *l;
        let antes = std::mem::take(&mut reglas.nacidos);
        for m in &marcas {
            if let Marca::Proceso(pid) = m {
                // El que ya estaba marcado conserva su hora: el motor repite sus marcas aunque el proceso haya muerto.
                let nacio = antes.get(pid).copied();
                let nacio = nacio.unwrap_or_else(|| origen.nacio(*pid));
                reglas.nacidos.insert(*pid, nacio);
            }
        }
        reglas.marcas = marcas;
        self.publicar(reglas);
    }

    /// Ejecutables o carpetas de los juegos de la persona: quedan abiertos aunque ya corrieran. Sustituye a lo anterior.
    /// Una carpeta donde haya otras cosas las abriría también: ver `juegos::Juego::rutas_propias`.
    ///
    /// `alrededor` son las carpetas de `juegos::Juego::carpeta_supuesta`: no abren nada, pero un intérprete (Java, Python…)
    /// que esté ahí deja de contar como herramienta de trabajo.
    pub fn mis_juegos(&self, rutas: Vec<PathBuf>, alrededor: Vec<PathBuf>) {
        let nuevas = [rutas, alrededor].map(|rutas| {
            let mut v: Vec<String> = rutas
                .iter()
                .map(|r| llave(r).trim_end_matches('/').to_string())
                // Ni la raíz del disco ni la de una unidad son un juego.
                .filter(|r| !r.is_empty() && !r.ends_with(':'))
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        });
        let mut l = tomar(&self.lector);
        let Reglas {
            mis_juegos,
            alrededor,
            ..
        } = &mut l.reglas;
        if [&*mis_juegos, &*alrededor] != [&nuevas[0], &nuevas[1]] {
            [*mis_juegos, *alrededor] = nuevas;
            self.publicar(&l.reglas);
        }
    }

    /// Lo que se le enseña a la persona.
    pub fn vista(&self) -> comun::api::Escudo {
        let t = self.tabla();
        comun::api::Escudo {
            puertas: t.puertas(),
            detenidos: self.detenidos.load(Relaxed),
            bloqueados_por_windows: t.bloqueados.clone(),
        }
    }

    fn ms(&self, ahora: Instant) -> Ms {
        // Empieza en 1: un 0 en las tablas significa «nunca».
        ahora.saturating_duration_since(self.inicio).as_millis() as Ms + 1
    }
}

fn veredicto(r: Respuesta) -> Juicio {
    match r {
        Respuesta::Abierta => Ok(()),
        Respuesta::Cerrada(m) => Err(Programa(m)),
        Respuesta::Nuestra => Err(Tunel),
        Respuesta::Nadie => Err(Nadie),
    }
}

fn clave(proto: u8, suyo: u16, mio: u16) -> Clave {
    Clave { proto, suyo, mio }
}

fn partido(v: &Vista) -> Partido {
    Partido {
        para: v.para,
        proto: v.proto,
        id: v.id,
    }
}

mod icmp {
    pub const ECO: u8 = 0;
    pub const NO_LLEGA: u8 = 3;
    pub const PIDE_ECO: u8 = 8;
    pub const CADUCO: u8 = 11;
}

/// De qué conversación habla un error ICMP: trae copiado el principio del paquete que lo causó, que tuvo que salir de
/// aquí hacia quien se queja. No sirve `Vista::leer`, porque la copia viene cortada.
fn citado(p: &[u8], mi_ip: Ipv4Addr, ella: Ipv4Addr) -> Option<Clave> {
    let primero = *p.first()?;
    let cabeza = (primero & 15) as usize * 4;
    if primero >> 4 != 4
        || cabeza < 20
        || p.get(12..16)? != mi_ip.octets()
        || p.get(16..20)? != ella.octets()
    {
        return None;
    }
    let u16a = |i: usize| Some(u16::from_be_bytes([*p.get(i)?, *p.get(i + 1)?]));
    if u16a(6)? & 0x1fff != 0 {
        return None; // no es el primer trozo: no trae puertos
    }
    p.get(cabeza..cabeza + 8)?; // lo mínimo que el estándar manda copiar
    match *p.get(9)? {
        proto @ (TCP | UDP) => Some(clave(proto, u16a(cabeza + 2)?, u16a(cabeza)?)),
        ICMP if *p.get(cabeza)? == icmp::PIDE_ECO => Some(clave(ICMP, 0, u16a(cabeza + 4)?)),
        _ => None,
    }
}
