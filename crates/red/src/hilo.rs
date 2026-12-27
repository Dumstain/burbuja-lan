//! Conversación confiable, en orden y con mensajes enteros, con una persona ya identificada.
use crate::{
    cierre::{Cierre, Error, ErrorHilo, Motivo},
    llave::id_de,
    registro::Ficha,
};
use bytes::{Bytes, BytesMut};
use comun::Id;
use iroh::endpoint::{Connection, ConnectionError, ReadError, RecvStream, SendStream};
use serde::{Serialize, de::DeserializeOwned};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{Mutex, mpsc},
    time::timeout,
};

/// Lo primero que escribe cada lado: comprueba que del otro hay un Burbuja y que nos dejó pasar.
const SALUDO: [u8; 4] = *b"BRB1";
const PARA_SALUDAR: Duration = Duration::from_secs(10);
const PARA_DESPEDIRSE: Duration = Duration::from_secs(2);
/// Mensajes que esperan a salir antes de que `mandar` haga esperar.
const COLA: usize = 32;
const BOCADO: usize = 64 * 1024;
/// Mensajes ilegibles seguidos que se le aguantan a un desconocido.
const PACIENCIA_BASURA: u32 = 8;

enum Orden {
    Mensaje(Bytes),
    Fin,
}

struct Lector {
    flujo: RecvStream,
    pendiente: BytesMut,
    basura: u32,
}

/// Una conversación. Se puede compartir con `Arc`: mandar y recibir funcionan a la vez desde tareas distintas, y
/// cancelar cualquiera de las dos esperas no pierde ni parte mensajes.
///
/// Al soltarla se corta en el acto; [`Hilo::cerrar`] espera a que salga lo pendiente.
pub struct Hilo {
    conn: Connection,
    ficha: Arc<Ficha>,
    id: Id,
    llame_yo: bool,
    lector: Mutex<Lector>,
    salida: mpsc::Sender<Orden>,
}

impl Hilo {
    /// El saludo de ida y vuelta. Si el otro lado nos rechazó después de identificarnos, aquí es donde se sabe.
    pub(crate) async fn abrir(
        conn: Connection,
        ficha: Arc<Ficha>,
        llame_yo: bool,
    ) -> Result<Hilo, Error> {
        let saludos = async {
            let (mut va, mut viene) = if llame_yo {
                conn.open_bi().await?
            } else {
                conn.accept_bi().await?
            };
            va.write_all(&SALUDO).await.map_err(|_| roto(&conn))?;
            let mut leido = [0u8; 4];
            match viene.read_exact(&mut leido).await {
                Ok(()) => Ok((va, viene, leido == SALUDO)),
                Err(_) => Err(roto(&conn)),
            }
        };
        let (va, viene) = match timeout(PARA_SALUDAR, saludos).await {
            Ok(Ok((va, viene, true))) => (va, viene),
            Ok(Ok(_)) => {
                ficha.cortar(&conn, Motivo::NoSeEntiende);
                return Err(Error::NoSeEntiende);
            }
            Ok(Err(e)) => return Err(Error::al_cortarse(Cierre::de(&e, ficha.motivo()))),
            Err(_) => {
                ficha.cortar(&conn, Motivo::Callado);
                return Err(Error::NoContesta);
            }
        };
        let (salida, cola) = mpsc::channel(COLA);
        tokio::spawn(escribir(va, cola));
        let id = id_de(conn.remote_id());
        let lector = Mutex::new(Lector {
            flujo: viene,
            pendiente: BytesMut::new(),
            basura: 0,
        });
        Ok(Hilo {
            conn,
            ficha,
            id,
            llame_yo,
            lector,
            salida,
        })
    }

    /// La otra persona, comprobada por criptografía.
    pub fn id(&self) -> Id {
        self.id
    }
    /// La llamada salió de esta computadora. Ver [`crate::gana_mi_llamada`].
    pub fn llame_yo(&self) -> bool {
        self.llame_yo
    }
    pub(crate) fn conexion(&self) -> &Connection {
        &self.conn
    }

    /// Pone el mensaje en la cola de salida. Solo espera si la otra persona va muy atrasada.
    pub async fn mandar<T: Serialize + ?Sized>(&self, m: &T) -> Result<(), ErrorHilo> {
        let b = self.empacar(m)?;
        self.salida
            .send(Orden::Mensaje(b))
            .await
            .map_err(|_| self.cerrado_ya())
    }

    /// Como [`Hilo::mandar`] pero nunca espera: para repartir a toda la sala sin que alguien lento frene al resto.
    pub fn mandar_ya<T: Serialize + ?Sized>(&self, m: &T) -> Result<(), ErrorHilo> {
        let b = self.empacar(m)?;
        self.salida
            .try_send(Orden::Mensaje(b))
            .map_err(|e| match e {
                mpsc::error::TrySendError::Full(_) => ErrorHilo::Lleno,
                mpsc::error::TrySendError::Closed(_) => self.cerrado_ya(),
            })
    }

    fn empacar<T: Serialize + ?Sized>(&self, m: &T) -> Result<Bytes, ErrorHilo> {
        if self.conn.close_reason().is_some() {
            return Err(self.cerrado_ya());
        }
        // Un valor que no se puede escribir es un error de programación, no de la red.
        let mut v = postcard::to_extend(m, vec![0u8; 4]).map_err(|_| ErrorHilo::NoSeEntiende)?;
        let largo = v.len() - 4;
        if largo > self.ficha.tope() {
            return Err(ErrorHilo::Grande);
        }
        v[..4].copy_from_slice(&(largo as u32).to_le_bytes());
        Ok(v.into())
    }

    /// El siguiente mensaje. [`ErrorHilo::NoSeEntiende`] no es el final: es un mensaje que esta versión no conoce,
    /// y se puede seguir leyendo.
    pub async fn recibir<T: DeserializeOwned>(&self) -> Result<T, ErrorHilo> {
        let mut l = self.lector.lock().await;
        loop {
            if let Some(m) = self.sacar(&mut l.pendiente)? {
                self.ficha.hablo();
                match postcard::from_bytes(&m) {
                    Ok(v) => {
                        l.basura = 0;
                        return Ok(v);
                    }
                    Err(_) => {
                        l.basura += 1;
                        if l.basura > PACIENCIA_BASURA && !self.ficha.conocido() {
                            return Err(self.cortar(Motivo::NoSeEntiende));
                        }
                        return Err(ErrorHilo::NoSeEntiende);
                    }
                }
            }
            // `read_chunk` no pierde nada si se cancela, y solo se guarda lo que ya llegó.
            match l.flujo.read_chunk(BOCADO).await {
                Ok(Some(b)) => l.pendiente.extend_from_slice(&b),
                // Terminó de hablar: el otro lado espera este cierre para saber que se leyó todo.
                Ok(None) if l.pendiente.is_empty() => {
                    self.ficha.cortar(&self.conn, Motivo::Adios);
                    return Err(self.fin(Cierre {
                        motivo: Motivo::Adios,
                        de_este_lado: false,
                    }));
                }
                Err(ReadError::ConnectionLost(e)) => {
                    return Err(self.fin(Cierre::de(&e, self.ficha.motivo())));
                }
                _ => return Err(self.cortar(Motivo::NoSeEntiende)),
            }
        }
    }

    /// Un mensaje entero de lo ya recibido, si lo hay. El largo se mira antes de guardar nada más.
    fn sacar(&self, b: &mut BytesMut) -> Result<Option<BytesMut>, ErrorHilo> {
        let Some(cabeza) = b.first_chunk::<4>() else {
            return Ok(None);
        };
        let largo = u32::from_le_bytes(*cabeza) as usize;
        if largo > self.ficha.tope() {
            return Err(self.cortar(Motivo::Grande));
        }
        if b.len() < 4 + largo {
            return Ok(None);
        }
        let _ = b.split_to(4);
        Ok(Some(b.split_to(largo)))
    }

    fn cortar(&self, m: Motivo) -> ErrorHilo {
        self.ficha.cortar(&self.conn, m);
        self.cerrado_ya()
    }
    fn fin(&self, c: Cierre) -> ErrorHilo {
        ErrorHilo::Cerrado(c)
    }
    fn cerrado_ya(&self) -> ErrorHilo {
        ErrorHilo::Cerrado(Cierre::de(&roto(&self.conn), self.ficha.motivo()))
    }

    /// Espera a que la conversación termine, por lo que sea.
    pub async fn terminado(&self) -> Cierre {
        Cierre::de(&self.conn.closed().await, self.ficha.motivo())
    }

    /// Se despide: espera hasta 2 segundos a que la otra persona lea lo pendiente y corta.
    pub async fn cerrar(&self) {
        let _ = timeout(PARA_DESPEDIRSE, async {
            if self.salida.send(Orden::Fin).await.is_ok() {
                self.conn.closed().await;
            }
        })
        .await;
        self.ficha.cortar(&self.conn, Motivo::Adios);
    }
}

impl Drop for Hilo {
    fn drop(&mut self) {
        // La tarea que escribe guarda parte de la conexión: sin esto quedaría abierta hasta vaciar la cola.
        self.ficha.cortar(&self.conn, Motivo::Adios);
    }
}

fn roto(conn: &Connection) -> ConnectionError {
    conn.close_reason().unwrap_or(ConnectionError::Reset)
}

async fn escribir(mut flujo: SendStream, mut cola: mpsc::Receiver<Orden>) {
    while let Some(Orden::Mensaje(b)) = cola.recv().await {
        if flujo.write_chunk(b).await.is_err() {
            return;
        }
    }
    let _ = flujo.finish();
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Escenario, Llave, OpcionesPuerta, Puerta};

    /// Anunciar un mensaje grande permitido y no mandarlo no hace reservar nada.
    #[tokio::test(flavor = "multi_thread")]
    async fn no_reserva_por_adelantado() {
        let e = Escenario::nuevo().await;
        let (la, lb) = (Llave::nueva(), Llave::nueva());
        let abrir = async |l: &Llave, otro: &Llave| {
            let mut o =
                OpcionesPuerta::nuevas(l.clone(), e.puentes(), [otro.id()].into_iter().collect());
            o.anunciar_numero = false;
            Puerta::abrir(o).await.unwrap()
        };
        let (a, b) = (abrir(&la, &lb).await, abrir(&lb, &la).await);
        let ha = loop {
            match a.llamar(lb.id()).await {
                Ok(h) => break h,
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        };
        let hb = b.contestar().await.unwrap();
        let mentira = Bytes::copy_from_slice(&(200_000u32).to_le_bytes());
        ha.salida.send(Orden::Mensaje(mentira)).await.unwrap();
        assert!(
            timeout(Duration::from_secs(1), hb.recibir::<Vec<u8>>())
                .await
                .is_err()
        );
        let l = hb.lector.lock().await;
        assert_eq!(l.pendiente.len(), 4);
        assert!(
            l.pendiente.capacity() < 1024,
            "reservó {}",
            l.pendiente.capacity()
        );
    }
}
