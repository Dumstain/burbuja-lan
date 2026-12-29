//! Lo que va a pasar y cuándo.
use crate::{
    datos::{self, Persona},
    mundo::Mundo,
};
use comun::{
    Id,
    api::{
        Camino, Codigo, EstadoServidor, Fase, Orden, Origen, PasoEnviada, Presencia, Problema,
        Respuesta, Resultado, Ronda, Suceso,
    },
};
use std::{sync::mpsc, time::Duration};

pub(crate) enum Accion {
    RedLista,
    Paso {
        clave: String,
        paso: PasoEnviada,
    },
    Aceptan {
        clave: String,
    },
    BuscarJuegos(mpsc::Sender<Resultado>),
    ProbarRed(mpsc::Sender<Resultado>),
    /// Llega la cápsula que me ofrecen.
    MirarOferta(mpsc::Sender<Resultado>),
    /// Lo que haría la persona al pulsar; la usan los guiones.
    Mandar(Orden),
    Despierta(Id),

    // De aquí en adelante solo tienen sentido dentro de la sala en la que se programaron.
    Fase(Fase),
    Abrir,
    Invitado(Id),
    Toca(Id),
    Entra(Id),
    Conectar(Id),
    Tarjeta(Id),
    /// Dice algo, en español o en inglés.
    Dice(Id, &'static str, &'static str),
    ServidorListo,
    /// Dice que sí a la cápsula que comparto.
    Instala(Id),
    /// Soy invitado y quien abrió la burbuja elige juego.
    ElegirAnfitrion,

    // Y estas, además, solo mientras no se cambie de juego.
    Listo(Id),
    Jugando(Id),
    AbrirJuego,
    /// Soy invitado y quien abrió la burbuja empieza a alojar.
    EmpiezaAnfitrion,
    /// Se puede entrar a la partida de quien aloja.
    Contesta,
    /// Aparece en la sala del emulador.
    EntraAlEmulador(Id),
    /// Su emulador terminó de comparar su juego.
    Compara(Id),
    Ronda(Ronda),
}

impl Accion {
    pub(crate) fn de_sala(&self) -> bool {
        !matches!(
            self,
            Accion::RedLista
                | Accion::Paso { .. }
                | Accion::Aceptan { .. }
                | Accion::BuscarJuegos(_)
                | Accion::ProbarRed(_)
                | Accion::MirarOferta(_)
                | Accion::Mandar(_)
                | Accion::Despierta(_)
        )
    }

    pub(crate) fn de_partida(&self) -> bool {
        matches!(
            self,
            Accion::Listo(_)
                | Accion::Jugando(_)
                | Accion::AbrirJuego
                | Accion::EmpiezaAnfitrion
                | Accion::Contesta
                | Accion::EntraAlEmulador(_)
                | Accion::Compara(_)
                | Accion::Ronda(_)
        )
    }

    pub(crate) fn de_capsula(&self) -> bool {
        matches!(self, Accion::ServidorListo | Accion::Instala(_))
    }
}

#[derive(Default)]
pub(crate) struct Agenda {
    /// En orden de llegada; a la misma hora, sale primero lo que se programó antes.
    citas: Vec<(Duration, Accion)>,
}

impl Agenda {
    pub(crate) fn poner(&mut self, cuando: Duration, accion: Accion) {
        let donde = self.citas.partition_point(|(t, _)| *t <= cuando);
        self.citas.insert(donde, (cuando, accion));
    }

    pub(crate) fn sacar_hasta(&mut self, meta: Duration) -> Option<(Duration, Accion)> {
        (self.citas.first()?.0 <= meta).then(|| self.citas.remove(0))
    }

    pub(crate) fn olvidar(&mut self, sobra: impl Fn(&Accion) -> bool) {
        self.citas.retain(|(_, a)| !sobra(a));
    }
}

impl Mundo {
    pub(crate) fn hacer(&mut self, accion: Accion) {
        match accion {
            Accion::RedLista => self.estado.red = comun::api::Conexion::Lista,
            Accion::Paso { clave, paso } => {
                if let Some(e) = self.estado.enviadas.iter_mut().find(|e| e.clave == clave) {
                    e.paso = paso;
                }
            }
            Accion::Aceptan { clave } => self.aceptan(&clave),
            Accion::BuscarJuegos(responde) => {
                let hallado = datos::juego(datos::JUEGO_DE_TODOS, Origen::Steam);
                if !self.estado.juegos.iter().any(|j| j.id == hallado.id) {
                    self.estado.juegos.push(hallado);
                }
                let _ = responde.send(Ok(Respuesta::Hecho));
            }
            Accion::ProbarRed(responde) => {
                let _ = responde.send(self.quienes_oyen());
            }
            Accion::MirarOferta(responde) => {
                let _ = responde.send(self.mirar_oferta());
            }
            Accion::Mandar(orden) => {
                // En un guion nadie espera la respuesta.
                let (responde, _) = mpsc::channel();
                self.obedecer(orden, responde);
            }
            Accion::Despierta(id) => {
                let dormido = self
                    .estado
                    .amigos
                    .iter()
                    .any(|a| a.id == id && a.presencia == Presencia::Dormido);
                if dormido {
                    self.presencia(id, Presencia::Despierto);
                    self.suceder(Suceso::Desperto(id));
                }
            }
            Accion::Fase(fase) => {
                if let Some(sala) = &mut self.estado.sala {
                    sala.fase = fase;
                }
            }
            Accion::Abrir => self.abierta(),
            Accion::Invitado(id) => {
                if let Some(sala) = &mut self.estado.sala
                    && !sala.invitados.contains(&id)
                    && !sala.gente.iter().any(|m| m.id == id)
                {
                    sala.invitados.push(id);
                }
            }
            Accion::Toca(id) => Persona::de(id).into_iter().for_each(|p| self.toca(p)),
            Accion::Entra(id) => Persona::de(id).into_iter().for_each(|p| self.entra(p)),
            Accion::Conectar(id) => self.conectar(id),
            Accion::Tarjeta(id) => self.con_tarjeta(id),
            Accion::Dice(de, es, en) => {
                if self
                    .estado
                    .sala
                    .as_ref()
                    .is_some_and(|s| s.gente.iter().any(|m| m.id == de))
                {
                    let texto = if self.en_ingles() { en } else { es };
                    self.suceder(Suceso::Dijo {
                        de,
                        texto: texto.into(),
                    });
                }
            }
            Accion::ServidorListo => {
                if let Some(capsula) = self.estado.sala.as_mut().and_then(|s| s.capsula.as_mut()) {
                    capsula.servidor = Some(EstadoServidor::Listo);
                }
            }
            Accion::Instala(id) => {
                if let Some(r) = self.reparto()
                    && !r.tienen.contains(&id)
                    && !r.no_pueden.contains(&id)
                {
                    r.tienen.push(id);
                }
            }
            Accion::ElegirAnfitrion => {
                if self.estado.sala.as_ref().is_some_and(|s| s.juego.is_none()) {
                    self.juego_de_sala(datos::JUEGO_DE_VALENTINA);
                    self.dentro_de(1_000, Accion::Listo(datos::MATEO.id()));
                }
            }
            Accion::Listo(id) => {
                if let Some(m) = self.miembro(id) {
                    m.listo = true;
                }
            }
            Accion::Jugando(id) => {
                if let Some(m) = self.miembro(id) {
                    m.jugando = true;
                }
            }
            Accion::AbrirJuego => self.abrir_juego(),
            Accion::EmpiezaAnfitrion => {
                if let Some(anfitrion) = self.estado.sala.as_ref().map(|s| s.anfitrion) {
                    self.aloja(anfitrion);
                }
            }
            Accion::Contesta => self.contesta(),
            Accion::EntraAlEmulador(id) => self.entra_al_emulador(id),
            Accion::Compara(id) => self.compara(id),
            Accion::Ronda(ronda) => self.ronda(ronda),
        }
    }

    fn aceptan(&mut self, clave: &str) {
        let mateo = datos::MATEO;
        if self.estado.amigos.iter().any(|a| a.id == mateo.id()) {
            return;
        }
        let antes = self.estado.enviadas.len();
        self.estado.enviadas.retain(|e| e.clave != clave);
        if self.estado.enviadas.len() < antes {
            self.estado
                .amigos
                .push(mateo.como_amigo(Presencia::Despierto));
            self.suceder(Suceso::AmigoNuevo(mateo.id()));
        }
    }

    fn quienes_oyen(&self) -> Resultado {
        let Some(sala) = &self.estado.sala else {
            return Err(Problema::nuevo(Codigo::SalaCerrada));
        };
        if sala.fase != Fase::Abierta {
            return Ok(Respuesta::Oyeron(Vec::new()));
        }
        let oyen = sala
            .gente
            .iter()
            .filter(|m| m.con_tarjeta && !matches!(m.camino, Camino::Buscando | Camino::Perdido));
        Ok(Respuesta::Oyeron(oyen.map(|m| m.id).collect()))
    }
}
