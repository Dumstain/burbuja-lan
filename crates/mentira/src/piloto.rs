//! El emulador que maneja Burbuja: aquí no se abre nada, solo pasa el tiempo.
use crate::{
    agenda::Accion,
    mundo::Mundo,
    ordenes::{HECHO, falla, interno},
};
use comun::{
    Id,
    api::{
        Aloja, Capsula, Codigo, ComoVa, Emulador, EnPartida, Partida, PasoPiloto, Permiso, Piloto,
        Problema, Resultado, Ronda, Sala,
    },
};
use std::path::Path;

pub(crate) const TITULO: &str = "BOSQUE DE FAROLES";
pub(crate) const ARCHIVO: &str = "Bosque de Faroles.rvz";
const RETRASO_MS: u32 = 75;

pub(crate) fn maneja(capsula: &Capsula) -> Option<Emulador> {
    capsula.permisos.iter().find_map(|p| match p {
        Permiso::Manejar(e) => Some(*e),
        _ => None,
    })
}

/// Lo que sale de la cápsula, de quién aloja y de quién está en la burbuja.
pub(crate) fn deducir(sala: &mut Sala, yo: Id, emulador: Option<Emulador>, archivo: Option<&str>) {
    let Some(emulador) = emulador else {
        sala.piloto = None;
        return;
    };
    let p = sala.piloto.get_or_insert(Piloto {
        emulador,
        archivo: None,
        falta_archivo: false,
        solo_ese: false,
        lejos: None,
        paso: PasoPiloto::Quieto,
        partida: None,
    });
    p.archivo = archivo.map(Into::into);
    if sala.aloja.is_none() {
        p.solo_ese = false;
        p.falta_archivo = archivo.is_none();
        p.partida = None;
        if !matches!(p.paso, PasoPiloto::Tropezo(_)) {
            p.paso = PasoPiloto::Quieto;
        }
    }
    let Some(partida) = &mut p.partida else {
        return;
    };
    let todos = || std::iter::once(yo).chain(sala.gente.iter().map(|m| m.id));
    let esta = |p: &EnPartida| p.quien.is_none_or(|id| todos().any(|x| x == id));
    partida.gente.retain(esta);
    for id in todos() {
        if !partida.gente.iter().any(|p| p.quien == Some(id)) {
            partida.gente.push(EnPartida {
                quien: Some(id),
                nombre: String::new(),
                dentro: false,
                como: ComoVa::SinSaber,
            });
        }
    }
}

impl Mundo {
    pub(crate) fn piloto(&mut self) -> Option<&mut Piloto> {
        self.estado.sala.as_mut()?.piloto.as_mut()
    }

    fn paso(&mut self, paso: PasoPiloto) {
        if let Some(p) = self.piloto() {
            p.paso = paso;
        }
    }

    /// La cápsula de la sala pide el piloto, y la tengo.
    pub(crate) fn lleva_piloto(&self) -> bool {
        let sala = self.estado.sala.as_ref();
        sala.is_some_and(|s| s.piloto.is_some())
    }

    pub(crate) fn elegir_archivo(&mut self, ruta: &Path) -> Resultado {
        let Some(p) = self.piloto() else {
            return interno("aquí no hay un emulador que manejar");
        };
        let tipo = ruta.extension().and_then(|e| e.to_str()).unwrap_or("");
        let suyas = p.emulador.extensiones();
        if !ruta.is_file() || !suyas.iter().any(|e| e.eq_ignore_ascii_case(tipo)) {
            return falla(Codigo::ArchivoNoSirve);
        }
        p.falta_archivo = false;
        let nombre = ruta.file_name().map(|n| n.to_string_lossy().into());
        self.archivo_de_juego = nombre;
        HECHO
    }

    /// Lo que sigue a `Alojar` y a `Jugar`, ya con todo en regla.
    pub(crate) fn abrir_con_piloto(&mut self) -> Resultado {
        let yo = self.estado.yo.id;
        let Some((sala, p)) = (self.estado.sala.as_mut())
            .and_then(|s| Some((s.aloja, s.piloto.as_mut()?)))
            .filter(|(_, p)| !matches!(p.paso, PasoPiloto::Abriendo | PasoPiloto::EnSala))
        else {
            return HECHO;
        };
        if p.falta_archivo {
            return falla(Codigo::ArchivoNoSirve);
        }
        let tarda = match sala {
            Some(a) if a.quien != yo => {
                let puedo = p.partida.as_ref().is_none_or(|x| {
                    let mio = x.gente.iter().find(|p| p.quien == Some(yo));
                    let otra = mio.is_some_and(|m| matches!(m.como, ComoVa::OtraVersion { .. }));
                    x.ronda != Ronda::Jugando && !otra
                });
                if !a.lista || !puedo {
                    return interno("todavía no se puede entrar");
                }
                1_300
            }
            _ => 2_000,
        };
        p.paso = PasoPiloto::Abriendo;
        self.dentro_de(tarda, Accion::EntraAlEmulador(yo));
        HECHO
    }

    /// Alguien aparece en la sala del emulador. Si es quien aloja, la sala empieza ahí.
    pub(crate) fn entra_al_emulador(&mut self, id: Id) {
        let yo = self.estado.yo.id;
        let aloja = self.estado.sala.as_ref().and_then(|s| s.aloja);
        if aloja.is_some_and(|a| a.quien == id) {
            self.sala_del_emulador(Ronda::PorEmpezar);
            let gente = self.estado.sala.iter().flat_map(|s| &s.gente);
            let demas: Vec<Id> = gente.map(|m| m.id).filter(|x| *x != id).collect();
            for (i, id) in demas.into_iter().enumerate() {
                self.dentro_de(1_500 + 1_300 * i as u64, Accion::EntraAlEmulador(id));
            }
            self.como_va(id, true, ComoVa::Bien);
        } else {
            self.como_va(id, true, ComoVa::Comparando);
            self.dentro_de(700, Accion::Compara(id));
        }
        if id == yo {
            self.abrir_juego();
            let elegido = self.archivo_de_juego.is_some();
            if let Some(p) = self.piloto() {
                p.solo_ese = elegido;
            }
            self.paso(PasoPiloto::EnSala);
        }
    }

    pub(crate) fn sala_del_emulador(&mut self, ronda: Ronda) {
        let Some(sala) = &mut self.estado.sala else {
            return;
        };
        if let (Some(a), Some(p)) = (&mut sala.aloja, &mut sala.piloto) {
            a.lista = true;
            // A quien entra no se le pregunta, mientras la sala no diga que le falta.
            p.falta_archivo = false;
            p.partida = Some(Partida {
                juego: Some(TITULO.into()),
                ronda,
                retraso_ms: Some(RETRASO_MS),
                bloqueada: false,
                gente: Vec::new(),
            });
        }
        // Para que ya estén todos en la lista.
        self.publicar();
    }

    pub(crate) fn como_va(&mut self, id: Id, dentro: bool, como: ComoVa) {
        let nombre = if id == self.estado.yo.id {
            self.estado.yo.nombre.clone()
        } else {
            self.miembro(id).map_or(String::new(), |m| m.nombre.clone())
        };
        let partida = self.piloto().and_then(|p| p.partida.as_mut());
        let suyo = partida.and_then(|x| x.gente.iter_mut().find(|p| p.quien == Some(id)));
        if let Some(p) = suyo {
            (p.dentro, p.como) = (dentro, como);
            p.nombre = if dentro { nombre } else { String::new() };
        }
        if let Some(m) = self.miembro(id) {
            m.jugando = dentro;
        }
    }

    pub(crate) fn compara(&mut self, id: Id) {
        self.como_va(id, true, ComoVa::Bien);
        let yo = self.estado.yo.id;
        let aloja = self.estado.sala.as_ref().and_then(|s| s.aloja);
        // Quien aloja empieza cuando ya entré.
        if id == yo && aloja.is_some_and(|a: Aloja| a.quien != yo) {
            self.dentro_de(3_000, Accion::Ronda(Ronda::Jugando));
        }
    }

    pub(crate) fn empezar(&mut self, vistos: &[String]) -> Resultado {
        let yo = self.estado.yo.id;
        let alojo = |s: &Sala| s.aloja.is_some_and(|a| a.quien == yo);
        let sala = self.estado.sala.as_mut().filter(|s| alojo(s));
        let Some(p) = sala.and_then(|s| s.piloto.as_mut()) else {
            return interno("solo empieza quien aloja");
        };
        let Some(partida) = p.partida.as_ref().filter(|_| p.paso == PasoPiloto::EnSala) else {
            return interno("todavía no hay sala");
        };
        let hay = |v: &&String| partida.dentro().any(|p| p.nombre == **v);
        let se_fue = vistos.iter().find(|v| !hay(v)).cloned();
        let le_falta = partida.dentro().find(|p| !p.como.sirve());
        let falta = se_fue.or_else(|| le_falta.map(|p| p.nombre.clone()));
        if falta.is_some() || !partida.se_puede_empezar() {
            return Err(Problema {
                codigo: Codigo::NoEmpezo,
                dato: falta,
            });
        }
        p.paso = PasoPiloto::Empezando;
        self.dentro_de(2_000, Accion::Ronda(Ronda::Jugando));
        HECHO
    }

    pub(crate) fn ronda(&mut self, ronda: Ronda) {
        let Some(p) = self.piloto() else { return };
        if let Some(partida) = &mut p.partida {
            partida.ronda = ronda;
        }
        if p.paso == PasoPiloto::Empezando {
            p.paso = PasoPiloto::EnSala;
        }
        if ronda == Ronda::Jugando {
            self.dentro_de(20_000, Accion::Ronda(Ronda::Termino));
        }
    }

    pub(crate) fn detener(&mut self) -> Resultado {
        let yo = self.estado.yo.id;
        let paso = self.piloto().map(|p| p.paso.clone());
        match paso {
            Some(PasoPiloto::Abriendo | PasoPiloto::Tropezo(_)) => {
                self.agenda
                    .olvidar(|a| matches!(a, Accion::EntraAlEmulador(id) if *id == yo));
                self.paso(PasoPiloto::Quieto);
                if let Some(sala) = &mut self.estado.sala
                    && sala.aloja.take_if(|a| a.quien == yo).is_some()
                {
                    sala.juego.iter_mut().for_each(|j| j.en_marcha = false);
                }
            }
            Some(PasoPiloto::Empezando) => {
                self.agenda.olvidar(|a| matches!(a, Accion::Ronda(_)));
                self.paso(PasoPiloto::EnSala);
            }
            _ => {}
        }
        HECHO
    }
}
