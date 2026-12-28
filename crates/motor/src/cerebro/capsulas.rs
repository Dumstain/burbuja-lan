//! La cápsula de la sala: pasos, argumentos y, en la PC del anfitrión, su servidor.
use super::{Cerebro, HECHO, falla, interno};
use crate::{
    avisos::{Aviso, DeSala},
    guardado::ProgramaAutorizado,
    mensajes::{ANFITRION, CapsulaContada, MsjSala, PasoContado},
    texto::{self, limpiar},
    vida::Vida,
};
use ::capsulas::{Clase, DatosSala, Falla, Manifiesto, Marcha, Paquete, Persona};
use ::juegos::Juego;
use comun::{
    Id,
    api::{Codigo, Entrada, EstadoServidor, Idioma, Paso, Problema, Resultado},
};
use escudo::Marca;
use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{OwnedMutexGuard, mpsc},
    task::JoinHandle,
};

const RENGLONES: usize = 40;

/// La que está puesta en la sala.
pub(super) struct CapsulaPuesta {
    /// La mía. Un invitado solo tiene lo que le contaron.
    paquete: Option<Arc<Paquete>>,
    contada: Option<CapsulaContada>,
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
    /// La puse yo, no me la contaron.
    pub fn es_mia(&self) -> bool {
        self.paquete.is_some()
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
    pub(super) fn datos_de_sala(&self) -> Option<DatosSala> {
        let s = self.sala.as_ref()?;
        Some(DatosSala {
            soy_anfitrion: s.soy_anfitrion,
            anfitrion: s.nombre_anfitrion.clone(),
            ip_anfitrion: s.ip(ANFITRION)?,
            mi_nombre: self.perfil.nombre.clone(),
            mi_ip: s.mi_ip()?,
        })
    }

    // --- En la sala ---

    /// Al elegir un juego se usa la cápsula que le toque, si no hay nada que preguntar.
    pub(super) fn capsula_sola(&mut self, programa: Option<&Path>, steam: Option<u32>) {
        let id = self.tienda.para_juego(programa, steam).map(str::to_string);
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
        self.poner_juego_de_capsula(&p.manifiesto.nombre);
        self.poner_capsula(p, autorizado);
        HECHO
    }

    fn poner_capsula(&mut self, p: Arc<Paquete>, programa: Option<PathBuf>) {
        let puesta = self.sala.as_ref().and_then(|s| s.capsula.as_ref());
        if puesta.is_some_and(|c| c.es_la_misma(&p, &programa)) {
            return;
        }
        self.guardar_la_anterior();
        if let Some(s) = &mut self.sala {
            s.capsula = Some(CapsulaPuesta::nueva(Some(p), None, programa));
        }
        self.resuelto(&[Codigo::CapsulaFallo, Codigo::CapsulaNoSirve]);
        self.cambio_la_capsula();
        self.revisar_servidor();
    }

    pub(super) fn soltar_capsula(&mut self) {
        if self.guardar_la_anterior() {
            self.quitar_juego_de_capsula();
            self.cambio_la_capsula();
        }
    }

    /// Apaga aparte la que hubiera.
    pub(super) fn guardar_la_anterior(&mut self) -> bool {
        let Some(vieja) = self.sala.as_mut().and_then(|s| s.capsula.take()) else {
            return false;
        };
        self.despedidas.spawn(vieja.apagar());
        true
    }

    fn cambio_la_capsula(&mut self) {
        self.poner_grupos();
        self.trabajar_escudo();
        self.contar_capsula();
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
        let datos = DatosSala {
            soy_anfitrion: false,
            mi_nombre: invitado.nombre.clone(),
            mi_ip: s.ip(invitado.lugar)?,
            ..self.datos_de_sala()?
        };
        let pasos =
            pasos_de(m, &datos, Idioma::Es)
                .into_iter()
                .zip(pasos_de(m, &datos, Idioma::En));
        Some(CapsulaContada {
            id: m.id.clone(),
            nombre: m.nombre.clone(),
            pasos: pasos
                .map(|(es, en)| PasoContado {
                    es: es.texto,
                    en: en.texto,
                    copiar: es.copiar,
                })
                .collect(),
            grupos: m.grupos.clone(),
            servidor: c.servidor.map(Into::into),
            directa: m.entra_directo(),
        })
    }

    pub(super) fn cuentan_capsula(&mut self, c: Option<CapsulaContada>) {
        let Some(s) = &mut self.sala else { return };
        s.capsula = c.map(|c| CapsulaPuesta::nueva(None, Some(c), None));
        self.poner_grupos();
        self.trabajar_escudo();
    }

    /// La que instalé para el juego que tengo puesto en la sala, si es la que dice el anfitrión. Nombrar otra de las mías no
    /// abre sus puertos ni le pasa sus argumentos a mi juego.
    pub(super) fn capsula_de_mi_juego(&self) -> Option<Arc<Paquete>> {
        let dicha = self.sala.as_ref()?.capsula.as_ref()?.id();
        let juego = self.mio_en_sala()?;
        let suya = self
            .tienda
            .para_juego(juego.programa.as_deref(), juego.steam)?;
        self.tienda.dar(suya).filter(|_| suya == dicha)
    }

    /// Qué le pasa a un invitado al abrir su juego.
    pub(super) fn entrada(&self) -> Entrada {
        let Some(s) = self.sala.as_ref().filter(|s| !s.soy_anfitrion) else {
            return Entrada::PorPasos;
        };
        let contada = s.capsula.as_ref().and_then(|c| c.contada.as_ref());
        if contada.is_some_and(|c| c.directa && self.tienda.dar(&c.id).is_none()) {
            return Entrada::FaltaCapsula;
        }
        let entra = self
            .capsula_de_mi_juego()
            .is_some_and(|p| p.manifiesto.entra_directo());
        if entra && self.mio_en_sala().is_some_and(Juego::admite_argumentos) {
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
        let puesta = self.sala.as_ref().and_then(|s| s.capsula.as_ref());
        let mia = puesta.and_then(|c| c.paquete.clone().or_else(|| self.capsula_de_mi_juego()));
        mia.map(|p| p.manifiesto.argumentos(&datos))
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
        let (Some(datos), gente) = (self.datos_de_sala(), self.gente_para_el_servidor()) else {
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
