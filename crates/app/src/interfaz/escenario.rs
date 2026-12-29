//! Del estado a la escena: quién se ve, dónde, cómo y con qué palabras. Es cálculo puro; `mundo.rs` lo lleva a la gráfica.
use super::sitios::{DESPIERTOS, DORMIDOS, FUERA, Fila, RADIO_MAS, Sitio};
use super::{
    identidad,
    palabras::{aloja, esta_listo, le_falta_red},
    partida,
};
use crate::piezas::Rotulo;
use comun::{
    Id,
    api::{Amigo, Camino, Conexion, Estado, Fase, Foto, Miembro, Presencia, Sala, Solicitud},
};
use eframe::egui::{Rect, Vec2};
use escena::{AGUA, AMBAR, Clave, TAN, YO};
use textos::Frases;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Quien {
    Yo,
    /// La burbuja «+».
    Mas,
    Persona(Id),
}
impl Quien {
    pub fn clave(self) -> Clave {
        match self {
            Quien::Yo => YO,
            Quien::Mas => 1,
            // Las llaves públicas son azar puro: ocho bytes sobran. El bit alto las aparta de las claves fijas.
            Quien::Persona(Id([a, b, c, d, e, f, g, h, ..])) => {
                u64::from_le_bytes([a, b, c, d, e, f, g, h]) | 1 << 63
            }
        }
    }
}

/// Para qué me busca alguien.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Llamada {
    Amistad,
    Invita,
    Toca,
    /// La cápsula de su burbuja, donde ya estoy.
    Comparte,
}

/// Lo que se ve de alguien en la orilla de su burbuja.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insignia {
    Listo,
    /// La partida es la suya.
    Aloja,
}
impl Insignia {
    /// Lo mismo para quien no la ve.
    pub fn dice(self, t: &Frases) -> &'static str {
        match self {
            Insignia::Listo => t.listo,
            Insignia::Aloja => t.aloja_la_partida,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Puesto {
    pub quien: Quien,
    pub foto: Option<Foto>,
    pub sitio: Sitio,
    pub brillo: f32,
    pub aro: f32,
    pub membrana: bool,
    /// Un amigo despierto que puedo arrastrar a mi burbuja.
    pub se_arrastra: bool,
    pub llama: Option<Llamada>,
    pub insignia: Option<Insignia>,
    pub clase: Rotulo,
    pub nombre: String,
    pub detalle: Option<String>,
    /// El detalle dice algo que hay que arreglar: se suelta al último.
    pub importa: bool,
    /// La cápsula que me comparte, si llama para eso.
    pub capsula: Option<String>,
    /// Su número, cuando hace falta para saber quién es: no es amigo mío, o alguien más se llama igual.
    pub numero: Option<String>,
    /// El detalle es ese número: no se puede omitir por falta de lugar.
    pub se_confunde: bool,
    /// Quiere que lo agregue y se llama como alguien que ya es mi amigo.
    pub repetido: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hebra {
    pub desde: Quien,
    pub hasta: Quien,
    pub fuerza: f32,
    pub trafico: f32,
    pub color: [f32; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Escenario {
    pub puestos: Vec<Puesto>,
    pub hebras: Vec<Hebra>,
    /// Mi burbuja, o la de quien me recibe, está abierta.
    pub abierta: bool,
    pub anillo: f32,
    /// Color y fuerza con que se tiñe la membrana.
    pub aviso: Option<([f32; 3], f32)>,
    /// Amigos que no cupieron en el mar.
    pub sobran: Vec<Id>,
}

/// Recuerda el lugar de cada quien entre una foto del estado y la siguiente.
#[derive(Default)]
pub struct Reparto {
    despiertos: Fila<8>,
    dormidos: Fila<6>,
    fuera: Fila<6>,
}

pub fn adentro(sala: &Sala) -> bool {
    sala.fase != Fase::Tocando
}

impl Reparto {
    /// `aspecto`: ancho entre alto de la ventana. En ventanas angostas todo se junta hacia el centro.
    pub fn acomodar(&mut self, e: &Estado, t: &Frases, aspecto: f32) -> Escenario {
        let mut r = match e.sala.as_ref().filter(|s| adentro(s)) {
            Some(s) => self.sala(e, s, t, aspecto),
            None => self.casa(e, t, aspecto),
        };
        for p in &mut r.puestos {
            let id = match p.quien {
                Quien::Yo => e.yo.id,
                Quien::Persona(id) => id,
                Quien::Mas => continue,
            };
            p.nombre = identidad::llamar(e, id, t);
            p.repetido = p.llama == Some(Llamada::Amistad) && identidad::como_un_amigo(e, id);
            if let Some(n) = identidad::si_se_confunde(e, id) {
                p.detalle = Some(n.clone());
                p.numero = Some(n);
                p.se_confunde = true;
            } else if p.llama.is_some()
                && !e.amigos.iter().any(|a| a.id == id)
                // Sin nombre, el número ya va en la frase.
                && identidad::nombre(e, id).is_some()
            {
                p.numero = identidad::numero(e, id);
            }
        }
        r
    }

    fn casa(&mut self, e: &Estado, t: &Frases, aspecto: f32) -> Escenario {
        let mut r = Escenario {
            anillo: if e.red == Conexion::Lista { 0.3 } else { 0. },
            ..Default::default()
        };
        let foto = Some(e.yo.foto.clone());
        r.puestos.push(Puesto {
            clase: Rotulo::Yo,
            foto,
            ..persona(Quien::Yo, sitio(0., 0.03, 0.120, 8.))
        });

        let anfitrion = e.sala.as_ref().map(|s| s.anfitrion);
        let quieren = llamadas(e, None);
        let despierto = |a: &&Amigo| a.presencia != Presencia::Dormido;
        let mut orden: Vec<Id> = quieren.iter().map(|q| q.0.de).collect();
        orden.extend(anfitrion);
        // Dos vueltas: primero quienes tienen su burbuja abierta.
        for abierta in [true, false] {
            let suya = |a: &&Amigo| matches!(a.presencia, Presencia::Anfitrion { .. }) == abierta;
            orden.extend(e.amigos.iter().filter(despierto).filter(suya).map(|a| a.id));
        }
        sin_repetir(&mut orden);
        let duermen: Vec<Id> = e
            .amigos
            .iter()
            .filter(|a| !despierto(a) && !orden.contains(&a.id))
            .map(|a| a.id)
            .collect();
        r.sobran = self.despiertos.repartir(&orden, DESPIERTOS.len() - 1);
        r.sobran
            .extend(self.dormidos.repartir(&duermen, DORMIDOS.len()));

        for (id, llamada) in quieren.iter().map(|q| (q.0.de, q.1)) {
            let Some(i) = self.despiertos.donde(id) else {
                continue;
            };
            let mut p = quien_llama(id, &quieren, DESPIERTOS[i]);
            let amigo = e.amigos.iter().find(|a| a.id == id);
            p.membrana = llamada == Llamada::Invita;
            p.detalle = amigo.and_then(|a| detalle(a, t));
            r.puestos.push(p);
        }
        for a in &e.amigos {
            if r.puestos.iter().any(|p| p.quien == Quien::Persona(a.id)) {
                continue;
            }
            if let Some(i) = self.despiertos.donde(a.id) {
                let mut p = amigo(a, DESPIERTOS[i], t);
                // Toqué su burbuja: se ve a quién espero.
                p.aro = if anfitrion == Some(a.id) { 0.8 } else { 0. };
                r.puestos.push(p);
            } else if let Some(i) = self.dormidos.donde(a.id) {
                r.puestos.push(amigo(a, DORMIDOS[i], t));
            }
        }
        if let Some(i) = self.despiertos.libre() {
            let nombre = match r.sobran.len() {
                0 => t.agregar.to_owned(),
                n => t.y_mas(n as u32),
            };
            let donde = Sitio {
                radio: RADIO_MAS,
                ..DESPIERTOS[i]
            };
            r.puestos.push(Puesto {
                foto: None,
                clase: Rotulo::Dormido,
                nombre,
                ..persona(Quien::Mas, donde)
            });
        }
        let k = (aspecto / 1.5).min(1.);
        for p in &mut r.puestos {
            p.sitio.lugar.0 *= k;
            p.sitio.radio *= k;
        }
        r
    }

    fn sala(&mut self, e: &Estado, s: &Sala, t: &Frases, aspecto: f32) -> Escenario {
        let mut r = Escenario {
            abierta: true,
            anillo: match s.fase {
                Fase::Abierta => 1.,
                Fase::SinTarjeta => 0.35,
                Fase::Reconectando => 0.12,
                _ => 0.5,
            },
            aviso: match s.fase {
                Fase::Reconectando => Some((AMBAR, 0.5)),
                _ if !s.tocando.is_empty() => Some((AGUA, 0.35)),
                _ => None,
            },
            ..Default::default()
        };
        let foto = Some(e.yo.foto.clone());
        let mucha = s.gente.len() > 7;
        let con_mas = s.soy_anfitrion && !mucha;
        let radio = if mucha { 0.064 } else { 0.078 };
        let insignia = |id, listo: bool| match aloja(s, id) {
            true => Some(Insignia::Aloja),
            false => listo.then_some(Insignia::Listo),
        };
        r.puestos.push(Puesto {
            foto,
            insignia: insignia(
                e.yo.id,
                partida::suyo(s, e.yo.id).map_or(s.listo, partida::esta_bien),
            ),
            ..persona(Quien::Yo, sitio(0., MIO.1, radio, 7.6))
        });
        let oferta = s.oferta.as_ref().filter(|o| !o.apartada);
        for (i, m) in s.gente.iter().enumerate() {
            let mut p = persona(Quien::Persona(m.id), arco(i, s.gente.len(), m, con_mas));
            p.foto = Some(m.foto.clone());
            // Tener abierto el emulador no es estar listo: manda lo que se ve en su sala.
            let suyo = partida::suyo(s, m.id);
            let listo = suyo.map_or(esta_listo(m), partida::esta_bien);
            p.insignia = insignia(m.id, listo && s.juego.is_some());
            p.importa = le_falta_red(m);
            p.detalle = match m.camino {
                Camino::Perdido => Some(t.sin_conexion.into()),
                Camino::Buscando => Some(t.conectando.into()),
                _ if p.importa => Some(t.le_falta_red.into()),
                _ => None,
            };
            if p.detalle.is_none()
                && let Some(suyo) = suyo.filter(|_| aloja(s, e.yo.id))
            {
                (p.detalle, p.importa) = partida::bajo_su_nombre(s, suyo, e.yo.id, t);
            }
            p.brillo = if m.camino == Camino::Perdido { 0. } else { 1. };
            if let Some(o) = oferta.filter(|o| o.de == m.id) {
                (p.llama, p.aro) = (Some(Llamada::Comparte), 1.);
                p.capsula = Some(o.nombre.clone());
            }
            r.puestos.push(p);
            r.hebras.extend(hebra(m, s.anfitrion));
        }
        let quieren = llamadas(e, Some(s));
        let dentro = |id: Id| s.gente.iter().any(|m| m.id == id);
        let mut orden: Vec<Id> = quieren.iter().map(|q| q.0.de).collect();
        orden.retain(|id| !dentro(*id));
        let libres = |a: &&Amigo| a.presencia != Presencia::Dormido && !dentro(a.id);
        orden.extend(e.amigos.iter().filter(libres).map(|a| a.id));
        sin_repetir(&mut orden);
        r.sobran = self.fuera.repartir(&orden, FUERA.len());
        for id in orden {
            let Some(i) = self.fuera.donde(id) else {
                continue;
            };
            let mut p = if quieren.iter().any(|q| q.0.de == id) {
                quien_llama(id, &quieren, FUERA[i])
            } else if let Some(a) = e.amigos.iter().find(|a| a.id == id) {
                amigo(a, FUERA[i], t)
            } else {
                continue;
            };
            p.se_arrastra &= s.soy_anfitrion;
            if s.invitados.contains(&id) && p.llama.is_none() {
                p.detalle = Some(t.invitado.into());
                p.aro = 0.45;
            }
            r.puestos.push(p);
        }
        if con_mas {
            r.puestos.push(Puesto {
                foto: None,
                clase: Rotulo::Dormido,
                nombre: t.invitar.into(),
                ..persona(
                    Quien::Mas,
                    // Arriba a la derecha; si alguien del arco le queda cerca, se arrima a la membrana.
                    match s.gente.len() {
                        0 | 1 | 3 => sitio(0.178, 0.186, 0.031, 7.9),
                        2 | 4 | 5 => sitio(0.190, 0.196, 0.026, 7.9),
                        _ => {
                            let (sen, cos) = (-20. - PASO_MAS / 2.).to_radians().sin_cos();
                            sitio(MIO.0 + 0.2 * cos, MIO.1 + 0.2 * sen, 0.026, 7.9)
                        }
                    },
                )
            });
        }
        // La burbuja grande se encoge antes que los amigos de fuera se salgan de la ventana.
        let (dentro, fuera) = ((aspecto / 1.25).min(1.), (aspecto / 1.5).min(1.));
        let de_fuera: Vec<Quien> = (0..FUERA.len())
            .filter_map(|i| self.fuera.en(i))
            .map(Quien::Persona)
            .collect();
        for p in &mut r.puestos {
            let (k, centro) = if de_fuera.contains(&p.quien) {
                (fuera, p.sitio.lugar.1)
            } else {
                (dentro, 0.02)
            };
            p.sitio.lugar.0 *= k;
            p.sitio.lugar.1 = centro + (p.sitio.lugar.1 - centro) * k;
            p.sitio.radio *= k;
        }
        r
    }
}

impl Escenario {
    /// Quienes duermen suben lo justo para que no los tape un aviso. `medida`: la de la ventana, en puntos.
    pub fn hacer_lugar(&mut self, aviso: Rect, medida: Vec2) {
        /// Lo que flotan de arriba abajo, y un poco de aire.
        const AIRE: f32 = 12.;
        let escala = medida.y / 2. / TAN;
        for p in &mut self.puestos {
            let (x, y) = p.sitio.lugar;
            let (x, r) = (medida.x / 2. + x * escala, p.sitio.radio * escala);
            let bajo = medida.y / 2. - y * escala + r + AIRE;
            let encima = x + r > aviso.left() && x - r < aviso.right();
            if p.clase == Rotulo::Dormido && p.quien != Quien::Mas && encima && bajo > aviso.top() {
                p.sitio.lugar.1 += (bajo - aviso.top()) / escala;
            }
        }
    }
}

/// Dónde estoy yo dentro de la burbuja abierta.
const MIO: (f32, f32) = (0., -0.025);
/// Los grados que ocupa «Invitar» cuando va en el arco.
const PASO_MAS: f32 = 30.;

const fn sitio(x: f32, y: f32, radio: f32, prof: f32) -> Sitio {
    Sitio {
        lugar: (x, y),
        radio,
        prof,
    }
}

/// El nombre de cada quien lo pone [`Reparto::acomodar`], en un solo lugar.
fn persona(quien: Quien, sitio: Sitio) -> Puesto {
    Puesto {
        quien,
        foto: None,
        sitio,
        brillo: 1.,
        aro: 0.,
        membrana: false,
        se_arrastra: false,
        llama: None,
        insignia: None,
        clase: Rotulo::Amigo,
        nombre: String::new(),
        detalle: None,
        importa: false,
        capsula: None,
        numero: None,
        se_confunde: false,
        repetido: false,
    }
}

fn amigo(a: &Amigo, sitio: Sitio, t: &Frases) -> Puesto {
    let duerme = a.presencia == Presencia::Dormido;
    Puesto {
        foto: Some(a.foto.clone()),
        brillo: if duerme { 0. } else { 1. },
        membrana: matches!(a.presencia, Presencia::Anfitrion { .. }),
        se_arrastra: !duerme,
        clase: if duerme {
            Rotulo::Dormido
        } else {
            Rotulo::Amigo
        },
        detalle: detalle(a, t),
        ..persona(Quien::Persona(a.id), sitio)
    }
}

/// Lo que se lee bajo el nombre de un amigo. De quien duerme no se dice nada: ya se ve.
pub fn detalle(a: &Amigo, t: &Frases) -> Option<String> {
    match &a.presencia {
        Presencia::Anfitrion { .. } => Some(t.en_su_burbuja.into()),
        Presencia::Jugando { juego: Some(j) } => Some(t.jugando_a(j)),
        _ => None,
    }
}

fn quien_llama(id: Id, quieren: &[(Solicitud, Llamada)], sitio: Sitio) -> Puesto {
    let radio = sitio.radio * 1.25;
    let mut p = persona(Quien::Persona(id), Sitio { radio, ..sitio });
    if let Some((s, llamada)) = quieren.iter().find(|q| q.0.de == id) {
        p.foto = Some(s.foto.clone());
        p.llama = Some(*llamada);
        p.aro = 1.;
    }
    p
}

/// Quienes esperan una respuesta mía, en orden de urgencia. Una sola llamada por persona.
pub fn llamadas(e: &Estado, sala: Option<&Sala>) -> Vec<(Solicitud, Llamada)> {
    let tocan = sala.into_iter().flat_map(|s| &s.tocando);
    let mut v: Vec<_> = tocan.map(|s| (s.clone(), Llamada::Toca)).collect();
    v.extend(e.invitaciones.iter().map(|i| {
        let s = Solicitud {
            de: i.de,
            nombre: i.nombre.clone(),
            numero: identidad::numero(e, i.de).unwrap_or_default(),
            foto: i.foto.clone(),
            cuando: i.cuando,
        };
        (s, Llamada::Invita)
    }));
    v.extend(e.solicitudes.iter().map(|s| (s.clone(), Llamada::Amistad)));
    let mut vistos = vec![];
    v.retain(|(s, _)| {
        let nuevo = !vistos.contains(&s.de);
        vistos.push(s.de);
        nuevo
    });
    v
}

fn sin_repetir(v: &mut Vec<Id>) {
    let mut vistos = vec![];
    v.retain(|id| {
        let nuevo = !vistos.contains(id);
        vistos.push(*id);
        nuevo
    });
}

/// El lugar de la persona `i` de `n` en el arco de arriba, de 200° a −20°. La distancia a mí dice el retraso: más cerca,
/// mejor. Con más de siete van dos arcos, uno detrás del otro.
fn arco(i: usize, n: usize, m: &Miembro, con_mas: bool) -> Sitio {
    let adelante = (n / 2).saturating_sub(1);
    let (i, cuantos, radio, cerca, lejos) = match n {
        0..=3 => (i, n, 0.055, 0.168, 0.212),
        4..=5 => (i, n, 0.055, 0.172, 0.208),
        6..=7 => (i, n, 0.046, 0.186, 0.212),
        // Se alternan los dos arcos hasta que se llena el de adelante, que es más corto.
        _ if i % 2 == 1 && i / 2 < adelante => (i / 2, adelante, 0.032, 0.140, 0.152),
        _ => (i - (i / 2).min(adelante), n - adelante, 0.034, 0.222, 0.232),
    };
    let tardanza = ((m.ms.unwrap_or(60) as f32 - 10.) / 140.).clamp(0., 1.);
    let d = cerca + (lejos - cerca) * tardanza;
    // Pocas personas no se van a las orillas del arco: se reparten alrededor de lo más alto.
    let paso = (220. / (cuantos.max(2) - 1) as f32).min(match cuantos {
        2 => 110.,
        3 => 74.,
        _ => 60.,
    });
    // Con seis o siete, «Invitar» es uno más del arco: se le abre lugar al final.
    let giro = if con_mas && n > 5 { PASO_MAS / 2. } else { 0. };
    let angulo = 90. + giro + paso * ((cuantos.max(1) - 1) as f32 / 2. - i as f32);
    let (sen, cos) = angulo.to_radians().sin_cos();
    let mut lugar = (MIO.0 + d * cos, MIO.1 + d * sen);
    if m.camino == Camino::Perdido {
        // Al filo de la membrana, en la misma dirección.
        let (x, y) = (lugar.0, lugar.1 - 0.02);
        let k = (0.292 - radio * 0.9) / x.hypot(y).max(0.01);
        lugar = (x * k, 0.02 + y * k);
    }
    Sitio {
        lugar,
        radio,
        prof: 8.,
    }
}

/// El hilo de luz hacia una persona. Por el anfitrión sale de él, no de mí.
fn hebra(m: &Miembro, anfitrion: Id) -> Option<Hebra> {
    let (desde, fuerza, color) = match m.camino {
        Camino::Directo => (Quien::Yo, 1., AGUA),
        Camino::Puente => (Quien::Yo, 1., AMBAR),
        Camino::Anfitrion => (Quien::Persona(anfitrion), 1., AGUA),
        Camino::Buscando => (Quien::Yo, 0.3, AGUA),
        Camino::Perdido => return None,
    };
    Some(Hebra {
        desde,
        hasta: Quien::Persona(m.id),
        fuerza,
        trafico: m.trafico,
        color,
    })
}

#[cfg(test)]
#[path = "escenario_pruebas.rs"]
mod pruebas;
