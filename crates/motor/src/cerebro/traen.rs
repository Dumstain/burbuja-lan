//! Lo que trae cada quien para jugar en el emulador: su versión, su disco y con qué nombre entra. Se lo cuenta a quien abrió la burbuja, que
//! lo reparte a todos.
use super::{
    Cerebro,
    gente::Persona,
    partida::{comparar, para_apodo},
    sala::SalaViva,
};
use crate::{
    avisos::Aviso,
    cubeta::Cubeta,
    emulador::{self, Mio},
    mensajes::{ANFITRION, MsjSala, SalaDelEmulador, Traigo, traen_limpio},
};
use ::piloto;
use comun::{
    Id,
    api::{ComoVa, Ronda},
};
use std::{
    collections::HashMap,
    mem,
    path::{Path, PathBuf},
    time::Instant,
};

/// Lo del emulador que se sabe en esta sala.
#[derive(Default)]
pub(super) struct EnSala {
    /// Lo último que conté de lo mío. `None`: nada, en este enlace.
    dicho: Option<Traigo>,
    /// En mi burbuja: lo que les conté a todos. En otra, lo que me contaron.
    traen: HashMap<u8, Traigo>,
    /// La solté y su puerto sigue abierto: no es una nueva.
    pub soltada: bool,
    /// Alojo una abierta a mano, y desde cuándo no se ve.
    pub sin_verse: Option<Instant>,
}
/// Lo que contó alguien de mi burbuja, si todavía no se atiende, y cada cuánto se puede.
pub(super) struct Trae {
    dice: Option<Traigo>,
    pub vale: Traigo,
    cambios: Cubeta,
    /// Lo contó alguna vez, aunque no trajera nada: su Burbuja sabe de emuladores.
    pub entiende: bool,
}
impl Default for Trae {
    fn default() -> Self {
        Trae {
            dice: None,
            vale: Traigo::default(),
            cambios: Cubeta::nueva(1, 5),
            entiende: false,
        }
    }
}

impl EnSala {
    /// Quien abrió la burbuja puso una cápsula que maneja su emulador: solo entonces cuenta lo que trae.
    pub fn es_con_piloto(&self) -> bool {
        self.traen.contains_key(&ANFITRION)
    }
}

impl Cerebro {
    pub(super) fn archivo(&self) -> Option<&Path> {
        self.juegos
            .archivos
            .get(self.asistencia()?.nombre())
            .map(PathBuf::as_path)
    }
    /// El que elegí, si no se sabe que ya no está.
    pub(super) fn mi_archivo(&self) -> Option<&Path> {
        self.archivo()
            .filter(|_| self.emulador.mio.hay != Some(false))
    }
    /// Ese, si no se sabe que sea otro juego: con ese, Dolphin no vería los demás.
    pub(super) fn para_entrar(&self, s: &SalaViva) -> Option<&Path> {
        let suyo = &self.trae(s, s.lugar_que_aloja()).disco;
        let (mio, suyo) = (self.emulador.mio.disco.as_ref(), suyo.as_ref());
        let otro = mio
            .zip(suyo)
            .is_some_and(|(m, s)| comparar(s, m) != ComoVa::Bien);
        self.mi_archivo().filter(|_| !otro)
    }

    /// Lo que contó quien está en ese lugar.
    pub(super) fn trae(&self, s: &SalaViva, lugar: u8) -> Traigo {
        if lugar == s.lugar {
            return self.lo_que_traigo();
        }
        let suyo = match s.soy_anfitrion {
            true => s.por_lugar(lugar).map(|p| &p.trae.vale),
            false => s.emulador.traen.get(&lugar),
        };
        suyo.cloned().unwrap_or_default()
    }

    fn lo_que_traigo(&self) -> Traigo {
        if !self.lleva_piloto() {
            return Traigo::default();
        }
        let m = &self.emulador;
        // Si se entró sin decirle cuál, su Dolphin usa uno de los suyos, y no se sabe.
        let ese = m.va.as_ref().is_none_or(|v| v.archivo.is_some());
        let leida = m.sala.as_ref().zip(m.bufer);
        let s = self.sala.as_ref().filter(|s| s.alojo());
        Traigo {
            version: m.mio.version.clone(),
            disco: m.mio.disco.clone().filter(|_| ese),
            apodo: m.va.as_ref().map(|v| v.apodo.clone()),
            sala: leida.zip(s).map(|((leida, bufer), s)| SalaDelEmulador {
                ronda: match leida.jugando {
                    true => Ronda::Jugando,
                    false if m.jugo => Ronda::Termino,
                    false => Ronda::PorEmpezar,
                },
                bufer: bufer.min(99) as u8,
                dentro: self.quienes_entraron(s, leida),
                bloqueada: self.lo_bloquea_windows(s),
            }),
        }
    }
    /// Los lugares de quienes están en mi sala.
    pub(super) fn quienes_entraron(&self, s: &SalaViva, leida: &piloto::Sala) -> Vec<u8> {
        let esta = |apodo: &String| leida.personas.iter().skip(1).any(|f| f.nombre == *apodo);
        let suyo = |p: &&Persona| {
            let apodo = self.trae(s, p.lugar).apodo;
            esta(&apodo.unwrap_or_else(|| para_apodo(&p.nombre)))
        };
        let lugares = s.presentes().filter(suyo).map(|p| p.lugar);
        std::iter::once(s.lugar).chain(lugares).collect()
    }

    /// A quien abrió la burbuja, o a todos si es la mía. Solo si cambió algo, y una vez aunque no haya nada: así sabe que la mía entiende.
    pub(super) fn contar_lo_que_traigo(&mut self) {
        let traigo = self.lo_que_traigo();
        let Some(s) = &mut self.sala else { return };
        if s.soy_anfitrion {
            return self.repartir_lo_que_traen(None);
        }
        if s.emulador.dicho.as_ref() != Some(&traigo) && s.veo_al_anfitrion() {
            s.emulador.dicho = Some(traigo.clone());
            let a = s.anfitrion;
            self.decir_en_sala(a, MsjSala::Traigo(traigo));
        }
    }
    /// Otro enlace con quien abrió la burbuja: hay que contárselo todo otra vez.
    pub(super) fn contar_otra_vez_lo_que_traigo(&mut self) {
        if let Some(s) = &mut self.sala {
            s.emulador.dicho = None;
            self.contar_lo_que_traigo();
        }
    }

    /// Lo que cuenta alguien de mi burbuja. Vale lo último.
    pub(super) fn dice_lo_que_trae(&mut self, de: Id, t: Traigo) {
        if let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(de)) {
            p.trae.dice = Some(t);
            let nuevo = !mem::replace(&mut p.trae.entiende, true);
            self.atender_lo_que_traen();
            if nuevo {
                self.ofrecer_a(de);
            }
        }
    }
    pub(super) fn atender_lo_que_traen(&mut self) {
        let ahora = Instant::now();
        let gente = self.sala.iter_mut().flat_map(|s| &mut s.gente);
        for p in gente {
            if p.trae.dice.is_some() && p.trae.cambios.cabe(ahora) {
                p.trae.vale = p.trae.dice.take().unwrap_or_default().comprobar();
            }
        }
        self.repartir_lo_que_traen(None);
    }
    /// En mi burbuja: a todos si cambió algo, y a quien acaba de llegar.
    pub(super) fn repartir_lo_que_traen(&mut self, nuevo: Option<Id>) {
        let mio = self.lo_que_traigo();
        let Some(s) = self.sala.as_mut().filter(|s| s.soy_anfitrion) else {
            return;
        };
        let demas = s.gente.iter().map(|p| (p.lugar, p.trae.vale.clone()));
        let todos = std::iter::once((s.lugar, mio)).chain(demas);
        let todos: HashMap<_, _> = todos.filter(|(_, t)| *t != Traigo::default()).collect();
        let cambio = s.emulador.traen != todos;
        let m = MsjSala::Traen(todos.clone().into_iter().collect());
        if cambio {
            s.emulador.traen = todos;
            self.a_todos(&m, None);
        } else if let Some(id) = nuevo.filter(|_| !todos.is_empty()) {
            self.decir_en_sala(id, m);
        }
    }
    pub(super) fn cuentan_lo_que_traen(&mut self, v: Vec<(u8, Traigo)>) {
        if let (Some(s), Some(traen)) = (&mut self.sala, traen_limpio(v)) {
            s.emulador.traen = traen;
        }
    }

    /// Qué versión es mi emulador y qué disco es el de mi archivo, si alguno es otro.
    pub(super) fn mirar_lo_mio(&mut self) {
        let Some(programa) = self.mio_en_sala().filter(|_| self.lleva_piloto()).cloned() else {
            return;
        };
        let archivo = self.archivo().map(Path::to_path_buf);
        let mio = &mut self.emulador.mio;
        if mem::replace(&mut mio.mirando, true) {
            return;
        }
        let antes = mio.de.clone();
        self.lanzar_pesado(move || {
            Some(Aviso::LoMio(emulador::mirar(
                &programa,
                archivo.as_deref(),
                &antes,
            )))
        });
    }
    pub(super) fn vi_lo_mio(&mut self, mio: Option<Mio>) {
        self.emulador.mio.mirando = false;
        let Some(mio) = mio else { return };
        let suyo = mio.de.last().map(|(ruta, _)| ruta.as_path());
        if suyo != Some(self.archivo().unwrap_or(Path::new(""))) {
            // Mientras se leía, la persona eligió otro.
            return self.mirar_lo_mio();
        }
        tracing::info!(
            "mi emulador: {}; se pudo leer mi disco: {}",
            mio.version.as_deref().unwrap_or("no se sabe cuál"),
            mio.disco.is_some()
        );
        self.emulador.mio = mio;
        self.contar_lo_que_traigo();
    }
}
