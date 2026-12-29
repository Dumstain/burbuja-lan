//! Amigos, solicitudes e invitaciones: qué significa cada cosa que llega por la puerta.
use super::{Cerebro, HECHO, espera, falla, hora};
use crate::{
    avisos::Aviso,
    guardado::{AmigoGuardado, EnviadaGuardada, Pendientes, RecibidaGuardada},
    mensajes::{MsjPuerta, PROTOCOLO, Tarjeta, juego_limpio},
};
use comun::{
    Id,
    api::{
        Codigo, Foto, Invitacion, PasoEnviada, Presencia, Problema, Resultado, Solicitud, Suceso,
    },
};
use red::{ErrorNumero, Numero};
use std::time::{Duration, Instant};

const TOPE_RECIBIDAS: usize = 50;
/// Cada cuánto cabe la solicitud de otra persona desconocida, y cuántas de golpe: las llaves son gratis, y sin esto unas
/// cuantas inventadas sacarían de la lista a las de verdad. Quien no cupo sigue intentando.
pub(super) const ENTRE_SOLICITUDES: (Duration, u32) = (Duration::from_secs(180), 20);
const TOPE_ENVIADAS: usize = 100;
const TOPE_RECHAZADAS: usize = 500;
/// Lo que vive una solicitud, y lo que se recuerda un no.
const VIDA: u64 = 30 * 86400;
/// Un registro pisado puede seguir así toda la semana: se vuelve a mirar, pero sin prisa.
const VOLVER_AL_ESTORBADO: Duration = Duration::from_secs(3600);
/// Lo que dura un «ahora no» aunque la persona retire su invitación y la mande otra vez.
const SIN_INSISTIR: Duration = Duration::from_secs(120);

/// La búsqueda de la persona que tiene un número.
pub(super) struct Busqueda {
    /// La única que vale; las anteriores ya no.
    pub cita: u64,
    pub paso: PasoEnviada,
    /// Búsquedas seguidas sin encontrarlo.
    fallos: u32,
    en_curso: bool,
}

/// Una invitación a la que dije que no.
pub(super) struct SinGanas {
    desde: Instant,
    /// Ya la retiró: la siguiente es otra, y vale pasado un rato.
    retirada: bool,
}

impl Cerebro {
    pub(super) fn es_amigo(&self, id: Id) -> bool {
        self.amigos.iter().any(|a| a.id == id)
    }
    /// El mejor nombre que se tiene de alguien. Vacío si no lo ha dicho: la pantalla enseña entonces su número.
    pub(super) fn nombre_de(&self, id: Id) -> String {
        let amigo = self.amigos.iter().find(|a| a.id == id);
        let tarjeta = || self.contactos.get(&id)?.tarjeta.as_ref();
        amigo
            .map(|a| &a.nombre)
            .filter(|n| !n.is_empty())
            .or_else(|| Some(&tarjeta()?.nombre))
            .cloned()
            .unwrap_or_default()
    }
    pub(super) fn tarjeta_de(&self, id: Id) -> Tarjeta {
        let vista = self.contactos.get(&id).and_then(|c| c.tarjeta.clone());
        let guardada = || {
            let s = self.pendientes.recibidas.iter().find(|s| s.de == id)?;
            Some(Tarjeta {
                nombre: s.nombre.clone(),
                foto: s.foto.clone(),
                edicion: 0,
            })
        };
        let de_amigo = || {
            let a = self.amigos.iter().find(|a| a.id == id)?;
            Some(Tarjeta {
                nombre: a.nombre.clone(),
                foto: a.foto.clone(),
                edicion: 0,
            })
        };
        vista
            .or_else(guardada)
            .or_else(de_amigo)
            .unwrap_or_else(|| Tarjeta {
                nombre: String::new(),
                foto: Foto::default(),
                edicion: 0,
            })
    }
    pub(super) fn solicitud_de(&self, id: Id) -> Solicitud {
        let t = self.tarjeta_de(id);
        Solicitud {
            de: id,
            nombre: t.nombre,
            numero: String::new(),
            foto: t.foto,
            cuando: hora(),
        }
    }

    pub(super) fn por_la_puerta(&mut self, de: Id, m: MsjPuerta) {
        // Sin saludo no se sabe ni qué nombre enseñar.
        let presentado = self.contactos.get(&de).is_some_and(|c| c.tarjeta.is_some());
        let amigo = self.es_amigo(de);
        match m {
            MsjPuerta::Hola { protocolo, tarjeta } => self.se_presento(de, protocolo, tarjeta),
            _ if !presentado => {}
            MsjPuerta::QuieroAgregarte => self.quiere_agregarme(de),
            MsjPuerta::Recibida => {
                if let Some(e) = self
                    .pendientes
                    .enviadas
                    .iter_mut()
                    .find(|e| e.de == Some(de) && !e.entregada)
                {
                    e.entregada = true;
                    self.guardar_pendientes();
                }
            }
            MsjPuerta::Acepto => {
                if !amigo && self.pendientes.enviadas.iter().any(|e| e.de == Some(de)) {
                    self.hacer_amigo(de);
                }
            }
            MsjPuerta::Estoy(donde) if amigo => self.esta_en(de, donde.presencia()),
            MsjPuerta::TeInvito { juego, gente } if amigo => self.me_invitan(de, juego, gente),
            MsjPuerta::YaNoTeInvito => self.retiro_la_invitacion(de),
            MsjPuerta::DameImagen(h) => self.dar_mi_foto(de, h),
            MsjPuerta::Imagen(h, datos) => self.llego_imagen(h, datos),
            MsjPuerta::QuieroEntrar { pase, vuelvo } => self.quiere_entrar(de, pase, vuelvo),
            MsjPuerta::YaNoQuiero => self.ya_no_quiere(de),
            MsjPuerta::Aqui { sala, senas, firma } => self.trajo_senas(de, sala, senas, firma),
            MsjPuerta::Espera => self.me_piden_esperar(de),
            MsjPuerta::Distancias(v) => self.me_dicen_distancias(de, v),
            MsjPuerta::Pasa(p) => self.me_dejan_pasar(de, *p),
            MsjPuerta::NoPasa(n) => self.no_me_dejan(de, n),
            MsjPuerta::Estoy(_) | MsjPuerta::TeInvito { .. } => {}
        }
    }

    fn se_presento(&mut self, de: Id, protocolo: u16, tarjeta: Tarjeta) {
        if protocolo != PROTOCOLO {
            tracing::info!(
                "{} habla el protocolo {protocolo} y yo el {PROTOCOLO}",
                de.corta()
            );
            // Lo que diga después no se atiende: puede significar otra cosa.
            if let Some(c) = self.contactos.get_mut(&de) {
                c.tarjeta = None;
            }
            return self.otra_version(de, &tarjeta.limpia().nombre);
        }
        self.contactos.entry(de).or_default().tarjeta = Some(tarjeta.limpia());
        self.atender_tarjeta(de);
        self.se_supo_el_nombre(de);
    }

    /// Guarda y reparte el nombre y la foto que dio alguien. Cada cambio cuesta disco y se le manda a toda la sala, así que
    /// quien cambia sin parar espera; al final siempre queda lo último que dijo.
    fn atender_tarjeta(&mut self, de: Id) {
        let Some(c) = self.contactos.get_mut(&de) else {
            return;
        };
        let Some(t) = c.tarjeta.clone().filter(|t| {
            let igual = |v: &Tarjeta| (&v.nombre, &v.foto) == (&t.nombre, &t.foto);
            !c.contada.as_ref().is_some_and(igual)
        }) else {
            return;
        };
        if !c.otra_tarjeta(self.o.tiempos.entre_tarjetas) {
            return;
        }
        c.contada = Some(t.clone());
        if let Some(a) = self.amigos.iter_mut().find(|a| a.id == de) {
            if (&a.nombre, &a.foto) != (&t.nombre, &t.foto) {
                (a.nombre, a.foto) = (t.nombre.clone(), t.foto.clone());
                self.guardar_amigos();
            }
            self.pedir_foto_a_amigo(de);
        }
        for s in self.pendientes.recibidas.iter_mut().filter(|s| s.de == de) {
            (s.nombre, s.foto) = (t.nombre.clone(), t.foto.clone());
        }
        self.cambio_en_la_sala(de, &t);
    }
    /// Las que no cupieron cuando llegaron.
    pub(super) fn atender_tarjetas(&mut self) {
        for id in self.contactos.keys().copied().collect::<Vec<_>>() {
            self.atender_tarjeta(id);
        }
    }

    fn esta_en(&mut self, de: Id, p: Presencia) {
        let Some(c) = self.contactos.get_mut(&de) else {
            return;
        };
        let dormia = c.presencia == Presencia::Dormido;
        if let (false, Some(r)) = (
            matches!(p, Presencia::Anfitrion { .. }),
            self.sin_ganas.get_mut(&de),
        ) {
            r.retirada = true;
        }
        c.presencia = p;
        if let Some(v) = &mut c.conversa {
            v.mutua = true;
        }
        if let Some(a) = self.amigos.iter_mut().find(|a| a.id == de) {
            a.visto = Some(hora());
        }
        if dormia {
            self.guardar_amigos();
            self.suceder(Suceso::Desperto(de));
        }
    }

    // --- Solicitudes ---

    fn quiere_agregarme(&mut self, de: Id) {
        if self.es_amigo(de) {
            // Me quitó y se arrepintió, o no le llegó mi sí.
            self.decir(de, MsjPuerta::Acepto);
            self.olvidar_lo_dicho(de);
        } else if self.pendientes.enviadas.iter().any(|e| e.de == Some(de)) {
            self.hacer_amigo(de);
        } else {
            let nueva = self.solicitud_de(de);
            let ya = self.pendientes.recibidas.iter().any(|s| s.de == de);
            let rechazada = self.pendientes.rechazadas.iter().any(|r| r.0 == de);
            if !ya && !rechazada {
                if !self.solicitudes.cabe(Instant::now()) {
                    return;
                }
                if self.pendientes.recibidas.len() >= TOPE_RECIBIDAS {
                    self.pendientes.recibidas.remove(0);
                }
                self.pendientes.recibidas.push(RecibidaGuardada {
                    de,
                    nombre: nueva.nombre,
                    foto: nueva.foto,
                    cuando: nueva.cuando,
                });
                self.guardar_pendientes();
                self.suceder(Suceso::SolicitudDe(de));
            }
            // A quien rechacé se le contesta lo mismo que a todos: no se entera.
            self.decir(de, MsjPuerta::Recibida);
        }
    }

    fn hacer_amigo(&mut self, id: Id) {
        let t = self.tarjeta_de(id);
        self.olvidar_pendientes(id);
        if self.es_amigo(id) {
            return;
        }
        self.amigos.push(AmigoGuardado {
            id,
            nombre: t.nombre,
            foto: t.foto,
            visto: Some(hora()),
        });
        self.pedir_foto_a_amigo(id);
        self.guardar_amigos();
        self.guardar_numeros();
        self.poner_conocidos();
        self.suceder(Suceso::AmigoNuevo(id));
        if !self.decir(id, MsjPuerta::Acepto) {
            self.llamar_ya(id);
        }
    }

    fn olvidar_pendientes(&mut self, id: Id) {
        let p = &mut self.pendientes;
        p.enviadas.retain(|e| e.de != Some(id));
        p.recibidas.retain(|s| s.de != id);
        p.rechazadas.retain(|r| r.0 != id);
        self.guardar_pendientes();
    }

    /// Que al publicar se le vuelva a contar dónde estoy.
    fn olvidar_lo_dicho(&mut self, id: Id) {
        if let Some(v) = self
            .contactos
            .get_mut(&id)
            .and_then(|c| c.conversa.as_mut())
        {
            (v.dicho, v.invitacion) = (None, None);
        }
    }

    pub(super) fn contestar_solicitud(&mut self, de: Id, acepta: bool) -> Resultado {
        if !self.pendientes.recibidas.iter().any(|s| s.de == de) {
            return super::interno("no hay solicitud de esa persona");
        }
        if acepta {
            self.hacer_amigo(de);
        } else {
            self.olvidar_pendientes(de);
            let r = &mut self.pendientes.rechazadas;
            if r.len() >= TOPE_RECHAZADAS {
                r.remove(0);
            }
            r.push((de, hora()));
            self.guardar_pendientes();
        }
        HECHO
    }

    pub(super) fn agregar_por_llave(&mut self, id: Id) -> Resultado {
        if id == self.yo {
            return falla(Codigo::EresTu);
        }
        if self.es_amigo(id) {
            return falla(Codigo::YaSonAmigos);
        }
        if self.pendientes.recibidas.iter().any(|s| s.de == id) {
            self.hacer_amigo(id);
            return HECHO;
        }
        if !self.reintentar_enviada(|e| e.de == Some(id)) {
            self.anotar_enviada(EnviadaGuardada {
                clave: id.corta(),
                de: Some(id),
                cuando: hora(),
                entregada: false,
            })?;
        }
        self.pendientes.rechazadas.retain(|r| r.0 != id);
        self.pedir_amistad(id);
        HECHO
    }

    fn pedir_amistad(&mut self, id: Id) {
        if !self.decir(id, MsjPuerta::QuieroAgregarte) {
            self.llamar_ya(id);
        }
    }

    pub(super) fn agregar_por_numero(&mut self, cifras: String) -> Resultado {
        if self.perfil.numero.as_ref().is_some_and(|n| n.1 == cifras) {
            return falla(Codigo::EresTu);
        }
        if !self.reintentar_enviada(|e| e.clave == cifras) {
            self.anotar_enviada(EnviadaGuardada {
                clave: cifras.clone(),
                de: None,
                cuando: hora(),
                entregada: false,
            })?;
        }
        // Que se note que se está buscando otra vez.
        if let Some(b) = self.busquedas.get_mut(&cifras) {
            b.paso = PasoEnviada::Buscando;
        }
        self.buscar_numero(cifras);
        HECHO
    }

    /// La que ya estaba, pedida otra vez, pasa a ser la más nueva. Falso si no estaba.
    fn reintentar_enviada(&mut self, cual: impl Fn(&EnviadaGuardada) -> bool) -> bool {
        let enviadas = &mut self.pendientes.enviadas;
        let Some(i) = enviadas.iter().position(cual) else {
            return false;
        };
        let suya = enviadas.remove(i);
        enviadas.push(EnviadaGuardada {
            cuando: hora(),
            ..suya
        });
        self.guardar_pendientes();
        true
    }

    fn anotar_enviada(&mut self, e: EnviadaGuardada) -> Result<(), Problema> {
        if self.pendientes.enviadas.len() >= TOPE_ENVIADAS {
            return Err(Problema::con(
                Codigo::Interno,
                "demasiadas solicitudes sin contestar",
            ));
        }
        self.pendientes.enviadas.push(e);
        self.guardar_pendientes();
        Ok(())
    }

    pub(super) fn cancelar_enviada(&mut self, clave: &str) -> Resultado {
        self.pendientes.enviadas.retain(|e| e.clave != clave);
        self.busquedas.remove(clave);
        self.guardar_pendientes();
        HECHO
    }

    pub(super) fn buscar_numero(&mut self, clave: String) {
        let falta = self
            .pendientes
            .enviadas
            .iter()
            .any(|e| e.clave == clave && e.de.is_none());
        let (Some(puerta), Ok(n)) = (self.puerta.clone(), clave.parse::<Numero>()) else {
            return; // al abrirse la puerta se buscan todas
        };
        if !falta || self.busquedas.get(&clave).is_some_and(|b| b.en_curso) {
            return;
        }
        let cita = self.otro();
        // Mientras no haya otra respuesta sigue valiendo la última.
        self.busquedas
            .entry(clave.clone())
            .and_modify(|b| (b.cita, b.en_curso) = (cita, true))
            .or_insert(Busqueda {
                cita,
                paso: PasoEnviada::Buscando,
                fallos: 0,
                en_curso: true,
            });
        #[cfg(test)]
        self.o.buscados.lock().unwrap().push(clave.clone());
        #[cfg(test)]
        let pisado = self.o.pisados.lock().unwrap().contains(&clave);
        self.lanzar(async move {
            #[cfg(test)]
            if pisado {
                return Some(Aviso::NumeroBuscado(clave, cita, Err(ErrorNumero::Pisado)));
            }
            Some(Aviso::NumeroBuscado(
                clave,
                cita,
                puerta.buscar_numero(n).await,
            ))
        });
    }

    pub(super) fn numero_buscado(&mut self, clave: String, cita: u64, r: Result<Id, ErrorNumero>) {
        let Some(b) = self.busquedas.get_mut(&clave).filter(|b| b.cita == cita) else {
            return; // la canceló, o ya se está buscando otra vez
        };
        b.en_curso = false;
        let id = match r {
            Ok(id) => id,
            Err(e) => {
                let pronto = espera(&self.o.tiempos.reintentos_numero, b.fallos);
                b.fallos += 1;
                let cuando = match e {
                    ErrorNumero::SinRed => pronto,
                    ErrorNumero::NoExiste => {
                        b.paso = PasoEnviada::NoEncontrada;
                        pronto
                    }
                    ErrorNumero::Pisado => {
                        b.paso = PasoEnviada::Estorbada;
                        VOLVER_AL_ESTORBADO
                    }
                };
                return self.luego(cuando, Aviso::BuscarNumero(clave, cita));
            }
        };
        self.busquedas.remove(&clave);
        let sin_dueno = |e: &EnviadaGuardada| e.clave == clave && e.de.is_none();
        let Some(i) = self.pendientes.enviadas.iter().position(sin_dueno) else {
            return;
        };
        let otra = self.pendientes.enviadas.iter().any(|e| e.de == Some(id));
        let (ya, tambien_quiere) = (
            self.es_amigo(id),
            self.pendientes.recibidas.iter().any(|s| s.de == id),
        );
        if ya || otra || id == self.yo {
            self.pendientes.enviadas.remove(i);
            // Era de alguien a quien ya se le había pedido con su enlace: queda esa, como la más nueva.
            self.reintentar_enviada(|e| e.de == Some(id));
            if ya {
                self.poner_problema(super::sobre_alguien(
                    Codigo::YaSonAmigos,
                    self.nombre_de(id),
                ));
            }
            return self.guardar_pendientes();
        }
        if let Some(e) = self.pendientes.enviadas.get_mut(i) {
            e.de = Some(id);
        }
        self.pendientes.rechazadas.retain(|r| r.0 != id);
        self.guardar_pendientes();
        if tambien_quiere {
            self.hacer_amigo(id);
        } else {
            self.pedir_amistad(id);
        }
    }

    pub(super) fn caducar_pendientes(&mut self) {
        let limite = hora().saturating_sub(VIDA);
        let p = &mut self.pendientes;
        let cuantas = |p: &Pendientes| p.enviadas.len() + p.recibidas.len() + p.rechazadas.len();
        let antes = cuantas(p);
        p.enviadas.retain(|e| e.cuando >= limite);
        p.recibidas.retain(|s| s.cuando >= limite);
        p.rechazadas.retain(|r| r.1 >= limite);
        if cuantas(p) != antes {
            self.guardar_pendientes();
        }
    }

    pub(super) fn quitar_amigo(&mut self, id: Id) -> Resultado {
        if !self.es_amigo(id) {
            return super::interno("esa persona no es un amigo");
        }
        self.amigos.retain(|a| a.id != id);
        self.guardar_amigos();
        self.quitar_invitacion(id);
        self.dejo_de_tocar(id);
        self.ya_no_lo_invito(id);
        self.poner_conocidos();
        // Colgar se ve igual que cerrar la aplicación. Si llama, nadie le dirá dónde estoy.
        if !self.gente_de_sala().contains(&id) {
            self.contactos.remove(&id);
        }
        HECHO
    }

    // --- Invitaciones ---

    fn me_invitan(&mut self, de: Id, juego: Option<String>, gente: u8) {
        if self.sala.as_ref().is_some_and(|s| s.anfitrion == de) {
            return;
        }
        if let Some(r) = self.sin_ganas.get(&de) {
            if !r.retirada || r.desde.elapsed() < SIN_INSISTIR {
                return;
            }
            self.sin_ganas.remove(&de);
        }
        let t = self.tarjeta_de(de);
        let gente = gente.clamp(1, crate::mensajes::TOPE_GENTE as u8);
        let cuando = self
            .invitaciones
            .iter()
            .find(|i| i.de == de)
            .map(|i| i.cuando);
        self.invitaciones.retain(|i| i.de != de);
        self.invitaciones.push(Invitacion {
            de,
            nombre: t.nombre,
            foto: t.foto,
            juego: juego_limpio(juego),
            gente,
            cuando: cuando.unwrap_or_else(hora),
        });
        if cuando.is_none() {
            self.suceder(Suceso::InvitacionDe(de));
        }
    }

    pub(super) fn retiro_la_invitacion(&mut self, de: Id) {
        self.invitaciones.retain(|i| i.de != de);
        if let Some(r) = self.sin_ganas.get_mut(&de) {
            r.retirada = true;
        }
    }

    /// Ya no hay nada que recordar de sus invitaciones.
    pub(super) fn quitar_invitacion(&mut self, de: Id) {
        self.invitaciones.retain(|i| i.de != de);
        self.sin_ganas.remove(&de);
    }

    pub(super) fn rechazar_invitacion(&mut self, de: Id) -> Resultado {
        if self.invitaciones.iter().any(|i| i.de == de) {
            self.invitaciones.retain(|i| i.de != de);
            let r = SinGanas {
                desde: Instant::now(),
                retirada: false,
            };
            self.sin_ganas.insert(de, r);
        }
        HECHO
    }
}
