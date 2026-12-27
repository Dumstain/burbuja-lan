//! Todas las hojas: qué título llevan y quién las llena.
mod agregar;
mod capsulas;
mod como_jugar;
mod escudo;
mod invitar;
mod juegos;
mod persona;
mod preguntas;
mod tu;

pub use como_jugar::luz as luz_del_servidor;

use super::{identidad, palabras, vista::Vista};
use crate::piezas::{Pagina, ya_respiro};
use comun::{
    Id,
    api::{Capsula, Orden},
    enlace::Enlace,
};
use eframe::egui::Ui;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hoja {
    Agregar,
    /// Los amigos que no cupieron en el mar.
    Lista,
    Invitar,
    Persona(Id),
    Juegos,
    /// Un juego solo, fuera de una sala.
    UnJuego,
    InstalarCapsula,
    ProgramaCapsula,
    /// Un acceso directo que trae instrucciones propias.
    Atajo,
    ComoJugar,
    Escudo,
    Tu,
    AntesDeEmpezar,
    EnlaceDeFuera,
    /// Entrar a otra burbuja, dejando en la que estoy.
    DejarBurbuja,
    /// Cerrar la mía con gente adentro.
    CerrarBurbuja,
    /// Se abrió una Burbuja más nueva que esta.
    VersionNueva,
    /// Quitar a esa persona de mis amigos.
    QuitarAmigo(Id),
    /// Quitar la cápsula de [`Memoria::por_quitar`].
    QuitarCapsula,
    Quitar,
    BorrarPerfil,
}

/// Lo escrito y elegido en cada hoja. Se conserva aunque la hoja se cierre por accidente.
#[derive(Default)]
pub struct Memoria {
    pub agregar: agregar::Memo,
    pub juegos: juegos::Memo,
    pub escudo: escudo::Memo,
    pub tu: tu::Memo,
    /// La cápsula que se está pensando instalar.
    pub por_instalar: Option<PorInstalar>,
    /// La cápsula por la que se pregunta si se quita.
    pub por_quitar: Option<PorQuitar>,
    /// El programa que se está pensando encender.
    pub por_encender: Option<PorEncender>,
    /// El acceso directo que se está pensando agregar.
    pub por_agregar: Option<PorAgregar>,
    /// Al quitar Burbuja, también lo mío. Nunca se queda encendido de una vez para otra.
    pub borrar_perfil: bool,
    /// Quitar Burbuja va a pedir permiso.
    pub pedira_permiso: bool,
    /// El enlace de fuera por el que se está preguntando.
    pub enlace: Option<PorPreguntar>,
    /// Con qué orden entraría a otra burbuja, y de quién es.
    pub por_entrar: Option<(Orden, Option<Id>)>,
    /// El enlace de mi burbuja que se pidió cambiar.
    pub enlace_viejo: Option<String>,
    /// La versión nueva que espera es la que se bajó aquí, no una que la persona abrió.
    pub la_baje: bool,
    /// Cuándo se vio por primera vez la hoja que está puesta. Las preguntas no contestan de inmediato, y con la ventana
    /// guardada nadie las lee.
    pub desde: Option<f64>,
    /// Lo que dice el servidor de la cápsula, a la vista.
    pub registro_abierto: bool,
    /// Amigos que no cupieron en la escena.
    pub sobran: Vec<Id>,
}

pub struct PorInstalar {
    pub ruta: PathBuf,
    pub capsula: Capsula,
    /// Es exactamente la que ya está instalada.
    pub ya_la_tengo: bool,
    /// La instalada a la que le quitaría el lugar.
    pub reemplaza: Option<Capsula>,
}

pub struct PorQuitar {
    pub id: String,
    /// Como se llamaba al preguntar.
    pub nombre: String,
    /// La que queda en su lugar, para no perder el foco.
    pub vecina: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PorEncender {
    pub id: String,
    pub nombre: String,
    pub ruta: PathBuf,
    pub orden: String,
}

pub struct PorPreguntar {
    /// Tal como llegó: es lo que se le manda al motor.
    pub texto: String,
    pub enlace: Enlace,
    /// De quién es, si el enlace lo dice.
    pub de: Option<Id>,
    /// Sus cifras, cuando no es nadie del estado. Tardan en saberse.
    pub numero: Option<String>,
    pub calculando: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PorAgregar {
    pub ruta: PathBuf,
    pub linea: String,
}

impl Hoja {
    /// Espera a que la persona decida algo: lo que nadie pidió no le quita el lugar.
    pub fn pregunta(&self) -> bool {
        match self {
            Hoja::InstalarCapsula
            | Hoja::ProgramaCapsula
            | Hoja::Atajo
            | Hoja::AntesDeEmpezar
            | Hoja::EnlaceDeFuera
            | Hoja::DejarBurbuja
            | Hoja::CerrarBurbuja
            | Hoja::VersionNueva
            | Hoja::QuitarAmigo(_)
            | Hoja::QuitarCapsula
            | Hoja::Quitar
            | Hoja::BorrarPerfil => true,
            Hoja::Agregar
            | Hoja::Lista
            | Hoja::Invitar
            | Hoja::Persona(_)
            | Hoja::Juegos
            | Hoja::UnJuego
            | Hoja::ComoJugar
            | Hoja::Escudo
            | Hoja::Tu => false,
        }
    }

    pub fn pagina(&self, v: &Vista, m: &Memoria) -> Pagina {
        let t = v.t;
        let titulo = match self {
            Hoja::Agregar => t.agregar_titulo.into(),
            Hoja::Lista => mayuscula(&t.y_mas(m.sobran.len() as u32)),
            Hoja::Invitar => t.invitar.into(),
            Hoja::Persona(id) => identidad::llamar(v.e, *id, t),
            Hoja::Juegos => t.juegos.into(),
            Hoja::UnJuego => {
                let suyo = |id: &String| v.e.juegos.iter().find(|j| j.id == *id);
                let j = m.juegos.elegido.as_ref().and_then(suyo);
                j.map(|j| j.nombre.clone()).unwrap_or_default()
            }
            Hoja::InstalarCapsula => match &m.por_instalar {
                Some(p) if p.ya_la_tengo => p.capsula.nombre.clone(),
                Some(p) => t.instalar_titulo(&p.capsula.nombre),
                None => String::new(),
            },
            Hoja::ProgramaCapsula => m
                .por_encender
                .as_ref()
                .map_or(String::new(), |p| t.encender_titulo(&p.nombre)),
            Hoja::Atajo => t.atajo_titulo.into(),
            Hoja::ComoJugar => t.como_jugar(como_jugar::que_juego(v.e)),
            Hoja::Escudo => t.escudo.into(),
            Hoja::Tu => t.casa_tu.into(),
            Hoja::AntesDeEmpezar => t.antes_de_empezar.into(),
            Hoja::EnlaceDeFuera => match &m.enlace {
                Some(p) if matches!(p.enlace, Enlace::Burbuja { .. }) => {
                    t.enlace_burbuja_titulo.into()
                }
                _ => t.enlace_amistad_titulo.into(),
            },
            Hoja::DejarBurbuja => t.enlace_burbuja_titulo.into(),
            Hoja::CerrarBurbuja => t.cerrar_burbuja_titulo.into(),
            Hoja::VersionNueva if m.la_baje => t.ya_esta_lista.into(),
            Hoja::VersionNueva => t.version_nueva.into(),
            Hoja::QuitarAmigo(id) => t.quitar_amigo_titulo(&identidad::en_medio(v.e, *id, t)),
            Hoja::QuitarCapsula => m
                .por_quitar
                .as_ref()
                .map_or(String::new(), |p| t.quitar_capsula_titulo(&p.nombre)),
            Hoja::Quitar => t.quitar_burbuja.into(),
            Hoja::BorrarPerfil => t.borrar_perfil_pregunta.into(),
        };
        Pagina {
            titulo,
            cerrar: t.cerrar.into(),
            // Cerrar la ventana no es decir que no: es dejarle el lugar a la nueva.
            sin_techo: *self == Hoja::VersionNueva,
        }
    }

    pub fn llenar(&self, ui: &mut Ui, v: &mut Vista, m: &mut Memoria) {
        let desde = *m.desde.get_or_insert(ui.ctx().time());
        v.leida = !self.pregunta() || ya_respiro(ui.ctx(), desde);
        match self {
            Hoja::Agregar => agregar::hoja(ui, v, &mut m.agregar),
            Hoja::Lista => persona::lista_larga(ui, v, &m.sobran),
            Hoja::Invitar => invitar::hoja(ui, v, &mut m.enlace_viejo),
            Hoja::Persona(id) => persona::hoja(ui, v, *id),
            Hoja::Juegos => juegos::hoja(ui, v, m),
            Hoja::UnJuego => juegos::uno(ui, v, m.juegos.elegido.as_deref()),
            Hoja::InstalarCapsula => capsulas::instalar(ui, v, m.por_instalar.as_ref()),
            Hoja::ProgramaCapsula => capsulas::programa(ui, v, m.por_encender.as_ref()),
            Hoja::Atajo => preguntas::atajo(ui, v, m.por_agregar.as_ref()),
            Hoja::ComoJugar => como_jugar::hoja(ui, v, m),
            Hoja::Escudo => escudo::hoja(ui, v, &mut m.escudo),
            Hoja::Tu => tu::hoja(ui, v, &mut m.tu, m.pedira_permiso),
            Hoja::AntesDeEmpezar => preguntas::antes_de_empezar(ui, v),
            Hoja::EnlaceDeFuera => preguntas::enlace_de_fuera(ui, v, m.enlace.as_ref()),
            Hoja::DejarBurbuja => preguntas::dejar_burbuja(ui, v, m.por_entrar.as_ref()),
            Hoja::CerrarBurbuja => preguntas::cerrar_burbuja(ui, v),
            Hoja::VersionNueva => preguntas::version_nueva(ui, v),
            Hoja::QuitarAmigo(id) => preguntas::quitar_amigo(ui, v, *id),
            Hoja::QuitarCapsula => capsulas::quitar(ui, v, m.por_quitar.as_ref()),
            Hoja::Quitar => preguntas::quitar(ui, v, m),
            Hoja::BorrarPerfil => preguntas::borrar_perfil(ui, v),
        }
    }

    /// Si todavía tiene algo que enseñar: la persona pudo irse, o la sala cerrarse, con la hoja abierta.
    pub fn sigue(&self, v: &Vista, m: &Memoria) -> bool {
        let sala = v.e.sala.as_ref();
        match self {
            Hoja::Invitar => sala.is_some_and(|s| s.soy_anfitrion),
            Hoja::Escudo => sala.is_some(),
            Hoja::ComoJugar => sala.is_some_and(|s| s.capsula.is_some()),
            Hoja::Persona(id) => {
                v.e.amigos.iter().any(|a| a.id == *id)
                    || sala.is_some_and(|s| s.gente.iter().any(|p| p.id == *id))
            }
            Hoja::QuitarAmigo(id) => v.e.amigos.iter().any(|a| a.id == *id),
            Hoja::InstalarCapsula => m.por_instalar.is_some(),
            Hoja::QuitarCapsula => {
                let suya = |p: &PorQuitar| v.e.capsulas.iter().any(|c| c.id == p.id);
                m.por_quitar.as_ref().is_some_and(suya)
            }
            Hoja::ProgramaCapsula => m.por_encender.is_some() && sala.is_some(),
            Hoja::Atajo => m.por_agregar.is_some(),
            Hoja::EnlaceDeFuera => m.enlace.is_some(),
            Hoja::DejarBurbuja => m.por_entrar.is_some(),
            Hoja::CerrarBurbuja => palabras::deja_a_alguien(v.e),
            Hoja::Lista => !m.sobran.is_empty(),
            _ => true,
        }
    }
}

fn mayuscula(texto: &str) -> String {
    let mut letras = texto.chars();
    let primera = letras.next().into_iter().flat_map(char::to_uppercase);
    primera.chain(letras).collect()
}
