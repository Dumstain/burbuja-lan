//! Las órdenes que van en camino y para qué se pidieron.
use super::partida::Sigue;
use comun::api::{Motor, Orden, Resultado};
use std::{
    path::PathBuf,
    sync::mpsc::{Receiver, TryRecvError},
};

/// Qué hacer con la respuesta.
#[derive(Clone, Debug, PartialEq)]
pub enum Asunto {
    /// Si sale mal se avisa; si sale bien no hay nada que decir.
    Nada,
    /// Mi nombre, al empezar.
    Nacer,
    /// Un número o enlace escrito en la hoja de agregar: la queja va bajo el campo.
    Agregar,
    MirarCapsula(PathBuf),
    /// De qué archivo.
    InstalarCapsula(PathBuf),
    MirarPrograma {
        id: String,
        ruta: PathBuf,
    },
    UsarCapsula,
    QuitarCapsula(String),
    ProbarRed,
    BuscarJuegos,
    /// Un juego nuevo, y de qué archivo sale.
    AgregarJuego(PathBuf),
    /// Ese juego de mi lista ahora está en ese archivo.
    MoverJuego {
        id: String,
        ruta: PathBuf,
    },
    /// Lo que se dijo a la sala: si no se pudo, vuelve al campo.
    Decir(String),
    Alojar,
    /// El archivo de mi juego para el emulador, y lo que se hace al tenerlo.
    ElegirArchivo(Sigue),
    /// La cápsula que me comparten: puede tardar en llegar.
    MirarOferta,
    InstalarOferta,
}

/// Lo que se manda con el archivo de un juego: es uno nuevo o, si `mueve`, donde está ahora ese de mi lista. `linea` son las
/// instrucciones de un acceso directo que la persona ya leyó.
pub fn traer_juego(
    programa: PathBuf,
    linea: Option<String>,
    mueve: Option<String>,
) -> (Orden, Asunto) {
    let ruta = programa.clone();
    match mueve {
        Some(id) => (
            Orden::MoverJuego {
                id: id.clone(),
                programa,
                linea,
            },
            Asunto::MoverJuego { id, ruta },
        ),
        None => (
            Orden::AgregarJuego {
                programa,
                nombre: None,
                linea,
            },
            Asunto::AgregarJuego(ruta),
        ),
    }
}

#[derive(Default)]
pub struct Mandados(Vec<(Asunto, Receiver<Resultado>)>);

impl Mandados {
    pub fn mandar(&mut self, motor: &dyn Motor, orden: Orden, asunto: Asunto) {
        self.0.push((asunto, motor.mandar(orden)));
    }

    pub fn esperan(&self, asunto: &Asunto) -> bool {
        self.alguno(|a| a == asunto)
    }

    pub fn alguno(&self, es: impl Fn(&Asunto) -> bool) -> bool {
        self.0.iter().any(|(a, _)| es(a))
    }

    pub fn vacio(&self) -> bool {
        self.0.is_empty()
    }

    /// Las respuestas que ya llegaron. Si el motor soltó una orden sin contestar, se olvida.
    pub fn recoger(&mut self) -> Vec<(Asunto, Resultado)> {
        let mut llegaron = vec![];
        self.0.retain(|(asunto, canal)| match canal.try_recv() {
            Ok(r) => {
                llegaron.push((asunto.clone(), r));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        llegaron
    }
}
