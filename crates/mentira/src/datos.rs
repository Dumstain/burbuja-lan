//! La gente, los juegos y las cápsulas de ejemplo. Todo inventado.
use comun::{
    Id,
    api::{
        Amigo, Capsula, ClaseCapsula, Figura, Foto, Hora, Idioma, Juego, Origen, Permiso,
        Presencia, Solicitud, Yo,
    },
    enlace,
};

/// El «ahora» de la escena en su segundo cero: 26 de diciembre de 2026.
pub(crate) const HORA_BASE: Hora = 1_798_300_000;

#[derive(Clone, Copy)]
pub(crate) struct Persona {
    pub nombre: &'static str,
    figura: Figura,
    semilla: u8,
    /// Ida y vuelta típica.
    pub ms: u32,
    /// Con esta persona no hay camino directo.
    pub puente: bool,
}

const fn persona(
    semilla: u8,
    nombre: &'static str,
    figura: Figura,
    ms: u32,
    puente: bool,
) -> Persona {
    Persona {
        nombre,
        figura,
        semilla,
        ms,
        puente,
    }
}

pub(crate) const MARISOL: Persona = persona(2, "Marisol", Figura::Margarita, 9, false);
pub(crate) const DIEGO: Persona = persona(3, "Diego", Figura::Pez, 42, false);
pub(crate) const VALENTINA: Persona = persona(4, "Valentina", Figura::Mariposa, 23, false);
pub(crate) const BRUNO: Persona = persona(5, "Bruno", Figura::Rana, 128, true);
pub(crate) const INES: Persona = persona(6, "Inés", Figura::Catarina, 67, false);
/// Todavía no es amigo: es quien manda la solicitud o contesta a un número nuevo.
pub(crate) const MATEO: Persona = persona(7, "Mateo", Figura::Medusa, 88, false);
pub(crate) const PERSONAS: [Persona; 6] = [MARISOL, DIEGO, VALENTINA, BRUNO, INES, MATEO];

/// Se llaman igual que dos amigos, y no son ellos.
pub(crate) const OTRA_MARISOL: Persona = persona(8, "Marisol", Figura::Nube, 51, false);
pub(crate) const OTRO_DIEGO: Persona = persona(9, "Diego", Figura::Pez, 60, false);
/// Con el nombre más largo que se permite.
pub(crate) const MAXIMILIANO: Persona =
    persona(10, "Maximiliano Alejandro R.", Figura::Hoja, 40, false);
/// Los que llenan una sala.
pub(crate) const GENTE: [Persona; 12] = [
    persona(20, "Regina", Figura::Globo, 12, false),
    persona(21, "Emiliano", Figura::Planeta, 35, false),
    persona(22, "Sofía", Figura::Hoja, 58, true),
    persona(23, "Leo", Figura::Nube, 81, false),
    persona(24, "Fernanda", Figura::Medusa, 104, false),
    persona(25, "Santiago", Figura::Gota, 127, false),
    persona(26, "Renata", Figura::Mariposa, 18, false),
    persona(27, "Iker", Figura::Rana, 41, true),
    persona(28, "Ximena", Figura::Tortuga, 64, false),
    persona(29, "Natalia", Figura::Catarina, 87, false),
    persona(30, "Andrés", Figura::Margarita, 110, false),
    persona(31, "Paola", Figura::Pez, 23, false),
];

/// Una cápsula que se lo pasa al juego de los invitados los mete directo en la partida.
pub(crate) const IP_DEL_ANFITRION: &str = "{ip_anfitrion}";

/// El juego de la burbuja de Valentina.
pub(crate) const JUEGO_DE_VALENTINA: &str = "Isla de Cubos";

pub(crate) fn id(semilla: u8) -> Id {
    Id(std::array::from_fn(|i| {
        semilla
            .wrapping_mul(37)
            .wrapping_add((i as u8).wrapping_mul(11))
    }))
}

/// 15 cifras y la verificadora de Luhn.
pub(crate) fn numero(semilla: u8) -> String {
    let cuerpo = format!(
        "{:015}",
        u64::from(semilla) * 382_610_947_205_113 % 1_000_000_000_000_000
    );
    ('0'..='9')
        .map(|v| format!("{cuerpo}{v}"))
        .find(|n| enlace::luhn(n))
        .unwrap_or_default()
}

/// `pase`: cambia cada vez que se renueva el enlace.
pub(crate) fn enlace_de_sala(yo: &Yo, pase: u32, idioma: Idioma) -> String {
    let pase = u128::from(pase).to_le_bytes();
    enlace::de_burbuja(&yo.id, &pase, &yo.nombre, &yo.foto, idioma)
}

pub(crate) fn yo() -> Yo {
    let (id, nombre) = (id(1), "Camila");
    let foto = Foto::Figura(Figura::Tortuga);
    Yo {
        id,
        nombre: nombre.into(),
        numero: numero(1),
        enlace: enlace::de_amistad(&id, nombre, &foto, Idioma::Es),
        foto,
        nacido: true,
    }
}

impl Persona {
    pub(crate) fn id(self) -> Id {
        id(self.semilla)
    }

    pub(crate) fn numero(self) -> String {
        numero(self.semilla)
    }

    pub(crate) fn foto(self) -> Foto {
        Foto::Figura(self.figura)
    }

    pub(crate) fn de(id: Id) -> Option<Persona> {
        PERSONAS
            .into_iter()
            .chain([OTRA_MARISOL, OTRO_DIEGO, MAXIMILIANO])
            .chain(GENTE)
            .find(|p| p.id() == id)
    }

    pub(crate) fn solicitud(self, cuando: Hora) -> Solicitud {
        Solicitud {
            de: self.id(),
            nombre: self.nombre.into(),
            numero: self.numero(),
            foto: self.foto(),
            cuando,
        }
    }

    pub(crate) fn como_amigo(self, presencia: Presencia) -> Amigo {
        let visto = match presencia {
            Presencia::Dormido => HORA_BASE - u64::from(self.semilla) * 3_700,
            _ => HORA_BASE,
        };
        Amigo {
            id: self.id(),
            nombre: self.nombre.into(),
            numero: self.numero(),
            foto: self.foto(),
            presencia,
            visto: Some(visto),
        }
    }
}

/// Dos despiertos, una anfitriona y dos dormidos.
pub(crate) fn amigos() -> Vec<Amigo> {
    let anfitriona = Presencia::Anfitrion {
        gente: 2,
        juego: Some(JUEGO_DE_VALENTINA.into()),
    };
    vec![
        MARISOL.como_amigo(Presencia::Despierto),
        DIEGO.como_amigo(Presencia::Despierto),
        VALENTINA.como_amigo(anfitriona),
        BRUNO.como_amigo(Presencia::Dormido),
        INES.como_amigo(Presencia::Dormido),
    ]
}

/// Identificador a partir de un nombre: minúsculas, cifras y guiones.
pub(crate) fn clave(nombre: &str) -> String {
    let s: String = nombre
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(40)
        .collect();
    let s = s
        .split('-')
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if s.is_empty() { "sin-nombre".into() } else { s }
}

pub(crate) fn juego(nombre: &str, origen: Origen) -> Juego {
    Juego {
        id: clave(nombre),
        nombre: nombre.into(),
        origen,
        imagen: None,
        capsula: None,
        usado: None,
    }
}

pub(crate) fn juegos() -> Vec<Juego> {
    let mut v = vec![
        juego("Carrera Lunar", Origen::Steam),
        juego(JUEGO_DE_VALENTINA, Origen::Mano),
        juego("Fortaleza Polar", Origen::Epic),
    ];
    v[0].capsula = Some("carrera-lunar".into());
    v[0].usado = Some(HORA_BASE - 90_000);
    v[1].usado = Some(HORA_BASE - 400_000);
    v
}

fn capsula(nombre: &str, resumen: &str, clase: ClaseCapsula, permisos: Vec<Permiso>) -> Capsula {
    Capsula {
        id: clave(nombre),
        nombre: nombre.into(),
        autor: "Comunidad de ejemplo".into(),
        version: "1.0.0".into(),
        resumen: resumen.into(),
        clase,
        permisos,
        incluida: false,
        programa: None,
    }
}

/// Los resúmenes sí se traducen; los nombres son nombres.
pub(crate) fn capsulas(en: bool) -> Vec<Capsula> {
    let dice = |es, ingles| if en { ingles } else { es };
    let mut receta = capsula(
        "Carrera Lunar",
        dice(
            "Carreras en la luna por LAN.",
            "Races on the moon over LAN.",
        ),
        ClaseCapsula::Receta,
        Vec::new(),
    );
    receta.autor = "Burbuja".into();
    receta.incluida = true;
    vec![
        receta,
        capsula(
            JUEGO_DE_VALENTINA,
            dice(
                "Enciende un servidor para construir juntos.",
                "Starts a server to build together.",
            ),
            ClaseCapsula::Servidor,
            vec![
                Permiso::Escuchar {
                    puertos: vec!["tcp/28900".into()],
                },
                Permiso::CodigoEncerrado,
                Permiso::Argumentos {
                    lineas: vec![format!("--unirse {IP_DEL_ANFITRION}")],
                },
            ],
        ),
        capsula(
            "Fortaleza Polar",
            dice(
                "Abre el servidor de la comunidad que ya tengas.",
                "Opens the community server you already have.",
            ),
            ClaseCapsula::Programa,
            vec![
                Permiso::Escuchar {
                    puertos: vec!["udp/27900".into()],
                },
                Permiso::AbrirPrograma {
                    nombre: "Servidor de la comunidad".into(),
                    busca: vec!["servidor.exe".into()],
                    linea: Some("--host {mi_ip} --puerto 27900".into()),
                },
            ],
        ),
    ]
}
