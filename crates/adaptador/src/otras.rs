//! Las otras direcciones de la gente de la sala: las que sus PC tienen en otras tarjetas. Un juego que manda «mi dirección» dentro
//! de sus datos muchas veces manda una de esas. Aquí el ayudante decide cuáles se llevan a la burbuja, cada una con su ruta, sin
//! quitarle a esta PC nada a lo que ya llegue. No se fía de la app: lo que ella diga lo pudo decir cualquiera de la sala.
use crate::{Fallo, MAX_OTRAS};
use std::{
    io,
    net::Ipv4Addr,
    sync::{Arc, PoisonError, RwLock, mpsc},
    thread,
    time::{Duration, Instant},
};

/// Cada cuánto se mira si esta PC cambió de red, y cada cuánto se vuelve a preguntar si alguien contesta.
pub const REPASO: Duration = Duration::from_secs(10);
const REPREGUNTA: Duration = Duration::from_secs(60);

/// Solo redes privadas, y las de Hamachi (25) y Radmin VPN (26). Nunca una dirección de internet: nadie de la sala puede quedarse con
/// lo que esta PC le manda a un sitio de verdad.
pub fn es_de_casa(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_private() || es_de_vpn(ip) || (a == 100 && (64..128).contains(&b))
}
/// De una VPN para jugar. Su red es de millones y casi nadie de ella es amigo de uno.
pub fn es_de_vpn(ip: Ipv4Addr) -> bool {
    matches!(ip.octets()[0], 25 | 26)
}

pub(crate) fn comprobar_otras(otras: &[Ipv4Addr]) -> Result<(), Fallo> {
    if otras.len() > MAX_OTRAS {
        return Err(Fallo::Sistema(format!(
            "demasiadas direcciones: {}",
            otras.len()
        )));
    }
    match otras.iter().all(|ip| es_de_casa(*ip)) {
        true => Ok(()),
        false => Err(Fallo::Sistema("esa dirección no es de una casa".into())),
    }
}

/// Una tarjeta por su número, una dirección o una red, y el largo de su prefijo.
pub type Tramo = (u64, Ipv4Addr, u8);

/// Cómo está la red de esta PC, sin contar la tarjeta de Burbuja.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Redes {
    pub mias: Vec<Tramo>,
    pub rutas: Vec<Tramo>,
    /// Puertas de enlace y servidores DNS.
    pub delicadas: Vec<Ipv4Addr>,
}

fn dentro(ip: Ipv4Addr, red: Ipv4Addr, prefijo: u8) -> bool {
    let mascara = u32::MAX
        .checked_shl(32 - u32::from(prefijo.min(32)))
        .unwrap_or(0);
    (ip.to_bits() ^ red.to_bits()) & mascara == 0
}

impl Redes {
    /// Para poder comparar dos fotos.
    pub fn ordenadas(mut self) -> Self {
        self.mias.sort();
        self.rutas.sort();
        self.delicadas.sort();
        self.delicadas.dedup();
        self
    }

    /// Lo que se sabe sin preguntarle a nadie. Si puede ser, en qué tarjetas mías está la red de esa dirección.
    fn juzgar(&self, ip: Ipv4Addr, sala: Ipv4Addr) -> Result<Vec<u64>, &'static str> {
        if !es_de_casa(ip) {
            return Err("no es de una red privada");
        }
        if dentro(ip, sala, 24) {
            return Err("es de la burbuja");
        }
        if self.mias.iter().any(|(_, mia, _)| *mia == ip) {
            return Err("es de esta PC");
        }
        let suyas = || self.mias.iter().filter(|(_, m, p)| dentro(ip, *m, *p));
        let de_nadie = |p: u8| {
            let resto = u32::MAX.checked_shr(p.into()).unwrap_or(0);
            p < 31 && [0, resto].contains(&(ip.to_bits() & resto))
        };
        if suyas().any(|(_, _, p)| de_nadie(*p)) {
            return Err("es el principio o el final de una red de esta PC");
        }
        if self.delicadas.contains(&ip) {
            return Err("es el módem o el DNS de esta PC");
        }
        // Un camino a internet es `/0`, o dos `/1` si lo puso una VPN. Uno más preciso que no sea el de mi propia red lo puso alguien
        // para llegar ahí.
        let de_mi_red =
            |(t, red, p): &Tramo| suyas().any(|(u, m, q)| (u, q) == (t, p) && dentro(*red, *m, *q));
        let ajena = |r: &&Tramo| r.2 > 1 && dentro(ip, r.1, r.2) && !de_mi_red(r);
        if self.rutas.iter().any(|r| ajena(&r)) {
            return Err("esta PC ya llega ahí por otro camino");
        }
        Ok(suyas().map(|(t, ..)| *t).collect())
    }
}

/// Algo que puede tardar segundos: si contesta alguien.
pub type Pregunta = Box<dyn FnOnce() -> bool + Send>;

pub trait Caminos {
    fn redes(&self) -> io::Result<Redes>;
    /// En la red de esa tarjeta, o por el camino de siempre.
    fn pregunta(&self, ip: Ipv4Addr, en: Option<u64>) -> Pregunta;
    /// Una ruta para esa sola dirección, por la tarjeta de Burbuja.
    fn poner(&mut self, ip: Ipv4Addr) -> io::Result<()>;
    fn quitar(&mut self, ip: Ipv4Addr);
}

/// Las que ya tienen ruta. Lo mira quien deja entrar paquetes.
#[derive(Clone, Default)]
pub struct Puestas(Arc<RwLock<Vec<Ipv4Addr>>>);
impl Puestas {
    pub fn tiene(&self, ip: Ipv4Addr) -> bool {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&ip)
    }
    /// Las rutas ya no están: en el siguiente repaso se ponen otra vez.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn olvidar(&self) {
        self.cambiar(Vec::clear);
    }
    fn cambiar(&self, f: impl FnOnce(&mut Vec<Ipv4Addr>)) {
        f(&mut self.0.write().unwrap_or_else(PoisonError::into_inner));
    }
}

pub struct Otras<C> {
    caminos: C,
    sala: Ipv4Addr,
    puestas: Puestas,
    pedidas: Vec<Ipv4Addr>,
    /// Se quedan fuera hasta que cambie la red de esta PC.
    negadas: Vec<Ipv4Addr>,
    redes: Redes,
    pregunte: Option<Instant>,
}
impl<C: Caminos> Otras<C> {
    pub fn nuevas(caminos: C, sala: Ipv4Addr, puestas: Puestas) -> Self {
        Otras {
            caminos,
            sala,
            puestas,
            pedidas: vec![],
            negadas: vec![],
            redes: Redes::default(),
            pregunte: None,
        }
    }
    pub fn hay(&self) -> bool {
        !self.pedidas.is_empty()
    }

    /// Deja las rutas como deben estar. `nuevas`: la lista completa, si es otra. Puede tardar lo que tarda en contestar una PC que no
    /// está; `sigue` dice si todavía vale la pena esperar. Devuelve por qué se quedó alguna fuera.
    pub fn repasar(
        &mut self,
        nuevas: Option<Vec<Ipv4Addr>>,
        ahora: Instant,
        sigue: &dyn Fn() -> bool,
    ) -> Vec<String> {
        if let Some(mut v) = nuevas {
            v.sort();
            v.dedup();
            v.truncate(MAX_OTRAS);
            self.pedidas = v;
            let pedidas = &self.pedidas;
            self.negadas.retain(|ip| pedidas.contains(ip));
        }
        let redes = match self.caminos.redes() {
            Ok(r) => r.ordenadas(),
            Err(e) => {
                // A ciegas no se deja nada puesto.
                self.quitar_todas();
                return vec![format!("no se pudo ver la red de esta PC: {e}")];
            }
        };
        let otra_red = redes != self.redes;
        self.redes = redes;
        if otra_red {
            self.negadas.clear();
        }
        let toca = otra_red
            || self
                .pregunte
                .is_none_or(|t| ahora.duration_since(t) >= REPREGUNTA);
        if toca {
            self.pregunte = Some(ahora);
        }

        let (mut fuera, mut dudas) = (vec![], vec![]);
        for ip in self.pedidas.iter().filter(|ip| !self.negadas.contains(ip)) {
            let puesta = self.puestas.tiene(*ip);
            match self.redes.juzgar(*ip, self.sala) {
                Err(por) => fuera.push((*ip, por)),
                // Con la ruta puesta, preguntar por el camino de siempre ya no es posible.
                Ok(en) if puesta && (!toca || en.is_empty()) => {}
                Ok(en) if en.is_empty() => {
                    dudas.push((*ip, vec![self.caminos.pregunta(*ip, None)]))
                }
                Ok(en) => {
                    let en = en.iter().map(|t| self.caminos.pregunta(*ip, Some(*t)));
                    dudas.push((*ip, en.collect()));
                }
            }
        }
        let ya_no = |ip: &Ipv4Addr| !self.pedidas.contains(ip) || fuera.iter().any(|f| f.0 == *ip);
        let mut sobran = vec![];
        self.puestas.cambiar(|v| {
            sobran = v.extract_if(.., |ip| ya_no(ip)).collect();
        });
        sobran.into_iter().for_each(|ip| self.caminos.quitar(ip));

        let mut notas = vec![];
        for (ip, contesta) in responder(dudas, sigue) {
            let puesta = self.puestas.tiene(ip);
            if contesta {
                fuera.push((ip, "ahí ya contesta alguien"));
                if puesta {
                    self.puestas.cambiar(|v| v.retain(|x| *x != ip));
                    self.caminos.quitar(ip);
                }
            } else if !puesta {
                match self.caminos.poner(ip) {
                    Ok(()) => self.puestas.cambiar(|v| v.push(ip)),
                    Err(e) => {
                        self.negadas.push(ip);
                        notas.push(format!("no se pudo poner una ruta: {e}"));
                    }
                }
            }
        }
        for (ip, por) in fuera {
            self.negadas.push(ip);
            notas.push(format!("una dirección de otra PC se queda fuera: {por}"));
        }
        notas
    }

    fn quitar_todas(&mut self) {
        let mut v = vec![];
        self.puestas.cambiar(|p| v = std::mem::take(p));
        v.into_iter().for_each(|ip| self.caminos.quitar(ip));
    }
}
impl<C> Drop for Otras<C> {
    /// Las rutas se van con la tarjeta; aquí solo se deja de aceptar lo que venga de ellas.
    fn drop(&mut self) {
        self.puestas.cambiar(Vec::clear);
    }
}

/// Todas a la vez, cada una en su hilo: esperar de una en una a quien no está tardaría minutos. De las que no alcanzaron a saberse no se
/// dice nada.
fn responder(
    dudas: Vec<(Ipv4Addr, Vec<Pregunta>)>,
    sigue: &dyn Fn() -> bool,
) -> Vec<(Ipv4Addr, bool)> {
    let (da, toma) = mpsc::channel();
    let mut v = vec![];
    for (i, (ip, preguntas)) in dudas.into_iter().enumerate() {
        v.push((ip, false));
        for pregunta in preguntas {
            let da = da.clone();
            let hilo = thread::Builder::new()
                .name("contesta".into())
                .stack_size(256 * 1024)
                .spawn(move || _ = da.send((i, pregunta())));
            // Sin poder preguntar, se supone que sí hay alguien.
            v[i].1 |= hilo.is_err();
        }
    }
    drop(da);
    loop {
        match toma.recv_timeout(Duration::from_millis(100)) {
            Ok((i, contesta)) => v[i].1 |= contesta,
            Err(mpsc::RecvTimeoutError::Disconnected) => return v,
            Err(mpsc::RecvTimeoutError::Timeout) if sigue() => {}
            Err(mpsc::RecvTimeoutError::Timeout) => return vec![],
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Mutex;

    const SALA: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
    const S: Duration = Duration::from_secs(1);

    fn ip(s: &str) -> Ipv4Addr {
        s.parse().unwrap()
    }
    fn tramo(t: u64, s: &str) -> Tramo {
        let (red, p) = s.split_once('/').unwrap();
        (t, ip(red), p.parse().unwrap())
    }
    /// La casa (1), Radmin (2) y una VPN del trabajo (3), con las rutas que pone Windows.
    fn casa() -> Redes {
        let t = |v: &[(u64, &str)]| v.iter().map(|(t, s)| tramo(*t, s)).collect();
        Redes {
            mias: t(&[
                (1, "192.168.1.40/24"),
                (2, "26.1.2.3/8"),
                (3, "10.8.0.6/32"),
            ]),
            rutas: t(&[
                (1, "0.0.0.0/0"),
                (1, "192.168.1.0/24"),
                (1, "192.168.1.40/32"),
                (1, "192.168.1.255/32"),
                (2, "26.0.0.0/8"),
                (3, "10.9.0.0/16"),
                (3, "0.0.0.0/1"),
                (3, "128.0.0.0/1"),
            ]),
            delicadas: vec![ip("192.168.1.1"), ip("10.0.0.53")],
        }
    }

    #[test]
    fn lo_que_se_rechaza_sin_preguntar() {
        for mala in [
            "8.8.8.8",
            "127.0.0.1",
            "169.254.1.1",
            "172.32.0.1",
            "100.63.0.1",
            "27.0.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "192.168.213.9",
            "192.168.213.2",
            "192.168.1.40",
            "26.1.2.3",
            "192.168.1.0",
            "192.168.1.255",
            "26.0.0.0",
            "26.255.255.255",
            "192.168.1.1",
            "10.0.0.53",
            "10.9.3.4",
            "10.8.0.6",
        ] {
            assert!(casa().juzgar(ip(mala), SALA).is_err(), "{mala}");
        }
        for (buena, en) in [
            ("26.10.20.30", vec![2]),
            ("192.168.1.77", vec![1]),
            ("172.20.16.1", vec![]),
            ("192.168.0.77", vec![]),
            ("10.8.0.9", vec![]),
            ("100.64.0.1", vec![]),
            ("25.1.1.1", vec![]),
        ] {
            assert_eq!(casa().juzgar(ip(buena), SALA), Ok(en), "{buena}");
        }
    }

    /// Una PC de mentira. `contestan`: por la tarjeta de su red o por el camino de siempre.
    #[derive(Default)]
    struct Pc {
        redes: Redes,
        contestan: Vec<Ipv4Addr>,
        rutas: Vec<Ipv4Addr>,
        preguntadas: usize,
        ciega: bool,
    }
    impl Caminos for Arc<Mutex<Pc>> {
        fn redes(&self) -> io::Result<Redes> {
            let pc = self.lock().unwrap();
            match pc.ciega {
                true => Err(io::ErrorKind::Other.into()),
                false => Ok(pc.redes.clone()),
            }
        }
        fn pregunta(&self, ip: Ipv4Addr, _: Option<u64>) -> Pregunta {
            let mut pc = self.lock().unwrap();
            pc.preguntadas += 1;
            let si = pc.contestan.contains(&ip);
            Box::new(move || si)
        }
        fn poner(&mut self, ip: Ipv4Addr) -> io::Result<()> {
            self.lock().unwrap().rutas.push(ip);
            Ok(())
        }
        fn quitar(&mut self, ip: Ipv4Addr) {
            self.lock().unwrap().rutas.retain(|x| *x != ip);
        }
    }

    #[test]
    fn pone_quita_y_no_estorba() {
        let pc = Arc::new(Mutex::new(Pc {
            redes: casa(),
            contestan: vec![ip("192.168.1.77")],
            ..Pc::default()
        }));
        let puestas = Puestas::default();
        let mut o = Otras::nuevas(pc.clone(), SALA, puestas.clone());
        let t = Instant::now();
        let siempre = || true;
        let rutas = || pc.lock().unwrap().rutas.clone();
        let (radmin, impresora, libre, wsl) = (
            ip("26.10.20.30"),
            ip("192.168.1.77"),
            ip("192.168.1.78"),
            ip("172.20.16.1"),
        );
        let v = vec![radmin, impresora, libre, wsl, ip("8.8.8.8"), radmin];
        let notas = o.repasar(Some(v.clone()), t, &siempre);
        assert_eq!(rutas(), [radmin, wsl, libre]);
        assert_eq!(notas.len(), 2, "{notas:?}");
        assert!(
            puestas.tiene(radmin) && !puestas.tiene(impresora) && !puestas.tiene(ip("8.8.8.8"))
        );

        // Sin cambios no pregunta ni repite las notas.
        let antes = pc.lock().unwrap().preguntadas;
        assert!(o.repasar(None, t + S, &siempre).is_empty());
        assert!(o.repasar(Some(v), t + S, &siempre).is_empty());
        assert_eq!(pc.lock().unwrap().preguntadas, antes);

        // Se conecta un aparato de la casa con esa dirección: se le devuelve.
        pc.lock().unwrap().contestan.push(libre);
        assert_eq!(o.repasar(None, t + S * 61, &siempre).len(), 1);
        assert!(!rutas().contains(&libre) && !puestas.tiene(libre));

        // Se enciende una VPN que ya sabe llegar.
        let suya = tramo(4, "172.20.0.0/16");
        pc.lock().unwrap().redes.rutas.push(suya);
        o.repasar(None, t + S * 62, &siempre);
        assert_eq!(rutas(), [radmin]);
        // Y al apagarse, vuelve. En otra red, la que era de la impresora está libre.
        let mut p = pc.lock().unwrap();
        p.redes.rutas.pop();
        p.contestan.clear();
        drop(p);
        o.repasar(None, t + S * 63, &siempre);
        assert_eq!(rutas().len(), 4);

        o.repasar(Some(vec![wsl]), t + S * 64, &siempre);
        assert_eq!(rutas(), [wsl]);
        pc.lock().unwrap().ciega = true;
        assert_eq!(o.repasar(None, t + S * 65, &siempre).len(), 1);
        assert!(rutas().is_empty() && !puestas.tiene(wsl));
    }

    #[test]
    fn al_cerrar_no_espera_a_quien_no_contesta() {
        let lenta: Pregunta = Box::new(|| {
            thread::sleep(Duration::from_secs(5));
            false
        });
        let t = Instant::now();
        assert!(responder(vec![(SALA, vec![lenta])], &|| false).is_empty());
        assert!(t.elapsed() < Duration::from_secs(2));
    }
}
