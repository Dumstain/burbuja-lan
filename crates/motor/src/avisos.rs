//! Todo lo que le puede llegar al cerebro. Lo que pertenece a una sala o a una llamada dice a cuál: si ya no existe, se tira.
use crate::{
    emulador::{Dicho, Mio},
    guardado::JuegoGuardado,
    imagenes::Huella,
    mensajes::{Disco, MsjPuerta, MsjSala},
    redes::Red,
};
use adaptador::{Fallo, Tarjeta};
use capsulas::{Falla, Marcha, Paquete, Tienda};
use comun::{
    Id,
    api::{Conexion, EstadoServidor, Hora, Resultado},
};
use escudo::Escudo;
use juegos::{ErrorAbrir, ErrorAgregar, Juego, Sitio};
use red::{
    Cable, Cierre, Distancias, Enlace, Error, ErrorNumero, EstadoEnlace, Hilo, Puerta, Senas,
};
use std::{
    io,
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::Duration,
};
use tokio::sync::OwnedMutexGuard;

pub(crate) type Responde = mpsc::Sender<Resultado>;

pub(crate) enum Aviso {
    Orden(comun::api::Orden, Responde),
    Apagar(mpsc::Sender<()>),
    MiNumero(String),
    /// El de alguien más, y lo que costó.
    Numero(Id, String, Duration),
    /// Ya se puede calcular el del siguiente desconocido.
    OtroNumero,
    /// Si un corte dejó algo puesto en esta PC.
    Restos(bool),
    RestosQuitados(Result<(), Fallo>, Responde),
    // --- Puerta ---
    PuertaAbierta(u64, Result<Arc<Puerta>, Error>),
    AbrirPuerta(u64),
    Conexion(u64, Conexion),
    /// Alguien tocó.
    Toca(u64, Arc<Hilo>),
    /// Terminó una llamada mía.
    Llamada {
        a: Id,
        n: u64,
        r: Result<Arc<Hilo>, Error>,
    },
    /// Toca volver a llamar.
    Llamar {
        a: Id,
        cita: u64,
    },
    De {
        de: Id,
        m: MsjPuerta,
    },
    Colgo {
        de: Id,
        n: u64,
        cierre: Cierre,
    },
    #[cfg(test)]
    CortarEnlaces,
    /// Como si la computadora hubiera dormido ese rato.
    #[cfg(test)]
    Dormida(Duration),
    #[cfg(test)]
    PuertosDelCable(mpsc::Sender<Vec<u16>>),
    /// En qué puente espera mi cable.
    #[cfg(test)]
    DondeEspera(mpsc::Sender<Option<String>>),
    /// Paquetes de otros que se pasaron de mano en esta sala.
    #[cfg(test)]
    Reenviados(mpsc::Sender<u64>),
    Dormir(Id),
    /// Con su cita: solo vale la última búsqueda de cada número.
    BuscarNumero(String, u64),
    NumeroBuscado(String, u64, Result<Id, ErrorNumero>),
    /// Lo que se recuerda se pudo escribir en el disco, o no.
    Guardado(bool),
    // --- Imágenes ---
    MiFoto(Option<Huella>, Responde),
    ImagenRecibida(Huella, bool),
    // --- Juegos y cápsulas ---
    Encontrados(Vec<(Juego, Option<PathBuf>)>, Option<Responde>),
    /// El juego, y a cuáles de los míos les quita el lugar.
    Agregado(Result<(JuegoGuardado, Vec<String>), ErrorAgregar>, Responde),
    /// Dónde están los puestos a mano. Con su cita: si la lista cambió mientras se miraba, no vale.
    Revisados(u64, Vec<(String, Sitio)>),
    /// Una cápsula que se está enseñando, ya leída entera.
    Mirada(PathBuf, Result<Box<Paquete>, Falla>, Responde),
    TiendaCambio(Result<(Tienda, Resultado), Falla>, Responde),
    // --- El emulador ---
    /// Cómo va ese encargo.
    Emulador(u64, Dicho),
    /// El archivo del juego y qué disco es, si se sabe. `None`: no sirve.
    ArchivoElegido(
        comun::api::Emulador,
        Option<(PathBuf, Option<Disco>)>,
        Responde,
    ),
    /// `None`: es lo mismo de la última vez.
    LoMio(Option<Mio>),
    // --- Sala ---
    Sala(u64, DeSala),
}

pub(crate) enum DeSala {
    Redes(Vec<Red>),
    /// Las de mis tarjetas.
    Direcciones(Vec<Red>),
    AvisoTarjeta(u64, adaptador::Aviso),
    Tarjeta {
        intento: u64,
        escudo: Arc<Escudo>,
        turno: OwnedMutexGuard<()>,
        r: Result<Arc<dyn Tarjeta>, Fallo>,
    },
    /// Con lo que midió esta PC si la burbuja es mía.
    Cable(Result<(Arc<Cable>, Senas, Distancias), Error>),
    AbrirCable,
    /// Mis señas al día, para volver a entrar.
    Senas(Senas),
    /// Terminó una llamada mía a alguien de la sala.
    Llamada {
        a: Id,
        n: u64,
        r: Result<Arc<Enlace>, Error>,
    },
    Contesto(Arc<Enlace>),
    /// Alguien contestó en mi segundo cable.
    Atajo {
        a: Id,
        cable: Arc<Cable>,
        enlace: Arc<Enlace>,
    },
    Llamar {
        a: Id,
        cita: u64,
    },
    De {
        enlace: u64,
        m: MsjSala,
    },
    Camino {
        enlace: u64,
        estado: EstadoEnlace,
    },
    EscudoListo(comun::api::Escudo),
    Oreja(Arc<dyn crate::Oreja>),
    Oido(Ipv4Addr, Vec<u8>),
    FinDelSaludo(u64),
    Abierto {
        juego: String,
        abierto: bool,
    },
    /// Cómo están todos los míos, mientras no hay juego en la sala.
    Mirados(Vec<(String, bool)>),
    Abrio {
        juego: String,
        r: Result<Option<u32>, ErrorAbrir>,
        hora: Hora,
        responde: Responde,
    },
    Marcha {
        n: u64,
        r: Result<Marcha, Falla>,
        turno: OwnedMutexGuard<()>,
    },
    Servidor {
        n: u64,
        estado: EstadoServidor,
        registro: Vec<String>,
    },
    /// La de mi sala, ya comprimida.
    ParaCompartir(Huella, io::Result<Vec<u8>>, Responde),
    /// Se leyó la que me mandaron.
    CompartidaRevisada(Huella, Result<Box<Paquete>, Falla>),
}
