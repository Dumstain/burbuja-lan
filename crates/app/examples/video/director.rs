//! El motor que obedece al guion. La gente, los juegos y el escudo salen de una escena de `mentira`; lo que hace cada quien pasa
//! en el segundo que el guion manda. Lo que pide la interfaz se cumple aquí y queda anotado, para comprobar que los clics
//! sirvieron.
use anyhow::{Context, anyhow};
use comun::{
    Id as Persona,
    api::{
        Aloja, Amigo, Camino, Capsula, CapsulaEnSala, ClaseCapsula, Conexion, Entrada, Escudo,
        Estado, EstadoServidor, Fase, Foto, Idioma, Juego, JuegoEnSala, Miembro, Motor, Orden,
        Origen, Paso, Permiso, Presencia, Reparto, Respuesta, Resultado, Sala, Solicitud, Suceso,
        Yo,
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

/// Los juegos de los videos, en el orden de la hoja «Juegos». El primero es el que se juega: su cápsula lo abre ya conectado.
pub const JUEGOS: [(&str, &str, Origen); 4] = [
    ("left-4-dead-2", "Left 4 Dead 2", Origen::Steam),
    ("minecraft", "Minecraft", Origen::Mano),
    ("warcraft-iii", "Warcraft III", Origen::Mano),
    ("blur", "Blur", Origen::Mano),
];
pub const EL_JUEGO: (&str, &str) = (JUEGOS[0].0, JUEGOS[0].1);

/// La cápsula de la comunidad que sale de ejemplo en la página. Su archivo se llama igual, en minúsculas.
pub fn tanques(idioma: Idioma) -> &'static str {
    if idioma == Idioma::En {
        "Tanks"
    } else {
        "Tanques"
    }
}

/// La del video de presentación, que hizo Camila: `mods.burbuja`. El juego de quien la instala se llama igual: así lo reconoce el motor.
pub fn con_mods(idioma: Idioma) -> &'static str {
    if idioma == Idioma::En {
        "Modded Minecraft"
    } else {
        "Minecraft con mods"
    }
}

impl Director {
    /// Empieza en el estado de `base`, con los juegos de los videos y las portadas que se le den.
    pub fn nuevo(base: &dyn Motor, portadas: &[(&str, PathBuf)]) -> Director {
        let mut estado = (*base.estado()).clone();
        let en = en_ingles(&estado);
        estado.juegos = JUEGOS
            .iter()
            .enumerate()
            .map(|(i, (id, nombre, origen))| Juego {
                id: (*id).into(),
                nombre: (*nombre).into(),
                origen: *origen,
                imagen: None,
                // Con su cápsula llevarían un sello en la esquina, encima del nombre que trae la portada.
                capsula: None,
                usado: Some(1_798_200_000 - 90_000 * i as u64),
                carpetas: vec!["Juegos".into(), (*nombre).into()],
                falta: false,
            })
            .collect();
        poner_portadas(&mut estado, portadas);
        estado.capsulas = vec![receta(en)];
        if let Some(j) = estado.sala.as_mut().and_then(|s| s.juego.as_mut()) {
            (j.nombre, j.mio) = (EL_JUEGO.1.into(), Some(EL_JUEGO.0.into()));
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

    pub fn portadas(&self, cuales: &[(&str, PathBuf)]) {
        self.cambiar(|e, _| poner_portadas(e, cuales));
    }

    /// Una Burbuja recién bajada, sin ninguna cápsula, en la PC de quien juega Minecraft con mods.
    pub fn recien_bajada(&self) {
        self.cambiar(|e, _| {
            e.capsulas.clear();
            let suyo = e.juegos.iter_mut().filter(|j| j.id == "minecraft");
            suyo.for_each(|j| j.nombre = con_mods(e.ajustes.idioma).into());
        });
    }

    // --- La misma historia desde otra PC ---

    /// Quien mira es esa persona, y quien miraba pasa a ser una de sus amigas.
    pub fn soy(&self, nombre: &str) -> anyhow::Result<()> {
        self.cambiar(|e, _| {
            let a = e.amigos.iter_mut().find(|a| a.nombre == nombre);
            let a = a.with_context(|| format!("no hay nadie que se llame {nombre}"))?;
            let mia = Yo {
                id: a.id,
                nombre: a.nombre.clone(),
                foto: a.foto.clone(),
                numero: a.numero.clone(),
                ..e.yo.clone()
            };
            let yo = std::mem::replace(&mut e.yo, mia);
            (a.id, a.nombre, a.foto, a.numero) = (yo.id, yo.nombre, yo.foto, yo.numero);
            a.presencia = Presencia::Despierto;
            Ok(())
        })
    }

    /// El enlace a la burbuja de esa persona, como lo recibe quien mira.
    pub fn enlace_de(&self, nombre: &str) -> anyhow::Result<String> {
        let de = self.quien(nombre)?;
        let e = self.estado();
        let a = e.amigos.iter().find(|a| a.id == de);
        let foto = a.map(|a| a.foto.clone()).unwrap_or_default();
        Ok(enlace(&de, nombre, &foto, e.ajustes.idioma))
    }

    /// Voy entrando a la burbuja de esa persona, donde ya están los demás.
    pub fn voy_con(&self, nombre: &str, estan: &[&str]) -> anyhow::Result<()> {
        let de = self.quien(nombre)?;
        let gente = estan.iter().map(|n| self.quien(n));
        let gente = gente.collect::<anyhow::Result<Vec<_>>>()?;
        self.cambiar(|e, _| {
            abrir_sala(e);
            if let Some(s) = &mut e.sala {
                (s.soy_anfitrion, s.enlace, s.fase) = (false, None, Fase::Entrando);
                (s.anfitrion, s.nombre_anfitrion) = (de, nombre.into());
            }
            // Quienes ya estaban no se anuncian.
            for id in [de].into_iter().chain(gente) {
                meter(e, &mut vec![], id);
            }
            if let Some(m) = e.sala.as_mut().and_then(|s| s.gente.first_mut()) {
                m.anfitrion = true;
            }
        });
        Ok(())
    }

    /// Ya estoy adentro, con camino directo a todos.
    pub fn llegue(&self) {
        self.cambiar(|e, _| {
            if let Some(s) = &mut e.sala {
                s.fase = Fase::Abierta;
                s.gente.iter_mut().for_each(|m| m.camino = Camino::Directo);
            }
        });
    }

    /// Quien abrió la burbuja eligió el juego y ya estamos todos listos. Con su cápsula instalada, entro directo.
    pub fn eligieron(&self) {
        self.cambiar(|e, _| {
            let Some(s) = &mut e.sala else { return };
            let mut juego = en_sala(EL_JUEGO.1.into(), Some(EL_JUEGO.0.into()));
            juego.capsula = Some(EL_JUEGO.0.into());
            (s.juego, s.listo, s.puedo_alojar) = (Some(juego), true, true);
            s.capsula = Some(CapsulaEnSala {
                id: EL_JUEGO.0.into(),
                nombre: EL_JUEGO.1.into(),
                pasos: vec![],
                entrada: Entrada::Directa,
                servidor: None,
                registro: vec![],
                reparto: None,
            });
            let anfitrion = s.anfitrion;
            let otros = s.gente.iter_mut().filter(|m| m.id != anfitrion);
            otros.for_each(|m| m.listo = true);
        });
    }

    /// Quien abrió la burbuja aloja la partida, y ya se puede entrar.
    pub fn empiezan(&self) {
        self.cambiar(|e, s| {
            let Some(sala) = &mut e.sala else { return };
            aloja(sala, s, sala.anfitrion, true);
            if let Some(j) = &mut sala.juego {
                j.en_marcha = true;
                s.push(Suceso::AJugar);
            }
        });
    }

    /// El juego que se mandó abrir en esta PC ya se ve.
    pub fn abrio(&self) {
        self.cambiar(|e, _| {
            let Some(sala) = &mut e.sala else { return };
            if let Some(j) = &mut sala.juego {
                (j.abriendo, j.abierto) = (false, true);
            }
            // Si la alojo yo, con eso los demás ya pueden entrar.
            sala.aloja.iter_mut().for_each(|a| a.lista = true);
        });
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

    /// Dice que sí a la cápsula que se compartió.
    pub fn acepta(&self, nombre: &str) -> anyhow::Result<()> {
        let id = self.quien(nombre)?;
        self.cambiar(|e, _| {
            let c = e.sala.as_mut().and_then(|s| s.capsula.as_mut());
            let r = c.and_then(|c| c.reparto.as_mut().filter(|r| r.ofrecida));
            r.context("nadie ha compartido una cápsula")?
                .tienen
                .push(id);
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
                    let sala = e.sala.as_mut()?;
                    (sala.juego, sala.puedo_alojar) = (Some(en_sala(nombre, mio)), true);
                }
                Orden::Jugar | Orden::Alojar => {
                    let sala = e.sala.as_mut()?;
                    if sala.aloja.is_none() {
                        aloja(sala, s, e.yo.id, false);
                    }
                    let j = sala.juego.as_mut()?;
                    (j.en_marcha, j.abriendo) = (true, true);
                    s.push(Suceso::AJugar);
                }
                Orden::MirarCapsula(ruta) => {
                    return Some(Ok(Respuesta::Capsula {
                        capsula: capsula(ruta, e.ajustes.idioma),
                        ya_la_tengo: false,
                        juegos: vec![],
                    }));
                }
                Orden::InstalarCapsula(ruta) => e.capsulas.push(capsula(ruta, e.ajustes.idioma)),
                Orden::UsarCapsula { id, .. } => {
                    let puesta =
                        poner_capsula(e.capsulas.iter().find(|c| c.id == *id)?, en_ingles(e));
                    let mio = e.juegos.iter().find(|j| j.nombre == puesta.nombre);
                    let mio = mio.map_or(id, |j| &j.id).clone();
                    let sala = e.sala.as_mut()?;
                    let mut juego = en_sala(puesta.nombre.clone(), Some(mio));
                    juego.capsula = Some(id.clone());
                    (sala.juego, sala.capsula) = (Some(juego), Some(puesta));
                    sala.puedo_alojar = true;
                }
                Orden::CompartirCapsula => {
                    let puesta = e.sala.as_mut()?.capsula.as_mut()?;
                    puesta.reparto.as_mut()?.ofrecida = true;
                }
                Orden::PonerFigura(f) => e.yo.foto = Foto::Figura(*f),
                // Lo que sigue a un enlace lo lleva el guion.
                Orden::BuscarJuegos | Orden::Ajustar(_) | Orden::AbrirEnlace(_) => {}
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

fn enlace(de: &Persona, nombre: &str, foto: &Foto, idioma: Idioma) -> String {
    comun::enlace::de_burbuja(de, &[7; 16], nombre, foto, idioma)
}

fn poner_portadas(e: &mut Estado, cuales: &[(&str, PathBuf)]) {
    for j in &mut e.juegos {
        let suya = cuales.iter().find(|p| p.0 == j.id);
        j.imagen = suya.map(|p| p.1.clone());
    }
}

fn abrir_sala(e: &mut Estado) {
    if e.sala.is_some() {
        return;
    }
    e.red = Conexion::Lista;
    let suyo = enlace(&e.yo.id, &e.yo.nombre, &e.yo.foto, e.ajustes.idioma);
    e.sala = Some(Sala {
        anfitrion: e.yo.id,
        nombre_anfitrion: e.yo.nombre.clone(),
        soy_anfitrion: true,
        fase: Fase::Abierta,
        mi_ip: Some(Ipv4Addr::new(192, 168, 77, 1)),
        gente: vec![],
        tocando: vec![],
        invitados: vec![],
        enlace: Some(suyo),
        juego: None,
        aloja: None,
        puedo_alojar: false,
        cierra_para_alojar: false,
        listo: false,
        escudo: Escudo::default(),
        capsula: None,
        oferta: None,
        ocultando_ip: false,
        piloto: None,
    });
}

fn aloja(sala: &mut Sala, s: &mut Vec<Suceso>, quien: Persona, lista: bool) {
    (sala.aloja, sala.puedo_alojar) = (Some(Aloja { quien, lista }), false);
    s.push(Suceso::Aloja(quien));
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
        "Marisol" | "Camila" => 9,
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
        puente_mas_rapido: false,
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

/// La receta de [`EL_JUEGO`] que viene con Burbuja, con lo que dice de sí misma.
fn receta(en: bool) -> Capsula {
    Capsula {
        id: EL_JUEGO.0.into(),
        nombre: EL_JUEGO.1.into(),
        autor: "Burbuja".into(),
        version: "1.0.0".into(),
        resumen: if en {
            "Campaigns against the infected, on the PC of whoever opens the match. Not yet tested between two PCs. For everyone else, the game opens already connected."
        } else {
            "Campañas contra infectados, en la PC de quien abre la partida. Sin probar todavía entre dos PC. A los demás el juego se les abre ya conectado."
        }
        .into(),
        clase: ClaseCapsula::Receta,
        permisos: vec![],
        directa: true,
        falta_juego: false,
        incluida: true,
        programa: None,
    }
}

/// Lo que trae el archivo que se suelta en la ventana. No se abre: los de estos videos solo tienen nombre.
fn capsula(ruta: &Path, idioma: Idioma) -> Capsula {
    let (en, archivo) = (idioma == Idioma::En, ruta.file_stem().unwrap_or_default());
    let con_servidor = archivo != "mods";
    let nombre = if con_servidor { tanques } else { con_mods };
    let base = Capsula {
        id: archivo.to_string_lossy().into(),
        nombre: nombre(idioma).into(),
        autor: "Camila".into(),
        version: "1.0.0".into(),
        resumen: if en {
            "Which mods to add and how to join."
        } else {
            "Qué mods poner y cómo entrar."
        }
        .into(),
        clase: ClaseCapsula::Receta,
        // Por donde Minecraft avisa que hay un mundo abierto en LAN.
        permisos: vec![Permiso::Escuchar {
            puertos: vec!["udp/4445".into()],
        }],
        directa: false,
        falta_juego: false,
        incluida: false,
        programa: None,
    };
    if !con_servidor {
        return base;
    }
    Capsula {
        autor: "Lucio".into(),
        version: "1.2.0".into(),
        resumen: if en {
            "Tank battles for up to eight people."
        } else {
            "Batallas de tanques, hasta ocho personas."
        }
        .into(),
        clase: ClaseCapsula::Servidor,
        permisos: vec![
            Permiso::Escuchar {
                puertos: vec!["udp/27900".into()],
            },
            Permiso::CodigoEncerrado,
        ],
        ..base
    }
}

fn poner_capsula(c: &Capsula, en: bool) -> CapsulaEnSala {
    let n = &c.nombre;
    let con_servidor = c.clase == ClaseCapsula::Servidor;
    let pasos = match (con_servidor, en) {
        (true, true) => [
            format!("Open {n} and go to Multiplayer, LAN."),
            "Pick the match called Burbuja. Everyone sees it.".into(),
        ],
        (true, false) => [
            format!("Abre {n} y entra a Multijugador, LAN."),
            "Elige la partida que se llama Burbuja. La ven todos.".into(),
        ],
        (false, true) => [
            "Add the same mods, on the same version of the game.".into(),
            "Enter your world, press Esc and open it to LAN.".into(),
        ],
        (false, false) => [
            "Pon los mismos mods, en la misma versión del juego.".into(),
            "Entra a tu mundo, pulsa Esc y ábrelo en LAN.".into(),
        ],
    };
    CapsulaEnSala {
        id: c.id.clone(),
        nombre: n.clone(),
        pasos: pasos
            .map(|texto| Paso {
                texto,
                copiar: None,
                a_mano: false,
            })
            .into(),
        entrada: Entrada::PorPasos,
        servidor: con_servidor.then_some(EstadoServidor::Encendiendo),
        registro: vec![],
        // Las que vienen con Burbuja no se comparten: ya las tienen todos.
        reparto: (!c.incluida).then(Reparto::default),
    }
}
