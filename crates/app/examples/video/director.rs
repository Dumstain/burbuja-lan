//! El motor que obedece al guion. La gente, los juegos y el escudo salen de una escena de `mentira`; lo que hace cada quien pasa
//! en el segundo que el guion manda. Lo que pide la interfaz se cumple aquí y queda anotado, para comprobar que los clics
//! sirvieron.
use anyhow::{Context, anyhow};
use comun::{
    Id as Persona,
    api::{
        Amigo, Camino, Capsula, CapsulaEnSala, ClaseCapsula, Conexion, Entrada, Escudo, Estado,
        EstadoServidor, Fase, Foto, Idioma, JuegoEnSala, Miembro, Motor, Orden, Paso, Permiso,
        Presencia, Respuesta, Resultado, Sala, Solicitud, Suceso,
    },
};
use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
};

struct Dentro {
    estado: Estado,
    foto: Arc<Estado>,
    sucesos: Vec<Suceso>,
    ordenes: Vec<Orden>,
    /// Los amigos que todavía no salen.
    fuera: Vec<Amigo>,
    /// Quien espera saber si lo oyeron.
    saludo: Option<Sender<Resultado>>,
    /// Órdenes que este motor no sabe cumplir: el guion está mal.
    raras: Vec<Orden>,
}

pub struct Director(Mutex<Dentro>);

/// Cómo se llama en ese idioma uno de los juegos inventados.
pub fn juego(nombre: &str, idioma: Idioma) -> &str {
    match nombre {
        _ if idioma != Idioma::En => nombre,
        "Carrera Lunar" => "Moon Race",
        "Isla de Cubos" => "Cube Island",
        "Fortaleza Polar" => "Polar Fortress",
        "Tanques" => "Tanks",
        _ => nombre,
    }
}

impl Director {
    /// Empieza en el estado de `base`, con las portadas que se le den.
    pub fn nuevo(base: &dyn Motor, portadas: &[(&str, PathBuf)]) -> Director {
        let mut estado = (*base.estado()).clone();
        let idioma = estado.ajustes.idioma;
        for c in &mut estado.capsulas {
            c.nombre = juego(&c.nombre, idioma).to_owned();
        }
        for j in &mut estado.juegos {
            let suya = portadas.iter().find(|p| p.0 == j.nombre);
            j.imagen = suya.map(|p| p.1.clone());
            j.nombre = juego(&j.nombre, idioma).to_owned();
        }
        Director(Mutex::new(Dentro {
            foto: Arc::new(estado.clone()),
            estado,
            sucesos: vec![],
            ordenes: vec![],
            fuera: vec![],
            saludo: None,
            raras: vec![],
        }))
    }

    fn abrir(&self) -> MutexGuard<'_, Dentro> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Cambia el estado como el motor de verdad: una foto nueva con otra versión.
    pub fn cambiar<R>(&self, f: impl FnOnce(&mut Estado, &mut Vec<Suceso>) -> R) -> R {
        let d = &mut *self.abrir();
        let r = f(&mut d.estado, &mut d.sucesos);
        d.estado.version += 1;
        d.foto = Arc::new(d.estado.clone());
        r
    }

    pub fn quien(&self, nombre: &str) -> anyhow::Result<Persona> {
        let d = self.abrir();
        let a = d.estado.amigos.iter().find(|a| a.nombre == nombre);
        a.map(|a| a.id)
            .with_context(|| format!("no hay ningún amigo que se llame {nombre}"))
    }

    /// Falla si la interfaz pidió algo que el guion no esperaba.
    pub fn revisar(&self) -> anyhow::Result<()> {
        match self.abrir().raras.first() {
            Some(o) => Err(anyhow!(
                "la interfaz pidió algo que no está en el guion: {o:?}"
            )),
            None => Ok(()),
        }
    }

    pub fn pidieron(&self, cual: fn(&Orden) -> bool) -> bool {
        self.abrir().ordenes.iter().any(cual)
    }

    // --- Lo que hace la gente ---

    /// Deja el mar sin nadie. Cada quien vuelve con [`Director::aparecer`].
    pub fn esconder(&self) {
        let todos = self.cambiar(|e, _| std::mem::take(&mut e.amigos));
        self.abrir().fuera = todos;
    }

    /// Sale dormido, como una boya.
    pub fn aparecer(&self, nombre: &str) -> anyhow::Result<()> {
        let mut a = {
            let fuera = &mut self.abrir().fuera;
            let i = fuera.iter().position(|a| a.nombre == nombre);
            fuera.remove(i.with_context(|| format!("{nombre} no estaba escondido"))?)
        };
        a.presencia = Presencia::Dormido;
        self.cambiar(|e, _| e.amigos.push(a));
        Ok(())
    }

    pub fn presencia(&self, nombre: &str, p: Presencia) -> anyhow::Result<()> {
        let id = self.quien(nombre)?;
        self.cambiar(|e, s| {
            if p != Presencia::Dormido {
                s.push(Suceso::Desperto(id));
            }
            for a in e.amigos.iter_mut().filter(|a| a.id == id) {
                a.presencia = p.clone();
            }
        });
        Ok(())
    }

    /// Entra a mi burbuja. Su hilo se enciende en [`Director::enlazar`].
    pub fn entrar(&self, nombre: &str) -> anyhow::Result<()> {
        let id = self.quien(nombre)?;
        self.cambiar(|e, s| meter(e, s, id));
        Ok(())
    }

    /// Ya hay camino directo.
    pub fn enlazar(&self, nombre: &str) -> anyhow::Result<()> {
        self.miembro(nombre, |m| {
            m.camino = Camino::Directo;
        })
    }

    pub fn listo(&self, nombre: &str) -> anyhow::Result<()> {
        self.miembro(nombre, |m| m.listo = true)
    }

    fn miembro(&self, nombre: &str, f: impl FnOnce(&mut Miembro)) -> anyhow::Result<()> {
        let id = self.quien(nombre)?;
        self.cambiar(|e, _| {
            let s = e.sala.as_mut();
            let m = s.and_then(|s| s.gente.iter_mut().find(|m| m.id == id));
            m.map(f)
                .with_context(|| format!("{nombre} no está en la burbuja"))
        })
    }

    pub fn toca(&self, nombre: &str) -> anyhow::Result<()> {
        let id = self.quien(nombre)?;
        self.cambiar(|e, s| {
            let a = e
                .amigos
                .iter()
                .find(|a| a.id == id)
                .context("no es amigo")?;
            let sala = e.sala.as_mut().context("no hay burbuja que tocar")?;
            sala.tocando.push(Solicitud {
                de: id,
                nombre: a.nombre.clone(),
                numero: a.numero.clone(),
                foto: a.foto.clone(),
                cuando: 0,
            });
            s.push(Suceso::Toco(id));
            Ok(())
        })
    }

    pub fn dice(&self, nombre: &str, es: &str, en: &str) -> anyhow::Result<()> {
        let de = self.quien(nombre)?;
        self.cambiar(|e, s| {
            let texto = if en_ingles(e) { en } else { es }.to_owned();
            s.push(Suceso::Dijo { de, texto });
        });
        Ok(())
    }

    /// Cuánto juego corre por los hilos, de 0 a 1. Respira distinto con cada quien.
    pub fn trafico(&self, cuanto: f32, t: f64) {
        self.cambiar(|e, _| {
            let gente = e.sala.iter_mut().flat_map(|s| &mut s.gente);
            for (i, m) in gente.enumerate() {
                let vaiven = (t * (2.1 + 0.4 * i as f64) + i as f64 * 2.).sin() as f32;
                m.trafico = cuanto * (0.86 + 0.14 * vaiven);
            }
        });
    }

    /// Contesta al saludo que mandó «Probar la red».
    pub fn oyeron(&self) -> anyhow::Result<()> {
        let d = &mut *self.abrir();
        let sala = d.estado.sala.as_ref().context("no hay sala")?;
        let todos = sala.gente.iter().map(|m| m.id).collect();
        let espera = d.saludo.take().context("nadie ha saludado todavía")?;
        espera
            .send(Ok(Respuesta::Oyeron(todos)))
            .context("ya nadie espera el saludo")
    }

    pub fn servidor_listo(&self) -> anyhow::Result<()> {
        self.cambiar(|e, _| {
            let c = e.sala.as_mut().and_then(|s| s.capsula.as_mut());
            c.context("no hay cápsula puesta")?.servidor = Some(EstadoServidor::Listo);
            Ok(())
        })
    }

    // --- Lo que pide la interfaz ---

    fn cumplir(&self, orden: &Orden) -> Option<Resultado> {
        self.cambiar(|e, s| {
            match orden {
                Orden::AbrirSala => abrir_sala(e),
                Orden::Invitar(id) => {
                    abrir_sala(e);
                    meter(e, s, *id);
                }
                Orden::ContestarToque { de, pasa: true } => meter(e, s, *de),
                Orden::ElegirJuego(id) => {
                    let j = e.juegos.iter().find(|j| j.id == *id)?;
                    let (nombre, mio) = (j.nombre.clone(), Some(j.id.clone()));
                    e.sala.as_mut()?.juego = Some(en_sala(nombre, mio));
                }
                Orden::Jugar => {
                    let j = e.sala.as_mut()?.juego.as_mut()?;
                    (j.en_marcha, j.abierto) = (true, true);
                    s.push(Suceso::AJugar);
                }
                Orden::MirarCapsula(ruta) => {
                    return Some(Ok(Respuesta::Capsula {
                        capsula: capsula(ruta, en_ingles(e)),
                        ya_la_tengo: false,
                    }));
                }
                Orden::InstalarCapsula(ruta) => e.capsulas.push(capsula(ruta, en_ingles(e))),
                Orden::UsarCapsula { id, .. } => {
                    let puesta =
                        poner_capsula(e.capsulas.iter().find(|c| c.id == *id)?, en_ingles(e));
                    let sala = e.sala.as_mut()?;
                    let mut juego = en_sala(puesta.nombre.clone(), Some(id.clone()));
                    juego.capsula = Some(id.clone());
                    (sala.juego, sala.capsula) = (Some(juego), Some(puesta));
                }
                Orden::BuscarJuegos | Orden::Ajustar(_) => {}
                _ => return None,
            }
            Some(Ok(Respuesta::Hecho))
        })
    }
}

impl Motor for Director {
    fn estado(&self) -> Arc<Estado> {
        self.abrir().foto.clone()
    }
    fn mandar(&self, orden: Orden) -> Receiver<Resultado> {
        let (dice, oye) = channel();
        self.abrir().ordenes.push(orden.clone());
        if orden == Orden::ProbarRed {
            self.abrir().saludo = Some(dice);
        } else if let Some(r) = self.cumplir(&orden) {
            let _ = dice.send(r);
        } else {
            self.abrir().raras.push(orden);
        }
        oye
    }
    fn sucesos(&self) -> Vec<Suceso> {
        std::mem::take(&mut self.abrir().sucesos)
    }
    fn imagen(&self, _: &Foto) -> Option<PathBuf> {
        None
    }
    fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
    fn apagar(&self) {}
}

fn en_ingles(e: &Estado) -> bool {
    e.ajustes.idioma == Idioma::En
}

fn abrir_sala(e: &mut Estado) {
    if e.sala.is_some() {
        return;
    }
    e.red = Conexion::Lista;
    e.sala = Some(Sala {
        anfitrion: e.yo.id,
        nombre_anfitrion: e.yo.nombre.clone(),
        soy_anfitrion: true,
        fase: Fase::Abierta,
        mi_ip: Some(Ipv4Addr::new(192, 168, 77, 1)),
        gente: vec![],
        tocando: vec![],
        invitados: vec![],
        enlace: None,
        juego: None,
        listo: false,
        escudo: Escudo::default(),
        capsula: None,
        ocultando_ip: false,
    });
}

fn meter(e: &mut Estado, s: &mut Vec<Suceso>, id: Persona) {
    let (Some(sala), Some(a)) = (&mut e.sala, e.amigos.iter_mut().find(|a| a.id == id)) else {
        return;
    };
    if sala.gente.iter().any(|m| m.id == id) {
        return;
    }
    sala.tocando.retain(|t| t.de != id);
    a.presencia = Presencia::Jugando { juego: None };
    let ms = match a.nombre.as_str() {
        "Marisol" => 9,
        "Valentina" => 23,
        "Diego" => 42,
        _ => 67,
    };
    sala.gente.push(Miembro {
        id,
        nombre: a.nombre.clone(),
        numero: a.numero.clone(),
        foto: a.foto.clone(),
        ip: Ipv4Addr::new(192, 168, 77, sala.gente.len() as u8 + 2),
        anfitrion: false,
        camino: Camino::Buscando,
        oculta: false,
        ms: Some(ms),
        trafico: 0.,
        con_tarjeta: true,
        listo: false,
        jugando: false,
    });
    s.push(Suceso::Entro(id));
}

fn en_sala(nombre: String, mio: Option<String>) -> JuegoEnSala {
    JuegoEnSala {
        nombre,
        mio,
        capsula: None,
        en_marcha: false,
        abriendo: false,
        abierto: false,
    }
}

/// Lo que trae el archivo que se suelta en la ventana. No se abre: el de este video solo tiene nombre.
fn capsula(ruta: &Path, en: bool) -> Capsula {
    let nombre = ruta.file_stem().unwrap_or_default().to_string_lossy();
    Capsula {
        id: nombre.to_lowercase(),
        nombre: nombre.into(),
        autor: "Lucio".into(),
        version: "1.2.0".into(),
        resumen: if en {
            "A server for tank battles, for up to eight people."
        } else {
            "Un servidor para batallas de tanques, hasta ocho personas."
        }
        .into(),
        clase: ClaseCapsula::Servidor,
        permisos: vec![
            Permiso::Escuchar {
                puertos: vec!["udp/27900".into()],
            },
            Permiso::CodigoEncerrado,
        ],
        incluida: false,
        programa: None,
    }
}

fn poner_capsula(c: &Capsula, en: bool) -> CapsulaEnSala {
    let n = &c.nombre;
    let pasos = if en {
        [
            format!("Open {n} and go to Multiplayer, LAN."),
            "Pick the match called Burbuja. Everyone in the bubble sees it.".into(),
        ]
    } else {
        [
            format!("Abre {n} y entra a Multijugador, LAN."),
            "Elige la partida que se llama Burbuja. La ven todos los de la burbuja.".into(),
        ]
    };
    CapsulaEnSala {
        id: c.id.clone(),
        nombre: n.clone(),
        pasos: pasos
            .map(|texto| Paso {
                texto,
                copiar: None,
            })
            .into(),
        entrada: Entrada::PorPasos,
        servidor: Some(EstadoServidor::Encendiendo),
        registro: vec![],
    }
}
