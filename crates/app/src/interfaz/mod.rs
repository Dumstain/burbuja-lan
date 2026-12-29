//! Todas las pantallas, sobre las piezas y la escena. No sabe si hay ventana: la usan igual la aplicación y el estudio.
//!
//! En cada vuelta la aplicación llama a [`Interfaz::logica`] (también con la ventana guardada) y, si se ve, a
//! [`Interfaz::cuadro`]. Aquí está lo que pasa; cómo se ve está en `pantalla.rs`.
mod acomodo;
pub mod caras;
mod escenario;
mod figuras;
mod hojas;
pub(crate) mod horizonte;
mod identidad;
mod mandados;
mod momento;
mod mundo;
mod nacer;
mod noticias;
mod novedad;
pub(crate) mod palabras;
mod pantalla;
mod partida;
pub(crate) mod portada;
mod quitar;
mod rotulos;
mod sala;
pub mod servicios;
mod sitios;
mod soltados;
mod soltando;
mod version;
mod vista;

pub use hojas::Hoja;

use crate::piezas::{Avisos, Clase, Hojas, capsula};
use caras::Caras;
use comun::{
    Id as Persona,
    api::{
        Ajustes, CapsulaEnSala, ClaseCapsula, Codigo, Estado, Fase, Motor, Orden, Permiso,
        Problema, Respuesta, Resultado, Suceso,
    },
    enlace::Enlace,
};
use eframe::egui::{Context, Rect, Vec2, ViewportCommand};
use escenario::adentro;
use hojas::{Memoria, Origen, PorAgregar, PorEncender, PorInstalar, PorPreguntar};
use mandados::{Asunto, Mandados, traer_juego};
use momento::Vuelo;
use mundo::Mundo;
use nacer::Nacer;
use noticias::{Pregunta, Recientes};
use novedad::Novedad;
use partida::Sigue;
use quitar::Quitando;
use sala::Decir;
use servicios::{AlCerrar, Copia, Servicios};
use soltados::Fila;
use soltando::Soltando;
use sonido::Sonido;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
};
use textos::Frases;
use version::Relevo;
use vista::{ParaQue, Pedido};

/// Lo que un problema se queda en el estado después de decirlo.
const OLVIDA: f64 = 8.;
pub struct Interfaz {
    motor: Arc<dyn Motor>,
    servicios: Box<dyn Servicios>,
    caras: Caras,
    avisos: Avisos,
    hojas: Hojas<Hoja>,
    memoria: Memoria,
    mandados: Mandados,
    /// Respuestas que abren una hoja y llegaron con una pregunta puesta: esperan a que se conteste.
    por_abrir: Vec<(Asunto, Respuesta)>,
    /// Los archivos que todavía no se miran.
    fila: Fila,
    /// Las cápsulas que alguien trae arrastrando.
    soltando: Soltando,
    mundo: Mundo,
    nacer: Option<Nacer>,
    decir: Decir,
    eligiendo: Option<(ParaQue, Receiver<PathBuf>)>,
    /// Lo que se hará cuando lea el aviso de confianza.
    por_confianza: Vec<Pedido>,
    /// Un enlace de fuera que todavía no se pregunta. Si llegan varios, espera el último.
    enlace: Option<String>,
    /// El número de quien mandó el enlace, que se está calculando.
    numero_del_enlace: Option<Receiver<String>>,
    relevo: Relevo,
    novedad: Novedad,
    /// Quienes tocaron la membrana, para que ondule en el siguiente cuadro.
    golpes: Vec<Persona>,
    /// Qué suena y de qué lado: -1 izquierda, 1 derecha.
    sonidos: Vec<(Sonido, f32)>,
    recientes: Recientes,
    /// Quién aloja sin que su juego conteste todavía, y desde cuándo.
    creando: Option<(Persona, f64)>,
    /// Podía alojar la última vez que la burbuja estuvo entera.
    podia: bool,
    /// La cápsula que se acaba de usar, camino a la pastilla.
    vuelo: Option<Vuelo>,
    atencion: bool,
    /// Lo que pregunta el aviso que está puesto, y lo que ya contestó.
    pregunta: Option<Pregunta>,
    contestadas: Vec<Pregunta>,
    /// Quienes me pidieron la cápsula de mi burbuja.
    piden: Vec<Pregunta>,
    /// Cómo está la copia del menú Inicio.
    copia: Copia,
    quitando: Quitando,
    /// Desde fuera pidieron la pregunta para quitar Burbuja, y todavía no sale.
    por_quitarse: bool,
    /// El estado que se está enseñando.
    visto: Arc<Estado>,
    olvidar_problema: Option<f64>,
    /// Pedí salir: que la burbuja reviente no es noticia.
    me_salgo: bool,
    instalar: bool,
}

impl Interfaz {
    pub fn nueva(motor: Arc<dyn Motor>, servicios: Box<dyn Servicios>, caras: Caras) -> Self {
        let e = motor.estado();
        // Un problema que ya estaba también se dice: para la persona es nuevo.
        let visto = Arc::new(Estado {
            problema: None,
            ..(*e).clone()
        });
        Interfaz {
            nacer: (!e.yo.nacido).then(|| Nacer::nuevo(e.yo.foto.clone())),
            copia: servicios.copia(),
            motor,
            servicios,
            caras,
            avisos: Avisos::default(),
            hojas: Hojas::default(),
            memoria: Memoria::default(),
            mandados: Mandados::default(),
            por_abrir: vec![],
            fila: Fila::default(),
            soltando: Soltando::default(),
            mundo: Mundo::default(),
            decir: Decir::default(),
            eligiendo: None,
            por_confianza: vec![],
            enlace: None,
            numero_del_enlace: None,
            relevo: Relevo::default(),
            novedad: Novedad::default(),
            golpes: vec![],
            sonidos: vec![],
            recientes: Recientes::default(),
            creando: None,
            podia: false,
            vuelo: None,
            atencion: false,
            pregunta: None,
            contestadas: vec![],
            piden: vec![],
            quitando: Quitando::default(),
            por_quitarse: false,
            visto,
            olvidar_problema: None,
            me_salgo: false,
            instalar: false,
        }
    }

    // --- Lo que la aplicación pregunta ---

    pub fn ajustes(&self) -> &Ajustes {
        &self.visto.ajustes
    }
    pub fn frases(&self) -> &'static Frases {
        textos::para(self.visto.ajustes.idioma)
    }
    pub fn frase(&self) -> String {
        palabras::frase(&self.visto, self.frases())
    }
    /// El juego de la sala está abierto en esta PC.
    pub fn jugando(&self) -> bool {
        let juego = self.visto.sala.as_ref().and_then(|s| s.juego.as_ref());
        juego.is_some_and(|j| j.abierto)
    }
    /// Lo que hay que tocar en este cuadro, y de qué lado.
    pub fn sonidos(&mut self) -> Vec<(Sonido, f32)> {
        std::mem::take(&mut self.sonidos)
    }
    /// Alguien me busca. Se pregunta una vez.
    pub fn atencion(&mut self) -> bool {
        std::mem::take(&mut self.atencion)
    }

    // --- Lo que llega de fuera ---

    /// Un enlace que abrió el sistema. Nunca hace nada solo: se pregunta en una hoja, y si todavía no hay nombre, después.
    pub fn enlace_de_fuera(&mut self, texto: String) {
        let abierta = self.hojas.cual() == Some(&Hoja::EnlaceDeFuera);
        let ya = abierta
            && self
                .memoria
                .enlace
                .as_ref()
                .is_some_and(|p| p.texto == texto);
        if !ya {
            self.enlace = Some(texto);
        }
    }

    /// Pregunta por encender ese programa para una cápsula, enseñando antes la orden exacta.
    pub fn preguntar_programa(&mut self, capsula: String, ruta: PathBuf) {
        self.elegido(ParaQue::Programa(capsula), ruta);
    }

    fn elegido(&mut self, que: ParaQue, ruta: PathBuf) {
        let (orden, asunto) = match que {
            ParaQue::MiFoto => (Orden::PonerFoto(ruta), Asunto::Nada),
            ParaQue::Capsula => (
                Orden::MirarCapsula(ruta.clone()),
                Asunto::MirarCapsula(ruta),
            ),
            ParaQue::Programa(id) => (
                Orden::MirarPrograma {
                    id: id.clone(),
                    programa: ruta.clone(),
                },
                Asunto::MirarPrograma { id, ruta },
            ),
            ParaQue::Juego => traer_juego(ruta, None, None),
            ParaQue::Mover(id) => traer_juego(ruta, None, Some(id)),
            // Mientras lo elegía pudo salir de la burbuja.
            ParaQue::DelEmulador(..) if !partida::hay_piloto(&self.visto) => return,
            ParaQue::DelEmulador(_, sigue) => {
                (Orden::ElegirArchivo(ruta), Asunto::ElegirArchivo(sigue))
            }
        };
        self.mandados.mandar(&*self.motor, orden, asunto);
    }

    // --- Cada vuelta ---

    /// Atiende lo que pasó desde la última vez. No dibuja: sirve también con la ventana guardada. `ahora` es la hora de
    /// `ctx.time()` puesta al día: con la ventana guardada, esa se queda en el último cuadro.
    pub fn logica(&mut self, ctx: &Context, ahora: f64) {
        // Quien aprieta despacio también toca. Aquí nada se hace dejando el dedo puesto.
        ctx.options_mut(|o| o.input_options.max_click_duration = f64::INFINITY);
        // El motor publica la foto y luego los sucesos y lo que contesta: pedidos al revés, la foto nunca es más vieja que ellos.
        let respuestas = self.mandados.recoger();
        let sucesos = self.motor.sucesos();
        let e = self.motor.estado();
        let t = textos::para(e.ajustes.idioma);
        // De la misma persona suena lo primero: que ya son amigos dice más que verla despertar.
        let (despiertan, primero): (Vec<_>, Vec<_>) = sucesos
            .into_iter()
            .partition(|s| matches!(s, Suceso::Desperto(_)));
        for s in primero.into_iter().chain(despiertan) {
            self.paso(ctx, ahora, s, &e, t);
        }
        self.cambio(ctx, ahora, &e, t);
        self.visto = e;
        let aloja = self.visto.sala.as_ref().and_then(|s| s.aloja);
        let espero = aloja.filter(|a| !a.lista).map(|a| a.quien);
        self.creando = espero.map(|quien| match self.creando {
            Some(ya) if ya.0 == quien => ya,
            _ => (quien, ahora),
        });
        self.podia = match &self.visto.sala {
            Some(s) if s.fase == Fase::Reconectando => self.podia,
            s => s.as_ref().is_some_and(|s| s.puedo_alojar),
        };
        for (asunto, r) in respuestas {
            self.contesto(ctx, asunto, r);
        }
        while !self.por_abrir.is_empty() && self.puede_preguntar() {
            let (asunto, r) = self.por_abrir.remove(0);
            self.cumplio(ctx, asunto, r);
        }
        if let Some((que, canal)) = &self.eligiendo {
            match canal.try_recv() {
                Ok(ruta) => {
                    let que = que.clone();
                    self.eligiendo = None;
                    match que {
                        ParaQue::Capsula | ParaQue::Juego => self.formar(ctx, que, ruta, false),
                        que => self.elegido(que, ruta),
                    }
                }
                Err(TryRecvError::Disconnected) => self.eligiendo = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Mientras el motor la mira se abre el vidrio: la hoja de una cápsula sale con todo.
        let mira = |a: &Asunto| matches!(a, Asunto::MirarCapsula(_) | Asunto::MirarOferta);
        if self.mandados.alguno(mira) {
            capsula::preparar(ctx);
        }
        self.atender_novedad(ahora);
        // Antes que pasar a la nueva: un enlace sin contestar se iría con esta.
        self.preguntar_enlace(ctx);
        self.preguntar_version(ctx);
        self.atender_fila(ctx);
        self.preguntar_quitar(ctx);
        self.atender_quitar(ctx, ahora);
    }

    fn quejarse(&mut self, ctx: &Context, dice: &str) {
        self.sonidos.push((Sonido::Error, 0.));
        self.avisos.decir(ctx, dice, Clase::Mal);
    }

    fn contesto(&mut self, ctx: &Context, asunto: Asunto, r: Resultado) {
        let t = self.frases();
        let agrega = matches!(asunto, Asunto::AgregarJuego(_) | Asunto::MoverJuego { .. });
        let r = match r {
            Ok(r) => r,
            Err(p) if asunto == Asunto::Agregar => {
                self.memoria.agregar.queja = Some(t.problema(&p));
                self.sonidos.push((Sonido::Error, 0.));
                return;
            }
            // No falló nada: alguien llegó antes y mi botón ya entra con esa persona, o mi juego se movió y ya pregunta dónde está.
            Err(p)
                if p.codigo == Codigo::YaAlojan || p.codigo == Codigo::JuegoNoEsta && !agrega =>
            {
                return self.avisos.decir(ctx, t.problema(&p), Clase::Normal);
            }
            Err(p) => {
                if let (Asunto::UsarCapsula, Some(v)) = (&asunto, &mut self.vuelo) {
                    v.falla(ctx.time());
                }
                if let Asunto::Decir(texto) = asunto {
                    self.decir.devolver(texto);
                }
                return self.quejarse(ctx, &t.problema(&p));
            }
        };
        if self.pisa_una_pregunta(&asunto, &r) {
            // Pedido dos veces, se pregunta una.
            self.por_abrir.retain(|(a, _)| *a != asunto);
            self.por_abrir.push((asunto, r));
        } else {
            self.cumplio(ctx, asunto, r);
        }
    }

    /// Esa respuesta abre una hoja donde hay una pregunta que todavía no se contesta. La que contesta a la pregunta puesta sí
    /// la releva.
    fn pisa_una_pregunta(&self, asunto: &Asunto, r: &Respuesta) -> bool {
        let (cual, m) = (self.hojas.cual(), &self.memoria);
        let suya = match (asunto, r) {
            (Asunto::InstalarCapsula(ruta) | Asunto::MirarCapsula(ruta), _) => {
                let puesta = m.por_instalar.as_ref().and_then(|p| p.ruta());
                cual == Some(&Hoja::InstalarCapsula) && puesta == Some(ruta)
            }
            (Asunto::MirarOferta, _) => false,
            (Asunto::MirarPrograma { id, .. }, _) => {
                let puesta = m.por_encender.as_ref().map(|p| &p.id);
                cual == Some(&Hoja::ProgramaCapsula) && puesta == Some(id)
            }
            (
                Asunto::AgregarJuego(ruta) | Asunto::MoverJuego { ruta, .. },
                Respuesta::Argumentos { .. },
            ) => {
                let puesta = m.por_agregar.as_ref().map(|p| &p.ruta);
                cual == Some(&Hoja::Atajo) && puesta == Some(ruta)
            }
            _ => return false,
        };
        !suya && !self.puede_preguntar()
    }

    fn cumplio(&mut self, ctx: &Context, asunto: Asunto, r: Respuesta) {
        match (asunto, r) {
            (Asunto::Agregar, _) => {
                self.memoria.agregar.texto.clear();
                self.memoria.agregar.queja = None;
            }
            (
                asunto @ (Asunto::MirarCapsula(_) | Asunto::MirarOferta),
                Respuesta::Capsula {
                    capsula,
                    ya_la_tengo,
                    juegos,
                },
            ) => {
                if ya_la_tengo {
                    return self.ver_de_cerca(ctx, capsula.id, true);
                }
                let oferta = self.visto.sala.as_ref().and_then(|s| s.oferta.as_ref());
                let de = match (asunto, oferta) {
                    (Asunto::MirarCapsula(ruta), _) => Origen::Archivo(ruta),
                    (_, Some(o)) => Origen::Amigo(o.de),
                    // Ya no la comparte: no hay por qué preguntar.
                    _ => return,
                };
                let mut mias = self.visto.capsulas.iter();
                let reemplaza = mias.find(|c| c.id == capsula.id);
                self.memoria.por_instalar = Some(PorInstalar {
                    de,
                    reemplaza: reemplaza.cloned(),
                    capsula,
                    juegos,
                });
                self.abrir(ctx, Hoja::InstalarCapsula);
            }
            (Asunto::InstalarCapsula(ruta), _) => {
                let suya = self.memoria.por_instalar.as_ref();
                match suya.filter(|p| p.ruta() == Some(&ruta)) {
                    Some(p) => self.ver_de_cerca(ctx, p.capsula.id.clone(), false),
                    None => self.ver_capsulas(ctx),
                }
            }
            (Asunto::InstalarOferta, _) => self.volar_la_de_un_amigo(ctx),
            (Asunto::MirarPrograma { id, ruta }, Respuesta::Programa { orden }) => {
                let nombre = self.nombre_del_programa(&id);
                self.memoria.por_encender = Some(PorEncender {
                    id,
                    nombre,
                    ruta,
                    orden,
                });
                self.abrir(ctx, Hoja::ProgramaCapsula);
            }
            (Asunto::ElegirArchivo(sigue), _) if sigue.en_pie(&self.visto) => {
                let (orden, asunto) = match sigue {
                    Sigue::Alojar => (Orden::Alojar, Asunto::Alojar),
                    _ => (Orden::Jugar, Asunto::Nada),
                };
                self.mandar(orden, asunto);
            }
            (Asunto::ProbarRed, Respuesta::Oyeron(quienes)) => {
                self.memoria.escudo.oyeron = Some(quienes);
            }
            // Un acceso directo que trae más que el programa: no se guarda nada hasta que lo lea y diga que sí.
            (Asunto::AgregarJuego(ruta), Respuesta::Argumentos { linea }) => {
                let mueve = None;
                self.memoria.por_agregar = Some(PorAgregar { ruta, linea, mueve });
                self.abrir(ctx, Hoja::Atajo);
            }
            (Asunto::MoverJuego { id, ruta }, Respuesta::Argumentos { linea }) => {
                let mueve = Some(id);
                self.memoria.por_agregar = Some(PorAgregar { ruta, linea, mueve });
                // Contestada, se regresa a la hoja de ese juego.
                match self.hojas.cual() {
                    Some(Hoja::UnJuego) => self.preguntar(ctx, Hoja::Atajo),
                    _ => self.abrir(ctx, Hoja::Atajo),
                }
            }
            (Asunto::AgregarJuego(_), Respuesta::Agregado(id)) => self.usar_juego_nuevo(ctx, id),
            (Asunto::MoverJuego { id, .. }, Respuesta::Agregado(nuevo)) => {
                self.se_mudo(ctx, &id, nuevo);
            }
            (Asunto::AgregarJuego(_) | Asunto::MoverJuego { .. }, otra) => {
                tracing::warn!("no se esperaba esa respuesta al agregar un juego: {otra:?}");
                self.fallo_interno(ctx);
            }
            _ => {}
        }
    }

    fn ver_capsulas(&mut self, ctx: &Context) {
        self.memoria.juegos.en_capsulas(true);
        self.abrir(ctx, Hoja::Juegos);
    }
    /// Una mía, con las demás debajo. `ya_la_tenia`: se quiso instalar otra vez.
    fn ver_de_cerca(&mut self, ctx: &Context, id: String, ya_la_tenia: bool) {
        self.ver_capsulas(ctx);
        // Si es la única, la pestaña ya es su hoja.
        let hay_otras = self.visto.capsulas.iter().any(|c| c.id != id);
        (self.memoria.de_cerca, self.memoria.ya_la_tenia) = (Some(id), ya_la_tenia);
        if hay_otras {
            self.preguntar(ctx, Hoja::UnaCapsula);
        }
    }

    fn nombre_del_programa(&self, id: &str) -> String {
        let Some(c) = self.visto.capsulas.iter().find(|c| c.id == id) else {
            return String::new();
        };
        let programa = c.permisos.iter().find_map(|p| match p {
            Permiso::AbrirPrograma { nombre, .. } => Some(nombre),
            _ => None,
        });
        programa.unwrap_or(&c.nombre).clone()
    }

    /// Si ese de los míos ya es el de la sala.
    fn es_el_de_la_sala(&self, id: &str) -> bool {
        let puesto = self.visto.sala.as_ref().and_then(|s| s.juego.as_ref());
        puesto.is_some_and(|j| j.mio.as_deref() == Some(id))
    }

    /// Su hoja sigue siendo la suya. Si es el de la sala, ya se contestó dónde estaba y no hay más que ver.
    fn se_mudo(&mut self, ctx: &Context, id: &str, nuevo: String) {
        let abierta = self.hojas.cual() == Some(&Hoja::UnJuego);
        if abierta && self.es_el_de_la_sala(&nuevo) {
            self.hojas.podar(|_| false);
            self.hojas.cerrar(ctx);
        }
        let elegido = &mut self.memoria.juegos.elegido;
        if elegido.as_deref() == Some(id) {
            *elegido = Some(nuevo);
        }
    }

    /// Un juego recién agregado con una sala abierta es el de la sala, igual que si se tocara su portada.
    fn usar_juego_nuevo(&mut self, ctx: &Context, id: String) {
        let sala = self.visto.sala.as_ref();
        if sala.is_some_and(|s| s.soy_anfitrion || s.juego.is_some()) {
            // Si tomó el lugar del que estaba, la partida sigue como iba.
            if !self.es_el_de_la_sala(&id) {
                self.mandar(Orden::ElegirJuego(id), Asunto::Nada);
            }
            // Quien lo agregó desde una cápsula se queda viéndola: pasa sola a «En tu burbuja».
            let en_capsulas = self.memoria.juegos.viendo_capsulas();
            if self.hojas.cual() == Some(&Hoja::Juegos) && !en_capsulas {
                self.hojas.cerrar(ctx);
            }
        }
    }

    /// Las preguntas que nadie pidió en ese momento van de una en una: relevar la que está abierta haría contestar por algo
    /// que nadie leyó. Y con la anterior ya ida: que es otra se tiene que notar.
    fn puede_preguntar(&self) -> bool {
        !self.hojas.cual().is_some_and(Hoja::pregunta) && !self.hojas.se_va()
    }

    fn preguntar_enlace(&mut self, ctx: &Context) {
        if let Some(canal) = &self.numero_del_enlace {
            let llego = canal.try_recv();
            if llego != Err(TryRecvError::Empty) {
                self.numero_del_enlace = None;
                if let Some(p) = &mut self.memoria.enlace {
                    (p.numero, p.calculando) = (llego.ok(), false);
                }
            }
        }
        if self.nacer.is_some() || !self.puede_preguntar() {
            return;
        }
        let Some(texto) = self.enlace.take() else {
            return;
        };
        let leido = Enlace::leer(&texto).map_err(|_| Codigo::EnlaceNoSirve);
        match leido.and_then(|e| self.por_preguntar(texto, e)) {
            Ok(p) => {
                self.memoria.enlace = Some(p);
                self.abrir(ctx, Hoja::EnlaceDeFuera);
            }
            Err(codigo) => {
                let p = Problema::nuevo(codigo);
                self.quejarse(ctx, &self.frases().problema(&p));
            }
        }
    }

    /// Lo que hay que saber para preguntar por un enlace, o por qué no hace falta ni preguntar.
    fn por_preguntar(&mut self, texto: String, enlace: Enlace) -> Result<PorPreguntar, Codigo> {
        let e = &self.visto;
        let (de, cifras) = match &enlace {
            Enlace::Amistad(de) | Enlace::Burbuja { de, .. } => (Some(*de), None),
            Enlace::Numero(n) => {
                let suyo = e.amigos.iter().find(|a| a.numero == *n);
                (suyo.map(|a| a.id), Some(n.clone()))
            }
        };
        let amigo = e.amigos.iter().any(|a| Some(a.id) == de);
        if de == Some(e.yo.id) || cifras.as_ref() == Some(&e.yo.numero) {
            return Err(Codigo::EresTu);
        }
        if amigo && !matches!(enlace, Enlace::Burbuja { .. }) {
            return Err(Codigo::YaSonAmigos);
        }
        let falta = de.filter(|de| !amigo && identidad::numero(e, *de).is_none());
        self.numero_del_enlace = falta.map(|de| self.servicios.numero_de(de));
        Ok(PorPreguntar {
            texto,
            enlace,
            de,
            numero: cifras,
            calculando: falta.is_some(),
        })
    }

    // --- Cumplir ---

    /// Abre una hoja que no salió de un botón, o releva a la que esté abierta.
    pub fn abrir(&mut self, ctx: &Context, hoja: Hoja) {
        if self.hojas.cual().is_some() {
            return self.pasar(ctx, hoja);
        }
        let abajo = ctx.viewport_rect().center_bottom() - Vec2::new(0., 60.);
        self.desplegar(ctx, hoja, Rect::from_center_size(abajo, Vec2::ZERO));
    }

    /// Releva a la hoja abierta. La nueva todavía no la lee nadie.
    fn pasar(&mut self, ctx: &Context, hoja: Hoja) {
        self.memoria.desde = None;
        self.hojas.pasar(ctx, hoja);
    }

    /// Igual, pero desde ella se regresa a la que estaba.
    fn preguntar(&mut self, ctx: &Context, hoja: Hoja) {
        self.memoria.desde = None;
        self.hojas.preguntar(ctx, hoja);
    }

    fn desplegar(&mut self, ctx: &Context, hoja: Hoja, desde: Rect) {
        let antes = self.hojas.cual().copied();
        self.hojas.abrir(ctx, hoja, desde);
        if self.hojas.cual() != antes.as_ref() {
            self.memoria.desde = None;
            self.sonidos.push((Sonido::Hoja, 0.));
        }
    }

    fn mandar(&mut self, orden: Orden, asunto: Asunto) {
        self.me_salgo |= orden == Orden::Salir;
        self.mandados.mandar(&*self.motor, orden, asunto);
    }

    /// La que voy a usar en mi burbuja sale volando de su hoja a la pastilla. La que ya está puesta no va a ningún lado.
    fn volar(&mut self, ctx: &Context, id: &str) {
        let sala = self.visto.sala.as_ref().filter(|s| adentro(s));
        let otra = |c: &CapsulaEnSala| c.id != id;
        if sala.is_some_and(|s| s.capsula.as_ref().is_none_or(otra)) {
            let enciende = self.hojas.cual() == Some(&Hoja::ProgramaCapsula);
            let ensena = enciende.then_some(ClaseCapsula::Programa);
            let (vidrio, antes) = (self.memoria.vidrio.as_ref(), self.visto.clone());
            self.vuelo = Some(Vuelo::nuevo(ctx, id, vidrio, ensena, antes));
        }
    }

    /// La que acepté: la hoja se cierra, porque ya no hay nada que preguntar, y su vidrio va a la pastilla del juego, que ya está puesta.
    fn volar_la_de_un_amigo(&mut self, ctx: &Context) {
        let suya = self.memoria.por_instalar.as_ref();
        let Some(p) = suya.filter(|p| matches!(p.de, Origen::Amigo(_))) else {
            return;
        };
        let puesta = self.visto.sala.as_ref().and_then(|s| s.capsula.as_ref());
        let vuela = puesta.is_some_and(|c| c.id == p.capsula.id);
        let abierta = self.hojas.cual() == Some(&Hoja::InstalarCapsula);
        if vuela && (abierta || self.hojas.se_va()) {
            let (c, vidrio) = (&p.capsula, self.memoria.vidrio.as_ref());
            let vuelo = Vuelo::nuevo(ctx, &c.id, vidrio, Some(c.clase), self.visto.clone());
            self.vuelo = Some(vuelo.corta());
        }
        if abierta {
            self.hojas.cerrar(ctx);
        }
    }

    /// Manda lo que me mete a una burbuja o, la primera vez, abre antes el aviso. Dice si lo abrió.
    fn con_confianza(&mut self, ctx: &Context, ordenes: Vec<Orden>) -> bool {
        if !self.visto.ajustes.leyo_confianza {
            let luego = |o| Pedido::Orden(o, Asunto::Nada);
            self.por_confianza = ordenes.into_iter().map(luego).collect();
            self.abrir(ctx, Hoja::AntesDeEmpezar);
            return true;
        }
        for o in ordenes {
            self.mandar(o, Asunto::Nada);
        }
        false
    }

    fn cumplir(&mut self, ctx: &Context, pedidos: Vec<Pedido>) {
        // Abrir otra hoja manda sobre cerrar aquella de donde salió.
        let mut releva = false;
        for p in pedidos {
            match p {
                Pedido::Orden(o, a) => {
                    if let (Orden::UsarCapsula { id, .. }, Asunto::UsarCapsula) = (&o, &a) {
                        self.volar(ctx, id);
                    }
                    self.mandar(o, a);
                }
                Pedido::ConConfianza(ordenes) => releva |= self.con_confianza(ctx, ordenes),
                Pedido::EntrarA { orden, de } => {
                    if palabras::lo_que_dejo(&self.visto, de, self.frases()).is_some() {
                        self.memoria.por_entrar = Some((orden, de));
                        self.abrir(ctx, Hoja::DejarBurbuja);
                        releva = true;
                    } else {
                        releva |= self.con_confianza(ctx, vec![orden]);
                    }
                }
                Pedido::Relevar => self.relevo = Relevo::Contesto(true),
                Pedido::Entendido => {
                    let ajustes = Ajustes {
                        leyo_confianza: true,
                        ..self.visto.ajustes.clone()
                    };
                    self.mandar(Orden::Ajustar(ajustes), Asunto::Nada);
                    let luego = std::mem::take(&mut self.por_confianza);
                    self.cumplir(ctx, luego);
                    self.hojas.cerrar(ctx);
                }
                Pedido::Abrir(h, desde) => self.desplegar(ctx, h, desde),
                Pedido::ElegirJuego(desde) => {
                    self.memoria.juegos.en_capsulas(false);
                    self.desplegar(ctx, Hoja::Juegos, desde);
                    if let Some(j) = palabras::perdido(&self.visto) {
                        self.memoria.juegos.elegido = Some(j.id.clone());
                        self.preguntar(ctx, Hoja::UnJuego);
                    }
                    releva = true;
                }
                Pedido::Pasar(h) => self.pasar(ctx, h),
                Pedido::Preguntar(h) => self.preguntar(ctx, h),
                Pedido::Regresar(foco) => {
                    let (e, mandados, m) = (&self.visto, &self.mandados, &self.memoria);
                    self.hojas.podar(|h| h.sigue(e, mandados, m));
                    if !self.hojas.regresar(ctx, foco) {
                        self.hojas.cerrar(ctx);
                    }
                }
                Pedido::Cerrar if !releva => self.hojas.cerrar(ctx),
                Pedido::Cerrar => {}
                // Primero se lee el aviso, y luego se busca el archivo.
                Pedido::Elegir(_) if !self.por_confianza.is_empty() => self.por_confianza.push(p),
                Pedido::Elegir(que) => {
                    if self.eligiendo.is_none() {
                        let t = self.frases();
                        let titulo = match &que {
                            ParaQue::MiFoto => t.nacer_foto.into(),
                            ParaQue::Juego => t.agregar_juego.into(),
                            ParaQue::Mover(id) => {
                                let suyo = self.visto.juegos.iter().find(|j| j.id == *id);
                                t.donde_esta(suyo.map_or("", |j| &j.nombre))
                            }
                            ParaQue::Capsula => t.instalar_capsula.into(),
                            ParaQue::Programa(_) => String::from(t.encender),
                            ParaQue::DelEmulador(..) => t.cual_es_tu_juego.into(),
                        };
                        let canal = self.servicios.elegir(que.clase(&self.visto), &titulo);
                        self.eligiendo = Some((que, canal));
                    }
                }
                Pedido::Quitar { perfil } => self.quitarse(perfil),
                Pedido::BorrarPerfil => {
                    self.servicios.al_cerrar(AlCerrar::BorrarPerfil);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Pedido::Instalar => self.instalarse(ctx),
                Pedido::Licencias => {
                    if let Err(e) = self.servicios.abrir_licencias() {
                        tracing::warn!("no se pudieron abrir las licencias: {e:#}");
                        self.fallo_interno(ctx);
                    }
                }
            }
        }
    }

    fn fallo_interno(&mut self, ctx: &Context) {
        let p = Problema::nuevo(Codigo::Interno);
        self.quejarse(ctx, &self.frases().problema(&p));
    }

    /// Deja esta Burbuja en el menú Inicio, o cambia la que había.
    fn instalarse(&mut self, ctx: &Context) {
        if let Err(e) = self.servicios.instalar() {
            tracing::warn!("no se pudo dejar en el menú: {e:#}");
            self.fallo_interno(ctx);
        }
        self.copia = self.servicios.copia();
    }

    /// Los archivos que alguien trae arrastrando se reciben en toda la ventana: se ve en el borde.
    fn invita_a_soltar(&self, ctx: &Context) -> bool {
        ctx.input(|i| !i.raw.hovered_files.is_empty())
    }
}

#[cfg(all(test, feature = "completa"))]
mod de_verdad;
#[cfg(test)]
mod pruebas;
