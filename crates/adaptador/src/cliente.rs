//! El lado de la app: sin permisos y sin `unsafe`. Habla con el ayudante por cualquier flujo de bytes, así que sirve
//! igual para la tubería de Windows que para un socket Unix.
use crate::{
    Aviso, Avisos, Config, Fallo, Futuro, Tarjeta, comprobar_grupos,
    mensaje::{Cortador, LOTE, Noticia, Orden, poner_paquete},
    otras::comprobar_otras,
};
use bytes::Bytes;
use std::{net::Ipv4Addr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::{Mutex, mpsc, watch},
    time::{sleep, timeout},
};

/// La primera vez Windows instala el controlador, y en discos lentos eso tarda.
const PREPARAR: Duration = Duration::from_secs(90);
/// Lo que se espera a que el ayudante limpie.
const DESPEDIDA: Duration = Duration::from_secs(10);
/// Colas cortas: en un juego un paquete viejo ya no sirve.
const COLA: usize = 512;

enum Envio {
    Paquete(Bytes),
    Grupos(Vec<Ipv4Addr>),
    Otras(Vec<Ipv4Addr>),
    Cerrar,
}

struct PorTuberia {
    ip: Ipv4Addr,
    salen: Mutex<mpsc::Receiver<Bytes>>,
    envios: mpsc::Sender<Envio>,
    /// Desde que vale `true`, que el ayudante cuelgue es lo esperado. Al soltar la tarjeta también se cierra el canal, y
    /// eso cuenta igual.
    cerrando: watch::Sender<bool>,
    /// Vale `true` cuando ya no hay ayudante al otro lado.
    fin: watch::Receiver<bool>,
}

fn cortada() -> Fallo {
    Fallo::Sistema("el ayudante se cerró".into())
}

/// Le da la configuración al ayudante, espera a que la tarjeta esté lista y deja corriendo las dos tareas que mueven
/// paquetes. Si devuelve un fallo, el flujo queda cerrado y el ayudante limpia solo.
pub async fn preparar<L, E>(
    mut leer: L,
    mut escribir: E,
    config: Config,
    avisos: Avisos,
) -> Result<Arc<dyn Tarjeta>, Fallo>
where
    L: AsyncRead + Unpin + Send + 'static,
    E: AsyncWrite + Unpin + Send + 'static,
{
    let mut saludo = vec![];
    Orden::Configurar {
        ip: config.ip,
        mtu: config.mtu,
    }
    .poner_en(&mut saludo);
    Orden::Grupos(config.grupos).poner_en(&mut saludo);
    escribir.write_all(&saludo).await.map_err(|_| cortada())?;

    let mut cortador = Cortador::default();
    timeout(PREPARAR, hasta_lista(&mut leer, &mut cortador))
        .await
        .map_err(|_| Fallo::Sistema("la tarjeta tardó demasiado en estar lista".into()))??;

    let (a_salen, salen) = mpsc::channel(COLA);
    let (envios, por_enviar) = mpsc::channel(COLA);
    let (cerrando, ya_cierra) = watch::channel(false);
    let (se_acabo, fin) = watch::channel(false);
    tokio::spawn(mandar(escribir, por_enviar, fin.clone()));
    tokio::spawn(async move {
        let murio = tokio::select! {
            f = recibir(leer, cortador, a_salen) => f,
            _ = despedida(ya_cierra.clone()) => cortada(),
        };
        let esperado = *ya_cierra.borrow() || ya_cierra.has_changed().is_err();
        if !esperado {
            tracing::warn!("la tarjeta de red se murió: {murio}");
            let _ = avisos.send(Aviso::Murio(murio));
        }
        let _ = se_acabo.send(true);
    });
    Ok(Arc::new(PorTuberia {
        ip: config.ip,
        salen: Mutex::new(salen),
        envios,
        cerrando,
        fin,
    }))
}

async fn hasta_lista(
    leer: &mut (impl AsyncRead + Unpin),
    cortador: &mut Cortador,
) -> Result<(), Fallo> {
    loop {
        while let Some((tipo, cuerpo)) = cortador.trama()? {
            match Noticia::leer(tipo, cuerpo)? {
                Noticia::Lista => return Ok(()),
                Noticia::Fallo(f) => return Err(f),
                Noticia::Nota(s) => tracing::warn!("ayudante: {s}"),
                Noticia::Paquete(_) | Noticia::Cerrada => return Err(cortada()),
            }
        }
        match leer.read(cortador.hueco()).await {
            Ok(n) if n > 0 => cortador.llegaron(n),
            _ => return Err(cortada()),
        }
    }
}

/// Lee hasta que el ayudante cuelga, y dice por qué fue.
async fn recibir(
    mut leer: impl AsyncRead + Unpin,
    mut cortador: Cortador,
    salen: mpsc::Sender<Bytes>,
) -> Fallo {
    let mut motivo = cortada();
    loop {
        loop {
            let noticia = match cortador.trama() {
                Ok(None) => break,
                Ok(Some((tipo, cuerpo))) => Noticia::leer(tipo, cuerpo),
                Err(b) => Err(b),
            };
            match noticia {
                Ok(Noticia::Paquete(p)) => _ = salen.try_send(Bytes::copy_from_slice(p)),
                Ok(Noticia::Nota(s)) => tracing::warn!("ayudante: {s}"),
                Ok(Noticia::Fallo(f)) => motivo = f,
                Ok(Noticia::Cerrada | Noticia::Lista) => {}
                Err(b) => return b.into(),
            }
        }
        match leer.read(cortador.hueco()).await {
            Ok(n) if n > 0 => cortador.llegaron(n),
            _ => return motivo,
        }
    }
}

/// Termina cuando ya se le dio al ayudante todo el tiempo que hay para limpiar.
async fn despedida(mut ya_cierra: watch::Receiver<bool>) {
    let _ = ya_cierra.wait_for(|si| *si).await; // un error es que soltaron la tarjeta: lo mismo
    sleep(DESPEDIDA).await;
}

async fn mandar(
    mut escribir: impl AsyncWrite + Unpin,
    mut envios: mpsc::Receiver<Envio>,
    mut fin: watch::Receiver<bool>,
) {
    let (mut juntos, mut lote) = (Vec::with_capacity(32), Vec::with_capacity(LOTE));
    let mut abierta = true;
    while abierta {
        // Toma de una vez todo lo que haya, sin esperar a que se junte más.
        abierta = envios.recv_many(&mut juntos, 32).await > 0;
        for e in juntos.drain(..) {
            match e {
                Envio::Paquete(p) => _ = poner_paquete(&mut lote, &p),
                Envio::Grupos(g) => Orden::Grupos(g).poner_en(&mut lote),
                Envio::Otras(v) => Orden::Otras(v).poner_en(&mut lote),
                Envio::Cerrar => abierta = false,
            }
        }
        if !abierta {
            Orden::Cerrar.poner_en(&mut lote);
        }
        tokio::select! {
            r = escribir.write_all(&lote) => if r.is_err() { return },
            _ = fin.wait_for(|si| *si) => return,
        }
        lote.clear();
    }
    // Se conserva este extremo hasta que el ayudante cuelgue: cerrarlo antes tiraría lo que aún no ha leído.
    let _ = fin.wait_for(|si| *si).await;
}

impl PorTuberia {
    fn pedir(&self, que: Envio) -> Result<(), Fallo> {
        self.envios
            .try_send(que)
            .map_err(|_| Fallo::Sistema("la tarjeta no está atendiendo".into()))
    }
}
impl Tarjeta for PorTuberia {
    fn ip(&self) -> Ipv4Addr {
        self.ip
    }
    fn siguiente(&self) -> Futuro<'_, Option<Bytes>> {
        Box::pin(async { self.salen.lock().await.recv().await })
    }
    fn escribir(&self, paquete: Bytes) -> bool {
        self.envios.try_send(Envio::Paquete(paquete)).is_ok()
    }
    fn poner_grupos(&self, grupos: Vec<Ipv4Addr>) -> Result<(), Fallo> {
        comprobar_grupos(&grupos)?;
        self.pedir(Envio::Grupos(grupos))
    }
    fn poner_otras(&self, otras: Vec<Ipv4Addr>) -> Result<(), Fallo> {
        comprobar_otras(&otras)?;
        self.pedir(Envio::Otras(otras))
    }
    fn cerrar(&self) -> Futuro<'_, ()> {
        Box::pin(async {
            self.cerrando.send_replace(true);
            let mut fin = self.fin.clone();
            let _ = timeout(DESPEDIDA + Duration::from_secs(1), async {
                let _ = self.envios.send(Envio::Cerrar).await;
                let _ = fin.wait_for(|si| *si).await;
            })
            .await;
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::nuevo_udp;
    use tokio::io::{DuplexStream, duplex, split};

    fn config() -> Config {
        Config {
            ip: Ipv4Addr::new(192, 168, 213, 2),
            mtu: 1400,
            grupos: vec![Ipv4Addr::new(224, 0, 2, 60)],
        }
    }
    fn paquete(n: u32) -> Vec<u8> {
        nuevo_udp(
            "192.168.213.2:1".parse().unwrap(),
            "192.168.213.3:2".parse().unwrap(),
            &n.to_be_bytes(),
        )
    }
    async fn decir(a: &mut DuplexStream, n: Noticia<'_>) {
        let mut b = vec![];
        n.poner_en(&mut b);
        a.write_all(&b).await.unwrap();
    }
    type Abriendo = tokio::task::JoinHandle<Result<Arc<dyn Tarjeta>, Fallo>>;
    fn lanzar() -> (Abriendo, DuplexStream, mpsc::UnboundedReceiver<Aviso>) {
        let (app, ayudante) = duplex(LOTE);
        let (avisos, oye) = mpsc::unbounded_channel();
        let (l, e) = split(app);
        (
            tokio::spawn(preparar(l, e, config(), avisos)),
            ayudante,
            oye,
        )
    }
    async fn abierta() -> (
        Arc<dyn Tarjeta>,
        DuplexStream,
        mpsc::UnboundedReceiver<Aviso>,
    ) {
        let (t, mut a, oye) = lanzar();
        let mut b = [0; 3 + 6 + 3 + 4];
        a.read_exact(&mut b).await.unwrap();
        assert_eq!(
            Orden::leer(b[0], &b[3..9]).unwrap(),
            Orden::Configurar {
                ip: config().ip,
                mtu: 1400
            }
        );
        assert_eq!(
            Orden::leer(b[9], &b[12..]).unwrap(),
            Orden::Grupos(config().grupos)
        );
        decir(&mut a, Noticia::Nota("aviso".into())).await;
        decir(&mut a, Noticia::Lista).await;
        (t.await.unwrap().unwrap(), a, oye)
    }

    #[tokio::test]
    async fn cuenta_por_que_no_se_pudo() {
        for f in [
            Fallo::YaHayOtra,
            Fallo::RedOcupada,
            Fallo::Sistema("sin sitio".into()),
        ] {
            let (t, mut a, _oye) = lanzar();
            decir(&mut a, Noticia::Fallo(f.clone())).await;
            assert_eq!(t.await.unwrap().err(), Some(f));
        }
        let (t, a, _oye) = lanzar();
        drop(a);
        assert_eq!(t.await.unwrap().err(), Some(cortada()));
        let (t, mut a, _oye) = lanzar();
        a.write_all(&[200, 0, 0]).await.unwrap();
        assert!(matches!(t.await.unwrap().err(), Some(Fallo::Sistema(_))));
    }

    #[tokio::test(start_paused = true)]
    async fn si_el_ayudante_no_contesta_se_rinde() {
        let (t, _a, _oye) = lanzar();
        assert!(matches!(t.await.unwrap().err(), Some(Fallo::Sistema(_))));
    }

    #[tokio::test]
    async fn avisa_si_se_muere_y_entrega_lo_que_ya_llego() {
        let (t, mut a, mut oye) = abierta().await;
        decir(&mut a, Noticia::Paquete(&paquete(1))).await;
        decir(
            &mut a,
            Noticia::Fallo(Fallo::Sistema("se quitó la tarjeta".into())),
        )
        .await;
        drop(a);
        assert_eq!(
            oye.recv().await,
            Some(Aviso::Murio(Fallo::Sistema("se quitó la tarjeta".into())))
        );
        assert_eq!(t.siguiente().await.unwrap(), paquete(1));
        assert_eq!(t.siguiente().await, None);
        timeout(Duration::from_secs(1), t.cerrar())
            .await
            .expect("cerrar una muerta no espera");
    }

    #[tokio::test]
    async fn basura_del_ayudante_corta() {
        let (t, mut a, mut oye) = abierta().await;
        a.write_all(&[1, 0xff, 0xff]).await.unwrap();
        assert!(matches!(oye.recv().await, Some(Aviso::Murio(_))));
        assert_eq!(t.siguiente().await, None);
    }

    #[tokio::test]
    async fn escribir_nunca_espera() {
        let (t, _a, _oye) = abierta().await; // nadie lee del otro lado
        let entraron = (0..20_000)
            .filter(|n| t.escribir(paquete(*n).into()))
            .count();
        assert!((COLA..20_000).contains(&entraron), "{entraron}");
    }

    #[tokio::test]
    async fn cierra_en_orden_y_tambien_al_soltarla() {
        for soltar in [false, true] {
            let (t, mut a, mut oye) = abierta().await;
            assert!(t.escribir(paquete(9).into()));
            let otro = tokio::spawn(async move {
                let mut todo = vec![];
                let largo = 3 + paquete(9).len() + 3;
                while todo.len() < largo {
                    assert!(a.read_buf(&mut todo).await.unwrap() > 0);
                }
                assert_eq!(
                    todo[largo - 3..],
                    [4, 0, 0],
                    "lo último es la orden de cerrar"
                );
                decir(&mut a, Noticia::Cerrada).await;
            });
            if soltar {
                drop(t);
            } else {
                t.cerrar().await;
                assert_eq!(t.siguiente().await, None);
            }
            otro.await.unwrap();
            assert_eq!(oye.recv().await, None, "cerrar a propósito no es morirse");
        }
    }
}
