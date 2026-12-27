//! Por dónde llega esta PC a cada dirección, y las rutas que Burbuja pone para las de los demás. Se van con la tarjeta. Preguntar si
//! alguien contesta tarda, así que todo corre en su propio hilo.
use super::{
    cortafuegos::correr,
    puro::{Pedido, TARJETA, dns_de, rutas_de},
    red::{Nucleo, direcciones, numero_de},
};
use crate::otras::{Caminos, Otras, Pregunta, Puestas, REPASO, Redes, es_de_vpn};
use std::{
    io,
    net::Ipv4Addr,
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread,
    time::Instant,
};

struct DeLaPc {
    nucleo: Nucleo,
    tarjeta: u32,
    yo: Ipv4Addr,
}
impl Caminos for DeLaPc {
    fn redes(&self) -> io::Result<Redes> {
        let (mut rutas, mut delicadas) = (vec![], vec![]);
        for r in rutas_de(&std::fs::read_to_string("/proc/net/route")?) {
            if !r.salto.is_unspecified() {
                delicadas.push(r.salto);
            }
            if r.tarjeta != TARJETA {
                rutas.push((u64::from(numero_de(&r.tarjeta)), r.red, r.prefijo));
            }
        }
        for archivo in ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"] {
            delicadas.extend(dns_de(
                &std::fs::read_to_string(archivo).unwrap_or_default(),
            ));
        }
        let mut mias = direcciones(true)?;
        mias.retain(|d| d.0 != u64::from(self.tarjeta));
        Ok(Redes {
            mias,
            rutas,
            delicadas,
        })
    }
    /// En una red de esta PC se supone que sí hay alguien, salvo en las VPN para jugar.
    fn pregunta(&self, ip: Ipv4Addr, en: Option<u64>) -> Pregunta {
        if en.is_some() && !es_de_vpn(ip) {
            return Box::new(|| true);
        }
        let ip = ip.to_string();
        Box::new(move || {
            let r = correr("ping", &["-n", "-q", "-c", "1", "-W", "1", &ip]);
            // Sin poder preguntar, se supone que sí.
            r.map_or(true, |(contesto, _)| contesto)
        })
    }
    fn poner(&mut self, para: Ipv4Addr) -> io::Result<()> {
        self.nucleo.pedir(&Pedido::Ruta { para, yo: self.yo })
    }
    fn quitar(&mut self, para: Ipv4Addr) {
        let _ = self.nucleo.pedir(&Pedido::QuitarRuta { para });
    }
}

/// El hilo que las cuida. Al soltarlo termina solo, sin que nadie lo espere.
pub struct Cuidador {
    pedir: Sender<Vec<Ipv4Addr>>,
    pub puestas: Puestas,
    notas: Arc<Mutex<Vec<String>>>,
}
impl Cuidador {
    pub fn nuevo(tarjeta: u32, yo: Ipv4Addr) -> io::Result<Self> {
        let (pedir, piden) = channel();
        let (puestas, notas) = (Puestas::default(), Arc::<Mutex<Vec<String>>>::default());
        let caminos = DeLaPc {
            nucleo: Nucleo::abrir(tarjeta)?,
            tarjeta,
            yo,
        };
        let otras = Otras::nuevas(caminos, yo, puestas.clone());
        let suyas = notas.clone();
        thread::Builder::new()
            .name("otras".into())
            .spawn(move || cuidar(otras, piden, suyas))?;
        Ok(Cuidador {
            pedir,
            puestas,
            notas,
        })
    }
    pub fn pedir(&self, otras: Vec<Ipv4Addr>) {
        let _ = self.pedir.send(otras);
    }
    /// Lo que se quedó fuera desde la última vez.
    pub fn notas(&self) -> Vec<String> {
        std::mem::take(&mut self.notas.lock().unwrap_or_else(PoisonError::into_inner))
    }
}
fn cuidar(
    mut otras: Otras<DeLaPc>,
    piden: Receiver<Vec<Ipv4Addr>>,
    notas: Arc<Mutex<Vec<String>>>,
) {
    loop {
        let nuevas = match piden.recv_timeout(REPASO) {
            Ok(v) => Some(piden.try_iter().last().unwrap_or(v)),
            Err(RecvTimeoutError::Timeout) if !otras.hay() => continue,
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let v = otras.repasar(nuevas, Instant::now(), &|| true);
        let mut notas = notas.lock().unwrap_or_else(PoisonError::into_inner);
        notas.extend(v);
        notas.truncate(100);
    }
}
