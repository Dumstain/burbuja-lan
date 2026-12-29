//! Lo que se dicen dos Burbujas. Todo lo que se lee aquí lo escribió otra computadora: nada vale hasta pasar por los
//! métodos de este archivo que lo comprueban.
//!
//! Los mensajes nuevos se agregan **al final** de cada lista: `postcard` numera las variantes por orden.
use crate::{
    firma::{Firma, Reto},
    imagenes::Huella,
    texto::{NOMBRE, NOMBRE_JUEGO, limpiar},
};
use adaptador::es_de_casa;
use comun::{
    Id,
    api::{EstadoServidor, Foto, Paso, Presencia, Ronda},
    enlace::Pase,
};
use red::{Distancias, Senas};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    net::Ipv4Addr,
};

/// Sube solo si dos versiones ya no pueden entenderse.
pub(crate) const PROTOCOLO: u16 = 1;
/// Personas en una sala, contando a quien la abrió.
pub(crate) const TOPE_GENTE: usize = 16;
/// Direcciones de sus otras tarjetas que cuenta cada persona.
pub(crate) const TOPE_OTRAS: usize = 8;
/// Bytes de una cápsula compartida, comprimida: va entera en un mensaje, y uno más grande corta el cable.
pub(crate) const TOPE_CAPSULA: usize = 250 << 10;
/// Último número de la dirección de quien abre la burbuja.
pub(crate) const ANFITRION: u8 = 1;

/// Con qué sala se está hablando: si el anfitrión cerró y abrió otra, no es la misma.
pub(crate) type ClaveSala = [u8; 16];

/// Por la puerta.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum MsjPuerta {
    /// Siempre el primero.
    Hola {
        protocolo: u16,
        tarjeta: Tarjeta,
    },
    QuieroAgregarte,
    /// La solicitud ya está en la pantalla del otro (o eso le decimos).
    Recibida,
    /// Te tengo entre mis amigos.
    Acepto,
    Estoy(EstoyEn),
    TeInvito {
        juego: Option<String>,
        gente: u8,
    },
    YaNoTeInvito,
    /// `vuelvo`: ya estaba dentro de esa sala y se me cortó.
    QuieroEntrar {
        pase: Option<Pase>,
        vuelvo: Option<ClaveSala>,
    },
    YaNoQuiero,
    Espera,
    Pasa(Box<Pasa>),
    NoPasa(Negativa),
    Aqui {
        sala: ClaveSala,
        senas: Senas,
        firma: Firma,
    },
    DameImagen(Huella),
    Imagen(Huella, Vec<u8>),
    /// De quien abrió la burbuja, justo antes de `Pasa`: a cuánto le queda cada puente público. Quien entra espera en el que les queda mejor a los dos.
    Distancias(Distancias),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tarjeta {
    pub nombre: String,
    pub foto: Foto,
    pub edicion: u64,
}
impl Tarjeta {
    /// Un nombre en el que no se ve nada queda vacío.
    pub fn limpia(self) -> Self {
        Tarjeta {
            nombre: limpiar(&self.nombre, NOMBRE),
            ..self
        }
    }
}
pub(crate) fn juego_limpio(j: Option<String>) -> Option<String> {
    j.map(|j| limpiar(&j, NOMBRE_JUEGO))
        .filter(|j| !j.is_empty())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum EstoyEn {
    Casa,
    MiSala { gente: u8, juego: Option<String> },
    OtraSala { juego: Option<String> },
}
impl EstoyEn {
    pub fn presencia(self) -> Presencia {
        match self {
            EstoyEn::Casa => Presencia::Despierto,
            EstoyEn::MiSala { gente, juego } => Presencia::Anfitrion {
                gente: gente.clamp(1, TOPE_GENTE as u8),
                juego: juego_limpio(juego),
            },
            EstoyEn::OtraSala { juego } => Presencia::Jugando {
                juego: juego_limpio(juego),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Negativa {
    /// No hay burbuja, o no es la de antes.
    Cerrada,
    Llena,
    /// La persona dijo que no.
    No,
    /// El pase ya no sirve.
    PaseViejo,
}

/// Lo que recibe quien fue admitido. **Lleva IP** (las señas): por eso no tiene `Debug`.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Pasa {
    pub sala: ClaveSala,
    /// La red es `192.168.<red>.0/24`.
    pub red: u8,
    /// Mi último número.
    pub lugar: u8,
    pub lista: Lista,
}

/// La gente de la sala, completa. Solo la escribe el anfitrión.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Lista {
    /// Solo sube.
    pub version: u32,
    pub gente: Vec<Ficha>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Ficha {
    pub id: Id,
    pub nombre: String,
    pub foto: Foto,
    pub lugar: u8,
    /// Orden de llegada: entre dos, llama el que tiene el número menor.
    pub turno: u32,
    pub senas: Senas,
    /// De esa persona, sobre esta sala y la llave de esas señas.
    pub firma: Firma,
    pub como: Como,
}
/// Lo que cada quien cuenta de sí.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Como {
    pub con_tarjeta: bool,
    pub listo: bool,
    pub jugando: bool,
}

impl Lista {
    /// Nadie repetido, el anfitrión en su sitio, todos por su propia mano y todo presentable. `None`: no se le hace caso a
    /// ninguna parte. `ya`: a quién se le comprobó antes con ese mismo cable, para no repetir la cuenta en cada lista.
    pub fn comprobar(
        mut self,
        anfitrion: Id,
        sala: &ClaveSala,
        ya: impl Fn(&Ficha) -> bool,
    ) -> Option<Lista> {
        if self.gente.len() > TOPE_GENTE {
            return None;
        }
        let (mut ids, mut lugares, mut cables) = (HashSet::new(), HashSet::new(), HashSet::new());
        for f in &mut self.gente {
            let bien = (1..=254).contains(&f.lugar)
                && (f.id == anfitrion) == (f.lugar == ANFITRION)
                && ids.insert(f.id)
                && lugares.insert(f.lugar)
                && cables.insert(f.senas.id())
                && (ya(f) || f.firma.vale(f.id, sala, anfitrion, f.senas.id()));
            if !bien {
                return None;
            }
            f.nombre = limpiar(&f.nombre, NOMBRE);
        }
        ids.contains(&anfitrion).then_some(self)
    }
}

/// Por el control del cable, ya dentro de la sala.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) enum MsjSala {
    /// Del anfitrión.
    Lista(Lista),
    /// Del anfitrión.
    Juego(Option<FichaJuego>),
    /// Del anfitrión.
    Capsula(Option<CapsulaContada>),
    /// Del anfitrión.
    AJugar,
    /// Del anfitrión: cómo llega él a cada quien, para saber si conviene pasar por él.
    Tramos(Vec<Tramo>),
    /// Del anfitrión: lo que dijo alguien.
    Dijo {
        lugar: u8,
        texto: String,
    },
    /// Del anfitrión.
    Fuera,
    /// Del anfitrión: la sala terminó.
    Revento,
    /// Al anfitrión.
    Yo(Como),
    /// Al anfitrión, que lo reparte.
    Digo(String),
    Adios,
    /// Oí tu saludo. `para`: de quién era; el anfitrión lo reenvía si no es suyo. `de`: quién lo oyó.
    Oi {
        de: u8,
        para: u8,
        numero: u64,
    },
    DameImagen(Huella),
    Imagen(Huella, Vec<u8>),
    /// ¿De verdad estás? `de` se lo pregunta a `para`; el anfitrión lo lleva.
    Reto {
        de: u8,
        para: u8,
        reto: Reto,
    },
    /// La respuesta, firmada por `de`.
    SigoAqui {
        de: u8,
        para: u8,
        firma: Firma,
    },
    /// Al anfitrión: las direcciones que mi PC tiene en otras tarjetas. **Lleva IP**, siempre privadas.
    TambienSoy(Vec<Ipv4Addr>),
    /// Del anfitrión: las de todos, contando las suyas, por lugar.
    Tambien(Vec<(u8, Vec<Ipv4Addr>)>),
    /// Al anfitrión: si alojo la partida.
    Alojo(Alojar),
    /// Del anfitrión: quién aloja la partida. A cada quien se le dice también al entrar, aunque nadie aloje: así sabe que en esta
    /// sala puede cualquiera. A ese primero se contesta con `Alojo`, y el anfitrión sabe que esa persona entiende este mensaje y los
    /// que siguen.
    Aloja(Option<Alojando>),
    /// Del anfitrión: comparte la cápsula que tiene puesta. Solo su ficha.
    Ofrece(OfertaContada),
    /// Al anfitrión: quiero ver la que ofrece.
    DameCapsula(Huella),
    /// Del anfitrión: el `.burbuja` de la que me pidieron. Es un archivo ajeno: se mira solo si se pidió, y nada se instala solo.
    Llevate(Huella, Vec<u8>),
    /// Al anfitrión: tengo instalada exactamente esa.
    YaLaTengo(Huella),
    /// Al anfitrión: lo que traigo para jugar en el emulador de la sala. Entero cada vez que cambia.
    Traigo(Traigo),
    /// Del anfitrión: lo que trae cada quien, contando lo suyo, por lugar.
    Traen(Vec<(u8, Traigo)>),
    /// Te llamo también con esta llave: es mi segundo cable, que solo va por el faro donde esperas.
    Atajo(Id),
    /// Ya con ese cable abierto: lo que te mando va por él, o ya no. Mándame lo tuyo por el mismo lado.
    PorElFaro(bool),
}

/// Lo que se compara antes de abrir el emulador. La ruta y el nombre del archivo del juego nunca van aquí.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Traigo {
    /// La versión de mi emulador. `None` es que no se sabe, nunca que sea distinta.
    pub version: Option<String>,
    /// El disco que elegí, si se pudo leer.
    pub disco: Option<Disco>,
    /// Cómo me llamo en la sala del emulador, desde que voy a entrar: es lo único con que se reconoce a cada quien en su tabla.
    pub apodo: Option<String>,
    /// La sala del emulador, mientras la alojo yo.
    pub sala: Option<SalaDelEmulador>,
}
/// Lo que trae escrito el disco de un juego: lo mismo en cada copia de esa edición.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Disco {
    /// Seis letras o números. La cuarta dice la región.
    pub id: String,
    pub numero: u8,
    pub revision: u8,
    /// Vacío si no se pudo leer. Solo es para enseñarlo: no se compara.
    pub titulo: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SalaDelEmulador {
    pub ronda: Ronda,
    /// Su retraso.
    pub bufer: u8,
    /// Los lugares de quienes ya entraron.
    pub dentro: Vec<u8>,
    /// El Firewall de Windows no deja entrar a nadie.
    pub bloqueada: bool,
}

const TOPE_VERSION: usize = 20;
/// El retraso más grande que acepta Dolphin.
const TOPE_BUFER: u8 = 99;
/// Letras de un nombre en la sala del emulador. Dolphin corta en las mismas.
pub(crate) const TOPE_APODO: usize = 30;

impl Traigo {
    /// Lo que no se entiende queda como que no se sabe.
    pub fn comprobar(self) -> Self {
        let vale = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
        let vale = |v: &String| (1..=TOPE_VERSION).contains(&v.len()) && v.chars().all(vale);
        let sala = self.sala.map(|s| SalaDelEmulador {
            bufer: s.bufer.min(TOPE_BUFER),
            dentro: s.dentro.into_iter().take(TOPE_GENTE).collect(),
            ..s
        });
        let apodo = self.apodo.map(|a| limpiar(&a, TOPE_APODO));
        Traigo {
            version: self.version.filter(vale),
            disco: self.disco.and_then(Disco::comprobar),
            apodo: apodo.filter(|a| !a.is_empty()),
            sala,
        }
    }
}
impl Disco {
    pub fn comprobar(self) -> Option<Self> {
        let vale = self.id.len() == 6 && self.id.chars().all(|c| c.is_ascii_alphanumeric());
        vale.then(|| Disco {
            titulo: limpiar(&self.titulo, NOMBRE_JUEGO),
            ..self
        })
    }
}
/// Lo de todos. Con un lugar malo o repetido no vale ninguno.
pub(crate) fn traen_limpio(v: Vec<(u8, Traigo)>) -> Option<HashMap<u8, Traigo>> {
    let n = v.len();
    if n > TOPE_GENTE {
        return None;
    }
    let m: HashMap<_, _> = v.into_iter().map(|(l, t)| (l, t.comprobar())).collect();
    (m.len() == n && !m.contains_key(&0) && !m.contains_key(&255)).then_some(m)
}

/// Lo que cada quien dice de alojar la partida.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Alojar {
    /// No la alojo, o ya no.
    No,
    /// La pido. Mientras el anfitrión no conteste que me toca, mi juego no se abre.
    Quiero,
    /// La alojo y mi juego ya contesta.
    Lista,
}

/// Quién aloja la partida, y si ya se puede entrar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Alojando {
    pub lugar: u8,
    pub lista: bool,
}

/// La ficha de una cápsula que se comparte.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct OfertaContada {
    pub id: String,
    pub nombre: String,
    pub version: String,
    /// BLAKE3 de lo que trae, archivo por archivo, y no del `.burbuja`: comprimida en otra PC sigue siendo la misma.
    pub huella: Huella,
    /// Bytes del `.burbuja`.
    pub peso: u32,
}
impl OfertaContada {
    /// `None`: no se puede enseñar, o no cabría en un mensaje.
    pub fn comprobar(self) -> Option<Self> {
        let id = limpiar(&self.id, TOPE_ID);
        let cabe = (1..=TOPE_CAPSULA).contains(&(self.peso as usize));
        let nombre = juego_limpio(Some(self.nombre)).filter(|_| cabe && !id.is_empty())?;
        Some(OfertaContada {
            id,
            nombre,
            version: limpiar(&self.version, 20),
            ..self
        })
    }
}

/// Las otras direcciones que cuenta alguien. Con una mala no vale ninguna.
pub(crate) fn otras_limpias(v: Vec<Ipv4Addr>) -> Option<Vec<Ipv4Addr>> {
    let mut vistas = HashSet::new();
    let bien = v.len() <= TOPE_OTRAS && v.iter().all(|ip| es_de_casa(*ip) && vistas.insert(*ip));
    bien.then_some(v)
}
/// Lo mismo, con las de todos.
pub(crate) fn todas_limpias(v: Vec<(u8, Vec<Ipv4Addr>)>) -> Option<HashMap<u8, Vec<Ipv4Addr>>> {
    let n = v.len();
    if n > TOPE_GENTE {
        return None;
    }
    let m: HashMap<_, _> = v
        .into_iter()
        .map(|(lugar, v)| Some((lugar, otras_limpias(v)?)))
        .collect::<Option<_>>()?;
    (m.len() == n && !m.contains_key(&0) && !m.contains_key(&255)).then_some(m)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tramo {
    pub lugar: u8,
    pub directo: bool,
    pub ms: u16,
}

/// Datos para reconocer un juego en otra PC. Nunca se usan como ruta, orden ni argumento.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct FichaJuego {
    pub nombre: String,
    pub steam: Option<u32>,
    /// Nombre del archivo, sin carpeta.
    pub ejecutable: Option<String>,
    pub en_marcha: bool,
}
impl FichaJuego {
    pub fn es_el_mismo(&self, otro: &FichaJuego) -> bool {
        (&self.nombre, self.steam, &self.ejecutable) == (&otro.nombre, otro.steam, &otro.ejecutable)
    }
    pub fn comprobar(self) -> Option<Self> {
        let nombre = juego_limpio(Some(self.nombre))?;
        let ejecutable = self
            .ejecutable
            .map(|e| limpiar(&e, 100))
            .filter(|e| !e.is_empty());
        Some(FichaJuego {
            nombre,
            ejecutable,
            ..self
        })
    }
}

/// Lo que un invitado sabe de la cápsula: texto ya escrito y a quién tiene que oír su tarjeta. Nada que se ejecute, y tampoco
/// puertos: el escudo de cada quien no abre nada porque se lo pida otra persona.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct CapsulaContada {
    pub id: String,
    pub nombre: String,
    pub pasos: Vec<PasoContado>,
    pub grupos: Vec<Ipv4Addr>,
    pub servidor: Option<ServidorContado>,
    /// Quien la tenga instalada entra a la partida con solo abrir su juego. Es un sí o un no: la línea no se manda.
    pub directa: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct PasoContado {
    pub es: String,
    pub en: String,
    pub copiar: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum ServidorContado {
    Encendiendo,
    Listo,
    Cayo,
}
impl From<EstadoServidor> for ServidorContado {
    fn from(e: EstadoServidor) -> Self {
        match e {
            EstadoServidor::Encendiendo => ServidorContado::Encendiendo,
            EstadoServidor::Listo => ServidorContado::Listo,
            EstadoServidor::Cayo => ServidorContado::Cayo,
        }
    }
}
impl From<ServidorContado> for EstadoServidor {
    fn from(e: ServidorContado) -> Self {
        match e {
            ServidorContado::Encendiendo => EstadoServidor::Encendiendo,
            ServidorContado::Listo => EstadoServidor::Listo,
            ServidorContado::Cayo => EstadoServidor::Cayo,
        }
    }
}

const TOPE_PASOS: usize = 30;
const TOPE_PASO: usize = 600;
const TOPE_ID: usize = 40;

impl CapsulaContada {
    pub fn comprobar(self) -> Option<Self> {
        let pasos = self
            .pasos
            .into_iter()
            .take(TOPE_PASOS)
            .map(|p| PasoContado {
                es: limpiar(&p.es, TOPE_PASO),
                en: limpiar(&p.en, TOPE_PASO),
                copiar: p
                    .copiar
                    .map(|c| limpiar(&c, TOPE_PASO))
                    .filter(|c| !c.is_empty()),
            });
        let nombre = juego_limpio(Some(self.nombre))?;
        Some(CapsulaContada {
            id: limpiar(&self.id, TOPE_ID),
            nombre,
            pasos: pasos.filter(|p| !p.es.is_empty()).collect(),
            grupos: self.grupos.into_iter().take(8).collect(),
            servidor: self.servidor,
            directa: self.directa,
        })
    }
    pub fn pasos(&self, ingles: bool) -> Vec<Paso> {
        let texto = |p: &PasoContado| {
            if ingles && !p.en.is_empty() {
                p.en.clone()
            } else {
                p.es.clone()
            }
        };
        self.pasos
            .iter()
            .map(|p| Paso {
                texto: texto(p),
                copiar: p.copiar.clone(),
                a_mano: false,
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "mensajes_pruebas.rs"]
mod pruebas;
