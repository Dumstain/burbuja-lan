//! El emulador que maneja Burbuja cuando lo pide la cápsula de la sala. Se cuelga de alojar y de jugar: aquí se decide con qué se abre, y
//! se junta lo que lee el piloto con lo que cuenta cada quien. Tocarlo y esperar es de [`crate::emulador`].
use super::{
    Cerebro, HECHO, falla, interno,
    partida::{esta, para_apodo, quien_falta},
    sala::SalaViva,
    sobre_alguien,
};
use crate::{
    avisos::{Aviso, Responde},
    carpeta::DOLPHIN,
    emulador::{Dicho, Encargo, Hilo, Mio, que_disco},
    mensajes::{Disco, TOPE_APODO},
    texto::limpiar,
};
use ::juegos::Juego;
use ::piloto::{self, Parar, dolphin};
use comun::{
    Id,
    api::{Codigo, ComoVa, Emulador, PasoPiloto, Problema, Resultado, Ronda, Tropiezo},
};
use std::{
    collections::VecDeque,
    mem,
    net::Ipv4Addr,
    path::PathBuf,
    time::{Duration, Instant},
};

/// Cada cuántos pulsos se mira si el emulador o el archivo son otros: la persona pudo actualizarlo ahí mismo.
const PULSOS_POR_MIRADA: u64 = 3;
/// Lo que puede dejar de verse una sala abierta a mano antes de darla por cerrada.
const PARPADEO: Duration = Duration::from_secs(5);
/// Si Dolphin no dejó cambiar el retraso, cuánto se espera para probar otra vez: mientras lo intenta no se le lee la sala.
const OTRA_VEZ: Duration = Duration::from_secs(30);
/// Lo más que se enseña de lo que pregunta el emulador.
const PREGUNTA: usize = 600;

/// Mi emulador. Es del motor y no de la sala: sigue abierto cuando salgo de ella.
#[derive(Default)]
pub(super) struct Manejo {
    hilo: Option<Hilo>,
    /// Cuál de los encargos es el de ahora.
    n: u64,
    parar: Parar,
    parar_empezar: Parar,
    pub paso: PasoPiloto,
    /// Para qué se abrió.
    pub va: Option<Va>,
    /// Lo abrió Burbuja, y todavía se sabe de él.
    vivo: bool,
    /// Lo último que se leyó en su sala.
    pub sala: Option<piloto::Sala>,
    pub jugo: bool,
    pub bufer: Option<u32>,
    retraso: Retraso,
    /// Ya se le pidió otro al hilo, y no ha contestado.
    pedido: bool,
    /// Cuándo no se dejó cambiar.
    no_se_pudo: Option<Instant>,
    /// Quien pidió alojar o entrar, mientras no abra.
    esperan: Vec<Responde>,
    /// A quiénes veía la persona cuando tocó «Empezar».
    vistos: Vec<String>,
    pub mio: Mio,
}
pub(super) struct Va {
    /// Quien aloja, y cómo se llama.
    lugar: u8,
    nombre: String,
    ip: Option<Ipv4Addr>,
    pub archivo: Option<PathBuf>,
    pub apodo: String,
}

/// El retraso que hizo falta en los últimos pulsos, mientras en la sala están los mismos.
#[derive(Default)]
struct Retraso {
    de: Vec<u8>,
    veces: VecDeque<u32>,
}
impl Retraso {
    const CUANTAS: usize = 5;
    /// Con menos no se toca: quien acaba de llegar puede estar cambiando de camino.
    const SE_SABE: usize = 3;

    fn anotar(&mut self, de: Vec<u8>, toca: u32) {
        if self.de != de {
            (self.de, self.veces) = (de, VecDeque::new());
        }
        self.veces.push_front(toca);
        self.veces.truncate(Self::CUANTAS);
    }
    /// El que hay que poner, si el que hay se queda corto. Nunca baja, y un tropiezo de la red no cuenta: es el de en medio.
    fn mayor_que(&self, hay: u32) -> Option<u32> {
        let mut veces = Vec::from(self.veces.clone());
        veces.sort_unstable();
        veces.get(veces.len() / 2).copied().filter(|n| *n > hay)
    }
}

impl Cerebro {
    pub(super) fn asistencia(&self) -> Option<Emulador> {
        self.capsula_que_vale()?.manifiesto.asistencia
    }
    /// Burbuja maneja el emulador de esta sala.
    pub(super) fn lleva_piloto(&self) -> bool {
        self.asistencia().is_some()
    }
    /// El de Burbuja está abierto.
    pub(super) fn emulador_vivo(&self) -> bool {
        self.emulador.vivo
    }

    // --- Lo que pide la persona ---

    pub(super) fn elegir_archivo(&mut self, ruta: PathBuf, responde: Responde) {
        let Some(emulador) = self.asistencia() else {
            let r = interno("aquí no hay un emulador que manejar");
            return self.contestar(responde, r);
        };
        let carpeta = self.o.datos.join(DOLPHIN);
        self.lanzar_pesado(move || {
            // Se prepara y se lee de una vez: lo que sigue es entrar, y con el de otro juego no.
            let sirve = match emulador {
                Emulador::Dolphin => dolphin::apuntar(&ruta, &carpeta).is_ok(),
            };
            Some(Aviso::ArchivoElegido(
                emulador,
                sirve.then(|| {
                    let disco = que_disco(&ruta);
                    (ruta, disco)
                }),
                responde,
            ))
        });
    }
    pub(super) fn archivo_elegido(
        &mut self,
        de: Emulador,
        elegido: Option<(PathBuf, Option<Disco>)>,
    ) -> Resultado {
        let Some((ruta, disco)) = elegido else {
            return falla(Codigo::ArchivoNoSirve);
        };
        self.juegos.archivos.insert(de.nombre().into(), ruta);
        self.guardar_juegos();
        (self.emulador.mio.disco, self.emulador.mio.hay) = (disco, Some(true));
        self.mirar_lo_mio();
        HECHO
    }

    /// Lo que falta para poder alojar.
    pub(super) fn falta_para_alojar(&self) -> Option<Problema> {
        let falta = self.lleva_piloto() && self.mi_archivo().is_none();
        falta.then(|| Problema::nuevo(Codigo::ArchivoNoSirve))
    }

    /// Abre el emulador y pone la sala, si la alojo yo, o entra a la de quien aloja.
    pub(super) fn abrir_con_piloto(&mut self, programa: Juego, responde: Responde) {
        let va = match self.a_donde_va() {
            Ok(Some(va)) => va,
            // Ya está en eso.
            Ok(None) => return self.contestar(responde, HECHO),
            Err(p) => {
                self.revisar_si_alojo();
                return self.contestar(responde, Err(p));
            }
        };
        self.soltar_emulador();
        self.resuelto(&[
            Codigo::CerroLaPartida,
            Codigo::SeCortoLaPartida,
            Codigo::NoEmpezo,
        ]);
        let gente = self.sala.iter().flat_map(|s| s.presentes());
        let ms: Vec<u32> = gente.filter_map(|p| p.ms).collect();
        let encargo = Encargo {
            n: self.otro(),
            parar: Parar::default(),
            programa,
            apodo: va.apodo.clone(),
            archivo: va.archivo.clone(),
            anfitrion: va.ip,
            puerto: self.puerto_del_emulador(),
            bufer: dolphin::bufer(&ms),
        };
        let m = &mut self.emulador;
        (m.n, m.parar, m.va) = (encargo.n, encargo.parar.clone(), Some(va));
        m.paso = PasoPiloto::Abriendo;
        m.esperan.push(responde);
        if self.emulador.hilo.is_none() {
            let hilo = Hilo::nuevo(
                self.o.ludoteca.clone(),
                self.o.piloto.clone(),
                self.o.datos.join(DOLPHIN),
                self.o.tiempos.vigia / 2,
                self.buzon.clone(),
            );
            match hilo {
                Ok(h) => self.emulador.hilo = Some(h),
                Err(e) => {
                    tracing::error!("no se pudo encender el hilo del emulador: {e}");
                    self.emulador.paso = PasoPiloto::Tropezo(Tropiezo::NoPudo);
                    self.revisar_si_alojo();
                    return self.ya_abrio(falla(Codigo::JuegoNoAbrio));
                }
            }
        }
        if let Some(h) = &self.emulador.hilo {
            h.abrir(encargo);
        }
        self.contar_lo_que_traigo();
    }

    /// `None`: ya está ahí, o en camino.
    fn a_donde_va(&self) -> Result<Option<Va>, Problema> {
        let no = |porque| Err(Problema::con(Codigo::Interno, porque));
        let Some(s) = &self.sala else {
            return Err(Problema::nuevo(Codigo::SalaCerrada));
        };
        let (m, alojo) = (&self.emulador, s.alojo());
        let aloja = self.quien_aloja(s);
        let Some(aloja) = aloja.filter(|a| alojo || a.lista) else {
            return no("todavía no se puede entrar");
        };
        let archivo = match alojo {
            true => self.mi_archivo(),
            false => self.para_entrar(s),
        };
        let lugar = s.lugar_que_aloja();
        let partida = self.partida(s, aloja);
        let yo = partida.as_ref().and_then(|p| esta(p, self.yo));
        let con_otro =
            m.va.as_ref()
                .is_some_and(|v| v.archivo.as_deref() != archivo);
        let mal = yo.is_some_and(|p| p.dentro && !p.como.sirve());
        let ya = match m.paso {
            PasoPiloto::Abriendo | PasoPiloto::Empezando => true,
            PasoPiloto::EnSala => alojo || !mal || !con_otro,
            // La abrió a mano.
            PasoPiloto::Quieto => alojo && aloja.lista,
            PasoPiloto::Tropezo(_) => false,
        };
        // El que elegí está, y no es de este juego.
        let otro = !alojo && archivo.is_none() && self.mi_archivo().is_some();
        if ya {
            return match otro && mal && m.paso == PasoPiloto::EnSala {
                true => Err(Problema::nuevo(Codigo::OtroJuego)),
                false => Ok(None),
            };
        }
        if alojo && archivo.is_none() {
            return Err(Problema::nuevo(Codigo::ArchivoNoSirve));
        }
        if !alojo {
            if self.falta_para_entrar(s, yo) {
                return Err(Problema::nuevo(match otro {
                    true => Codigo::OtroJuego,
                    false => Codigo::ArchivoNoSirve,
                }));
            }
            if yo.is_some_and(|p| matches!(p.como, ComoVa::OtraVersion { .. })) {
                return no("todos necesitan la misma versión");
            }
            let dentro = yo.is_some_and(|p| p.dentro);
            if !dentro && partida.as_ref().is_some_and(|p| p.ronda == Ronda::Jugando) {
                return no("ya están jugando");
            }
        }
        let nombre = s.nombre_del_lugar(lugar).filter(|_| !alojo);
        Ok(Some(Va {
            lugar,
            nombre: nombre.cloned().unwrap_or_default(),
            ip: (!alojo).then(|| s.ip(lugar)).flatten(),
            archivo: archivo.map(Into::into),
            apodo: self.mi_apodo(s),
        }))
    }

    /// Mi nombre. Si en la burbuja hay otro igual lleva mi lugar: en la sala solo se distingue a la gente por su apodo.
    fn mi_apodo(&self, s: &SalaViva) -> String {
        let mio = para_apodo(&self.perfil.nombre);
        let otro = |lugar, nombre| {
            let apodo = self.trae(s, lugar).apodo;
            apodo.unwrap_or_else(|| para_apodo(nombre)) == mio
        };
        let repetido = s.gente.iter().any(|p| otro(p.lugar, &p.nombre));
        match mio.is_empty() || repetido {
            true => format!("{mio} {}", s.lugar).trim().into(),
            false => mio,
        }
    }

    fn puerto_del_emulador(&self) -> u16 {
        let capsula = self.capsula_que_vale();
        let puerto = capsula.and_then(|p| Some(p.manifiesto.puertos.first()?.numero));
        puerto.unwrap_or(2626)
    }

    /// Los que entraron a mi sala y el retraso que les toca. Si a alguien no se le reconoce, cuentan todos los de la burbuja. `None` si estoy a
    /// solas, o si de alguien no se sabe qué tan lejos está.
    fn retraso_que_toca(&self) -> Option<(Vec<u8>, u32)> {
        let s = self.sala.as_ref().filter(|s| s.alojo())?;
        let leida = self.emulador.sala.as_ref()?;
        let dentro = self.quienes_entraron(s, leida);
        let todos = dentro.len() < leida.personas.len();
        let cuentan = s.presentes();
        let cuentan = cuentan.filter(|p| todos || dentro.contains(&p.lugar));
        let lejos: Option<Vec<(u8, u32)>> = cuentan.map(|p| Some((p.lugar, p.ms?))).collect();
        let (lugares, ms): (Vec<u8>, Vec<u32>) = lejos?.into_iter().unzip();
        (leida.personas.len() > 1 && !ms.is_empty()).then(|| (lugares, dolphin::bufer(&ms)))
    }

    /// Quien llega puede estar más lejos que los que estaban, y el camino cambia. A media partida no se toca.
    fn cuidar_el_retraso(&mut self) {
        let toca = self.retraso_que_toca();
        let m = &mut self.emulador;
        let (Some((de, toca)), Some(hay)) = (toca, m.bufer) else {
            m.no_se_pudo = None;
            return;
        };
        m.retraso.anotar(de, toca);
        let juegan = m.sala.as_ref().is_some_and(|s| s.jugando);
        if m.paso != PasoPiloto::EnSala || juegan || m.pedido {
            return;
        }
        let Some(bufer) = m.retraso.mayor_que(hay) else {
            // Se fue quien estaba lejos.
            m.no_se_pudo = None;
            return;
        };
        let espera = m.no_se_pudo.is_some_and(|d| d.elapsed() < OTRA_VEZ);
        if espera || m.retraso.veces.len() < Retraso::SE_SABE {
            return;
        }
        tracing::info!("el retraso de la sala sube de {hay} a {bufer}");
        if let Some(h) = &m.hilo {
            h.retraso(bufer);
            m.pedido = true;
        }
    }

    /// Quien está tan lejos que la sala necesita otro retraso, si Dolphin no se lo dejó poner a Burbuja.
    pub(super) fn quien_esta_lejos(&self, s: &SalaViva) -> Option<Id> {
        self.emulador.no_se_pudo?;
        let cuentan = s.presentes();
        let cuentan = cuentan.filter(|p| self.emulador.retraso.de.contains(&p.lugar));
        Some(cuentan.max_by_key(|p| p.ms)?.id)
    }

    pub(super) fn empezar(&mut self, vistos: Vec<String>) -> Resultado {
        let Some(s) = self.sala.as_ref().filter(|s| s.alojo()) else {
            return interno("solo empieza quien aloja");
        };
        let partida = self.quien_aloja(s).and_then(|a| self.partida(s, a));
        let lista = partida.filter(|_| self.emulador.paso == PasoPiloto::EnSala);
        let Some(partida) = lista else {
            return interno("todavía no hay sala");
        };
        let falta = quien_falta(&partida, &vistos);
        if self.quien_esta_lejos(s).is_some() {
            return interno("la sala necesita otro retraso");
        }
        if falta.is_some() || !partida.se_puede_empezar() {
            return Err(Problema {
                codigo: Codigo::NoEmpezo,
                dato: falta,
            });
        }
        self.resuelto(&[Codigo::NoEmpezo]);
        let m = &mut self.emulador;
        m.paso = PasoPiloto::Empezando;
        m.parar_empezar = Parar::default();
        // Quien acaba de entrar puede necesitar otro.
        let otro = m.bufer.and_then(|hay| m.retraso.mayor_que(hay));
        if let Some(h) = &m.hilo {
            h.empezar(vistos.len(), otro, m.parar_empezar.clone());
        }
        m.vistos = vistos;
        HECHO
    }

    pub(super) fn detener(&mut self) -> Resultado {
        match self.emulador.paso {
            PasoPiloto::Empezando => {
                self.emulador.parar_empezar.ya();
                self.emulador.paso = PasoPiloto::EnSala;
            }
            PasoPiloto::Abriendo | PasoPiloto::Tropezo(_) => {
                tracing::info!("la persona detuvo al piloto");
                self.soltar_emulador();
                self.solte_la_mia();
            }
            PasoPiloto::Quieto | PasoPiloto::EnSala => {}
        }
        HECHO
    }

    /// Lo que haga Burbuja en el emulador se detiene, y ya no se mira. Sigue abierto: es de la persona.
    fn soltar_emulador(&mut self) {
        let m = &mut self.emulador;
        m.parar.ya();
        m.parar_empezar.ya();
        m.paso = PasoPiloto::Quieto;
        (m.n, m.va, m.sala, m.bufer) = (0, None, None, None);
        (m.vivo, m.jugo) = (false, false);
        (m.retraso, m.pedido, m.no_se_pudo) = (Retraso::default(), false, None);
        self.ya_abrio(HECHO);
    }
    /// Salí de la burbuja.
    pub(super) fn salir_del_emulador(&mut self) {
        self.ya_abrio(falla(Codigo::SalaCerrada));
        self.soltar_emulador();
    }
    fn ya_abrio(&mut self, r: Resultado) {
        for responde in mem::take(&mut self.emulador.esperan) {
            self.contestar(responde, r.clone());
        }
    }

    // --- Lo que dice el hilo ---

    pub(super) fn dice_el_emulador(&mut self, n: u64, d: Dicho) {
        if n != self.emulador.n || self.sala.is_none() {
            // Se abrió cuando ya no hacía falta. Queda abierto, y la persona lo ve.
            return;
        }
        let alojo = self.sala.as_ref().is_some_and(SalaViva::alojo);
        let m = &mut self.emulador;
        match d {
            Dicho::ArchivoNoSirve => {
                m.mio.hay = Some(false);
                self.ya_abrio(falla(Codigo::ArchivoNoSirve));
                self.soltar_emulador();
                self.solte_la_mia();
            }
            Dicho::Abrio(r, bufer) => {
                (m.vivo, m.bufer) = (r.is_ok(), Some(bufer));
                // Ya cerraron el de antes.
                m.paso = PasoPiloto::Abriendo;
                let mio = self.mio_en_sala().map(|j| j.id.clone());
                let r = self.juego_abrio(&mio.unwrap_or_default(), r, super::hora());
                let abrio = r.is_ok();
                self.ya_abrio(r);
                if !abrio {
                    self.soltar_emulador();
                    self.solte_la_mia();
                }
            }
            Dicho::YaEstaba(bufer) => {
                (m.vivo, m.bufer) = (true, Some(bufer));
                m.paso = PasoPiloto::Abriendo;
                self.ya_abrio(HECHO);
            }
            Dicho::Sala(mut sala) => {
                for p in &mut sala.personas {
                    p.nombre = limpiar(&p.nombre, TOPE_APODO);
                }
                m.jugo |= sala.jugando;
                m.sala = Some(sala);
                if m.paso != PasoPiloto::Empezando {
                    m.paso = PasoPiloto::EnSala;
                }
                if let Some(s) = &mut self.sala {
                    s.emulador.soltada = false;
                }
                self.ya_abrio(HECHO);
            }
            Dicho::Tropezo(t) => self.tropezo(t),
            Dicho::NoSeDejo(t) => {
                m.vivo = false;
                self.tropezo(match t {
                    // Tardó en asomarse, o no se deja: con esto no se sabe cuál de las dos.
                    piloto::Tropiezo::Tardo(_) => piloto::Tropiezo::SinPermiso,
                    t => t,
                });
            }
            Dicho::Retraso(bufer, quedo) => {
                m.pedido = false;
                m.no_se_pudo = (!quedo).then(Instant::now);
                if quedo {
                    m.bufer = Some(bufer);
                } else if m.paso == PasoPiloto::Empezando {
                    m.paso = PasoPiloto::EnSala;
                }
            }
            Dicho::Contesto => {
                self.soltar_emulador();
                self.revisar_si_alojo();
            }
            // De uno que se detuvo: ya se dio por detenido, y puede ir otro en camino.
            Dicho::Empezo(Err(piloto::Tropiezo::Detenido)) => {}
            Dicho::Empezo(_) if m.paso != PasoPiloto::Empezando => {}
            Dicho::Empezo(Ok(())) => m.paso = PasoPiloto::EnSala,
            Dicho::Empezo(Err(t)) => self.no_empezo(t),
            Dicho::SeAcabo { cerrada, cortada } => {
                let suya = m.va.take().filter(|_| !cerrada && !alojo);
                self.soltar_emulador();
                if let Some(va) = suya {
                    let que = match cortada {
                        true => Codigo::SeCortoLaPartida,
                        false => Codigo::CerroLaPartida,
                    };
                    self.poner_problema(sobre_alguien(que, va.nombre));
                }
                self.solte_la_mia();
            }
            Dicho::SeCerro => {
                // En la sala, o después de un tropiezo, es que lo cerró la persona.
                let a_la_mitad = m.paso == PasoPiloto::Abriendo;
                self.soltar_emulador();
                if a_la_mitad {
                    self.emulador.paso = PasoPiloto::Tropezo(Tropiezo::SeCerro);
                }
                if let Some(id) = self.mio_en_sala().map(|j| j.id.clone())
                    && let Some(j) = self.puesto_mio(&id)
                {
                    j.ya_no_abre();
                }
                self.solte_la_mia();
            }
        }
        self.contar_lo_que_traigo();
    }

    fn tropezo(&mut self, t: piloto::Tropiezo) {
        use piloto::Tropiezo as T;
        let t = match t {
            T::Detenido => return,
            T::SeCerro => Tropiezo::SeCerro,
            T::Pregunta(dice) => Tropiezo::Pregunta(limpiar(&dice, PREGUNTA)),
            T::SinJuego => Tropiezo::SinJuego,
            T::SalaDeAntes => Tropiezo::SalaDeAntes,
            T::SinPermiso => Tropiezo::SinPermiso,
            T::NoSeParece(_) | T::Tardo(_) => Tropiezo::NoPudo,
        };
        self.emulador.paso = PasoPiloto::Tropezo(t);
        self.ya_abrio(HECHO);
        self.revisar_si_alojo();
    }

    fn no_empezo(&mut self, t: piloto::Tropiezo) {
        let vistos = mem::take(&mut self.emulador.vistos);
        self.emulador.paso = PasoPiloto::EnSala;
        let s = self.sala.as_ref();
        let partida = s.and_then(|s| self.partida(s, self.quien_aloja(s)?));
        match partida.and_then(|p| quien_falta(&p, &vistos)) {
            Some(falta) => self.poner_problema(Problema::con(Codigo::NoEmpezo, falta)),
            None => self.tropezo(t),
        }
    }

    // --- Quién aloja ---

    /// Alojo mientras haya sala, o se esté abriendo. Después de un tropiezo, mientras el emulador siga abierto: la persona la pone a mano.
    pub(super) fn sigo_alojando(&mut self) -> bool {
        let escucha = self.escucha_la_sala();
        let m = &self.emulador;
        let tropezo = matches!(m.paso, PasoPiloto::Tropezo(_));
        // En cuanto la persona cierre el de antes se abre otro: entre uno y otro no hay ninguno, y sigo alojando.
        let espera = m.paso == PasoPiloto::Tropezo(Tropiezo::SalaDeAntes);
        let manejado = m.paso != PasoPiloto::Quieto && (!tropezo || espera || m.vivo);
        let Some(s) = &mut self.sala else {
            return false;
        };
        let abierto = s.juego.as_ref().is_some_and(|j| j.abierto);
        if manejado || escucha || (tropezo && abierto) {
            s.emulador.sin_verse = None;
            return true;
        }
        // La abrió a mano: que no se vea un momento no quiere decir que la cerró.
        let desde = s
            .partida_lista()
            .then(|| *s.emulador.sin_verse.get_or_insert_with(Instant::now));
        desde.is_some_and(|d| d.elapsed() < PARPADEO)
    }

    /// Dejo de alojarla ya. Su puerto sigue abierto un rato: con gente adentro, Dolphin tarda hasta 7 segundos en soltarlo.
    fn solte_la_mia(&mut self) {
        if let Some(s) = self.sala.as_mut().filter(|s| s.alojo()) {
            s.emulador.soltada = true;
            self.dejar_de_alojar();
        }
    }

    /// El piloto está dentro de una sala.
    pub(super) fn en_la_sala(&self) -> bool {
        matches!(
            self.emulador.paso,
            PasoPiloto::EnSala | PasoPiloto::Empezando
        )
    }

    /// Hay una sala abierta en esta PC, que no es la que se acaba de cerrar.
    pub(super) fn escucha_la_sala(&self) -> bool {
        let soltada = self.sala.as_ref().is_some_and(|s| s.emulador.soltada);
        !soltada && self.sigue_su_puerto()
    }
    fn sigue_su_puerto(&self) -> bool {
        let puerto = self.puerto_del_emulador();
        let puertas = self.sala.iter().flat_map(|s| &s.vista_escudo.puertas);
        let suya = |x: &&comun::api::Puerta| (x.puerto, x.udp) == (puerto, true);
        let suya = puertas.into_iter().find(suya);
        suya.is_some_and(|x| x.abierta && !x.programa.is_empty())
    }

    /// Una sala abierta a mano también es alojar. Ver el emulador abierto no basta: puede estar viendo sus controles.
    pub(super) fn la_abri_a_mano(&mut self) -> bool {
        let sigue = self.sigue_su_puerto();
        if let Some(s) = &mut self.sala {
            s.emulador.soltada &= sigue;
        }
        let escucha = self.escucha_la_sala();
        let Some(s) = &self.sala else {
            return false;
        };
        // Un invitado que la abre por fuera puede estar practicando. Si el piloto tropezó, no.
        let tropezo = matches!(self.emulador.paso, PasoPiloto::Tropezo(_));
        escucha && s.aloja().is_none() && (s.soy_anfitrion || tropezo)
    }

    /// Cambió quién aloja. Lo que haga mi emulador era para la partida de antes.
    pub(super) fn cambio_quien_aloja(&mut self) {
        let ahora = self
            .sala
            .as_ref()
            .and_then(SalaViva::aloja)
            .map(|a| a.lugar);
        let mio = self.sala.as_ref().map(|s| s.lugar);
        let Some(va) = &self.emulador.va else { return };
        if ahora == Some(va.lugar) {
            return;
        }
        let (alojaba, nombre) = (mio == Some(va.lugar), va.nombre.clone());
        match self.emulador.paso {
            // Lo que pasó se tiene que poder leer.
            PasoPiloto::Tropezo(_) if alojaba && ahora.is_none() => return,
            PasoPiloto::Abriendo | PasoPiloto::EnSala if !alojaba => {
                self.poner_problema(sobre_alguien(Codigo::CerroLaPartida, nombre));
            }
            _ => {}
        }
        self.soltar_emulador();
    }

    // --- Cada segundo ---

    pub(super) fn pulso_del_emulador(&mut self) {
        if !self.lleva_piloto() {
            // Quitaron la cápsula.
            if self.emulador.paso != PasoPiloto::Quieto {
                self.soltar_emulador();
            }
            return self.contar_lo_que_traigo();
        }
        self.cambio_quien_aloja();
        self.si_la_abri_a_mano();
        let toca = |s: &SalaViva| s.pulsos.is_multiple_of(PULSOS_POR_MIRADA);
        if self.sala.as_ref().is_some_and(toca) {
            self.mirar_lo_mio();
        }
        self.atender_lo_que_traen();
        self.cuidar_el_retraso();
        self.contar_lo_que_traigo();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_retraso_solo_sube_y_no_por_un_tropiezo() {
        let mut r = Retraso::default();
        assert_eq!(r.mayor_que(5), None);
        for toca in [22, 80, 22] {
            r.anotar(vec![2], toca);
        }
        assert_eq!((r.mayor_que(5), r.mayor_que(22)), (Some(22), None));
        for _ in 0..9 {
            r.anotar(vec![2], 6);
        }
        assert_eq!(r.mayor_que(22), None, "no baja");
        // Llegó alguien más: lo de antes no cuenta.
        r.anotar(vec![2, 3], 30);
        assert_eq!(r.mayor_que(22), Some(30));
    }
}
