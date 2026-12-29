//! Por dónde conviene mandarle a cada quien los paquetes: por su propio enlace o por el anfitrión.
use super::{Cerebro, atajo::Toca, gente::Persona};
use crate::{
    mensajes::{ANFITRION, MsjSala, Tramo},
    reparto::{Puesto, Tabla},
};
use comun::api::Camino;
use std::time::{Duration, Instant};

/// Tráfico con el que la burbuja se dibuja a tope, en bytes por segundo.
const MUCHO_TRAFICO: f32 = 60_000.0;
/// Rato por el puente antes de volver a marcar, cada vez.
const VOLVER_A_MARCAR: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(15),
    Duration::from_secs(30),
];

/// Lo mismo, cuando quien marca es el que había contestado: un enlace más joven que 10 s no siempre se cambia por otro del lado contrario.
const MARCAR_AL_REVES: Duration = Duration::from_secs(12);

/// El camino directo se cae con que la red (o la PC) se trabe 3 s, y la biblioteca de red solo lo vuelve a buscar cada minuto o
/// cuando hay una conexión nueva. Un minuto por el puente a media partida se siente: se marca otra vez.
#[derive(Default)]
pub(super) struct Rodeo {
    lleva: Duration,
    veces: usize,
    fue_bien: bool,
}
impl Rodeo {
    /// Cada segundo. `bien`: directo o por el faro cercano. Si nunca lo hubo, lo normal es que no se pueda: se intenta una sola vez.
    fn toca_marcar(&mut self, bien: bool, llame_yo: bool, paso: Duration) -> bool {
        if bien {
            *self = Rodeo {
                fue_bien: true,
                ..Rodeo::default()
            };
            return false;
        }
        self.lleva += paso;
        let tope = if self.fue_bien {
            VOLVER_A_MARCAR.len()
        } else {
            1
        };
        let toca = self.veces < tope
            && self.lleva >= VOLVER_A_MARCAR[self.veces]
            && (llame_yo || self.lleva >= MARCAR_AL_REVES);
        if toca {
            (self.lleva, self.veces) = (Duration::ZERO, self.veces + 1);
        }
        toca
    }
}

/// ¿Es mejor pasar por el anfitrión? `propio`: si hay enlace, si es directo y cuánto tarda. `rodeo`: cuánto tardan los dos
/// tramos juntos, cuando los dos son directos. `llega`: el anfitrión tiene algún enlace con esa persona.
fn conviene_el_anfitrion(
    ahora: bool,
    propio: Option<(bool, Option<u32>)>,
    rodeo: Option<u32>,
    llega: bool,
    sin_enlace: Duration,
    limite: Duration,
) -> bool {
    match (propio, rodeo) {
        (None, _) => llega && (ahora || sin_enlace >= limite),
        (Some((true, _)), _) | (Some(_), None) => false,
        (Some((false, Some(mio))), Some(rodeo)) => {
            // Cambiar cuesta: hace falta ganar un 20 % para irse, y perderlo para volver.
            if ahora {
                rodeo * 10 <= mio * 12
            } else {
                rodeo * 12 <= mio * 10
            }
        }
        (Some((false, None)), Some(_)) => ahora,
    }
}

impl Cerebro {
    /// Le da al reparto la tabla nueva.
    pub(super) fn rehacer_rutas(&self) {
        let Some(s) = &self.sala else { return };
        let (Some(mi_ip), Some(escudo)) = (s.mi_ip(), s.escudo.clone()) else {
            return;
        };
        let puesto = |p: &Persona| Puesto {
            lugar: p.lugar,
            cable: p.senas.id(),
            enlace: p.boca(),
            por_anfitrion: p.por_anfitrion,
        };
        s.reparto.poner(Some(Tabla {
            mi_ip,
            soy_anfitrion: s.soy_anfitrion,
            puestos: s.presentes().map(puesto).collect(),
            puertos_del_cable: s.cable.as_ref().map(|c| c.puertos()).unwrap_or_default(),
            escudo,
            tarjeta: s.tarjeta().cloned(),
            otras: s.direcciones.puestas.clone(),
        }));
    }

    /// Una vez por segundo: quién calló, retraso, tráfico y si conviene cambiar de camino. Dice si alguien calló o volvió.
    pub(super) fn medir(&mut self, paso: Duration) -> bool {
        let t = &self.o.tiempos;
        let (limite, entre) = (t.sin_enlace, t.entre_caminos);
        #[cfg(test)]
        let solo_puente = self.o.solo_puente_con.lock().unwrap().clone();
        #[cfg(test)]
        let lento = self.o.lento_con.lock().unwrap().clone();
        let puentes = self.puentes();
        let Some(s) = &mut self.sala else {
            return false;
        };
        let mut callo = false;
        let (mut volver_a_marcar, mut abrir_atajo, mut otra_boca) = (vec![], vec![], vec![]);
        let segundos = paso.as_secs_f32().max(0.1);
        for p in &mut s.gente {
            let Some(e) = &mut p.enlace else { continue };
            let v = e.enlace.vista();
            if e.oir(v.oidos, paso) {
                callo = true;
                tracing::info!(
                    "{}: {}",
                    p.id.corta(),
                    if e.callo() {
                        "calló"
                    } else {
                        "se le vuelve a oír"
                    }
                );
            }
            let ida_y_vuelta = v.ida_y_vuelta.filter(|_| !e.callo());
            #[cfg(test)]
            let ida_y_vuelta = lento.get(&p.id).copied().or(ida_y_vuelta);
            let bytes = v.entrada + v.salida + p.atajo.bytes();
            let ritmo = bytes.saturating_sub(e.bytes) as f32 / segundos;
            e.bytes = bytes;
            // La raíz deja ver también el tráfico chico.
            p.trafico = (ritmo / MUCHO_TRAFICO).sqrt().min(1.0);
            let llame_yo = e.enlace.control().llame_yo();
            let por_el_faro =
                ida_y_vuelta.and_then(|va| e.enlace.por_el_faro(&puentes, &p.senas, va));
            if p.atajo.abierto() {
                e.enlace.latir();
            }
            match p
                .atajo
                .pulso(p.id, llame_yo, ida_y_vuelta, por_el_faro, paso, t)
            {
                Some(Toca::Abrirlo) => abrir_atajo.push(p.id),
                Some(Toca::Cambiar(faro)) => otra_boca.push((p.id, faro)),
                None => {}
            }
            p.ms = (p.atajo.si_va().or(ida_y_vuelta)).map(|d| d.as_millis().max(1) as u32);
            // Marca otra vez quien marcó, o quien contestó si es el único que no se enteró del camino directo; a quien oculta su IP solo se
            // llega por el puente.
            let puede = e.vivo()
                && (llame_yo || e.camino == Camino::Directo || e.enlace.directo_sin_ver())
                && s.ocultando_ip != Some(true)
                && !p.senas.sin_ip();
            let bien = e.camino == Camino::Directo || v.cercano;
            if puede && p.rodeo.toca_marcar(bien, llame_yo, paso) {
                volver_a_marcar.push(p.id);
            }
        }
        let soy_anfitrion = s.soy_anfitrion;
        for id in volver_a_marcar {
            tracing::info!("{}: a buscar otra vez el camino directo", id.corta());
            self.marcar(id);
        }
        for id in abrir_atajo {
            self.abrir_atajo(id);
        }
        if !otra_boca.is_empty() {
            self.rehacer_rutas();
        }
        for (id, faro) in otra_boca {
            self.decir_en_sala(id, MsjSala::PorElFaro(faro));
        }
        let Some(s) = self.sala.as_mut().filter(|_| !soy_anfitrion) else {
            return callo;
        };
        // Por un anfitrión que calló no llega nada a nadie.
        let hacia = s.persona(s.anfitrion).and_then(|p| {
            let e = p.enlace.as_ref().filter(|e| !e.callo())?;
            Some((e.camino, p.ms))
        });
        let mut cambio = false;
        for p in s.gente.iter_mut().filter(|p| p.lugar != ANFITRION) {
            let tramo = s.tramos.get(&p.lugar);
            let rodeo = match (hacia, tramo) {
                (
                    Some((Camino::Directo, Some(a))),
                    Some(Tramo {
                        directo: true, ms, ..
                    }),
                ) => Some(a + u32::from(*ms)),
                _ => None,
            };
            let propio = p
                .enlace
                .as_ref()
                .filter(|e| !matches!(e.camino, Camino::Buscando | Camino::Perdido));
            let propio = propio.map(|e| (e.camino == Camino::Directo, p.ms));
            #[cfg(test)]
            let propio = match solo_puente.get(&p.id) {
                Some(ms) => propio.map(|_| (false, Some(*ms))),
                None => propio,
            };
            let llega = hacia.is_some() && tramo.is_some();
            let conviene = conviene_el_anfitrion(
                p.por_anfitrion,
                propio,
                rodeo,
                llega,
                p.sin_enlace.elapsed(),
                limite,
            );
            let puede = propio.is_none() || p.cambio.is_none_or(|c| c.elapsed() >= entre);
            if conviene != p.por_anfitrion && puede {
                (p.por_anfitrion, p.cambio, cambio) = (conviene, Some(Instant::now()), true);
                tracing::info!(
                    "{}: {}",
                    p.id.corta(),
                    if conviene {
                        "por el anfitrión"
                    } else {
                        "por su propio enlace"
                    }
                );
            }
            if p.por_anfitrion && propio.is_none() {
                let (a, b) = (hacia.and_then(|h| h.1), tramo.map(|t| u32::from(t.ms)));
                p.ms = a.zip(b).map(|(a, b)| a + b);
            }
        }
        if cambio {
            self.rehacer_rutas();
        }
        callo
    }

    /// El anfitrión cuenta cómo llega él a cada quien.
    pub(super) fn contar_tramos(&mut self) {
        let Some(s) = &self.sala else { return };
        let tramo = |p: &Persona| {
            let e = p.enlace.as_ref().filter(|e| !e.callo())?;
            let ms = p.ms.unwrap_or(0).min(u16::MAX.into()) as u16;
            Some(Tramo {
                lugar: p.lugar,
                directo: e.camino == Camino::Directo,
                ms,
            })
        };
        let tramos = s.gente.iter().filter_map(tramo).collect();
        self.a_todos(&MsjSala::Tramos(tramos), None);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuando_volver_a_marcar() {
        let s = Duration::from_secs(1);
        let veces = |r: &mut Rodeo, bien, n: usize| {
            let v = (1..=n).filter(|_| r.toca_marcar(bien, true, s));
            v.count()
        };
        // Nunca fue directo: una sola vez.
        let mut r = Rodeo::default();
        assert_eq!(veces(&mut r, false, 4), 0);
        assert!(r.toca_marcar(false, true, s));
        assert_eq!(veces(&mut r, false, 500), 0);
        // Lo fue: tres, cada vez más separadas; y volver a serlo empieza de nuevo.
        for _ in 0..2 {
            assert_eq!(veces(&mut r, true, 9), 0);
            assert_eq!(veces(&mut r, false, 5), 1);
            assert_eq!(veces(&mut r, false, 14), 0);
            assert_eq!(veces(&mut r, false, 31), 2);
            assert_eq!(veces(&mut r, false, 500), 0);
        }
    }

    #[test]
    fn quien_contesto_marca_mas_tarde() {
        let s = Duration::from_secs(1);
        let mut r = Rodeo::default();
        let v: Vec<_> = (1..=60)
            .filter(|_| r.toca_marcar(false, false, s))
            .collect();
        assert_eq!(v, [12]);
    }

    #[test]
    fn cuando_conviene_pasar_por_el_anfitrion() {
        let s = Duration::from_secs;
        let c =
            |ahora, propio, rodeo| conviene_el_anfitrion(ahora, propio, rodeo, true, s(0), s(12));
        assert!(
            !c(false, Some((true, Some(200))), Some(20)),
            "directo siempre gana"
        );
        assert!(!c(true, Some((true, None)), Some(20)));
        assert!(c(false, Some((false, Some(100))), Some(80)));
        assert!(
            !c(false, Some((false, Some(100))), Some(90)),
            "no vale la pena por tan poco"
        );
        assert!(
            c(true, Some((false, Some(100))), Some(115)),
            "ni volver por tan poco"
        );
        assert!(!c(true, Some((false, Some(100))), Some(125)));
        assert!(
            !c(false, Some((false, Some(100))), None),
            "el rodeo no es directo"
        );
        // Sin enlace propio.
        let sin = |ahora, llega, t| conviene_el_anfitrion(ahora, None, None, llega, s(t), s(12));
        assert!(!sin(false, true, 11) && sin(false, true, 12) && sin(true, true, 0));
        assert!(!sin(false, false, 99) && !sin(true, false, 99));
    }
}
