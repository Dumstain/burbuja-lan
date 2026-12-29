//! La partida en el emulador que maneja Burbuja: qué dice el botón grande, qué se lee debajo, y qué le falta a cada quien.
use super::{
    identidad,
    palabras::{Central, alcanzo, aloja, entra_directo},
};
use comun::{
    Id,
    api::{
        ComoVa, EnPartida, Estado, JuegoEnSala, Orden, Partida, PasoPiloto, Piloto, Ronda, Sala,
        Tropiezo,
    },
};
use textos::Frases;

/// Lo que se hace al tener el archivo de mi juego, o al volver a intentar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sigue {
    Nada,
    Alojar,
    Entrar,
}
impl Sigue {
    /// Mientras elegía el archivo pudo alojar alguien más, o irse quien alojaba.
    pub fn en_pie(self, e: &Estado) -> bool {
        let Some((s, p)) = con_piloto(e) else {
            return false;
        };
        match (self, s.aloja) {
            (Sigue::Nada, _) => false,
            (Sigue::Alojar, a) => a.is_none_or(|a| a.quien == e.yo.id),
            (Sigue::Entrar, a) => a.is_some_and(|a| a.lista && a.quien != e.yo.id) && !juegan(p),
        }
    }
}

/// El botón chico que va junto a la nota.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chico {
    Listo,
    Detener,
    OtroJuego,
    Pasos,
}

pub fn hay_piloto(e: &Estado) -> bool {
    con_piloto(e).is_some()
}
fn con_piloto(e: &Estado) -> Option<(&Sala, &Piloto)> {
    let s = e.sala.as_ref()?;
    Some((s, s.piloto.as_ref()?))
}
/// La sala del emulador, si se sabe de ella.
pub fn partida(s: &Sala) -> Option<&Partida> {
    s.piloto.as_ref()?.partida.as_ref()
}
pub fn suyo(s: &Sala, id: Id) -> Option<&EnPartida> {
    partida(s)?.gente.iter().find(|p| p.quien == Some(id))
}
fn juegan(p: &Piloto) -> bool {
    p.partida
        .as_ref()
        .is_some_and(|x| x.ronda == Ronda::Jugando)
}
/// Hay con quién, a nadie le falta nada, y el retraso alcanza para todos.
fn puedo_empezar(p: &Piloto) -> bool {
    p.lejos.is_none() && p.partida.as_ref().is_some_and(Partida::se_puede_empezar)
}
/// También quien entró a mano.
fn estoy_dentro(s: &Sala, p: &Piloto, yo: Id) -> bool {
    p.partida.is_some() && (p.paso == PasoPiloto::EnSala || suyo(s, yo).is_some_and(|p| p.dentro))
}

// --- El botón grande ---

/// El que toca con el emulador. Nada: el de siempre.
pub fn central(e: &Estado, s: &Sala, p: &Piloto, j: &JuegoEnSala) -> Option<Central> {
    let yo = e.yo.id;
    match p.paso {
        // Con el de antes abierto se espera a que lo cierre, y se sigue solo.
        PasoPiloto::Abriendo | PasoPiloto::Tropezo(Tropiezo::SalaDeAntes) => {
            let otra = s.aloja.filter(|a| a.quien != yo);
            return Some(otra.map_or(Central::AbriendoSala(p.emulador), |a| {
                Central::Entrando(a.quien)
            }));
        }
        PasoPiloto::Empezando => return Some(Central::Empezando),
        _ => {}
    }
    let a = s.aloja?;
    let (alojo, juegan) = (a.quien == yo, juegan(p));
    let sigue = if alojo { Sigue::Alojar } else { Sigue::Entrar };
    match &p.paso {
        PasoPiloto::Tropezo(Tropiezo::SinJuego) => return Some(Central::ElegirArchivo(sigue)),
        PasoPiloto::Tropezo(_) if alojo || a.lista && !juegan => {
            return Some(Central::OtraVez(sigue));
        }
        _ => {}
    }
    if let Some(x) = p.partida.as_ref().filter(|_| estoy_dentro(s, p, yo)) {
        return Some(if juegan {
            Central::Jugando(x.juego.as_ref().unwrap_or(&j.nombre).clone())
        } else if alojo {
            Central::Empezar {
                otra: x.ronda == Ronda::Termino,
                ya: puedo_empezar(p),
            }
        } else if me_falta(s, yo) {
            Central::ElegirArchivo(Sigue::Entrar)
        } else {
            Central::EsperoQueEmpiece(a.quien)
        });
    }
    if alojo {
        return None;
    }
    // Aquí no se entra «de todos modos» después de un rato: si no contesta, su emulador no deja pasar a nadie.
    if !a.lista {
        return Some(Central::Creando(a.quien));
    }
    Some(Central::Abrir {
        juego: j.nombre.clone(),
        de: a.quien,
        directo: entra_directo(s),
        late: alcanzo(s, a.quien) && !juegan && !otra_version(s, yo),
    })
}

/// Con la mía, su sala no me deja pasar.
pub fn otra_version(s: &Sala, yo: Id) -> bool {
    suyo(s, yo).is_some_and(|p| matches!(p.como, ComoVa::OtraVersion { .. }))
}
/// Ya se comparó mi juego, y con ese no se puede jugar aquí.
pub fn me_falta(s: &Sala, yo: Id) -> bool {
    let como = suyo(s, yo).map(|p| &p.como);
    como.is_some_and(|c| !c.sirve() && *c != ComoVa::Comparando)
}

/// Qué archivo me hace falta antes de alojar o de entrar.
pub fn falta_archivo(e: &Estado) -> bool {
    con_piloto(e).is_some_and(|(_, p)| p.falta_archivo)
}

/// Los que quien aloja ve en la sala, contándose.
pub fn empezar(e: &Estado) -> Option<Orden> {
    let dentro = partida(e.sala.as_ref()?)?.dentro();
    Some(Orden::Empezar {
        vistos: dentro.map(|p| p.nombre.clone()).collect(),
    })
}

/// Lo que hace volver a esta ventana a quien está mirando la del emulador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Llama {
    PuedoEmpezar,
    MeFalta,
    Tropezo,
}
pub fn llama(e: &Estado) -> Option<Llama> {
    let (s, p) = con_piloto(e)?;
    if matches!(p.paso, PasoPiloto::Tropezo(_)) {
        return Some(Llama::Tropezo);
    }
    if me_falta(s, e.yo.id) {
        return Some(Llama::MeFalta);
    }
    let puedo = p.paso == PasoPiloto::EnSala && aloja(s, e.yo.id);
    (puedo && puedo_empezar(p)).then_some(Llama::PuedoEmpezar)
}

/// Lo que el emulador le está preguntando a la persona.
pub fn lo_que_pregunta(e: &Estado) -> Option<&str> {
    match &con_piloto(e)?.1.paso {
        PasoPiloto::Tropezo(Tropiezo::Pregunta(q)) => Some(q),
        _ => None,
    }
}
/// Mi emulador ya enseña la lista de un solo juego.
pub fn abrio_la_sala(e: &Estado) -> bool {
    con_piloto(e).is_some_and(|(_, p)| p.paso == PasoPiloto::EnSala && p.solo_ese)
}

// --- Lo que se lee debajo ---

pub fn chico(central: &Central, e: &Estado) -> Option<Chico> {
    let (_, p) = con_piloto(e)?;
    match (central, &p.paso) {
        (Central::AbriendoSala(_) | Central::Entrando(_) | Central::Empezando, _) => {
            Some(Chico::Detener)
        }
        (_, PasoPiloto::Tropezo(_)) if !central.espera() => Some(Chico::Pasos),
        (Central::Alojar, _) => p.archivo.as_ref().map(|_| Chico::OtroJuego),
        _ => None,
    }
}

/// De lo más a lo menos importante: se lee lo que quepa en el renglón. Nada: la nota de siempre.
pub fn notas(central: &Central, e: &Estado, t: &Frases) -> Option<Vec<String>> {
    let (s, p) = con_piloto(e)?;
    let (yo, programa) = (e.yo.id, p.emulador.nombre());
    if let PasoPiloto::Tropezo(que) = &p.paso
        && (!central.espera() || *que == Tropiezo::SalaDeAntes)
    {
        let admin = (*que == Tropiezo::SinPermiso).then(|| t.si_es_de_administrador.into());
        let dice = [tropiezo(que, programa, t)];
        return Some(dice.into_iter().chain(admin).collect());
    }
    let alojo = aloja(s, yo);
    let mia = || suyo(s, yo).and_then(|p| lo_mio(&p.como, e, s, t));
    let retraso = || p.partida.as_ref().and_then(|x| retraso(x, t));
    Some(match central {
        Central::Alojar => vec![t.tu_juego_es(p.archivo.as_ref()?)],
        Central::Empezar { ya, .. } if alojo => {
            let bloqueado = (s.escudo.bloqueados_por_windows.first())
                .filter(|_| s.aloja.is_some_and(|a| !a.lista));
            if let Some(ruta) = bloqueado {
                let programa = ruta.file_name().unwrap_or(ruta.as_os_str());
                let programa = programa.to_string_lossy();
                return Some(vec![
                    t.firewall_bloquea(&programa),
                    t.firewall_se_arregla(&programa),
                ]);
            }
            if let Some(id) = p.lejos {
                return Some(vec![
                    t.esta_mas_lejos(&identidad::sin_confundir(e, id, t), programa),
                ]);
            }
            como_estan(p.partida.as_ref()?, *ya, e, t)
        }
        Central::Creando(quien) if p.partida.as_ref().is_some_and(|x| x.bloqueada) => {
            vec![t.windows_no_deja_entrar(&identidad::sin_confundir(e, *quien, t))]
        }
        Central::EsperoQueEmpiece(_) => mia().into_iter().chain(retraso()).collect(),
        Central::ElegirArchivo(_) => vec![mia()?],
        Central::Abrir { .. } => {
            let titulo = p.partida.as_ref().and_then(|x| x.juego.as_ref());
            if let Some(dice) = mia() {
                let que_hago = otra_version(s, yo).then(|| t.misma_version.into());
                [dice].into_iter().chain(que_hago).collect()
            } else if juegan(p) {
                vec![t.ya_empezaron.into()]
            } else if p.falta_archivo {
                vec![t.primero_tu_juego.into()]
            } else {
                vec![t.van_a_jugar(titulo?)]
            }
        }
        _ => return None,
    })
}

/// Lo que lee quien aloja: quién está, qué falta, y qué tan rápido va a responder.
fn como_estan(x: &Partida, ya: bool, e: &Estado, t: &Frases) -> Vec<String> {
    let falta = |dentro: bool| {
        let suyos = x.gente.iter().filter(move |p| p.dentro == dentro);
        suyos.filter_map(|p| lo_suyo(p, e, t))
    };
    // Quien quiere entrar y no puede también cuenta.
    let hay = x.gente.iter().filter(|p| p.dentro || !p.como.sirve());
    let hay = hay.count();
    let listos = x.dentro().filter(|p| p.como == ComoVa::Bien).count();
    let cuenta = t.estan_listos(listos as u32, hay as u32);
    let mut dice = vec![];
    if ya {
        // Con alguien de quien no se sabe, la cuenta no explicaría por qué ya se puede.
        dice.extend((listos == hay).then_some(cuenta));
        dice.extend(retraso(x, t));
        dice.extend(falta(true).chain(falta(false)));
    } else if hay > 1 {
        dice.push(cuenta);
        dice.extend(falta(true).chain(falta(false)));
    } else {
        dice.extend(falta(false));
        dice.push(t.falta_alguien.into());
    }
    dice
}

pub fn retraso(x: &Partida, t: &Frases) -> Option<String> {
    Some(t.tus_botones((x.retraso_ms? + 5) / 10))
}

pub fn tropiezo(que: &Tropiezo, programa: &str, t: &Frases) -> String {
    match que {
        Tropiezo::SeCerro => t.se_cerro_a_medias(programa),
        Tropiezo::Pregunta(_) => t.te_pregunta_algo(programa),
        Tropiezo::SinJuego => t.no_reconoce_tu_juego(programa),
        Tropiezo::SalaDeAntes => t.quedo_la_de_antes(programa),
        Tropiezo::SinPermiso => t.no_se_dejo(programa),
        Tropiezo::NoPudo => t.no_pude_seguir(programa),
    }
}

// --- Lo que trae cada quien ---

fn como_se_llama(p: &EnPartida, e: &Estado, t: &Frases) -> String {
    match p.quien {
        Some(id) => identidad::sin_confundir(e, id, t),
        None => p.nombre.clone(),
    }
}

/// A quien aloja, de alguien más: con su nombre, y solo si hay algo que decir.
fn lo_suyo(p: &EnPartida, e: &Estado, t: &Frases) -> Option<String> {
    let n = &como_se_llama(p, e, t);
    let programa = con_piloto(e)?.1.emulador.nombre();
    Some(match &p.como {
        ComoVa::Bien => return None,
        ComoVa::SinSaber if !p.dentro => return None,
        ComoVa::SinSaber => t.no_se_sabe_su_juego(n),
        ComoVa::Comparando => t.comparando_el_de(n),
        ComoVa::OtraVersion {
            suya,
            de_quien_aloja,
        } => t.trae_otra_version(n, programa, suya, de_quien_aloja),
        ComoVa::FaltaJuego => t.le_falta_el_juego(n),
        ComoVa::OtraRegion => t.su_otra_region(n),
        ComoVa::OtraEdicion => t.su_otra_edicion(n),
        ComoVa::OtroDisco => t.su_otro_disco(n),
        ComoVa::OtroArchivo => t.su_otro_archivo(n),
    })
}

/// A mí, de lo mío.
pub fn lo_mio(como: &ComoVa, e: &Estado, s: &Sala, t: &Frases) -> Option<String> {
    let programa = s.piloto.as_ref()?.emulador.nombre();
    Some(match como {
        ComoVa::Bien | ComoVa::SinSaber => return None,
        ComoVa::Comparando => t.comparando_el_tuyo.into(),
        ComoVa::OtraVersion {
            suya,
            de_quien_aloja,
        } => {
            let quien = identidad::sin_confundir(e, s.aloja?.quien, t);
            t.traes_otra_version(programa, suya, &quien, de_quien_aloja)
        }
        ComoVa::FaltaJuego => t.te_falta_el_juego.into(),
        ComoVa::OtraRegion => t.tu_otra_region.into(),
        ComoVa::OtraEdicion => t.tu_otra_edicion.into(),
        ComoVa::OtroDisco => t.tu_otro_disco.into(),
        ComoVa::OtroArchivo => t.tu_otro_archivo.into(),
    })
}

/// Ya entró, y tiene lo mismo que quien aloja.
pub fn esta_bien(p: &EnPartida) -> bool {
    p.dentro && p.como == ComoVa::Bien
}

/// Lo que quien aloja lee en la escena bajo un nombre. A quien está bien le basta su palomita, y mientras se juega ya no se espera a nadie.
pub fn bajo_su_nombre(s: &Sala, p: &EnPartida, yo: Id, t: &Frases) -> (Option<String>, bool) {
    let (dice, mal) = junto_a(s, p, yo, t);
    let juegan = partida(s).is_some_and(|x| x.ronda == Ronda::Jugando);
    let calla = esta_bien(p) || juegan && !mal;
    ((!calla).then_some(dice), mal)
}

/// En pocas palabras, para ir junto a otra persona, y si es algo que hay que arreglar. Lo que le falta solo lo lee quien aloja.
pub fn junto_a(s: &Sala, p: &EnPartida, yo: Id, t: &Frases) -> (String, bool) {
    let corto = |dice: &str| (dice.to_owned(), false);
    let mal = |dice: &str| (dice.to_owned(), true);
    let programa = s.piloto.as_ref().map_or("", |p| p.emulador.nombre());
    if !aloja(s, yo) {
        return corto(if p.dentro {
            t.ya_entro
        } else {
            t.falta_que_entre
        });
    }
    match &p.como {
        ComoVa::SinSaber if !p.dentro => corto(t.falta_que_entre),
        ComoVa::SinSaber => corto(t.su_juego_no_se_sabe),
        ComoVa::Bien => corto(if p.dentro { t.listo } else { t.falta_que_entre }),
        ComoVa::Comparando => corto(t.comparando),
        ComoVa::OtraVersion { suya, .. } => mal(&t.tiene_la(programa, suya)),
        ComoVa::FaltaJuego => mal(t.sin_el_juego),
        ComoVa::OtraRegion => mal(t.otra_region),
        ComoVa::OtraEdicion => mal(t.otra_edicion),
        ComoVa::OtroDisco => mal(t.otro_disco),
        ComoVa::OtroArchivo => mal(t.archivo_distinto),
    }
}

#[cfg(test)]
#[path = "partida_pruebas.rs"]
mod pruebas;
