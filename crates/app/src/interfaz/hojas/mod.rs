//! Todas las hojas: qué título llevan y quién las llena.
mod agregar;
mod ajeno;
mod capsulas;
mod como_jugar;
mod compartir;
mod de_cerca;
mod emulador;
mod escudo;
mod instalar;
mod invitar;
mod juegos;
mod persona;
mod preguntas;
mod tu;

pub use ajeno::nombre_de_archivo;
use ajeno::{como_se_llama, seguido};
pub use capsulas::{que_lleva, tono as tono_de_capsula};
pub use como_jugar::luz as luz_del_servidor;
pub use compartir::pedirla;
pub use instalar::dos;

use super::{
    identidad,
    mandados::{Asunto, Mandados},
    palabras,
    vista::Vista,
};
use crate::piezas::{BOTONES, Pagina, Parte, ya_respiro};
use comun::{
    Id,
    api::{Capsula, Estado, Orden, ParaJuego},
    enlace::Enlace,
};
use eframe::egui::{Pos2, Ui};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hoja {
    Agregar,
    /// Los amigos que no cupieron en el mar.
    Lista,
    Invitar,
    Persona(Id),
    Juegos,
    /// El juego de [`juegos::Memo::elegido`].
    UnJuego,
    /// La cápsula de [`Memoria::de_cerca`].
    UnaCapsula,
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
    /// La cápsula que se está viendo de cerca.
    pub de_cerca: Option<String>,
    /// Se abrió porque el archivo es, letra por letra, la que ya tengo.
    pub ya_la_tenia: bool,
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
    /// Los pasos a mano, donde Burbuja maneja el emulador.
    pub pasos_abiertos: bool,
    /// Amigos que no cupieron en la escena.
    pub sobran: Vec<Id>,
    /// El último vidrio grande que se vio en una hoja. Lo apunta quien lo pinta; al usar esa cápsula, de ahí sale.
    pub vidrio: Option<VidrioVisto>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VidrioVisto {
    /// De qué cápsula es.
    pub id: String,
    pub centro: Pos2,
    /// El ancho de su cuerpo, como en [`crate::piezas::capsula`].
    pub d: f32,
}

/// De dónde sale una cápsula que se está pensando instalar.
#[derive(Clone, Debug, PartialEq)]
pub enum Origen {
    Archivo(PathBuf),
    /// La comparte esa persona, en su burbuja.
    Amigo(Id),
}

pub struct PorInstalar {
    pub de: Origen,
    pub capsula: Capsula,
    /// La instalada a la que le quitaría el lugar.
    pub reemplaza: Option<Capsula>,
    /// En cuáles de mis juegos se usaría sola.
    pub juegos: Vec<ParaJuego>,
}

impl PorInstalar {
    /// Su archivo, si sale de uno.
    pub fn ruta(&self) -> Option<&PathBuf> {
        match &self.de {
            Origen::Archivo(ruta) => Some(ruta),
            Origen::Amigo(_) => None,
        }
    }

    pub fn instalar(&self) -> (Orden, Asunto) {
        match &self.de {
            Origen::Archivo(ruta) => (
                Orden::InstalarCapsula(ruta.clone()),
                Asunto::InstalarCapsula(ruta.clone()),
            ),
            Origen::Amigo(_) => (Orden::InstalarOferta, Asunto::InstalarOferta),
        }
    }

    /// Lo que se lee es lo que se instalaría: la que comparten puede cambiar o irse mientras tanto.
    fn sigue(&self, e: &Estado) -> bool {
        let Origen::Amigo(de) = self.de else {
            return true;
        };
        let oferta = e.sala.as_ref().and_then(|s| s.oferta.as_ref());
        let esta = (de, &self.capsula.id, &self.capsula.version);
        oferta.is_some_and(|o| (o.de, &o.id, &o.version) == esta)
    }
}

pub struct PorQuitar {
    pub id: String,
    /// Como se llamaba al preguntar.
    pub nombre: String,
    /// La que queda en su lugar en la repisa, para no perder el foco.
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
    /// El de mi lista que estaría ahí, si no es uno nuevo.
    pub mueve: Option<String>,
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
            | Hoja::UnaCapsula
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
            Hoja::UnaCapsula => de_cerca::cual(v, m).map_or(String::new(), como_se_llama),
            Hoja::InstalarCapsula => m.por_instalar.as_ref().map_or(String::new(), |p| {
                t.instalar_titulo(&como_se_llama(&p.capsula))
            }),
            Hoja::ProgramaCapsula => m.por_encender.as_ref().map_or(String::new(), |p| {
                let suyo = Some(seguido(&p.nombre)).filter(|n| !n.is_empty());
                t.encender_titulo(&suyo.unwrap_or_else(|| nombre_de_archivo(&p.ruta)))
            }),
            Hoja::Atajo => t.atajo_titulo.into(),
            Hoja::ComoJugar => {
                let sala = v.e.sala.as_ref();
                match sala.and_then(|s| s.piloto.as_ref()) {
                    Some(p) => t.la_partida_en(p.emulador.nombre()),
                    None => t.como_jugar(como_jugar::que_juego(v.e)),
                }
            }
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
        let pide = match self {
            Hoja::Juegos => juegos::pagina(v, &m.juegos),
            Hoja::UnaCapsula => Pagina {
                pie: de_cerca::cual(v, m).and_then(|c| de_cerca::alto_del_pie(v, c)),
                volver: Some(t.volver.into()),
                ..Pagina::default()
            },
            // Lo que le podría hacer algo a mi PC se lee entero antes de poder decir que sí.
            Hoja::InstalarCapsula | Hoja::ProgramaCapsula => Pagina {
                pie: Some(BOTONES),
                hasta_el_final: Some(t.ver_lo_que_hara.into()),
                ..Pagina::default()
            },
            // Desde la pastilla del juego no hay a dónde volver, y la flecha no sale.
            Hoja::UnJuego | Hoja::ComoJugar => Pagina {
                volver: Some(t.volver.into()),
                ..Pagina::default()
            },
            _ => Pagina::default(),
        };
        Pagina {
            titulo,
            cerrar: t.cerrar.into(),
            // Cerrar la ventana no es decir que no: es dejarle el lugar a la nueva.
            sin_techo: *self == Hoja::VersionNueva,
            ..pide
        }
    }

    pub fn llenar(&self, ui: &mut Ui, parte: Parte, v: &mut Vista, m: &mut Memoria) {
        let se_abre = m.desde.is_none();
        let desde = *m.desde.get_or_insert(ui.ctx().time());
        let hasta_el_final = parte != Parte::Pie { visto: false };
        v.leida = hasta_el_final && (!self.pregunta() || ya_respiro(ui.ctx(), desde));
        if matches!(self, Hoja::Juegos | Hoja::UnJuego) {
            juegos::revisar(ui, v, &mut m.juegos, se_abre);
        }
        match self {
            Hoja::Agregar => agregar::hoja(ui, v, &mut m.agregar),
            Hoja::Lista => persona::lista_larga(ui, v, &m.sobran),
            Hoja::Invitar => invitar::hoja(ui, v, &mut m.enlace_viejo),
            Hoja::Persona(id) => persona::hoja(ui, v, *id),
            Hoja::Juegos => juegos::hoja(ui, parte, v, m),
            Hoja::UnJuego => juegos::uno(ui, v, m.juegos.elegido.as_deref()),
            Hoja::UnaCapsula => match (parte, de_cerca::cual(v, m)) {
                (Parte::Pie { .. }, Some(c)) => de_cerca::pie(ui, v, c),
                (_, Some(c)) => de_cerca::cuerpo(ui, v, m, c, false),
                _ => {}
            },
            Hoja::InstalarCapsula => instalar::instalar(ui, parte, v, m),
            Hoja::ProgramaCapsula => instalar::programa(ui, parte, v, m),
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
    pub fn sigue(&self, e: &Estado, mandados: &Mandados, m: &Memoria) -> bool {
        let sala = e.sala.as_ref();
        // La que ya pedí quitar tampoco: el motor puede tardar en hacerlo.
        let mia = |id: &String| {
            let se_va = Asunto::QuitarCapsula(id.clone());
            e.capsulas.iter().any(|c| c.id == *id) && !mandados.esperan(&se_va)
        };
        match self {
            Hoja::Invitar => sala.is_some_and(|s| s.soy_anfitrion),
            Hoja::Escudo => sala.is_some(),
            Hoja::ComoJugar => sala.is_some_and(|s| s.capsula.is_some()),
            Hoja::Persona(id) => {
                e.amigos.iter().any(|a| a.id == *id)
                    || sala.is_some_and(|s| s.gente.iter().any(|p| p.id == *id))
            }
            Hoja::QuitarAmigo(id) => e.amigos.iter().any(|a| a.id == *id),
            Hoja::UnJuego => m.juegos.elegido.as_ref().is_some_and(|id| {
                // Al cambiar de lugar su identificador es otro, y enseguida lo dice el motor.
                let se_muda =
                    |a: &Asunto| matches!(a, Asunto::MoverJuego { id: ese, .. } if ese == id);
                e.juegos.iter().any(|j| j.id == *id) || mandados.alguno(se_muda)
            }),
            Hoja::UnaCapsula => m.de_cerca.as_ref().is_some_and(mia),
            Hoja::InstalarCapsula => m.por_instalar.as_ref().is_some_and(|p| p.sigue(e)),
            Hoja::QuitarCapsula => m.por_quitar.as_ref().is_some_and(|p| mia(&p.id)),
            Hoja::ProgramaCapsula => m.por_encender.is_some() && sala.is_some(),
            Hoja::Atajo => m.por_agregar.is_some(),
            Hoja::EnlaceDeFuera => m.enlace.is_some(),
            Hoja::DejarBurbuja => m.por_entrar.is_some(),
            Hoja::CerrarBurbuja => palabras::deja_a_alguien(e),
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
