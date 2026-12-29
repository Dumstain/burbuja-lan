//! La cápsula de la sala: pasos, argumentos y, en la PC de quien abrió la burbuja, su servidor.
use super::{Cerebro, HECHO, falla, interno};
use crate::{
    avisos::{Aviso, DeSala},
    guardado::ProgramaAutorizado,
    mensajes::{ANFITRION, CapsulaContada, MsjSala, PasoContado},
    texto::{self, limpiar},
    vida::Vida,
};
use ::capsulas::{Clase, DatosSala, Falla, Manifiesto, Marcha, Paquete, Persona};
use comun::{
    Id,
    api::{Codigo, Entrada, EstadoServidor, Idioma, Paso, Problema, Resultado},
};
use escudo::Marca;
use std::{net::Ipv4Addr, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    sync::{OwnedMutexGuard, mpsc},
    task::JoinHandle,
};

const RENGLONES: usize = 40;
/// Lo primero que lee quien trae una versión vieja y no puede entrar directo: los pasos le hablan de un botón que no tiene.
const ENTRA_A_MANO: (&str, &str) = (
    "Abre tu juego y entra a mano con los pasos de abajo. Si actualizas Burbuja, entras de un toque.",
    "Open your game and join by hand with the steps below. If you update Burbuja, you’ll join with one click.",
);

/// La que está puesta en la sala.
pub(super) struct CapsulaPuesta {
    /// La mía. Un invitado solo tiene lo que le contaron.
    paquete: Option<Arc<Paquete>>,
    contada: Option<CapsulaContada>,
    /// Ya la compartí: su `.burbuja`, para quien la pida.
    pub ofrecida: Option<Arc<Vec<u8>>>,
    pub servidor: Option<EstadoServidor>,
    pub registro: Vec<String>,
    /// El programa que la persona autorizó, si es de esa clase.
    programa: Option<PathBuf>,
    /// Cuál de los servidores que se han encendido es el de ahora.
    n: u64,
    marcha: Option<Cuidada>,
    /// Se suelta al quitarla, aunque su servidor tarde en apagarse.
    vida: Vida,
}

/// Un servidor encendido y la tarea que lo cuida. Al soltar `gente`, se apaga.
struct Cuidada {
    gente: mpsc::UnboundedSender<Vec<Persona>>,
    fin: JoinHandle<()>,
}

impl CapsulaPuesta {
    fn nueva(
        paquete: Option<Arc<Paquete>>,
        contada: Option<CapsulaContada>,
        programa: Option<PathBuf>,
    ) -> Self {
        CapsulaPuesta {
            servidor: contada.as_ref().and_then(|c| c.servidor).map(Into::into),
            paquete,
            contada,
            ofrecida: None,
            registro: vec![],
            programa,
            n: 0,
            marcha: None,
            vida: Vida::default(),
        }
    }
    /// Ponerla otra vez no cambiaría nada. La que se cayó sí se vuelve a poner: así se enciende de nuevo.
    fn es_la_misma(&self, p: &Paquete, programa: &Option<PathBuf>) -> bool {
        self.servidor != Some(EstadoServidor::Cayo)
            && self.programa == *programa
            && self.paquete.as_ref().is_some_and(|m| m.es_igual(p))
    }
    /// La que puse yo. De la de otra persona solo tengo lo que me contaron.
    pub fn mia(&self) -> Option<&Arc<Paquete>> {
        self.paquete.as_ref()
    }
    /// Un servidor, o un programa de quien la puso.
    pub fn trae_servidor(&self) -> bool {
        let receta = |p: &Arc<Paquete>| matches!(p.manifiesto.clase, Clase::Receta);
        let mia = self.paquete.as_ref();
        mia.map_or(self.servidor.is_some(), |p| !receta(p))
    }
    /// Es la de otra persona, y a quien la tenga lo lleva directo a la partida.
    pub fn mete_directo(&self) -> bool {
        self.contada.as_ref().is_some_and(|c| c.directa)
    }
    pub fn id(&self) -> &str {
        match (&self.paquete, &self.contada) {
            (Some(p), _) => &p.manifiesto.id,
            (_, Some(c)) => &c.id,
            _ => "",
        }
    }
    pub fn nombre(&self) -> &str {
        match (&self.paquete, &self.contada) {
            (Some(p), _) => &p.manifiesto.nombre,
            (_, Some(c)) => &c.nombre,
            _ => "",
        }
    }
    pub fn pasos(&self, datos: &DatosSala, idioma: Idioma) -> Vec<Paso> {
        match (&self.paquete, &self.contada) {
            (Some(p), _) => pasos_de(&p.manifiesto, datos, idioma),
            (_, Some(c)) => c.pasos(idioma == Idioma::En),
            _ => vec![],
        }
    }
    pub fn grupos(&self) -> Vec<Ipv4Addr> {
        match (&self.paquete, &self.contada) {
            (Some(p), _) => p.manifiesto.grupos.clone(),
            (_, Some(c)) => c.grupos.clone(),
            _ => vec![],
        }
    }
    /// Los puertos que me cuentan no se abren: eso solo lo decide una cápsula `instalada` en esta PC.
    pub fn marcas(&self, instalada: Option<&Paquete>) -> Vec<Marca> {
        let Some(p) = self.paquete.as_deref().or(instalada) else {
            return vec![];
        };
        let mut v = p.manifiesto.puertos.clone();
        if let (Clase::Servidor(s), Some(_)) = (&p.manifiesto.clase, &self.paquete) {
            v.extend(&s.escucha);
        }
        v.into_iter()
            .map(|p| Marca::Puerto {
                puerto: p.numero,
                udp: p.udp,
            })
            .collect()
    }
    pub async fn apagar(self) {
        drop(self.vida);
        if let Some(Cuidada { gente, fin }) = self.marcha {
            drop(gente);
            let _ = fin.await;
        }
    }
}

/// Donde iría el nombre de quien no lo ha dicho no queda un hueco.
fn pasos_de(m: &Manifiesto, datos: &DatosSala, idioma: Idioma) -> Vec<Paso> {
    let mut datos = datos.clone();
    for nombre in [&mut datos.anfitrion, &mut datos.mi_nombre] {
        if nombre.is_empty() {
            *nombre = if idioma == Idioma::En {
                "someone"
            } else {
                "alguien"
            }
            .into();
        }
    }
    m.pasos(&datos, idioma)
}

impl Cerebro {
    pub(super) fn idioma(&self) -> Idioma {
        texto::idioma(self.ajustes.idioma)
    }
    pub(super) fn no_sirve(&self, f: &Falla) -> Problema {
        Problema::con(Codigo::CapsulaNoSirve, f.texto(self.idioma()))
    }
    pub(super) fn no_instalada(&self) -> Problema {
        self.no_sirve(&Falla::nueva("id", "no está instalada", "is not installed"))
    }

    pub(super) fn datos_de_muestra(&self) -> DatosSala {
        let ip = Ipv4Addr::new(192, 168, 213, ANFITRION);
        let nombre = self.perfil.nombre.clone();
        DatosSala {
            soy_anfitrion: true,
            anfitrion: nombre.clone(),
            ip_anfitrion: ip,
            mi_nombre: nombre,
            mi_ip: ip,
        }
    }
    /// El nombre y la dirección con que se entra a la partida: los de quien la aloja.
    pub(super) fn datos_de_sala(&self) -> Option<DatosSala> {
        self.datos_con(self.sala.as_ref()?.lugar_que_aloja())
    }
    /// Para los servidores: corren siempre en la PC de quien abrió la burbuja.
    pub(super) fn datos_de_quien_abrio(&self) -> Option<DatosSala> {
        self.datos_con(ANFITRION)
    }
    fn datos_con(&self, lugar: u8) -> Option<DatosSala> {
        let s = self.sala.as_ref()?;
        let mi_nombre = &self.perfil.nombre;
        let yo = lugar == s.lugar;
        let suyo = if yo {
            mi_nombre
        } else {
            s.nombre_del_lugar(lugar)?
        };
        Some(DatosSala {
            soy_anfitrion: yo,
            anfitrion: suyo.clone(),
            ip_anfitrion: s.ip(lugar)?,
            mi_nombre: mi_nombre.clone(),
            mi_ip: s.mi_ip()?,
        })
    }

    // --- En la sala ---

    /// Al elegir un juego se usa la cápsula que le toque, si no hay nada que preguntar. La que ya está, si es de ese juego, se queda.
    pub(super) fn capsula_sola(&mut self, juego: &str) {
        let Some(juego) = self.mi_juego(juego) else {
            return;
        };
        let suya = self
            .tienda
            .para_juego(juego.ejecutable().as_deref(), juego.steam);
        let puesta = self.sala.as_ref().and_then(|s| s.capsula.as_ref()?.mia());
        let sigue = puesta.map(|p| &p.manifiesto).filter(|m| {
            let indicio = self.indicio(juego, m);
            indicio.is_some_and(|i| i.seguro() || suya.is_none())
        });
        let id = sigue.map(|m| m.id.as_str()).or(suya).map(str::to_string);
        let lista = id.and_then(|id| {
            let p = self.tienda.dar(&id)?;
            let autorizado = self.programa_de(&p);
            (!matches!(p.manifiesto.clase, Clase::Programa(_)) || autorizado.is_some())
                .then_some((p, autorizado))
        });
        match lista {
            Some((p, autorizado)) => self.poner_capsula(p, autorizado),
            None => self.soltar_capsula(),
        }
    }

    pub(super) fn usar_capsula(&mut self, id: &str, programa: Option<PathBuf>) -> Resultado {
        let Some(s) = &self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if !s.soy_anfitrion {
            return interno("la cápsula la pone quien abrió la burbuja");
        }
        let Some(p) = self.tienda.dar(id) else {
            return Err(self.no_instalada());
        };
        let mut autorizado = None;
        if let Some(huella) = p.huella_del_programa() {
            if let Some(ruta) = programa {
                let huella = huella.into();
                self.juegos
                    .programas
                    .insert(id.into(), ProgramaAutorizado { huella, ruta });
                self.guardar_juegos();
            }
            autorizado = self.programa_de(&p);
            if autorizado.is_none() {
                return Err(self.no_sirve(&Falla::nueva(
                    "program",
                    "falta elegir su archivo",
                    "its file has not been picked yet",
                )));
            }
        }
        self.poner_juego_de_capsula(&p.manifiesto);
        self.poner_capsula(p, autorizado);
        HECHO
    }

    fn poner_capsula(&mut self, p: Arc<Paquete>, programa: Option<PathBuf>) {
        let puesta = self.sala.as_ref().and_then(|s| s.capsula.as_ref());
        if puesta.is_some_and(|c| c.es_la_misma(&p, &programa)) {
            return;
        }
        self.guardar_la_anterior();
        let puesta = CapsulaPuesta::nueva(Some(p), None, programa);
        let servidor = puesta.trae_servidor();
        if let Some(s) = &mut self.sala {
            s.capsula = Some(puesta);
        }
        // Un servidor no lo aloja un invitado.
        if servidor && self.sala.as_ref().is_some_and(|s| !s.alojo()) {
            self.queda_libre();
        }
        self.resuelto(&[Codigo::CapsulaFallo, Codigo::CapsulaNoSirve]);
        self.cambio_la_capsula();
        self.revisar_servidor();
        self.mirar_si_contesta();
    }

    pub(super) fn soltar_capsula(&mut self) {
        if self.guardar_la_anterior() {
            self.quitar_juego_de_capsula();
            self.cambio_la_capsula();
        }
    }

    /// Apaga aparte la que hubiera.
    fn guardar_la_anterior(&mut self) -> bool {
        let Some(vieja) = self.sala.as_mut().and_then(|s| s.capsula.take()) else {
            return false;
        };
        if vieja.ofrecida.is_some() {
            // La que sigue puede ser otra versión con el mismo nombre: lo ofrecido ya no vale.
            self.a_todos(&MsjSala::Capsula(None), None);
        }
        self.despedidas.spawn(vieja.apagar());
        true
    }

    fn cambio_la_capsula(&mut self) {
        self.poner_grupos();
        self.trabajar_escudo();
        self.contar_capsula();
        self.mirar_lo_mio();
    }

    /// Cada invitado recibe los pasos con su nombre y su dirección ya puestos.
    pub(super) fn contar_capsula(&mut self) {
        let Some(s) = self.sala.as_ref().filter(|s| s.soy_anfitrion) else {
            return;
        };
        for id in s.gente.iter().map(|p| p.id).collect::<Vec<_>>() {
            let c = self.capsula_para(id);
            self.decir_en_sala(id, MsjSala::Capsula(c));
        }
    }

    pub(super) fn capsula_para(&self, id: Id) -> Option<CapsulaContada> {
        let s = self.sala.as_ref()?;
        let (c, invitado) = (s.capsula.as_ref()?, s.persona(id)?);
        let m = &c.paquete.as_ref()?.manifiesto;
        let aloja = s.lugar_que_aloja();
        // Una versión vieja le daría a su juego la dirección de quien abrió la burbuja: que siga los pasos.
        let a_mano = m.entra_directo() && aloja != ANFITRION && !invitado.trato.entiende;
        // Aunque todavía no se encienda: así nadie más se ofrece a alojar.
        let encendiendo = c.trae_servidor().then_some(EstadoServidor::Encendiendo);
        let datos = DatosSala {
            soy_anfitrion: invitado.lugar == aloja,
            mi_nombre: invitado.nombre.clone(),
            mi_ip: s.ip(invitado.lugar)?,
            ..self.datos_de_sala()?
        };
        let pasos =
            pasos_de(m, &datos, Idioma::Es)
                .into_iter()
                .zip(pasos_de(m, &datos, Idioma::En));
        let pasos = pasos.map(|(es, en)| PasoContado {
            es: es.texto,
            en: en.texto,
            copiar: es.copiar,
        });
        let primero = a_mano.then(|| PasoContado {
            es: ENTRA_A_MANO.0.into(),
            en: ENTRA_A_MANO.1.into(),
            copiar: None,
        });
        Some(CapsulaContada {
            id: if a_mano { String::new() } else { m.id.clone() },
            nombre: m.nombre.clone(),
            pasos: primero.into_iter().chain(pasos).collect(),
            grupos: m.grupos.clone(),
            servidor: c.servidor.or(encendiendo).map(Into::into),
            directa: m.entra_directo() && !a_mano,
        })
    }

    pub(super) fn cuentan_capsula(&mut self, c: Option<CapsulaContada>) {
        let Some(s) = &mut self.sala else { return };
        s.capsula = c.map(|c| CapsulaPuesta::nueva(None, Some(c), None));
        if s.capsula.as_ref().is_some_and(CapsulaPuesta::trae_servidor) {
            self.dejar_de_pedir(Problema::con(Codigo::Interno, "se cambió de cápsula"));
        }
        self.reconocer_el_de_la_sala();
        self.poner_grupos();
        self.trabajar_escudo();
        self.revisar_la_compartida();
        self.mirar_lo_mio();
    }

    /// La que dice quien abrió la burbuja, si la tengo y es para el juego que puse en la sala. Nombrar otra de las mías no abre
    /// sus puertos ni le pasa sus argumentos a mi juego.
    pub(super) fn capsula_de_mi_juego(&self) -> Option<Arc<Paquete>> {
        let dicha = self.sala.as_ref()?.capsula.as_ref()?.id();
        let juego = self.mio_en_sala()?;
        let programa = juego.ejecutable();
        let suyas = self.tienda.de_juego(programa.as_deref(), juego.steam);
        let esa = suyas.into_iter().find(|p| p.manifiesto.id == dicha);
        esa.cloned()
    }

    /// La que habla con mi juego: la que puse yo, o la de la sala si la tengo instalada para él.
    pub(super) fn capsula_que_vale(&self) -> Option<Arc<Paquete>> {
        let puesta = self.sala.as_ref()?.capsula.as_ref()?;
        let mia = puesta.paquete.clone();
        mia.or_else(|| self.capsula_de_mi_juego())
    }

    /// Qué pasa al abrir mi juego para entrar a la partida de otra persona. Quien la aloja la crea: no entra a ninguna.
    pub(super) fn entrada(&self) -> Entrada {
        let (Some(s), mio) = (&self.sala, self.mio_en_sala()) else {
            return Entrada::PorPasos;
        };
        // A ese no se le puede decir a dónde entrar: con la cápsula sería igual.
        if mio.is_some_and(|j| !j.admite_argumentos()) {
            return Entrada::PorPasos;
        }
        let esa = s.capsula.as_ref().filter(|c| c.mete_directo());
        // Una de antes, que no mete a la sala como la suya, es como no tenerla.
        let con_piloto = s.emulador.es_con_piloto();
        let sirve = |id| {
            self.tienda.dar(id).is_some_and(|p| {
                let m = &p.manifiesto;
                m.entra_directo() && (m.asistencia.is_some() || !con_piloto)
            })
        };
        if esa.is_some_and(|c| !sirve(c.id())) {
            return Entrada::FaltaCapsula;
        }
        let entra = self
            .capsula_que_vale()
            .is_some_and(|p| p.manifiesto.entra_directo());
        if entra && mio.is_some() && s.lugar_que_aloja() != s.lugar {
            Entrada::Directa
        } else {
            Entrada::PorPasos
        }
    }

    /// Salen de una cápsula instalada en esta PC. Un invitado que no la tiene abre su juego sin nada de más.
    pub(super) fn argumentos_de_la_capsula(&self) -> Vec<String> {
        let Some(datos) = self.datos_de_sala() else {
            return vec![];
        };
        self.capsula_que_vale()
            .map(|p| p.manifiesto.argumentos(&datos))
            .unwrap_or_default()
    }

    // --- Servidor ---

    fn mi_capsula(&mut self) -> Option<&mut CapsulaPuesta> {
        self.sala.as_mut()?.capsula.as_mut()
    }

    fn gente_para_el_servidor(&self) -> Vec<Persona> {
        let Some(s) = self.sala.as_ref() else {
            return vec![];
        };
        let yo = s.mi_ip().map(|ip| Persona {
            nombre: self.perfil.nombre.clone(),
            ip,
            anfitrion: true,
        });
        let demas = s.gente.iter().filter_map(|p| {
            Some(Persona {
                nombre: p.nombre.clone(),
                ip: s.ip(p.lugar)?,
                anfitrion: false,
            })
        });
        yo.into_iter().chain(demas).collect()
    }
    pub(super) fn gente_al_servidor(&self) {
        let marcha = self
            .sala
            .as_ref()
            .and_then(|s| s.capsula.as_ref()?.marcha.as_ref());
        if let Some(m) = marcha {
            let _ = m.gente.send(self.gente_para_el_servidor());
        }
    }

    /// Enciende el servidor si la cápsula trae uno, ya hay dirección donde abrirlo y no está encendido.
    pub(super) fn revisar_servidor(&mut self) {
        let n = self.otro();
        let (Some(datos), gente) = (self.datos_de_quien_abrio(), self.gente_para_el_servidor())
        else {
            return;
        };
        let Some(s) = self
            .sala
            .as_mut()
            .filter(|s| s.soy_anfitrion && s.tarjeta().is_some())
        else {
            return;
        };
        let sala = s.n;
        let Some(c) = s.capsula.as_mut().filter(|c| c.servidor.is_none()) else {
            return;
        };
        let Some(paquete) = c.paquete.clone() else {
            return;
        };
        let programa = c.programa.clone();
        if matches!(paquete.manifiesto.clase, Clase::Receta) {
            return;
        }
        (c.n, c.servidor) = (n, Some(EstadoServidor::Encendiendo));
        let (ip, ejecutable) = (
            self.o.equipo.ip_de_servidores(datos.mi_ip),
            self.o.ejecutable.clone(),
        );
        let (vigente, cola) = (c.vida.testigo(), self.turno_servidor.clone());
        self.lanzar(async move {
            // El anterior puede tener todavía los mismos puertos.
            let turno = cola.lock_owned().await;
            if !vigente.vive() {
                return None;
            }
            let r = match programa {
                Some(elegido) => match ::capsulas::preparar(&paquete, &elegido, &datos) {
                    Ok(orden) => orden.encender().await,
                    Err(f) => Err(f),
                },
                None => ::capsulas::encender(&paquete, &ejecutable, ip, gente).await,
            };
            Some(Aviso::Sala(sala, DeSala::Marcha { n, r, turno }))
        });
        self.contar_capsula();
    }

    pub(super) fn servidor_encendio(
        &mut self,
        n: u64,
        r: Result<Marcha, Falla>,
        turno: OwnedMutexGuard<()>,
    ) {
        let idioma = self.idioma();
        let (Some(sala), buzon) = (self.sala.as_ref().map(|s| s.n), self.buzon.clone()) else {
            return;
        };
        let Some(c) = self.mi_capsula().filter(|c| c.n == n) else {
            let tarde =
                super::sala::llego_tarde(DeSala::Marcha { n, r, turno }, self.cables.clone());
            self.despedidas.spawn(tarde);
            return;
        };
        match r {
            Ok(m) => {
                let (gente, cambios) = mpsc::unbounded_channel();
                c.marcha = Some(Cuidada {
                    gente,
                    fin: tokio::spawn(cuidar(m, turno, cambios, sala, n, buzon)),
                });
                self.gente_al_servidor();
            }
            Err(f) => {
                c.servidor = Some(EstadoServidor::Cayo);
                c.registro = vec![f.texto(idioma)];
                self.poner_problema(Problema::con(Codigo::CapsulaFallo, f.texto(idioma)));
                self.contar_capsula();
                self.mirar_si_contesta();
            }
        }
    }

    pub(super) fn servidor_dijo(&mut self, n: u64, estado: EstadoServidor, registro: Vec<String>) {
        let Some(c) = self.mi_capsula().filter(|c| c.n == n) else {
            return;
        };
        c.registro = registro;
        if c.servidor == Some(estado) {
            return;
        }
        c.servidor = Some(estado);
        if estado == EstadoServidor::Cayo {
            let nombre = c.nombre().to_string();
            self.poner_problema(Problema::con(Codigo::CapsulaFallo, nombre));
        }
        self.contar_capsula();
        self.trabajar_escudo();
        self.mirar_si_contesta();
    }
}

/// Cuenta lo que le pasa al servidor hasta que se suelta el canal de la gente; entonces lo apaga, espera y cede el `turno`.
async fn cuidar(
    mut m: Marcha,
    turno: OwnedMutexGuard<()>,
    mut cambios: mpsc::UnboundedReceiver<Vec<Persona>>,
    sala: u64,
    n: u64,
    buzon: mpsc::UnboundedSender<Aviso>,
) {
    let mut contado = (None, vec![]);
    let mut caido = false;
    loop {
        let ultimos = m.registro();
        let renglones: Vec<String> = ultimos
            .iter()
            .skip(ultimos.len().saturating_sub(RENGLONES))
            .map(|r| limpiar(r, 500))
            .collect();
        let ahora = (Some(m.estado()), renglones);
        if ahora != contado {
            contado = ahora.clone();
            if let (Some(estado), registro) = ahora {
                caido = estado == EstadoServidor::Cayo;
                let _ = buzon.send(Aviso::Sala(
                    sala,
                    DeSala::Servidor {
                        n,
                        estado,
                        registro,
                    },
                ));
            }
        }
        tokio::select! {
            _ = m.cambio(), if !caido => {}
            () = tokio::time::sleep(Duration::from_secs(1)), if !caido => {}
            g = cambios.recv() => match g {
                Some(g) => m.poner_gente(g),
                None => break,
            },
        }
    }
    m.apagar().await;
    drop(turno);
}
