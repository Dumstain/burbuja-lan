//! La foto que ve la pantalla, y lo que los amigos deben saber de mí cuando algo cambia.
use super::{Cerebro, sala::SalaViva};
use crate::{
    mensajes::{EstoyEn, MsjPuerta},
    texto,
};
use comun::{
    Id,
    api::{
        Amigo, Capsula, CapsulaEnSala, Codigo, Enviada, Estado, Juego, JuegoEnSala, Miembro,
        PasoEnviada, Presencia, Problema, Sala, Solicitud, Yo,
    },
    enlace,
};

impl Cerebro {
    /// Se llama después de cada tanda de avisos: solo publica si hay algo distinto que ver.
    pub(super) fn publicar(&mut self) {
        self.contar_a_los_amigos();
        let mut foto = self.foto();
        foto.version = self.publicada.version;
        let cambio =
            foto != self.publicada || std::mem::take(&mut self.despertar) || self.version == 0;
        if cambio {
            self.version += 1;
            foto.version = self.version;
            self.publicada = foto.clone();
        }
        let sucesos = std::mem::take(&mut self.sucesos);
        if cambio || !sucesos.is_empty() {
            self.ventana.poner(cambio.then_some(foto), sucesos);
        }
        for (a_quien, r) in self.contestadas.drain(..) {
            let _ = a_quien.send(r);
        }
    }

    fn donde_estoy(&self) -> EstoyEn {
        match &self.sala {
            Some(s) if s.soy_anfitrion => EstoyEn::MiSala {
                gente: self.cuantos(s),
                juego: self.nombre_del_juego(),
            },
            Some(s) if s.red.is_some() => EstoyEn::OtraSala {
                juego: self.nombre_del_juego(),
            },
            _ => EstoyEn::Casa,
        }
    }
    fn cuantos(&self, s: &SalaViva) -> u8 {
        s.gente.len() as u8 + 1
    }
    fn nombre_del_juego(&self) -> Option<String> {
        Some(self.sala.as_ref()?.juego.as_ref()?.ficha.nombre.clone())
    }

    /// A cada amigo se le cuenta solo lo que cambió desde la última vez.
    fn contar_a_los_amigos(&mut self) {
        let donde = self.donde_estoy();
        let invitacion = self
            .sala
            .as_ref()
            .filter(|s| s.soy_anfitrion)
            .map(|s| (self.nombre_del_juego(), self.cuantos(s)));
        let invitados = self
            .sala
            .as_ref()
            .map(|s| s.invitados.clone())
            .unwrap_or_default();
        for id in self.amigos.iter().map(|a| a.id).collect::<Vec<Id>>() {
            let Some(v) = self
                .contactos
                .get_mut(&id)
                .and_then(|c| c.conversa.as_mut())
            else {
                continue;
            };
            let mut mensajes = vec![];
            if v.dicho.as_ref() != Some(&donde) {
                v.dicho = Some(donde.clone());
                mensajes.push(MsjPuerta::Estoy(donde.clone()));
            }
            let toca = invitacion.clone().filter(|_| invitados.contains(&id));
            if v.invitacion != toca {
                mensajes.push(match toca.clone() {
                    Some((juego, gente)) => MsjPuerta::TeInvito { juego, gente },
                    None => MsjPuerta::YaNoTeInvito,
                });
                v.invitacion = toca;
            }
            for m in mensajes {
                self.decir(id, m);
            }
        }
    }

    fn foto(&self) -> Estado {
        let idioma = texto::idioma(self.ajustes.idioma);
        let paso = |e: &crate::guardado::EnviadaGuardada| match e.de {
            None => self
                .busquedas
                .get(&e.clave)
                .map_or(PasoEnviada::Buscando, |b| b.paso),
            Some(_) if e.entregada => PasoEnviada::Entregada,
            Some(_) => PasoEnviada::Esperando,
        };
        let capsula = |c: Capsula| match self.tienda.dar(&c.id) {
            Some(p) => self.en_esta_pc(&p, c),
            None => c,
        };
        Estado {
            version: 0,
            yo: Yo {
                id: self.yo,
                nombre: self.perfil.nombre.clone(),
                foto: self.perfil.foto.clone(),
                numero: self
                    .perfil
                    .numero
                    .as_ref()
                    .filter(|n| n.0 == self.yo)
                    .map(|n| n.1.clone())
                    .unwrap_or_default(),
                enlace: enlace::de_amistad(
                    &self.yo,
                    &self.perfil.nombre,
                    &self.perfil.foto,
                    idioma,
                ),
                nacido: self.perfil.nacido,
            },
            ajustes: self.ajustes.clone(),
            red: self.red,
            amigos: self
                .amigos
                .iter()
                .map(|a| Amigo {
                    id: a.id,
                    nombre: a.nombre.clone(),
                    numero: self.numeros.de(&a.id),
                    foto: a.foto.clone(),
                    presencia: self
                        .contactos
                        .get(&a.id)
                        .map_or(Presencia::Dormido, |c| c.presencia.clone()),
                    visto: a.visto,
                })
                .collect(),
            solicitudes: self
                .pendientes
                .recibidas
                .iter()
                .map(|s| Solicitud {
                    de: s.de,
                    nombre: s.nombre.clone(),
                    numero: self.numeros.de(&s.de),
                    foto: s.foto.clone(),
                    cuando: s.cuando,
                })
                .collect(),
            enviadas: self
                .pendientes
                .enviadas
                .iter()
                .map(|e| Enviada {
                    clave: e.clave.clone(),
                    paso: paso(e),
                })
                .collect(),
            invitaciones: self.invitaciones.clone(),
            sala: self.sala.as_ref().map(|s| self.foto_de_sala(s)),
            juegos: self
                .juegos
                .juegos
                .iter()
                .map(|g| Juego {
                    id: g.juego.id.clone(),
                    nombre: g.juego.nombre.clone(),
                    origen: g.juego.origen,
                    imagen: g.imagen.clone(),
                    capsula: self
                        .tienda
                        .para_juego(g.juego.ejecutable().as_deref(), g.juego.steam)
                        .map(Into::into),
                    usado: g.usado,
                    carpetas: g.juego.ultimas_carpetas(),
                    falta: self.faltan.contains(&g.juego.id),
                })
                .collect(),
            capsulas: self
                .tienda
                .listar(idioma)
                .into_iter()
                .map(capsula)
                .collect(),
            restos: self.restos == Some(true),
            problema: self.problema.clone().or_else(|| {
                let sin = Problema::nuevo(Codigo::NoSeGuarda);
                self.sin_guardar.then_some(sin)
            }),
        }
    }

    fn foto_de_sala(&self, s: &SalaViva) -> Sala {
        let idioma = texto::idioma(self.ajustes.idioma);
        let limite = self.o.tiempos.sin_enlace;
        let aloja = self.quien_aloja(s);
        let (puedo_alojar, cierra_para_alojar) = self.puedo_alojar(s);
        Sala {
            anfitrion: s.anfitrion,
            nombre_anfitrion: s.nombre_anfitrion.clone(),
            soy_anfitrion: s.soy_anfitrion,
            fase: s.fase(),
            mi_ip: s.mi_ip(),
            gente: s
                .presentes()
                .filter_map(|p| {
                    Some(Miembro {
                        id: p.id,
                        nombre: p.nombre.clone(),
                        numero: self.numeros.de(&p.id),
                        foto: p.foto.clone(),
                        ip: s.ip(p.lugar)?,
                        anfitrion: p.id == s.anfitrion,
                        camino: p.camino(limite),
                        oculta: p.senas.sin_ip(),
                        puente_mas_rapido: p.atajo.si_va().is_some(),
                        ms: p.ms,
                        trafico: p.trafico,
                        con_tarjeta: p.como.con_tarjeta,
                        listo: p.como.listo,
                        jugando: p.como.jugando,
                    })
                })
                .collect(),
            tocando: s
                .tocando
                .iter()
                .map(|t| Solicitud {
                    numero: self.numeros.de(&t.de),
                    ..t.clone()
                })
                .collect(),
            invitados: s.invitados.clone(),
            enlace: (s.soy_anfitrion && s.senas.is_some()).then(|| {
                enlace::de_burbuja(
                    &self.yo,
                    &s.pase,
                    &self.perfil.nombre,
                    &self.perfil.foto,
                    idioma,
                )
            }),
            juego: s.juego.as_ref().map(|j| JuegoEnSala {
                nombre: j.ficha.nombre.clone(),
                mio: j.mio.clone(),
                capsula: s.capsula.as_ref().map(|c| c.id().into()),
                en_marcha: aloja.is_some(),
                abriendo: j.abriendo(),
                abierto: j.abierto,
            }),
            aloja,
            puedo_alojar,
            cierra_para_alojar,
            listo: s.como.listo,
            escudo: s.vista_escudo.clone(),
            capsula: s.capsula.as_ref().map(|c| CapsulaEnSala {
                id: c.id().into(),
                nombre: c.nombre().into(),
                pasos: self
                    .datos_de_sala()
                    .map(|d| match self.capsula_que_vale() {
                        // La mía dice cuáles son para cuando Burbuja no puede.
                        Some(p) if self.lleva_piloto() => p.manifiesto.pasos(&d, idioma),
                        _ => c.pasos(&d, idioma),
                    })
                    .unwrap_or_default(),
                entrada: self.entrada(),
                servidor: c.servidor,
                registro: c.registro.clone(),
                reparto: self.reparto(s),
            }),
            oferta: self.oferta(s),
            // Mientras no nazca, nacerá como digan los ajustes.
            ocultando_ip: s.ocultando_ip.unwrap_or(self.ajustes.ocultar_ip),
            piloto: self.foto_del_piloto(s),
        }
    }
}
