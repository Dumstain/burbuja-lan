//! El faro como un camino más. Si por el de Burbuja se llega antes que directo o por el de Cloudflare, los paquetes del juego van por un segundo cable, que
//! solo usa ese faro. El primero ni se entera: sigue vivo, midiéndose y llevando lo que se dicen, y si el faro se cae todo vuelve a él.
//!
//! El segundo lo abre quien había llamado, o quien contestó si es el único al que le parece que conviene. Quien lo abre decide por dónde van los dos: lo que se
//! tarda es la ida de uno y la vuelta del otro, y con uno por cada lado se puede tardar más que por cualquiera de los dos caminos.
use super::{
    Cerebro,
    gente::{ENSEGUIDA, Persona, VECES_ENSEGUIDA},
};
use crate::{
    Tiempos,
    avisos::{Aviso, DeSala},
    mensajes::MsjSala,
    reparto::{self, Boca},
};
use comun::{Id, api::Camino};
use red::{Cable, Enlace, Error};
use std::{sync::Arc, time::Duration};
use tokio::{task::JoinSet, time::sleep};

/// Lo menos que tiene que ganar el faro, además de un 15 %. Un empate es para el camino de siempre: por el faro pasan todos.
const POR_LO_MENOS: Duration = Duration::from_millis(10);
/// Aunque nadie hable, por ahí se oye algo cada segundo. Con este silencio, el faro se cayó.
const CALLADO: Duration = Duration::from_secs(2);
/// Si no se pudo abrir o se calló: cada tropiezo cuesta unos segundos sin que llegue nada. Una Burbuja de antes no sabe de esto, y nunca contesta.
const OTRO_INTENTO: Duration = Duration::from_secs(600);

/// El que hay con una persona, y cuál de los dos lados va ganando.
#[derive(Default)]
pub(super) struct Atajo {
    /// La llave de su segundo cable, si lo abrió esa persona.
    llave: Option<Id>,
    /// El mío, si lo abrí yo.
    cable: Option<Arc<Cable>>,
    enlace: Option<Arc<Enlace>>,
    /// Lee lo que llega por ahí. Se detiene al soltarlo.
    _oye: JoinSet<()>,
    oidos: u64,
    callado: Duration,
    ms: Option<Duration>,
    /// Lo que mando yo va por ahí.
    va: bool,
    /// El rato que lleva ganando el lado que no se usa, y lo que falta para poder cambiar.
    gana: Duration,
    espera: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toca {
    Abrirlo,
    /// Lo que mando va ahora por el otro lado, y la otra persona tiene que hacer lo mismo. Cierto: por el faro.
    Cambiar(bool),
}

impl Atajo {
    fn nuevo(llave: Option<Id>, espera: Duration) -> Self {
        Atajo {
            llave,
            espera,
            ..Atajo::default()
        }
    }

    pub fn abierto(&self) -> bool {
        self.enlace.is_some()
    }

    /// Lo que se tarda por ahí, si lo que mando va por ahí.
    pub fn si_va(&self) -> Option<Duration> {
        self.ms.filter(|_| self.va)
    }

    /// Bytes de paquetes del juego, en los dos sentidos.
    pub fn bytes(&self) -> u64 {
        let v = self.enlace.as_ref().map(|e| e.vista());
        v.map_or(0, |v| v.entrada + v.salida)
    }

    /// Cada segundo. `llame_yo`: al abrir el primer cable. `siempre`: lo que se tarda por ahí. `faro`: lo que se tardaría por el faro, si todavía no hay
    /// segundo.
    pub fn pulso(
        &mut self,
        quien: Id,
        llame_yo: bool,
        siempre: Option<Duration>,
        faro: Option<Duration>,
        paso: Duration,
        t: &Tiempos,
    ) -> Option<Toca> {
        // Si esta PC se durmió o se trabó, el rato de más no cuenta.
        let paso = paso.min(Duration::from_millis(1500));
        let Some(e) = &self.enlace else {
            // De un camino lento de vuelta y no de ida solo se entera quien contestó. Espera el doble, para que no lo abran los dos.
            let paso = if llame_yo { paso } else { paso / 2 };
            let gana = self.pesar(siempre, faro, paso, t);
            if gana {
                self.espera = OTRO_INTENTO;
            }
            return gana.then_some(Toca::Abrirlo);
        };
        e.latir();
        let v = e.vista();
        self.callado = match v.oidos == self.oidos {
            true => self.callado + paso,
            false => Duration::ZERO,
        };
        (self.oidos, self.ms) = (v.oidos, v.ida_y_vuelta);
        let iba = self.va;
        if v.camino == Camino::Perdido || self.callado >= CALLADO {
            *self = Atajo::nuevo(self.llave, OTRO_INTENTO);
        } else if self.cable.is_some() && self.pesar(siempre, self.ms, paso, t) {
            self.va = !iba;
        }
        if self.va == iba {
            return None;
        }
        let ms = |d: Option<Duration>| match d {
            Some(d) => format!("{} ms", d.as_millis()),
            None => "sin respuesta".into(),
        };
        tracing::info!(
            "{}: los paquetes van {}; por el faro, {}; por el de siempre, {}",
            quien.corta(),
            if self.va {
                "por el faro"
            } else {
                "por el camino de siempre"
            },
            ms(self.ms),
            ms(siempre)
        );
        Some(Toca::Cambiar(self.va))
    }

    /// ¿Lleva ya bastante ganando el lado que no se usa?
    fn pesar(
        &mut self,
        siempre: Option<Duration>,
        faro: Option<Duration>,
        paso: Duration,
        t: &Tiempos,
    ) -> bool {
        let gana = siempre
            .zip(faro)
            .is_some_and(|(siempre, faro)| match self.va {
                true => siempre <= faro,
                false => faro + POR_LO_MENOS <= siempre && faro * 100 <= siempre * 85,
            });
        self.espera = self.espera.saturating_sub(paso);
        self.gana = match gana {
            true => self.gana + paso,
            false => Duration::ZERO,
        };
        let toca = self.gana >= t.faro_gana && self.espera.is_zero();
        if toca {
            (self.gana, self.espera) = (Duration::ZERO, t.entre_faros);
        }
        toca
    }
}

/// Por el faro, y si ese enlace ya se cerró, por el de siempre.
struct ConRespaldo {
    faro: Arc<dyn Boca>,
    siempre: Arc<dyn Boca>,
}
impl Boca for ConRespaldo {
    fn mandar(&self, para: u8, difusion: bool, datos: &[u8]) -> bool {
        self.faro.mandar(para, difusion, datos) || self.siempre.mandar(para, difusion, datos)
    }
}

impl Persona {
    /// Por dónde le van los paquetes.
    pub fn boca(&self) -> Option<Arc<dyn Boca>> {
        let siempre = self.enlace.as_ref()?.enlace.clone();
        Some(match self.atajo.enlace.clone().filter(|_| self.atajo.va) {
            Some(faro) => Arc::new(ConRespaldo { faro, siempre }),
            None => siempre,
        })
    }

    /// Esa llave es la del cable de alguien más: si la había anunciado como suya, no lo era.
    pub fn no_es_suya(&mut self, llave: Id) {
        if self.atajo.llave == Some(llave) {
            self.atajo = Atajo::default();
        }
    }

    /// Con las que puede llamar: la de su cable y, si abrió otro, la de ese.
    pub fn llaves(&self) -> impl Iterator<Item = Id> {
        [Some(self.senas.id()), self.atajo.llave]
            .into_iter()
            .flatten()
    }
}

impl Cerebro {
    /// Le digo la llave de mi segundo cable y le llamo por él. El mismo sirve con todos los que esperan en ese faro.
    pub(super) fn abrir_atajo(&mut self, a: Id) {
        tracing::info!("{}: quizá se llegue antes por el faro", a.corta());
        let puentes = self.puentes();
        let Some(s) = &self.sala else { return };
        let Some(p) = s.persona(a) else { return };
        let Some(e) = &p.enlace else { return };
        // Sin tomarlo: mientras alguien lo tenga, el enlace no se despide.
        let (sala, senas, salida) = (s.n, p.senas.clone(), e.salida.downgrade());
        let vecinos = (s.gente.iter()).filter(|v| v.senas.donde_espera() == senas.donde_espera());
        let ya = vecinos.map(|v| &v.atajo).find_map(|a| a.cable.clone());
        self.lanzar(async move {
            let cable = match ya {
                Some(c) => c,
                None => Arc::new(Cable::por_su_puente(puentes, &senas).await.ok()?),
            };
            let aviso = MsjSala::Atajo(cable.id());
            salida.upgrade()?.send(aviso).await.ok()?;
            cable.permitir(&senas);
            for _ in 0..VECES_ENSEGUIDA {
                match cable.llamar(&senas).await {
                    Ok(e) => {
                        let enlace = Arc::new(e);
                        return Some(Aviso::Sala(sala, DeSala::Atajo { a, cable, enlace }));
                    }
                    Err(Error::NoPermitido) => sleep(ENSEGUIDA).await,
                    Err(_) => break,
                }
            }
            None
        });
    }

    /// Esa persona va a llamar también con esa llave.
    pub(super) fn me_anuncian_un_atajo(&mut self, de: Id, llave: Id) {
        let Some(s) = &mut self.sala else { return };
        let Some(cable) = s.cable.clone() else { return };
        // La de alguien más no se le apunta: se le quitaría a su dueño cuando esta persona se vaya.
        if s.gente.iter().any(|p| p.llaves().any(|l| l == llave)) {
            return;
        }
        let Some(p) = s.persona_mut(de) else { return };
        if let Some(vieja) = p.atajo.llave {
            cable.quitar(vieja);
        }
        p.atajo = Atajo::nuevo(Some(llave), Duration::ZERO);
        cable.permitir_otra(llave);
        self.rehacer_rutas();
    }

    /// Me llamaron. Falso: no es por un atajo.
    pub(super) fn llego_un_atajo(&mut self, enlace: &Arc<Enlace>) -> bool {
        let gente = self.sala.iter().flat_map(|s| &s.gente);
        let mut suyos = gente.filter(|p| p.atajo.llave == Some(enlace.id()));
        let Some(id) = suyos.next().map(|p| p.id) else {
            return false;
        };
        self.estrenar_atajo(id, None, enlace.clone());
        true
    }

    /// Me contestó, si es que no ha cambiado de cable.
    pub(super) fn atajo_abierto(&mut self, a: Id, cable: Arc<Cable>, enlace: Arc<Enlace>) {
        let p = self.sala.as_ref().and_then(|s| s.persona(a));
        if p.is_some_and(|p| p.senas.id() == enlace.id()) {
            self.estrenar_atajo(a, Some(cable), enlace);
        }
    }

    pub(super) fn me_dicen_por_donde(&mut self, de: Id, faro: bool) {
        let p = self.sala.as_mut().and_then(|s| s.persona_mut(de));
        if let Some(p) = p.filter(|p| p.atajo.abierto()) {
            p.atajo.va = faro;
            tracing::info!("{}: vamos por el faro: {faro}", de.corta());
            self.rehacer_rutas();
        }
    }

    /// Desde ahora se mide, y lo que llegue por ahí es de esa persona, igual que lo del primero.
    fn estrenar_atajo(&mut self, a: Id, cable: Option<Arc<Cable>>, enlace: Arc<Enlace>) {
        let Some(s) = &mut self.sala else { return };
        let reparto = s.reparto.clone();
        let Some(p) = s.persona_mut(a) else { return };
        let mut oye = JoinSet::new();
        oye.spawn(reparto::recibir(enlace.clone(), p.senas.id(), reparto));
        p.atajo = Atajo {
            cable,
            enlace: Some(enlace),
            _oye: oye,
            ..Atajo::nuevo(p.atajo.llave, Duration::ZERO)
        };
        self.rehacer_rutas();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    const S: Duration = Duration::from_secs(1);

    /// En qué segundos se cambia de lado, con lo que se tarda en cada uno por el camino de siempre y por el faro. Se empieza por el de siempre.
    fn cambios(ms: impl IntoIterator<Item = (u64, u64)>) -> Vec<usize> {
        let (mut a, t) = (Atajo::default(), Tiempos::default());
        let ms = ms.into_iter().zip(1..);
        let toca = ms.filter(|((siempre, faro), _)| {
            let [siempre, faro] = [siempre, faro].map(|ms| Some(Duration::from_millis(*ms)));
            let toca = a.pesar(siempre, faro, S, &t);
            a.va ^= toca;
            toca
        });
        toca.map(|(_, s)| s).collect()
    }

    fn seguidos(ms: (u64, u64), n: usize) -> impl Iterator<Item = (u64, u64)> + Clone {
        std::iter::repeat_n(ms, n)
    }

    #[test]
    fn se_cambia_si_gana_claro_diez_segundos() {
        for (siempre, faro, gana) in [
            (100, 80, true),
            (100, 85, true),
            (100, 86, false),
            (100, 100, false),
            (100, 120, false),
            // Gana por mucho, pero son muy pocos milisegundos.
            (30, 20, true),
            (30, 21, false),
            (5, 1, false),
        ] {
            let toca = cambios(seguidos((siempre, faro), 60));
            let espera = if gana { vec![10] } else { vec![] };
            assert_eq!(toca, espera, "{siempre} y {faro}");
        }
    }

    /// Para volver basta con que empaten, pero nunca antes de un minuto.
    #[test]
    fn se_vuelve_si_deja_de_ganar() {
        let gana = seguidos((100, 80), 100);
        for (siempre, faro, toca) in [(100, 100, true), (70, 80, true), (90, 89, false)] {
            let espera = if toca { vec![10, 110] } else { vec![10] };
            let v = cambios(gana.clone().chain(seguidos((siempre, faro), 50)));
            assert_eq!(v, espera, "{siempre} y {faro}");
        }
        let enseguida = seguidos((100, 80), 10).chain(seguidos((50, 80), 100));
        assert_eq!(cambios(enseguida), [10, 70]);
    }

    #[test]
    fn con_los_tiempos_temblando_no_brinca() {
        // Cada pocos segundos, uno en que el faro no gana claro.
        let tiembla = (0..600).map(|s| if s % 7 == 0 { (100, 95) } else { (100, 70) });
        assert!(cambios(tiembla).is_empty());
        // Ya en el faro, que de vez en cuando tarda más.
        let gana = seguidos((100, 70), 10);
        let tiembla = (0..600).map(|s| if s % 3 == 0 { (100, 130) } else { (100, 70) });
        assert_eq!(cambios(gana.chain(tiembla)), [10]);
    }

    /// Entre que se cierra y que se nota pasa hasta un segundo.
    #[test]
    fn con_el_faro_cerrado_nada_se_pierde() {
        struct Fija(bool, AtomicU32);
        impl Boca for Fija {
            fn mandar(&self, _: u8, _: bool, _: &[u8]) -> bool {
                self.1.fetch_add(1, Relaxed);
                self.0
            }
        }
        let fija = |sale| Arc::new(Fija(sale, AtomicU32::new(0)));
        for (abierto, por_cada_uno) in [(true, [1, 0]), (false, [1, 1])] {
            let (faro, siempre) = (fija(abierto), fija(true));
            let boca = ConRespaldo {
                faro: faro.clone(),
                siempre: siempre.clone(),
            };
            assert!(boca.mandar(0, false, b"hola"));
            assert_eq!([faro, siempre].map(|f| f.1.load(Relaxed)), por_cada_uno);
        }
    }

    /// Y con una Burbuja de antes, que no contesta, no se insiste.
    #[test]
    fn sin_saber_lo_que_tardan_los_dos_no_se_abre() {
        let (mut a, t) = (Atajo::default(), Tiempos::default());
        let ms = |ms| Some(Duration::from_millis(ms));
        let mut abre = |llame_yo, siempre, faro| {
            let mut pulso = || a.pulso(Id([1; 32]), llame_yo, siempre, faro, S, &t);
            let v = (1..=900).filter(|_| pulso() == Some(Toca::Abrirlo));
            v.collect::<Vec<_>>()
        };
        for (siempre, faro) in [(None, ms(1)), (ms(300), None), (None, None)] {
            assert!(abre(true, siempre, faro).is_empty());
        }
        assert_eq!(abre(true, ms(300), ms(1)), [10, 610]);
        a = Atajo::default();
        let mut pulso = || a.pulso(Id([1; 32]), false, ms(300), ms(1), S, &t);
        let quien_contesto = (1..=900).find(|_| pulso() == Some(Toca::Abrirlo));
        assert_eq!(quien_contesto, Some(20));
    }
}
