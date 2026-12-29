//! Lo que se ve de la sala del emulador: quién está, con qué, y qué le falta a cada quien.
use super::{Cerebro, sala::SalaViva};
use crate::{
    mensajes::{Disco, TOPE_APODO, Traigo},
    texto::limpiar,
};
use ::piloto::{self, dolphin};
use comun::{
    Id,
    api::{Aloja, ComoVa, EnPartida, Partida, PasoPiloto, Piloto, Ronda},
};
use std::path::Path;

impl Cerebro {
    pub(super) fn foto_del_piloto(&self, s: &SalaViva) -> Option<Piloto> {
        let emulador = self.asistencia()?;
        let aloja = self.quien_aloja(s);
        let (alojo, m) = (s.alojo(), &self.emulador);
        let tropezo = matches!(m.paso, PasoPiloto::Tropezo(_));
        let partida = aloja.filter(|_| !(alojo && tropezo));
        let partida = partida.and_then(|a| self.partida(s, a));
        // La sala se acabó y mi emulador todavía no lo nota.
        let paso = match &m.paso {
            PasoPiloto::EnSala | PasoPiloto::Empezando if partida.is_none() => PasoPiloto::Quieto,
            paso => paso.clone(),
        };
        let archivo = self.archivo().and_then(Path::file_name);
        let yo = partida.as_ref().and_then(|p| esta(p, self.yo));
        Some(Piloto {
            emulador,
            archivo: archivo.map(|a| a.to_string_lossy().into_owned()),
            solo_ese: m.va.as_ref().is_some_and(|v| v.archivo.is_some()),
            lejos: self.quien_esta_lejos(s),
            falta_archivo: match aloja.filter(|_| !alojo) {
                Some(_) => self.falta_para_entrar(s, yo),
                None => self.mi_archivo().is_none(),
            },
            paso,
            partida,
        })
    }

    /// Si a quien va a entrar hay que preguntarle cuál es su juego. Solo cuando hace falta: su emulador lo busca entre los suyos.
    pub(super) fn falta_para_entrar(&self, s: &SalaViva, yo: Option<&EnPartida>) -> bool {
        let elegido = self.para_entrar(s);
        // Ya entró, y con ese no sirve.
        if let Some(yo) = yo.filter(|p| p.dentro) {
            let va = self.emulador.va.as_ref();
            let mal = !yo.como.sirve() && yo.como != ComoVa::Comparando;
            return mal && va.is_some_and(|v| v.archivo.as_deref() == elegido);
        }
        let suyo = self.trae(s, s.lugar_que_aloja());
        let versiones = [self.emulador.mio.version.as_ref(), suyo.version.as_ref()];
        let no_sabe = |v: &&String| !dolphin::compara_bien(v);
        elegido.is_none() && versiones.into_iter().flatten().any(|v| no_sabe(&v))
    }

    /// La sala de quien aloja, si se sabe de ella: porque la cuenta, o porque estoy adentro.
    pub(super) fn partida(&self, s: &SalaViva, a: Aloja) -> Option<Partida> {
        let m = &self.emulador;
        let suyo = self.trae(s, s.lugar_que_aloja());
        let dentro = matches!(m.paso, PasoPiloto::EnSala | PasoPiloto::Empezando);
        let leida = m.sala.as_ref().filter(|_| dentro);
        if leida.is_none() && suyo.sala.is_none() {
            return None;
        }
        let bufer = suyo.sala.as_ref().map(|x| u32::from(x.bufer));
        let contada = suyo.sala.as_ref().map(|x| x.ronda);
        let ronda = match leida {
            Some(l) if l.jugando => Ronda::Jugando,
            Some(_) if m.jugo || contada == Some(Ronda::Termino) => Ronda::Termino,
            Some(_) => Ronda::PorEmpezar,
            None => contada.unwrap_or(Ronda::PorEmpezar),
        };
        let tarda = |b| dolphin::tarda(b).as_millis() as u32;
        Some(Partida {
            juego: suyo
                .disco
                .as_ref()
                .map(|d| d.titulo.clone())
                .filter(|t| !t.is_empty()),
            ronda,
            retraso_ms: bufer.map(tarda),
            bloqueada: suyo.sala.as_ref().is_some_and(|x| x.bloqueada),
            gente: self.gente_de_la_partida(s, a.quien, &suyo, leida),
        })
    }

    fn gente_de_la_partida(
        &self,
        s: &SalaViva,
        aloja: Id,
        suyo: &Traigo,
        leida: Option<&piloto::Sala>,
    ) -> Vec<EnPartida> {
        let mut filas: Vec<&piloto::Persona> = leida.iter().flat_map(|l| &l.personas).collect();
        // En la tabla, quien aloja siempre es el primero.
        let primera = (!filas.is_empty()).then(|| filas.remove(0));
        let cuentan = suyo.sala.as_ref().filter(|_| leida.is_none());
        let yo = (self.yo, s.lugar, self.perfil.nombre.as_str());
        let demas = s.presentes().map(|p| (p.id, p.lugar, p.nombre.as_str()));
        let mut todos: Vec<_> = std::iter::once(yo).chain(demas).collect();
        todos.sort_by_key(|(id, ..)| *id != aloja);
        let mut gente = vec![];
        for (id, lugar, nombre) in todos {
            let (es_quien_aloja, soy) = (id == aloja, id == self.yo);
            let trae = self.trae(s, lugar);
            let apodo = trae.apodo.clone().unwrap_or_else(|| para_apodo(nombre));
            let fila = if es_quien_aloja {
                primera
            } else {
                let i = filas.iter().position(|f| f.nombre == apodo);
                i.map(|i| filas.remove(i))
            };
            let dentro = match cuentan {
                _ if es_quien_aloja => true,
                _ if soy => leida.is_some(),
                Some(c) => c.dentro.contains(&lugar),
                None => fila.is_some(),
            };
            let como = match (es_quien_aloja, dentro) {
                (true, _) => ComoVa::Bien,
                (_, true) => como_va(fila.map(|f| f.juego), suyo, &trae),
                (_, false) => antes_de_entrar(suyo, &trae),
            };
            let nombre = fila.map(|f| f.nombre.clone()).unwrap_or(apodo);
            gente.push(EnPartida {
                quien: Some(id),
                nombre: if dentro {
                    visible(nombre)
                } else {
                    String::new()
                },
                dentro,
                como,
            });
        }
        // Quien entró por fuera.
        gente.extend(filas.into_iter().map(|f| EnPartida {
            quien: None,
            nombre: visible(f.nombre.clone()),
            dentro: true,
            como: como_va(Some(f.juego), suyo, &Traigo::default()),
        }));
        gente
    }
}

pub(super) fn esta(p: &Partida, id: Id) -> Option<&EnPartida> {
    p.gente.iter().find(|p| p.quien == Some(id))
}

/// Alguno de los que veía quien tocó «Empezar» ya no está, o a alguien le falta algo.
pub(super) fn quien_falta(p: &Partida, vistos: &[String]) -> Option<String> {
    let mut hay: Vec<&str> = p.dentro().map(|p| p.nombre.as_str()).collect();
    let se_fue = vistos.iter().find(|v| {
        let i = hay.iter().position(|h| *h == v.as_str());
        i.map(|i| hay.swap_remove(i)).is_none()
    });
    let mal = || p.dentro().find(|p| !p.como.sirve()).map(|p| &p.nombre);
    se_fue.or_else(mal).cloned()
}

/// Como lo deja Dolphin: sin «=», y hasta 30 letras.
pub(super) fn para_apodo(nombre: &str) -> String {
    limpiar(&nombre.replace('=', ""), TOPE_APODO)
}
/// Quien está en la sala siempre lleva algo escrito.
fn visible(nombre: String) -> String {
    match nombre.trim().is_empty() {
        true => "?".into(),
        false => nombre,
    }
}

fn antes_de_entrar(de_quien_aloja: &Traigo, suyo: &Traigo) -> ComoVa {
    match (&suyo.version, &de_quien_aloja.version) {
        (Some(suya), Some(de_quien_aloja)) if suya != de_quien_aloja => ComoVa::OtraVersion {
            suya: suya.clone(),
            de_quien_aloja: de_quien_aloja.clone(),
        },
        _ => ComoVa::SinSaber,
    }
}

/// Lo que dice su emulador de su juego. Uno viejo dice que está bien aunque le falte: entonces se comparan los discos.
fn como_va(dice: Option<piloto::Juego>, de_quien_aloja: &Traigo, suyo: &Traigo) -> ComoVa {
    use piloto::Juego as J;
    match dice {
        Some(J::Comparando) => return ComoVa::Comparando,
        Some(J::Falta) => return ComoVa::FaltaJuego,
        Some(J::OtraRegion) => return ComoVa::OtraRegion,
        Some(J::OtraEdicion) => return ComoVa::OtraEdicion,
        Some(J::OtroDisco) => return ComoVa::OtroDisco,
        Some(J::Distinto) => return ComoVa::OtroArchivo,
        Some(J::Bien) | None => {}
    }
    // Dentro de una sala todos traen la misma: basta con saber una.
    let version = de_quien_aloja.version.as_ref().or(suyo.version.as_ref());
    if dice.is_some() && version.is_some_and(|v| dolphin::compara_bien(v)) {
        return ComoVa::Bien;
    }
    match (&de_quien_aloja.disco, &suyo.disco) {
        (Some(a), Some(b)) => comparar(a, b),
        _ => ComoVa::SinSaber,
    }
}

pub(super) fn comparar(de_quien_aloja: &Disco, suyo: &Disco) -> ComoVa {
    // Tres letras del juego, una de la región y dos de quien lo publicó.
    let sin_region = |d: &Disco| {
        (
            d.id.get(..3).map(String::from),
            d.id.get(4..).map(String::from),
        )
    };
    let (a, b) = (de_quien_aloja, suyo);
    if a.id != b.id {
        return match sin_region(a) == sin_region(b) {
            true => ComoVa::OtraRegion,
            false => ComoVa::FaltaJuego,
        };
    }
    match (a.numero == b.numero, a.revision == b.revision) {
        (false, _) => ComoVa::OtroDisco,
        (_, false) => ComoVa::OtraEdicion,
        _ => ComoVa::Bien,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn trae(version: Option<&str>, disco: Option<(&str, u8, u8)>) -> Traigo {
        Traigo {
            version: version.map(Into::into),
            disco: disco.map(|(id, numero, revision)| Disco {
                id: id.into(),
                numero,
                revision,
                titulo: String::new(),
            }),
            ..Traigo::default()
        }
    }

    #[test]
    fn a_un_dolphin_viejo_no_se_le_cree() {
        use piloto::Juego as J;
        let bien = Some(("GAFE01", 0, 0));
        for (version, mio, dice, sale) in [
            // Los nuevos sí comparan, y no hace falta saber qué disco es.
            (Some("2612"), None, J::Bien, ComoVa::Bien),
            (Some("2612"), None, J::Falta, ComoVa::FaltaJuego),
            (Some("2603a"), bien, J::Bien, ComoVa::Bien),
            (Some("2603a"), None, J::Bien, ComoVa::SinSaber),
            (None, None, J::Bien, ComoVa::SinSaber),
            (
                Some("2603a"),
                Some(("GAFP01", 0, 0)),
                J::Bien,
                ComoVa::OtraRegion,
            ),
            (
                Some("2603a"),
                Some(("GALE01", 0, 0)),
                J::Bien,
                ComoVa::FaltaJuego,
            ),
            (
                Some("2603a"),
                Some(("GAFE01", 1, 0)),
                J::Bien,
                ComoVa::OtroDisco,
            ),
            (None, Some(("GAFE01", 0, 1)), J::Bien, ComoVa::OtraEdicion),
            // Lo que diga mal siempre es cierto.
            (Some("2603a"), bien, J::Distinto, ComoVa::OtroArchivo),
        ] {
            let (aloja, entra) = (trae(version, bien), trae(version, mio));
            assert_eq!(
                como_va(Some(dice), &aloja, &entra),
                sale,
                "{version:?} {mio:?}"
            );
        }
    }

    #[test]
    fn solo_es_otra_version_si_se_saben_las_dos() {
        let de = |v| trae(v, None);
        let como = |mia, suya| antes_de_entrar(&de(mia), &de(suya));
        assert!(matches!(
            como(Some("2612"), Some("2609b")),
            ComoVa::OtraVersion { .. }
        ));
        for (mia, suya) in [(None, Some("2612")), (Some("2612"), None), (None, None)] {
            assert_eq!(como(mia, suya), ComoVa::SinSaber);
        }
        assert_eq!(como(Some("2612"), Some("2612")), ComoVa::SinSaber);
    }

    #[test]
    fn falta_quien_se_fue_aunque_haya_otro_que_se_llama_igual() {
        let dentro = |nombre: &str, como| EnPartida {
            quien: None,
            nombre: nombre.into(),
            dentro: true,
            como,
        };
        let partida = |gente| Partida {
            juego: None,
            ronda: Ronda::PorEmpezar,
            retraso_ms: None,
            bloqueada: false,
            gente,
        };
        let dos = partida(vec![
            dentro("Ana", ComoVa::Bien),
            dentro("Beto", ComoVa::SinSaber),
        ]);
        let vio = |v: &[&str]| v.iter().map(|v| v.to_string()).collect::<Vec<_>>();
        assert_eq!(quien_falta(&dos, &vio(&["Ana", "Beto"])), None);
        assert_eq!(
            quien_falta(&dos, &vio(&["Ana", "Beto", "Beto"])).as_deref(),
            Some("Beto")
        );
        let mal = partida(vec![
            dentro("Ana", ComoVa::Bien),
            dentro("Beto", ComoVa::FaltaJuego),
        ]);
        assert_eq!(
            quien_falta(&mal, &vio(&["Ana", "Beto"])).as_deref(),
            Some("Beto")
        );
    }

    #[test]
    fn el_apodo_es_como_lo_deja_dolphin() {
        assert_eq!(para_apodo(" José = Ñandú "), "José  Ñandú");
        assert_eq!(para_apodo("="), "");
        assert_eq!(visible(para_apodo("=")), "?");
    }
}
