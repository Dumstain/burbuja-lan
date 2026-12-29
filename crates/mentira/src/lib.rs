//! Un motor sin red, con amigos de ejemplo: para dibujar la pantalla, probarla y grabar videos.
//!
//! No mira ningún reloj: el tiempo solo pasa cuando alguien llama a [`Mentira::avanzar`], así que la misma escena con
//! las mismas órdenes sale siempre igual.
//!
//! ```
//! use comun::api::{Motor, Orden};
//! use std::time::Duration;
//!
//! let motor = mentira::Mentira::escena("casa").unwrap();
//! motor.mandar(Orden::AbrirSala);
//! motor.avanzar(Duration::from_secs(3));
//! assert!(motor.estado().sala.is_some());
//! ```

mod agenda;
mod capsulas;
mod datos;
mod escenas;
mod guiones;
mod juegos;
mod mano;
mod mundo;
mod ordenes;
mod piloto;

use comun::{
    Id,
    api::{Estado, Foto, Motor, Orden, Resultado, Suceso},
};
use mundo::Mundo;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    time::Duration,
};

pub use escenas::ESCENAS;
pub use guiones::GUIONES;

type Aviso = Arc<dyn Fn() + Send + Sync>;

pub struct Mentira {
    mundo: Mutex<Mundo>,
    aviso: Mutex<Option<Aviso>>,
}

impl Mentira {
    /// La casa con cinco amigos.
    pub fn nueva() -> Mentira {
        Mentira::con(escenas::casa())
    }

    /// Una de [`ESCENAS`].
    pub fn escena(nombre: &str) -> Option<Mentira> {
        escenas::montar(nombre).map(Mentira::con)
    }

    fn con(mut mundo: Mundo) -> Mentira {
        mundo.publicar();
        // La primera foto no es un cambio: todavía no hay quien haya visto otra.
        mundo.hay_novedad = false;
        Mentira {
            mundo: Mutex::new(mundo),
            aviso: Mutex::new(None),
        }
    }

    /// Cambia de escena y vuelve el reloj a cero. `false` si no la conozco.
    pub fn poner_escena(&self, nombre: &str) -> bool {
        let Some(mut nuevo) = escenas::montar(nombre) else {
            return false;
        };
        self.cambiar(|mundo| {
            nuevo.heredar(mundo);
            *mundo = nuevo;
        });
        true
    }

    /// Echa a andar uno de [`GUIONES`]; si otro no ha terminado, empieza cuando acabe.
    /// Devuelve cuánto falta para que termine, o `None` si no lo conozco.
    pub fn guion(&self, nombre: &str) -> Option<Duration> {
        self.cambiar(|mundo| guiones::empezar(mundo, nombre))
    }

    /// Hace pasar el tiempo: ocurre todo lo que estuviera previsto, en orden.
    pub fn avanzar(&self, cuanto: Duration) {
        self.cambiar(|mundo| mundo.avanzar(cuanto));
    }

    /// Alguien dice algo que los guiones no traen.
    pub fn dice(&self, de: Id, texto: String) {
        self.cambiar(|mundo| mundo.suceder(Suceso::Dijo { de, texto }));
    }

    /// Cuánto tiempo ha pasado desde que se montó la escena.
    pub fn ahora(&self) -> Duration {
        self.abrir().ahora
    }

    fn abrir(&self) -> MutexGuard<'_, Mundo> {
        self.mundo.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cambiar<T>(&self, hacer: impl FnOnce(&mut Mundo) -> T) -> T {
        let (salida, avisar) = {
            let mut mundo = self.abrir();
            let salida = hacer(&mut mundo);
            mundo.publicar();
            (salida, std::mem::take(&mut mundo.hay_novedad))
        };
        // Sin candados puestos: quien recibe el aviso suele pedir el estado ahí mismo.
        if avisar {
            let aviso = self
                .aviso
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(aviso) = aviso {
                aviso();
            }
        }
        salida
    }
}

impl Default for Mentira {
    fn default() -> Self {
        Mentira::nueva()
    }
}

impl Motor for Mentira {
    fn estado(&self) -> Arc<Estado> {
        self.abrir().foto.clone()
    }

    fn mandar(&self, orden: Orden) -> mpsc::Receiver<Resultado> {
        let (responde, respuesta) = mpsc::channel();
        self.cambiar(|mundo| mundo.obedecer(orden, responde));
        respuesta
    }

    fn sucesos(&self) -> Vec<Suceso> {
        std::mem::take(&mut self.abrir().sucesos)
    }

    fn imagen(&self, foto: &Foto) -> Option<PathBuf> {
        match foto {
            Foto::Imagen(huella) => self.abrir().fotos.get(huella).cloned(),
            Foto::Figura(_) => None,
        }
    }

    fn al_cambiar(&self, aviso: Arc<dyn Fn() + Send + Sync>) {
        *self.aviso.lock().unwrap_or_else(PoisonError::into_inner) = Some(aviso);
    }

    fn apagar(&self) {
        self.cambiar(Mundo::apagar);
    }
}
