//! Una tarjeta en memoria, para probar el motor sin permisos ni red.
use crate::{Fallo, Futuro, MAX_PAQUETE, Tarjeta, comprobar_grupos, otras::comprobar_otras};
use bytes::Bytes;
use comun::paquete::Vista;
use std::{
    net::Ipv4Addr,
    sync::{Arc, Mutex as Candado, PoisonError},
};
use tokio::sync::{Mutex, mpsc};

const COLA: usize = 1024;

type Lista = Arc<Candado<Vec<Ipv4Addr>>>;
fn ver(l: &Lista) -> Vec<Ipv4Addr> {
    l.lock().unwrap_or_else(PoisonError::into_inner).clone()
}
fn cambiar(l: &Lista, v: Vec<Ipv4Addr>) {
    *l.lock().unwrap_or_else(PoisonError::into_inner) = v;
}
type Boca = Arc<Candado<Option<mpsc::Sender<Bytes>>>>;
fn mandar(b: &Boca, p: Bytes) -> bool {
    let bien = p.len() <= MAX_PAQUETE && Vista::leer(&p).is_some();
    bien && b
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .is_some_and(|b| b.try_send(p).is_ok())
}
fn callar(b: &Boca) {
    *b.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

struct DeMentira {
    ip: Ipv4Addr,
    de_programas: Mutex<mpsc::Receiver<Bytes>>,
    a_programas: Boca,
    /// Para que, al cerrar, `siguiente` termine.
    boca_de_programas: Boca,
    grupos: Lista,
    otras: Lista,
}
/// El otro lado de la tarjeta de mentira: los programas de esta PC.
pub struct Programas {
    a_tarjeta: Boca,
    boca_de_tarjeta: Boca,
    de_tarjeta: Mutex<mpsc::Receiver<Bytes>>,
    grupos: Lista,
    otras: Lista,
}

/// Crea la tarjeta y su otro extremo. Se comporta como la de verdad: rechaza lo mal formado y tira lo que no cabe.
pub fn de_mentira(ip: Ipv4Addr) -> (Arc<dyn Tarjeta>, Programas) {
    let ((a1, b1), (a2, b2)) = (mpsc::channel(COLA), mpsc::channel(COLA));
    let boca = |b| Arc::new(Candado::new(Some(b)));
    let (sale, entra) = (boca(a1), boca(a2));
    let (grupos, otras) = (Lista::default(), Lista::default());
    let t = DeMentira {
        ip,
        de_programas: Mutex::new(b1),
        a_programas: entra.clone(),
        boca_de_programas: sale.clone(),
        grupos: grupos.clone(),
        otras: otras.clone(),
    };
    (
        Arc::new(t),
        Programas {
            a_tarjeta: sale,
            boca_de_tarjeta: entra,
            de_tarjeta: Mutex::new(b2),
            grupos,
            otras,
        },
    )
}

impl Programas {
    /// Un programa manda un paquete: saldrá por [`Tarjeta::siguiente`].
    pub fn mandar(&self, paquete: impl Into<Bytes>) -> bool {
        mandar(&self.a_tarjeta, paquete.into())
    }
    /// Lo siguiente que la burbuja le entregó a esta PC. `None` cuando la tarjeta se cerró.
    pub async fn recibir(&self) -> Option<Bytes> {
        self.de_tarjeta.lock().await.recv().await
    }
    /// Los últimos grupos que pidió el motor.
    pub fn grupos(&self) -> Vec<Ipv4Addr> {
        ver(&self.grupos)
    }
    /// Las direcciones de otras tarjetas que pidió el motor. La de verdad solo recibe lo que va a estas, a la burbuja o a todos.
    pub fn otras(&self) -> Vec<Ipv4Addr> {
        ver(&self.otras)
    }
    /// Como si el ayudante se hubiera muerto.
    pub fn matar(&self) {
        callar(&self.a_tarjeta);
        callar(&self.boca_de_tarjeta);
    }
}

impl Tarjeta for DeMentira {
    fn ip(&self) -> Ipv4Addr {
        self.ip
    }
    fn siguiente(&self) -> Futuro<'_, Option<Bytes>> {
        Box::pin(async { self.de_programas.lock().await.recv().await })
    }
    fn escribir(&self, paquete: Bytes) -> bool {
        mandar(&self.a_programas, paquete)
    }
    fn poner_grupos(&self, grupos: Vec<Ipv4Addr>) -> Result<(), Fallo> {
        comprobar_grupos(&grupos)?;
        cambiar(&self.grupos, grupos);
        Ok(())
    }
    fn poner_otras(&self, otras: Vec<Ipv4Addr>) -> Result<(), Fallo> {
        comprobar_otras(&otras)?;
        cambiar(&self.otras, otras);
        Ok(())
    }
    fn cerrar(&self) -> Futuro<'_, ()> {
        Box::pin(async {
            callar(&self.boca_de_programas);
            callar(&self.a_programas);
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::nuevo_udp;

    #[tokio::test]
    async fn va_vuelve_y_se_muere() {
        let ip = Ipv4Addr::new(192, 168, 213, 2);
        let (t, programas) = de_mentira(ip);
        let p = |n: u8| {
            Bytes::from(nuevo_udp(
                "192.168.213.2:1".parse().unwrap(),
                "192.168.213.3:2".parse().unwrap(),
                &[n],
            ))
        };
        assert!(programas.mandar(p(1)) && t.escribir(p(2)));
        assert_eq!(
            (t.siguiente().await, programas.recibir().await),
            (Some(p(1)), Some(p(2)))
        );
        assert!(!t.escribir(Bytes::from_static(b"basura")) && !programas.mandar(vec![0; 2000]));
        assert!(
            t.poner_grupos(vec![ip]).is_err()
                && t.poner_grupos(vec![Ipv4Addr::new(224, 0, 2, 60)]).is_ok()
        );
        assert_eq!(programas.grupos(), [Ipv4Addr::new(224, 0, 2, 60)]);

        let lleno = (0..COLA + 5).filter(|_| t.escribir(p(3))).count();
        assert_eq!(lleno, COLA, "lo que no cabe se pierde, sin esperar");

        programas.mandar(p(4));
        programas.matar();
        assert_eq!(t.siguiente().await, Some(p(4)));
        assert_eq!(t.siguiente().await, None);
        assert!(!t.escribir(p(5)));

        let (t, programas) = de_mentira(ip);
        t.cerrar().await;
        assert_eq!(
            (t.siguiente().await, programas.recibir().await),
            (None, None)
        );
    }
}
