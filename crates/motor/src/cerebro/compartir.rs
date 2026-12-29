//! Compartir la cápsula de la burbuja, como una invitación. A todos les llega su ficha; los bytes, solo a quien la quiere ver. Lo que llega
//! es un archivo de otra persona: se revisa igual que cualquiera, y hasta que se acepta no toca el disco ni abre nada.
use super::{
    Cerebro, HECHO, falla,
    gente::Persona,
    interno,
    sala::{SalaViva, al_final},
};
use crate::{
    avisos::{Aviso, DeSala, Responde},
    cubeta::Cubeta,
    imagenes::Huella,
    mensajes::{MsjSala, OfertaContada, TOPE_CAPSULA},
};
use ::capsulas::{Falla, Paquete};
use comun::{
    Id,
    api::{Codigo, Oferta, Reparto, Resultado, Suceso},
};
use std::{
    io,
    sync::Arc,
    time::{Duration, Instant},
};

/// Quien no contesta en este rato trae una versión que no puede recibirla.
const CONTESTAN: Duration = Duration::from_secs(5);
/// Cuántas veces se me pregunta por una distinta. Las que pasen de ahí llegan ya apartadas.
const PREGUNTAS: (Duration, u32) = (Duration::from_secs(60), 3);
const TOPE_APARTADAS: usize = 50;

/// La que me comparten en esta sala. Solo hay una: la nueva ocupa el lugar de la anterior.
pub(super) struct Compartida {
    oferta: Option<OfertaContada>,
    /// Por las que no se pregunta: dije «Ahora no», ya las tuve, o cambian demasiado.
    apartadas: Vec<Huella>,
    preguntas: Cubeta,
    pedida: Option<Pedida>,
    /// La última que se enseñó: es la única que se puede instalar.
    mirada: Option<Box<Paquete>>,
    /// Cuál le dije a quien abrió la burbuja que tengo, en este enlace.
    dije: Option<Huella>,
}
struct Pedida {
    desde: Instant,
    esperan: Vec<Responde>,
    /// Ya llegó y se está revisando.
    llego: bool,
}
impl Default for Compartida {
    fn default() -> Self {
        Compartida {
            oferta: None,
            apartadas: vec![],
            preguntas: Cubeta::cada(PREGUNTAS.0, PREGUNTAS.1),
            pedida: None,
            mirada: None,
            dije: None,
        }
    }
}
impl Compartida {
    /// Quien abrió la burbuja me va a contar todo otra vez.
    pub fn otro_enlace(&mut self) {
        self.dije = None;
    }
    /// Los que esperaban verla. Ya no la pido.
    pub fn esperan(&mut self) -> Vec<Responde> {
        self.pedida.take().map_or(vec![], |p| p.esperan)
    }
    fn apartar(&mut self, h: Huella) {
        al_final(&mut self.apartadas, h, TOPE_APARTADAS, |x| *x == h);
    }
}

impl Cerebro {
    // --- Quien la puso ---

    /// La de mi burbuja, si la puse yo y no viene con Burbuja.
    fn la_que_comparto<'a>(&self, s: &'a SalaViva) -> Option<&'a Arc<Paquete>> {
        let mia = s.capsula.as_ref()?.mia()?;
        (!self.tienda.es_incluida(&mia.manifiesto.id)).then_some(mia)
    }

    pub(super) fn reparto(&self, s: &SalaViva) -> Option<Reparto> {
        let huella = self.la_que_comparto(s)?.huella();
        let quienes = |son: &dyn Fn(&Persona) -> bool| {
            let v = s.presentes().filter(|p| son(p));
            v.map(|p| p.id).collect::<Vec<Id>>()
        };
        // Las de antes de la 0.1.4 no saben leer una que pide el piloto.
        let pide = self.la_que_comparto(s)?.manifiesto.asistencia.is_some();
        let sin_contestar = |p: &Persona| {
            let (e, entiende) = (p.enlace.as_ref(), p.trato.entiende);
            let sabe = entiende && (!pide || p.trae.entiende);
            !sabe && e.is_some_and(|e| e.lleva() >= CONTESTAN)
        };
        Some(Reparto {
            tienen: quienes(&|p| p.trato.tiene == Some(huella)),
            ofrecida: s.capsula.as_ref().is_some_and(|c| c.ofrecida.is_some()),
            no_pueden: quienes(&sin_contestar),
        })
    }

    pub(super) fn compartir_capsula(&mut self, responde: Responde) {
        let Some(s) = &self.sala else {
            return self.contestar(responde, falla(Codigo::SalaCerrada));
        };
        let Some(mia) = self.la_que_comparto(s).cloned() else {
            let r = interno("aquí no hay una cápsula que compartir");
            return self.contestar(responde, r);
        };
        if s.capsula.as_ref().is_some_and(|c| c.ofrecida.is_some()) {
            return self.contestar(responde, HECHO);
        }
        let n = s.n;
        self.lanzar_pesado(move || {
            let lista = DeSala::ParaCompartir(mia.huella(), mia.comprimir(), responde);
            Some(Aviso::Sala(n, lista))
        });
    }

    pub(super) fn lista_para_compartir(
        &mut self,
        h: Huella,
        zip: io::Result<Vec<u8>>,
    ) -> Resultado {
        let zip = match zip {
            Ok(zip) if zip.len() <= TOPE_CAPSULA => zip,
            Ok(_) => return falla(Codigo::CapsulaPesada),
            Err(e) => {
                tracing::warn!("la cápsula no se pudo preparar para compartirla: {e}");
                return interno("la cápsula no se pudo preparar");
            }
        };
        let puesta = self.sala.as_mut().and_then(|s| s.capsula.as_mut());
        let Some(c) = puesta.filter(|c| c.mia().is_some_and(|p| p.huella() == h)) else {
            return interno("se cambió de cápsula");
        };
        c.ofrecida = Some(Arc::new(zip));
        let gente = self.sala.iter().flat_map(|s| &s.gente);
        for id in gente.map(|p| p.id).collect::<Vec<_>>() {
            self.ofrecer_a(id);
        }
        HECHO
    }

    /// Si ya se compartió, su Burbuja la puede recibir y no la tiene.
    pub(super) fn ofrecer_a(&mut self, id: Id) {
        let Some(s) = &self.sala else { return };
        let (Some(c), Some(p)) = (&s.capsula, s.persona(id)) else {
            return;
        };
        let (Some(zip), Some(mia)) = (&c.ofrecida, c.mia()) else {
            return;
        };
        let (m, huella) = (&mia.manifiesto, mia.huella());
        let sabe = p.trato.entiende && (m.asistencia.is_none() || p.trae.entiende);
        if !sabe || p.trato.tiene == Some(huella) {
            return;
        }
        let ficha = OfertaContada {
            id: m.id.clone(),
            nombre: m.nombre.clone(),
            version: m.version.clone(),
            huella,
            peso: zip.len() as u32,
        };
        self.decir_en_sala(id, MsjSala::Ofrece(ficha));
    }

    /// Solo la que comparto, y sin que nadie la pueda pedir sin parar.
    pub(super) fn dar_capsula(&mut self, a: Id, h: Huella) {
        let Some(s) = &mut self.sala else { return };
        let puesta = s.capsula.as_ref();
        let esa = puesta.filter(|c| c.mia().is_some_and(|p| p.huella() == h));
        let Some(zip) = esa.and_then(|c| c.ofrecida.clone()) else {
            return;
        };
        let cabe = |p: &mut Persona| p.trato.pide.cabe(Instant::now());
        if s.persona_mut(a).is_some_and(cabe) {
            self.decir_en_sala(a, MsjSala::Llevate(h, zip.to_vec()));
        }
    }

    pub(super) fn dice_que_la_tiene(&mut self, de: Id, h: Huella) {
        if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(de)) {
            p.trato.tiene = Some(h);
        }
    }

    // --- A quien se la comparten ---

    pub(super) fn oferta(&self, s: &SalaViva) -> Option<Oferta> {
        let o = s.compartida.oferta.as_ref()?;
        let mia = self.tienda.dar(&o.id).map(|p| p.huella());
        (mia != Some(o.huella)).then(|| Oferta {
            de: s.anfitrion,
            id: o.id.clone(),
            nombre: o.nombre.clone(),
            version: o.version.clone(),
            tengo_otra: mia.is_some(),
            apartada: s.compartida.apartadas.contains(&o.huella),
        })
    }

    /// De quien abrió la burbuja, y solo la que tiene puesta.
    pub(super) fn me_ofrecen(&mut self, o: OfertaContada) {
        let mia = self.tienda.dar(&o.id).map(|p| p.huella());
        let incluida = self.tienda.es_incluida(&o.id);
        let Some(s) = &mut self.sala else { return };
        if incluida || s.capsula.as_ref().is_none_or(|c| c.id() != o.id) {
            return;
        }
        let (anfitrion, h, c) = (s.anfitrion, o.huella, &mut s.compartida);
        if c.oferta.as_ref().is_some_and(|x| x.huella == h) {
            return self.pedir_la_compartida();
        }
        let pregunta =
            mia != Some(h) && !c.apartadas.contains(&h) && c.preguntas.cabe(Instant::now());
        if !pregunta {
            c.apartar(h);
        }
        self.soltar_la_compartida();
        if let Some(s) = &mut self.sala {
            s.compartida.oferta = Some(o);
        }
        if pregunta {
            tracing::info!("{} comparte su cápsula", anfitrion.corta());
            self.suceder(Suceso::Comparte(anfitrion));
        }
    }

    /// La que me ofrecían ya no es la de la burbuja.
    fn soltar_la_compartida(&mut self) {
        let Some(s) = &mut self.sala else { return };
        s.compartida.oferta = None;
        for responde in s.compartida.esperan() {
            self.contestar(responde, interno("se cambió de cápsula"));
        }
    }

    /// Me contaron cuál es la cápsula de la burbuja, o cambiaron las que tengo.
    pub(super) fn revisar_la_compartida(&mut self) {
        let Some(s) = self.sala.as_ref().filter(|s| !s.soy_anfitrion) else {
            return;
        };
        let id = s.capsula.as_ref().map(|c| c.id()).unwrap_or_default();
        let otra = (s.compartida.oferta.as_ref()).is_some_and(|o| o.id != id);
        let mia = self.tienda.dar(id).map(|p| p.huella());
        if otra {
            self.soltar_la_compartida();
        }
        // La quité: digo que tengo una que no es de nadie.
        if mia.is_none()
            && let Some(s) = &mut self.sala
            && s.compartida.dije.take().is_some()
        {
            let anfitrion = s.anfitrion;
            self.decir_en_sala(anfitrion, MsjSala::YaLaTengo([0; 32]));
        }
        let (Some(s), Some(h)) = (&mut self.sala, mia) else {
            return;
        };
        let (anfitrion, c) = (s.anfitrion, &mut s.compartida);
        // Si un día la quito, no se me vuelve a preguntar.
        if c.oferta.as_ref().is_some_and(|o| o.huella == h) {
            c.apartar(h);
        }
        if s.partida.cualquiera && c.dije.replace(h) != Some(h) {
            self.decir_en_sala(anfitrion, MsjSala::YaLaTengo(h));
        }
    }

    pub(super) fn mirar_oferta(&mut self, responde: Responde) {
        let hay = |s: &&mut SalaViva| s.compartida.oferta.is_some();
        let Some(s) = self.sala.as_mut().filter(hay) else {
            return self.contestar(responde, interno("nadie comparte una cápsula"));
        };
        let c = &mut s.compartida;
        if let Some(p) = &mut c.pedida {
            return p.esperan.push(responde);
        }
        let es_esa = |p: &Paquete| c.oferta.as_ref().is_some_and(|o| o.huella == p.huella());
        if c.mirada.as_deref().is_some_and(es_esa) {
            let r = self.ensenar_la_compartida();
            return self.contestar(responde, r);
        }
        c.pedida = Some(Pedida {
            desde: Instant::now(),
            esperan: vec![responde],
            llego: false,
        });
        self.pedir_la_compartida();
    }

    /// Si alguien la espera y no ha llegado. Tras un corte se vuelve a ofrecer, y a pedir.
    fn pedir_la_compartida(&mut self) {
        let Some(s) = &self.sala else { return };
        let (Some(o), Some(p)) = (&s.compartida.oferta, &s.compartida.pedida) else {
            return;
        };
        if !p.llego {
            self.decir_en_sala(s.anfitrion, MsjSala::DameCapsula(o.huella));
        }
    }

    pub(super) fn pulso_de_la_compartida(&mut self) {
        let paciencia = self.o.tiempos.respuesta;
        let Some(s) = &mut self.sala else { return };
        let vencida = |p: &Pedida| !p.llego && p.desde.elapsed() >= paciencia;
        if s.compartida.pedida.as_ref().is_some_and(vencida) {
            let (esperan, nombre) = (s.compartida.esperan(), s.nombre_anfitrion.clone());
            let no = super::sobre_alguien(Codigo::NoHayCamino, nombre);
            for responde in esperan {
                self.contestar(responde, Err(no.clone()));
            }
        }
    }

    /// Solo se revisa si se pidió, y una vez.
    pub(super) fn llego_la_compartida(&mut self, h: Huella, zip: Vec<u8>) {
        let Some(s) = &mut self.sala else { return };
        let c = &mut s.compartida;
        let (Some(o), Some(p)) = (&c.oferta, &mut c.pedida) else {
            return;
        };
        if o.huella != h || std::mem::replace(&mut p.llego, true) {
            return;
        }
        let (n, id, tienda) = (s.n, o.id.clone(), self.tienda.clone());
        self.lanzar_pesado(move || {
            let r = tienda.revisar_recibida(&zip).and_then(|p| {
                if (p.huella(), &p.manifiesto.id) == (h, &id) {
                    return Ok(Box::new(p));
                }
                Err(Falla::nueva(
                    id,
                    "no es la que se ofreció",
                    "is not the one that was offered",
                ))
            });
            Some(Aviso::Sala(n, DeSala::CompartidaRevisada(h, r)))
        });
    }

    pub(super) fn compartida_revisada(&mut self, h: Huella, r: Result<Box<Paquete>, Falla>) {
        let Some(s) = &mut self.sala else { return };
        let c = &mut s.compartida;
        // A quienes esperaban otra ya se les dijo.
        if c.oferta.as_ref().is_none_or(|o| o.huella != h) {
            return;
        }
        let esperan = c.esperan();
        let r = match r {
            Ok(p) => {
                c.mirada = Some(p);
                self.ensenar_la_compartida()
            }
            Err(f) => {
                tracing::warn!("la cápsula que comparten no sirve: {f}");
                Err(self.no_sirve(&f))
            }
        };
        for responde in esperan {
            self.contestar(responde, r.clone());
        }
    }

    fn ensenar_la_compartida(&self) -> Resultado {
        let mirada = self
            .sala
            .as_ref()
            .and_then(|s| s.compartida.mirada.as_ref());
        mirada.map_or_else(
            || interno("nadie comparte una cápsula"),
            |p| Ok(self.ensenar(p)),
        )
    }

    /// Instala la que la persona vio, aunque ya se ofrezca otra.
    pub(super) fn instalar_oferta(&mut self, responde: Responde) {
        let s = self.sala.as_ref();
        match s.and_then(|s| s.compartida.mirada.clone()) {
            Some(p) => self.instalar(*p, responde),
            None => self.contestar(responde, interno("esa cápsula no se ha mirado")),
        }
    }

    pub(super) fn rechazar_oferta(&mut self) -> Resultado {
        let c = self.sala.as_mut().map(|s| &mut s.compartida);
        if let Some(c) = c
            && let Some(h) = c.oferta.as_ref().map(|o| o.huella)
        {
            c.apartar(h);
        }
        HECHO
    }
}
