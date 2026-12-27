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
    api::{EstadoServidor, Foto, Paso, Presencia},
    enlace::Pase,
};
use red::Senas;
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
            id: limpiar(&self.id, 40),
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
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use red::Llave;

    fn senas() -> Senas {
        Senas::inventadas(Llave::nueva().id(), None, vec![])
    }
    const SALA: ClaveSala = [5; 16];
    fn llave(n: u8) -> Llave {
        Llave::de_bytes(&[n; 32])
    }
    fn ficha(n: u8, lugar: u8) -> Ficha {
        let senas = senas();
        Ficha {
            id: llave(n).id(),
            nombre: format!("P{n}"),
            foto: Foto::default(),
            lugar,
            turno: n.into(),
            firma: Firma::nueva(&llave(n), &SALA, llave(1).id(), senas.id()),
            senas,
            como: Como::default(),
        }
    }
    fn lista(gente: Vec<Ficha>) -> Lista {
        Lista { version: 1, gente }
    }

    #[test]
    fn listas_tramposas() {
        let comprobar = |l: Lista| l.comprobar(llave(1).id(), &SALA, |_| false);
        let buena = lista(vec![ficha(1, 1), ficha(2, 2), ficha(3, 9)]);
        assert!(comprobar(buena.clone()).is_some());
        let mut repetida = buena.clone();
        repetida.gente[2].senas = repetida.gente[1].senas.clone();
        repetida.gente[2].firma = Firma::nueva(
            &llave(3),
            &SALA,
            llave(1).id(),
            repetida.gente[2].senas.id(),
        );
        // El anfitrión pone un cable suyo a nombre de alguien que no vino, con la firma que sí puede hacer: la propia.
        let mut suplantada = buena.clone();
        let cable = senas();
        suplantada.gente[2].firma = Firma::nueva(&llave(1), &SALA, llave(1).id(), cable.id());
        suplantada.gente[2].senas = cable;
        for (que, mala) in [
            ("vacía", lista(vec![])),
            ("sin anfitrión", lista(vec![ficha(2, 2)])),
            (
                "alguien se sienta en su lugar",
                lista(vec![ficha(1, 5), ficha(2, 1)]),
            ),
            (
                "lugar repetido",
                lista(vec![ficha(1, 1), ficha(2, 2), ficha(3, 2)]),
            ),
            (
                "persona repetida",
                lista(vec![ficha(1, 1), ficha(2, 2), ficha(2, 3)]),
            ),
            ("lugar 0", lista(vec![ficha(1, 1), ficha(2, 0)])),
            ("lugar 255", lista(vec![ficha(1, 1), ficha(2, 255)])),
            ("mismo cable", repetida),
            ("alguien que no vino", suplantada),
            (
                "17 personas",
                lista((1..=17).map(|n| ficha(n, n)).collect()),
            ),
        ] {
            assert!(comprobar(mala).is_none(), "{que}");
        }
        assert!(comprobar(lista((1..=16).map(|n| ficha(n, n)).collect())).is_some());
        let mut sucia = lista(vec![ficha(1, 1), ficha(2, 2)]);
        sucia.gente[1].nombre = "\u{202e}\u{200b}".into();
        assert_eq!(comprobar(sucia).unwrap().gente[1].nombre, "");
    }

    #[test]
    fn lo_que_cuenta_otro_llega_limpio_y_acotado() {
        let paso = |es: &str| PasoContado {
            es: es.into(),
            en: String::new(),
            copiar: Some("\u{7}".into()),
        };
        let mut pasos = vec![paso("uno\u{202e}\n dos"), paso("\u{0}")];
        pasos.extend((0..100).map(|_| paso(&"x".repeat(5000))));
        let c = CapsulaContada {
            id: "x".into(),
            nombre: "Cometa".into(),
            pasos,
            grupos: vec![Ipv4Addr::LOCALHOST; 90],
            servidor: None,
            directa: false,
        };
        let c = c.comprobar().unwrap();
        assert_eq!(
            c.pasos(true)[0],
            Paso {
                texto: "uno  dos".into(),
                copiar: None
            }
        );
        assert!(c.pasos.len() < 30 && c.grupos.len() == 8 && c.pasos[1].es.len() == TOPE_PASO);
        assert_eq!(
            FichaJuego {
                nombre: " ".into(),
                ..FichaJuego::default()
            }
            .comprobar(),
            None
        );
        assert_eq!(
            EstoyEn::MiSala {
                gente: 255,
                juego: Some("\u{0}".into())
            }
            .presencia(),
            Presencia::Anfitrion {
                gente: 16,
                juego: None
            }
        );
    }

    #[test]
    fn direcciones_mentirosas() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let buenas = vec![ip("26.224.160.59"), ip("172.29.240.1"), ip("192.168.1.40")];
        assert_eq!(otras_limpias(buenas.clone()), Some(buenas.clone()));
        for mala in [
            "8.8.8.8",
            "127.0.0.1",
            "169.254.1.1",
            "224.0.2.60",
            "0.0.0.0",
            "255.255.255.255",
            "172.32.0.1",
            "100.128.0.1",
            "27.0.0.1",
        ] {
            let v = vec![buenas[0], ip(mala)];
            assert_eq!(otras_limpias(v), None, "{mala}");
        }
        assert_eq!(otras_limpias(vec![buenas[0]; 2]), None, "repetida");
        let muchas = |n: u32| (0..n).map(|n| Ipv4Addr::from((10 << 24) + n)).collect();
        assert!(otras_limpias(muchas(8)).is_some());
        assert!(otras_limpias(muchas(300)).is_none());

        let todas = |v: Vec<u8>| todas_limpias(v.into_iter().map(|l| (l, muchas(2))).collect());
        assert_eq!(todas(vec![1, 2, 9]).unwrap().len(), 3);
        assert!(todas(vec![1, 2, 2]).is_none() && todas(vec![0]).is_none());
        assert!(todas((1..=17).collect()).is_none());
        assert!(todas_limpias(vec![(1, buenas), (2, vec![ip("8.8.8.8")])]).is_none());
    }

    /// Una versión anterior no los conoce, los pasa por alto y entiende todo lo demás.
    #[test]
    fn los_mensajes_nuevos_van_al_final() {
        let numero = |m| postcard::to_allocvec(&m).unwrap()[0];
        assert_eq!(numero(MsjSala::Imagen([0; 32], vec![])), 13);
        assert_eq!(numero(MsjSala::TambienSoy(vec![])), 16);
        assert_eq!(numero(MsjSala::Tambien(vec![])), 17);
    }

    /// Lo más grande que manda el anfitrión cabe de sobra en un mensaje entre conocidos (256 KB).
    #[test]
    fn caben_en_un_mensaje() {
        let mut l = lista((1..=16).map(|n| ficha(n, n)).collect());
        let directas: Vec<std::net::SocketAddr> = (0..16)
            .map(|n| ([0x2001, 0xdb8, 0, 0, 0, 0, 0, n], 60000).into())
            .collect();
        let puente = format!("https://{}.org/", "a".repeat(180));
        for f in &mut l.gente {
            f.senas = Senas::inventadas(Llave::nueva().id(), Some(&puente), directas.clone());
            f.nombre = "ñ".repeat(24);
        }
        let largo = postcard::to_allocvec(&MsjSala::Lista(l)).unwrap().len();
        assert!((4096..64 << 10).contains(&largo), "{largo}");
    }
}
