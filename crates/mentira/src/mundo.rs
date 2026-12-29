//! Lo que el motor de mentira sabe, y lo que pasa dentro de una sala.
use crate::{
    agenda::{Accion, Agenda},
    capsulas,
    datos::{self, HORA_BASE, Persona},
    piloto,
};
use comun::{
    Id,
    api::{
        Aloja, Camino, Capsula, CapsulaEnSala, ClaseCapsula, Entrada, Escudo, Estado,
        EstadoServidor, Fase, Hora, Idioma, JuegoEnSala, Miembro, Motivo, Paso, Permiso, Presencia,
        Puerta, Reparto, Sala, Suceso,
    },
};
use std::{collections::HashMap, net::Ipv4Addr, path::PathBuf, sync::Arc, time::Duration};

#[derive(Default)]
pub(crate) struct Mundo {
    /// Lo que se está cambiando; `foto` es lo último publicado.
    pub estado: Estado,
    pub foto: Arc<Estado>,
    pub ahora: Duration,
    pub agenda: Agenda,
    pub sucesos: Vec<Suceso>,
    pub hay_novedad: bool,
    pub fotos: HashMap<[u8; 32], PathBuf>,
    /// Dónde está cada juego que agregó la persona.
    pub archivos: HashMap<String, PathBuf>,
    /// El último octeto de cada quien: se conserva si sale y vuelve.
    octetos: HashMap<Id, u8>,
    pub fin_guion: Duration,
    /// Cuándo dije lo último que todavía cuenta para «Espera un momento».
    pub dichos: Vec<Duration>,
    pub enlaces: u32,
    /// El juego de la sala lo puso la cápsula y la persona no lo ha elegido.
    pub juego_de_capsula: bool,
    /// La cápsula de la sala, entera: también la que solo tiene quien abrió la burbuja.
    pub capsula: Option<Capsula>,
    /// Cómo se llama el archivo que elegí para el emulador.
    pub archivo_de_juego: Option<String>,
    /// La última cápsula que se miró: solo esa se puede instalar. Sin ruta, es la que me ofrecen.
    pub mirada: Option<(Option<PathBuf>, Capsula)>,
}

impl Mundo {
    /// Al cambiar de escena, la pantalla tiene que notar que el estado es otro.
    pub(crate) fn heredar(&mut self, anterior: &Mundo) {
        self.estado.version = anterior.estado.version + 1;
        self.foto = anterior.foto.clone();
    }

    pub(crate) fn publicar(&mut self) {
        self.respirar();
        self.deducir();
        if self.estado != *self.foto {
            self.estado.version = self.estado.version.max(self.foto.version) + 1;
            self.foto = Arc::new(self.estado.clone());
            self.hay_novedad = true;
        }
    }

    pub(crate) fn suceder(&mut self, suceso: Suceso) {
        self.sucesos.push(suceso);
        self.hay_novedad = true;
    }

    pub(crate) fn hora(&self) -> Hora {
        HORA_BASE + self.ahora.as_secs()
    }

    pub(crate) fn en_ingles(&self) -> bool {
        // `Auto` es español: leer el idioma de la PC haría que los videos salieran distintos en cada una.
        self.estado.ajustes.idioma == Idioma::En
    }

    pub(crate) fn dentro_de(&mut self, ms: u64, accion: Accion) {
        self.agenda
            .poner(self.ahora + Duration::from_millis(ms), accion);
    }

    pub(crate) fn avanzar(&mut self, cuanto: Duration) {
        let meta = self.ahora.saturating_add(cuanto);
        while let Some((cuando, accion)) = self.agenda.sacar_hasta(meta) {
            // Lo que esta acción programe se cuenta desde su hora, no desde el salto entero.
            self.ahora = self.ahora.max(cuando);
            self.hacer(accion);
        }
        self.ahora = meta;
    }

    /// Los pings y el tráfico se mueven solos; dependen solo de la hora, no de cuántos pasos se dieron.
    fn respirar(&mut self) {
        let t_ms = self.ahora.as_millis() as u64;
        let (lento, rapido) = ((t_ms / 500) as f64 * 0.5, (t_ms / 100) as f64 * 0.1);
        let oculta = self.estado.ajustes.ocultar_ip;
        let Some(sala) = &mut self.estado.sala else {
            return;
        };
        let jugando = sala.juego.as_ref().is_some_and(|j| j.en_marcha);
        for (i, m) in sala.gente.iter_mut().enumerate() {
            if matches!(m.camino, Camino::Buscando | Camino::Perdido) {
                (m.ms, m.trafico) = (None, 0.0);
                continue;
            }
            let p = Persona::de(m.id);
            let mut base = f64::from(p.map_or(50, |p| p.ms));
            if oculta && p.is_some_and(|p| !p.puente) {
                base += 60.0;
            }
            let i = i as f64;
            let vaiven = (base * 0.08).max(1.0) * (lento * (0.9 + 0.13 * i) + i * 2.1).sin();
            m.ms = Some((base + vaiven).round().max(1.0) as u32);
            let trafico = if jugando {
                0.6 + 0.3 * (rapido * 2.3 + i).sin() * (rapido * 0.7 + i * 1.7).sin()
            } else {
                0.08 + 0.07 * (rapido * 1.1 + i * 2.5).sin()
            };
            m.trafico = trafico as f32;
        }
    }

    /// Lo que sale de quién aloja, y de los juegos y las cápsulas que tengo.
    fn deducir(&mut self) {
        let (yo, en) = (self.estado.yo.id, self.en_ingles());
        for c in self.estado.capsulas.iter_mut().chain(&mut self.capsula) {
            c.falta_juego = capsulas::falta_juego(c, &self.estado.juegos);
        }
        let Some(sala) = &mut self.estado.sala else {
            return;
        };
        let mias = &self.estado.capsulas;
        let la_tengo = |c: &&Capsula| mias.iter().any(|x| x.id == c.id);
        let puedo = puedo_alojar(sala);
        let puesta = self.capsula.as_ref().filter(la_tengo);
        let emulador = puesta.and_then(piloto::maneja);
        // Al que ya está abierto no hay cómo decirle que aloja, salvo al emulador que maneja Burbuja.
        let cierra = sala.juego.as_ref().is_some_and(|j| j.abierto)
            && emulador.is_none()
            && puesta.is_some_and(aloja_al_abrir);
        (sala.puedo_alojar, sala.cierra_para_alojar) = (puedo && !cierra, puedo && cierra);
        piloto::deducir(sala, yo, emulador, self.archivo_de_juego.as_deref());
        let (Some(puesta), Some(capsula)) = (&mut sala.capsula, &self.capsula) else {
            return;
        };
        if mias.contains(capsula) {
            sala.oferta = None;
        }
        let dentro = |id: &Id| sala.gente.iter().any(|m| m.id == *id);
        if let Some(r) = &mut puesta.reparto {
            r.tienen.retain(dentro);
            r.no_pueden.retain(dentro);
        }
        // Mientras nadie aloja, los datos son los de quien abrió la burbuja.
        let quien = sala.aloja.map_or(sala.anfitrion, |a| a.quien);
        let suyo = sala.gente.iter().find(|m| m.id == quien);
        let (nombre, ip) =
            suyo.map_or((&sala.nombre_anfitrion, Self::ip(1)), |m| (&m.nombre, m.ip));
        puesta.pasos = pasos(capsula, (quien != yo).then_some((nombre, ip)), en);
        puesta.entrada = if !capsula.directa {
            Entrada::PorPasos
        } else if !la_tengo(&capsula) {
            Entrada::FaltaCapsula
        } else if quien == yo {
            Entrada::PorPasos
        } else {
            Entrada::Directa
        };
    }

    // --- Sala ---

    pub(crate) fn octeto(&mut self, id: Id) -> u8 {
        let siguiente = (2..=254)
            .find(|n| !self.octetos.values().any(|v| v == n))
            .unwrap_or(254);
        *self.octetos.entry(id).or_insert(siguiente)
    }

    pub(crate) fn ip(octeto: u8) -> Ipv4Addr {
        Ipv4Addr::new(192, 168, 77, octeto)
    }

    pub(crate) fn enlace_de_sala(&self) -> String {
        let (yo, idioma) = (&self.estado.yo, self.estado.ajustes.idioma);
        datos::enlace_de_sala(yo, self.enlaces, idioma)
    }

    /// Una sala sin nadie más todavía. `anfitrion`: `None` si es la mía.
    pub(crate) fn sala_nueva(&self, anfitrion: Option<Persona>, fase: Fase) -> Sala {
        let soy = anfitrion.is_none();
        Sala {
            anfitrion: anfitrion.map_or(self.estado.yo.id, Persona::id),
            nombre_anfitrion: anfitrion
                .map_or_else(|| self.estado.yo.nombre.clone(), |p| p.nombre.into()),
            soy_anfitrion: soy,
            fase,
            mi_ip: None,
            gente: Vec::new(),
            tocando: Vec::new(),
            invitados: Vec::new(),
            enlace: None,
            juego: None,
            aloja: None,
            puedo_alojar: false,
            cierra_para_alojar: false,
            listo: false,
            escudo: Escudo::default(),
            capsula: None,
            oferta: None,
            ocultando_ip: self.estado.ajustes.ocultar_ip,
            piloto: None,
        }
    }

    pub(crate) fn abrir_sala(&mut self) {
        match &self.estado.sala {
            Some(s) if s.soy_anfitrion => return,
            Some(_) => self.salir(),
            None => {}
        }
        self.estado.sala = Some(self.sala_nueva(None, Fase::Preparando));
        self.dentro_de(700, Accion::Fase(Fase::Permiso));
        self.dentro_de(1_900, Accion::Abrir);
    }

    pub(crate) fn entrar_como_invitado(&mut self, anfitrion: Persona, invitado: bool) {
        self.salir();
        self.estado.invitaciones.retain(|i| i.de != anfitrion.id());
        self.estado.sala = Some(self.sala_nueva(
            Some(anfitrion),
            if invitado {
                Fase::Entrando
            } else {
                Fase::Tocando
            },
        ));
        if invitado {
            self.dentro_de(1_300, Accion::Abrir);
        } else {
            self.dentro_de(2_500, Accion::Fase(Fase::Entrando));
            self.dentro_de(3_800, Accion::Abrir);
        }
    }

    /// La tarjeta quedó puesta: la sala funciona.
    pub(crate) fn abierta(&mut self) {
        let yo = self.estado.yo.id;
        let Some(sala) = &self.estado.sala else {
            return;
        };
        let (soy, anfitrion) = (sala.soy_anfitrion, sala.anfitrion);
        let mi_octeto = if soy { 1 } else { self.octeto(yo) };
        let enlace = soy.then(|| self.enlace_de_sala());
        if !soy && let Some(host) = Persona::de(anfitrion) {
            // En la burbuja de otra persona ya hay gente cuando llego.
            for p in [host, datos::MATEO] {
                self.sentar(p);
            }
            self.dentro_de(3_000, Accion::ElegirAnfitrion);
        }
        if let Some(sala) = &mut self.estado.sala {
            sala.fase = Fase::Abierta;
            sala.mi_ip = Some(Self::ip(mi_octeto));
            sala.enlace = enlace;
        }
        self.estado.problema = None;
    }

    /// Pone a alguien en la sala ya conectado, sin pasos intermedios.
    pub(crate) fn sentar(&mut self, p: Persona) {
        self.meter(p);
        self.conectar(p.id());
        self.con_tarjeta(p.id());
    }

    /// Alguien aparece en la sala; el camino y la tarjeta llegan después.
    fn meter(&mut self, p: Persona) -> bool {
        let id = p.id();
        let Some(sala) = &self.estado.sala else {
            return false;
        };
        if sala.gente.iter().any(|m| m.id == id) {
            return false;
        }
        let (es_anfitrion, soy) = (sala.anfitrion == id, sala.soy_anfitrion);
        let juego = sala.juego.as_ref().map(|j| j.nombre.clone());
        let octeto = if es_anfitrion { 1 } else { self.octeto(id) };
        if let Some(sala) = &mut self.estado.sala {
            sala.tocando.retain(|s| s.de != id);
            sala.invitados.retain(|i| *i != id);
            sala.gente.push(Miembro {
                id,
                nombre: p.nombre.into(),
                numero: p.numero(),
                foto: p.foto(),
                ip: Self::ip(octeto),
                anfitrion: es_anfitrion,
                camino: Camino::Buscando,
                oculta: false,
                puente_mas_rapido: false,
                ms: None,
                trafico: 0.0,
                con_tarjeta: false,
                listo: false,
                jugando: false,
            });
        }
        if soy {
            self.presencia(id, Presencia::Jugando { juego });
        }
        true
    }

    pub(crate) fn entra(&mut self, p: Persona) {
        let abierta = self
            .estado
            .sala
            .as_ref()
            .is_some_and(|s| matches!(s.fase, Fase::Abierta | Fase::SinTarjeta));
        if !abierta || !self.meter(p) {
            return;
        }
        self.suceder(Suceso::Entro(p.id()));
        self.dentro_de(400, Accion::Conectar(p.id()));
        self.dentro_de(900, Accion::Tarjeta(p.id()));
        // Si ya compartí la cápsula, también le llega.
        if self.reparto().is_some_and(|r| r.ofrecida) {
            self.dentro_de(4_000, Accion::Instala(p.id()));
        }
    }

    pub(crate) fn miembro(&mut self, id: Id) -> Option<&mut Miembro> {
        self.estado
            .sala
            .as_mut()?
            .gente
            .iter_mut()
            .find(|m| m.id == id)
    }

    pub(crate) fn conectar(&mut self, id: Id) {
        let puente = self.estado.ajustes.ocultar_ip || Persona::de(id).is_some_and(|p| p.puente);
        if let Some(m) = self.miembro(id) {
            m.camino = if puente {
                Camino::Puente
            } else {
                Camino::Directo
            };
        }
    }

    pub(crate) fn con_tarjeta(&mut self, id: Id) {
        if let Some(m) = self.miembro(id) {
            m.con_tarjeta = true;
        }
    }

    pub(crate) fn toca(&mut self, p: Persona) {
        let cuando = self.hora();
        let Some(sala) = &mut self.estado.sala else {
            return;
        };
        let id = p.id();
        if !sala.soy_anfitrion
            || sala.gente.iter().any(|m| m.id == id)
            || sala.tocando.iter().any(|s| s.de == id)
        {
            return;
        }
        sala.tocando.push(p.solicitud(cuando));
        self.suceder(Suceso::Toco(id));
    }

    /// Alguien pide que lo agregue.
    pub(crate) fn pide_amistad(&mut self, p: Persona) {
        let suya = p.solicitud(self.hora());
        self.estado.solicitudes.push(suya);
        self.suceder(Suceso::SolicitudDe(p.id()));
    }

    pub(crate) fn sacar(&mut self, id: Id) -> bool {
        let Some(sala) = &mut self.estado.sala else {
            return false;
        };
        let antes = sala.gente.len();
        sala.gente.retain(|m| m.id != id);
        if sala.gente.len() == antes {
            return false;
        }
        if sala.aloja.take_if(|a| a.quien == id).is_some() {
            sala.juego.iter_mut().for_each(|j| j.en_marcha = false);
            self.agenda.olvidar(|a| matches!(a, Accion::Contesta));
        }
        self.presencia(id, Presencia::Despierto);
        // Quien sacaron no puede volver con el enlace que tenía.
        self.enlaces += 1;
        let enlace = self.enlace_de_sala();
        if let Some(e) = self.estado.sala.as_mut().and_then(|s| s.enlace.as_mut()) {
            *e = enlace;
        }
        self.suceder(Suceso::Salio(id));
        true
    }

    pub(crate) fn presencia(&mut self, id: Id, presencia: Presencia) {
        if let Some(a) = self.estado.amigos.iter_mut().find(|a| a.id == id) {
            a.presencia = presencia;
        }
    }

    pub(crate) fn salir(&mut self) {
        let Some(sala) = self.estado.sala.take() else {
            return;
        };
        self.agenda.olvidar(Accion::de_sala);
        if sala.soy_anfitrion {
            for m in &sala.gente {
                self.presencia(m.id, Presencia::Despierto);
            }
        }
        self.octetos.clear();
        self.capsula = None;
        self.estado.problema = None;
        self.suceder(Suceso::Revento { por: None });
    }

    pub(crate) fn apagar(&mut self) {
        self.salir();
        self.agenda.olvidar(|_| true);
    }

    // --- Juego ---

    /// Pone en la sala un juego por su nombre; `mio` queda vacío si no lo tengo.
    pub(crate) fn juego_de_sala(&mut self, nombre: &str) {
        let mio = self.estado.juegos.iter().find(|j| j.nombre == nombre);
        let juego = JuegoEnSala {
            nombre: nombre.into(),
            mio: mio.map(|j| j.id.clone()),
            capsula: mio.and_then(|j| j.capsula.clone()),
            en_marcha: false,
            abriendo: false,
            abierto: false,
        };
        self.agenda.olvidar(Accion::de_partida);
        self.juego_de_capsula = false;
        if let Some(sala) = &mut self.estado.sala {
            (sala.juego, sala.aloja, sala.piloto) = (Some(juego), None, None);
            sala.listo = false;
            for m in &mut sala.gente {
                (m.listo, m.jugando) = (false, false);
            }
        }
    }

    /// Empieza a alojar la partida. El primero que lo pide gana: si ya hay alguien, no cambia nada.
    pub(crate) fn aloja(&mut self, quien: Id) {
        let Some(sala) = self.estado.sala.as_mut().filter(|s| s.aloja.is_none()) else {
            return;
        };
        let Some(juego) = &mut sala.juego else { return };
        juego.en_marcha = true;
        sala.aloja = Some(Aloja {
            quien,
            lista: false,
        });
        let ids: Vec<Id> = sala.gente.iter().map(|m| m.id).collect();
        self.suceder(Suceso::Aloja(quien));
        self.suceder(Suceso::AJugar);
        if self.lleva_piloto() {
            // La sala se abre sola a su hora, y ahí entra cada quien.
            if quien != self.estado.yo.id {
                self.dentro_de(2_000, Accion::EntraAlEmulador(quien));
            }
            return;
        }
        for (i, id) in ids.into_iter().enumerate() {
            self.dentro_de(1_200 + 400 * i as u64, Accion::Jugando(id));
        }
        if quien != self.estado.yo.id {
            self.dentro_de(3_000, Accion::Contesta);
        }
    }

    /// El juego de quien aloja ya contesta: se puede entrar.
    pub(crate) fn contesta(&mut self) {
        if let Some(a) = self.estado.sala.as_mut().and_then(|s| s.aloja.as_mut()) {
            a.lista = true;
        }
    }

    /// El juego está abierto en esta PC, y el escudo ve su puerta.
    pub(crate) fn abrir_juego(&mut self) {
        let yo = self.estado.yo.id;
        let Some(sala) = &mut self.estado.sala else {
            return;
        };
        let Some(juego) = &mut sala.juego else { return };
        (juego.abierto, juego.abriendo) = (true, false);
        // Sin la cápsula no se sabe cuándo creo la partida.
        let falta = |c: &CapsulaEnSala| c.entrada == Entrada::FaltaCapsula;
        if let Some(a) = sala.aloja.as_mut().filter(|a| a.quien == yo) {
            a.lista = !sala.capsula.as_ref().is_some_and(falta);
        }
        let puerta = Puerta {
            puerto: 27015,
            udp: true,
            programa: juego.nombre.clone(),
            abierta: true,
            motivo: Motivo::Sala,
            tocada: false,
        };
        if !sala
            .escudo
            .puertas
            .iter()
            .any(|p| p.puerto == puerta.puerto && p.udp == puerta.udp)
        {
            sala.escudo.puertas.push(puerta);
        }
    }

    /// Pone la cápsula en la sala. Sus pasos y cómo se entra salen de quién aloje: los llena [`Mundo::deducir`].
    pub(crate) fn poner_en_sala(&mut self, capsula: Capsula) {
        let Some(sala) = &mut self.estado.sala else {
            return;
        };
        let servidor =
            (capsula.clase != ClaseCapsula::Receta).then_some(EstadoServidor::Encendiendo);
        let mia = sala.soy_anfitrion;
        sala.capsula = Some(CapsulaEnSala {
            id: capsula.id.clone(),
            nombre: capsula.nombre.clone(),
            pasos: Vec::new(),
            entrada: Entrada::default(),
            servidor,
            registro: if mia && servidor.is_some() {
                vec!["Escuchando en 28900".into()]
            } else {
                Vec::new()
            },
            reparto: (mia && !capsula.incluida).then(Reparto::default),
        });
        if let Some(j) = &mut sala.juego {
            j.capsula = Some(capsula.id.clone());
        }
        self.capsula = Some(capsula);
    }

    pub(crate) fn reparto(&mut self) -> Option<&mut Reparto> {
        let puesta = self.estado.sala.as_mut()?.capsula.as_mut()?;
        puesta.reparto.as_mut()
    }
}

/// Nadie aloja y tengo el juego. El servidor de una cápsula corre en la PC de quien abrió la burbuja: ahí solo aloja esa persona.
pub(crate) fn puedo_alojar(sala: &Sala) -> bool {
    let sin_servidor = sala.capsula.as_ref().is_none_or(|c| c.servidor.is_none());
    sala.aloja.is_none()
        && sala.juego.as_ref().is_some_and(|j| j.mio.is_some())
        && (sala.soy_anfitrion || (sala.fase == Fase::Abierta && sin_servidor))
}

/// Quien aloja lo es desde que abre su juego.
fn aloja_al_abrir(capsula: &Capsula) -> bool {
    let lineas = capsula.permisos.iter().filter_map(|p| match p {
        Permiso::Argumentos { lineas } => Some(lineas),
        _ => None,
    });
    let se_le_dice = lineas
        .flatten()
        .any(|l| !l.contains(capsulas::IP_DEL_ANFITRION));
    capsula.clase == ClaseCapsula::Receta && (se_le_dice || piloto::maneja(capsula).is_some())
}

/// Qué hacer en el juego. `con`: el nombre y la dirección de quien aloja, o nadie si la partida la creo yo.
fn pasos(capsula: &Capsula, con: Option<(&String, Ipv4Addr)>, en: bool) -> Vec<Paso> {
    let nombre = &capsula.nombre;
    let paso = |texto: String, copiar: Option<Ipv4Addr>| Paso {
        texto,
        copiar: copiar.map(|ip| ip.to_string()),
        a_mano: false,
    };
    // Como los de la cápsula de Dolphin: lo que hace Burbuja, y luego cómo se hace a mano.
    if piloto::maneja(capsula).is_some() {
        let (sola, a_mano) = match (con.is_none(), en) {
            (true, true) => (
                "Press Host. The first time, pick your game's file. Burbuja opens Dolphin with the room ready.",
                "If Burbuja couldn't do it, by hand: in Dolphin's game list, right-click the game and pick Host with NetPlay.",
            ),
            (true, false) => (
                "Toca Alojar. La primera vez, elige el archivo de tu juego. Burbuja abre Dolphin con la sala lista.",
                "Si Burbuja no pudo, a mano: en la lista de juegos de Dolphin, toca el juego con el botón derecho y elige Alojar partida de juego en red.",
            ),
            (false, true) => (
                "Press Join. Burbuja opens Dolphin and puts you in the room.",
                "If Burbuja couldn't do it, by hand: in Dolphin go to Tools, Start NetPlay, and press Connect. Paste this address and use port 2626.",
            ),
            (false, false) => (
                "Toca Entrar. Burbuja abre Dolphin y te mete en la sala.",
                "Si Burbuja no pudo, a mano: en Dolphin entra a Herramientas, Comenzar juego en red, y toca Conectar. Pega esta dirección y usa el puerto 2626.",
            ),
        };
        let a_mano = Paso {
            a_mano: true,
            ..paso(a_mano.into(), con.map(|(_, ip)| ip))
        };
        return vec![paso(sola.into(), None), a_mano];
    }
    let mut pasos = vec![match con {
        None if en => paso(
            format!("Open {nombre}, go to Multiplayer, LAN, and create the match."),
            None,
        ),
        None => paso(
            format!("Abre {nombre}, entra a Multijugador, LAN, y crea la partida."),
            None,
        ),
        Some((quien, ip)) if en => {
            let quien = if quien.is_empty() { "someone" } else { quien };
            let texto = format!("Go to Multiplayer, LAN, and pick {quien}'s match.");
            paso(texto, Some(ip))
        }
        Some((quien, ip)) => {
            let quien = if quien.is_empty() { "alguien" } else { quien };
            let texto = format!("Entra a Multijugador, LAN, y elige la partida de {quien}.");
            paso(texto, Some(ip))
        }
    }];
    if capsula.clase != ClaseCapsula::Receta {
        let texto = if en {
            "If the game asks for a server, paste this address."
        } else {
            "Si el juego pide un servidor, pega esta dirección."
        };
        pasos.push(paso(texto.into(), Some(Mundo::ip(1))));
    }
    pasos
}
