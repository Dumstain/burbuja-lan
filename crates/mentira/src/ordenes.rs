//! Cada orden, contestada como lo haría el motor de verdad.
use crate::{
    agenda::Accion,
    capsulas,
    datos::{self, Persona},
    mundo::Mundo,
};
use comun::{
    Id,
    api::{
        Ajustes, Codigo, Enviada, Fase, Figura, Foto, Motivo, Orden, PasoEnviada, Presencia,
        Problema, Puerta, Respuesta, Resultado, Suceso,
    },
    enlace::{self, Enlace, EnlaceMalo},
    paquete::siempre_cerrado,
};
use std::{path::PathBuf, sync::mpsc, time::Duration};

/// Lo que se puede decir de corrido en ese rato. Lo que siga espera.
const DE_CORRIDO: usize = 5;
const SEGUIDO: Duration = Duration::from_secs(5);

pub(crate) const HECHO: Resultado = Ok(Respuesta::Hecho);

pub(crate) fn falla(codigo: Codigo) -> Resultado {
    Err(Problema::nuevo(codigo))
}

pub(crate) fn interno(detalle: &str) -> Resultado {
    Err(Problema::con(Codigo::Interno, detalle))
}

/// Nombre presentable: sin controles ni marcas de dirección, de 1 a 24 caracteres.
pub(crate) fn limpiar(texto: &str, maximo: usize) -> String {
    let limpio: String =
        texto.chars().filter(|&c| !c.is_control() && !matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect();
    limpio
        .trim()
        .chars()
        .take(maximo)
        .collect::<String>()
        .trim_end()
        .into()
}

impl Mundo {
    pub(crate) fn obedecer(&mut self, orden: Orden, responde: mpsc::Sender<Resultado>) {
        let resultado = match orden {
            // Estas dos tardan: contestan cuando les toque.
            Orden::BuscarJuegos => return self.dentro_de(1_500, Accion::BuscarJuegos(responde)),
            Orden::ProbarRed if self.estado.sala.is_some() => {
                return self.dentro_de(1_400, Accion::ProbarRed(responde));
            }
            Orden::ProbarRed => falla(Codigo::SalaCerrada),
            // La cápsula viene de otra PC.
            Orden::MirarOferta => return self.dentro_de(800, Accion::MirarOferta(responde)),

            Orden::PonerNombre(nombre) => self.poner_nombre(&nombre),
            Orden::PonerFigura(figura) => self.poner_figura(figura),
            Orden::PonerFoto(ruta) => self.poner_foto(ruta),
            Orden::Ajustar(ajustes) => self.ajustar(ajustes),
            Orden::OlvidarProblema => {
                self.estado.problema = None;
                HECHO
            }

            Orden::AbrirEnlace(texto) => self.abrir_enlace(&texto),
            Orden::ContestarSolicitud { de, acepta } => self.contestar_solicitud(de, acepta),
            Orden::CancelarEnviada(clave) => {
                self.estado.enviadas.retain(|e| e.clave != clave);
                HECHO
            }
            Orden::QuitarAmigo(id) => self.quitar_amigo(id),

            Orden::AbrirSala => {
                self.abrir_sala();
                HECHO
            }
            Orden::Invitar(id) => self.invitar(id),
            Orden::Entrar(id) => self.entrar(id),
            Orden::RechazarInvitacion(id) => {
                self.estado.invitaciones.retain(|i| i.de != id);
                HECHO
            }
            Orden::ContestarToque { de, pasa } => self.contestar_toque(de, pasa),
            Orden::RenovarEnlace => self.renovar_enlace(),
            Orden::Sacar(id) => match &self.estado.sala {
                Some(s) if s.soy_anfitrion => {
                    if self.sacar(id) {
                        HECHO
                    } else {
                        interno("esa persona no está en la sala")
                    }
                }
                _ => interno("solo quien abrió la burbuja puede sacar"),
            },
            Orden::Salir => {
                self.salir();
                HECHO
            }
            Orden::ReintentarTarjeta => self.reintentar_tarjeta(),
            Orden::Listo(listo) => self.listo(listo),
            Orden::Decir(texto) => self.decir(&texto),

            Orden::AgregarJuego {
                programa,
                nombre,
                linea,
            } => self.agregar_juego(&programa, nombre, linea.as_deref()),
            Orden::MoverJuego {
                id,
                programa,
                linea,
            } => self.mover_juego(&id, &programa, linea.as_deref()),
            Orden::RevisarJuegos => {
                self.revisar_juegos();
                HECHO
            }
            Orden::LimpiarRestos if self.estado.sala.is_some() => {
                interno("con la sala abierta la regla hace falta")
            }
            Orden::LimpiarRestos => {
                self.estado.restos = false;
                HECHO
            }
            Orden::OlvidarJuego(id) => self.olvidar_juego(&id),
            Orden::ElegirJuego(id) => self.elegir_juego(&id),
            Orden::QuitarJuego => self.quitar_juego(),
            Orden::Jugar => self.jugar(),
            Orden::Alojar => self.alojar(),
            Orden::ElegirArchivo(ruta) => self.elegir_archivo(&ruta),
            Orden::Empezar { vistos } => self.empezar(&vistos),
            Orden::Detener => self.detener(),

            Orden::Puerta {
                puerto,
                udp,
                abierta,
            } => self.puerta(puerto, udp, abierta),
            Orden::PasarPrograma { programa } => self.pasar_programa(&programa),

            Orden::MirarCapsula(ruta) => self.mirar_capsula(ruta),
            Orden::InstalarCapsula(ruta) => self.instalar_capsula(Some(&ruta)),
            Orden::QuitarCapsula(id) => self.quitar_capsula(&id),
            Orden::MirarPrograma { id, programa } => self.mirar_programa(&id, &programa),
            Orden::UsarCapsula { id, programa } => self.usar_capsula(&id, programa),
            Orden::SoltarCapsula => {
                if self.estado.sala.as_ref().is_some_and(|s| s.soy_anfitrion) {
                    self.soltar_capsula();
                }
                HECHO
            }
            Orden::CompartirCapsula => self.compartir_capsula(),
            Orden::InstalarOferta => self.instalar_capsula(None),
            Orden::RechazarOferta => {
                let sala = self.estado.sala.as_mut();
                if let Some(o) = sala.and_then(|s| s.oferta.as_mut()) {
                    o.apartada = true;
                }
                HECHO
            }
        };
        let _ = responde.send(resultado);
    }

    fn poner_nombre(&mut self, nombre: &str) -> Resultado {
        let nombre = limpiar(nombre, 24);
        if nombre.is_empty() {
            return falla(Codigo::NombreVacio);
        }
        self.estado.yo.nombre = nombre;
        self.rehacer_enlaces();
        self.estado.yo.nacido = true;
        HECHO
    }

    fn rehacer_enlaces(&mut self) {
        let (yo, idioma) = (&self.estado.yo, self.estado.ajustes.idioma);
        self.estado.yo.enlace = enlace::de_amistad(&yo.id, &yo.nombre, &yo.foto, idioma);
        let suyo = self.enlace_de_sala();
        if let Some(enlace) = self.estado.sala.as_mut().and_then(|s| s.enlace.as_mut()) {
            *enlace = suyo;
        }
    }

    fn poner_figura(&mut self, figura: Figura) -> Resultado {
        self.estado.yo.foto = Foto::Figura(figura);
        self.rehacer_enlaces();
        HECHO
    }

    fn poner_foto(&mut self, ruta: PathBuf) -> Resultado {
        let extension = ruta
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") || !ruta.is_file()
        {
            return falla(Codigo::FotoNoSirve);
        }
        // Sin decodificar nada: la «huella» sale de la ruta, que basta para volver a encontrarla.
        let mut huella = [0u8; 32];
        for (i, b) in ruta.to_string_lossy().bytes().enumerate() {
            huella[i % 32] = huella[i % 32].wrapping_mul(31).wrapping_add(b);
        }
        self.fotos.insert(huella, ruta);
        self.estado.yo.foto = Foto::Imagen(huella);
        self.rehacer_enlaces();
        HECHO
    }

    fn ajustar(&mut self, ajustes: Ajustes) -> Resultado {
        if ajustes.puente.as_ref().is_some_and(|p| {
            !p.strip_prefix("https://")
                .is_some_and(|resto| !resto.is_empty())
        }) {
            return falla(Codigo::PuenteNoSirve);
        }
        self.estado.ajustes = ajustes;
        self.rehacer_enlaces();
        for c in capsulas::todas(self.en_ingles()) {
            let mias = self.estado.capsulas.iter_mut().chain(&mut self.capsula);
            for mia in mias.filter(|m| (&m.id, &m.version) == (&c.id, &c.version)) {
                mia.resumen.clone_from(&c.resumen);
                mia.permisos.clone_from(&c.permisos);
            }
        }
        HECHO
    }

    /// Un número, un enlace de amistad o uno de sala, aunque venga con texto alrededor.
    fn abrir_enlace(&mut self, texto: &str) -> Resultado {
        let cifras = match Enlace::leer(texto) {
            Err(EnlaceMalo::NoSirve) => return falla(Codigo::EnlaceNoSirve),
            Err(EnlaceMalo::Numero) => return falla(Codigo::NumeroMalEscrito),
            Ok(Enlace::Amistad(de) | Enlace::Burbuja { de, .. }) if de == self.estado.yo.id => {
                return falla(Codigo::EresTu);
            }
            Ok(Enlace::Amistad(de)) if self.es_amigo(de) => return falla(Codigo::YaSonAmigos),
            Ok(Enlace::Amistad(de)) => {
                return self.enviar_solicitud(de.corta(), PasoEnviada::Entregada);
            }
            // El enlace de una sala deja entrar sin tocar.
            Ok(Enlace::Burbuja { de, .. }) => {
                return match Persona::de(de) {
                    Some(p) if self.tiene_burbuja(de) => {
                        self.entrar_como_invitado(p, true);
                        HECHO
                    }
                    _ => falla(Codigo::SalaCerrada),
                };
            }
            Ok(Enlace::Numero(cifras)) => cifras,
        };
        if cifras == self.estado.yo.numero {
            return falla(Codigo::EresTu);
        }
        if datos::PERSONAS
            .into_iter()
            .any(|p| p.numero() == cifras && self.es_amigo(p.id()))
        {
            return falla(Codigo::YaSonAmigos);
        }
        // Para poder verlo todo: los que empiezan por cuatro ceros «nadie los ha usado» y los de cuatro nueves están
        // estorbados.
        let acaba = match cifras.get(..4) {
            Some("0000") => PasoEnviada::NoEncontrada,
            Some("9999") => PasoEnviada::Estorbada,
            _ => PasoEnviada::Entregada,
        };
        self.enviar_solicitud(cifras, acaba)
    }

    fn enviar_solicitud(&mut self, clave: String, acaba: PasoEnviada) -> Resultado {
        if let Some(i) = self.estado.enviadas.iter().position(|e| e.clave == clave) {
            // Pedida otra vez, pasa a ser la más nueva.
            let suya = self.estado.enviadas.remove(i);
            self.estado.enviadas.push(suya);
            return HECHO;
        }
        self.estado.enviadas.push(Enviada {
            clave: clave.clone(),
            paso: PasoEnviada::Buscando,
        });
        let paso = |paso| Accion::Paso {
            clave: clave.clone(),
            paso,
        };
        if acaba == PasoEnviada::Entregada {
            self.dentro_de(1_200, paso(PasoEnviada::Esperando));
            self.dentro_de(2_600, paso(PasoEnviada::Entregada));
            self.dentro_de(6_000, Accion::Aceptan { clave });
        } else {
            self.dentro_de(1_500, paso(acaba));
        }
        HECHO
    }

    fn es_amigo(&self, id: Id) -> bool {
        self.estado.amigos.iter().any(|a| a.id == id)
    }

    fn tiene_burbuja(&self, id: Id) -> bool {
        self.estado
            .amigos
            .iter()
            .any(|a| a.id == id && matches!(a.presencia, Presencia::Anfitrion { .. }))
    }

    fn contestar_solicitud(&mut self, de: Id, acepta: bool) -> Resultado {
        let antes = self.estado.solicitudes.len();
        self.estado.solicitudes.retain(|s| s.de != de);
        if self.estado.solicitudes.len() == antes {
            return interno("no hay solicitud de esa persona");
        }
        if acepta
            && !self.es_amigo(de)
            && let Some(p) = Persona::de(de)
        {
            self.estado.amigos.push(p.como_amigo(Presencia::Despierto));
            self.suceder(Suceso::AmigoNuevo(de));
        }
        HECHO
    }

    fn quitar_amigo(&mut self, id: Id) -> Resultado {
        if !self.es_amigo(id) {
            return interno("esa persona no es un amigo");
        }
        self.estado.amigos.retain(|a| a.id != id);
        self.estado.invitaciones.retain(|i| i.de != id);
        // Ya no está invitado, y si tocaba la puerta deja de hacerlo.
        if let Some(s) = &mut self.estado.sala {
            s.invitados.retain(|i| *i != id);
            s.tocando.retain(|t| t.de != id);
        }
        (self.agenda).olvidar(|a| matches!(a, Accion::Entra(quien) if *quien == id));
        HECHO
    }

    /// Un amigo con Burbuja abierta, o por qué no se puede contar con él.
    fn amigo_despierto(&self, id: Id) -> Result<Persona, Problema> {
        let amigo = self.estado.amigos.iter().find(|a| a.id == id);
        match (amigo, Persona::de(id)) {
            (Some(a), Some(_)) if a.presencia == Presencia::Dormido => {
                Err(Problema::con(Codigo::AmigoDormido, a.nombre.clone()))
            }
            (Some(_), Some(p)) => Ok(p),
            _ => Err(Problema::con(Codigo::Interno, "esa persona no es un amigo")),
        }
    }

    fn invitar(&mut self, id: Id) -> Resultado {
        let p = self.amigo_despierto(id)?;
        if self.estado.sala.as_ref().is_some_and(|s| !s.soy_anfitrion) {
            return interno("solo quien abrió la burbuja puede invitar");
        }
        // Invitar desde la casa abre la burbuja.
        self.abrir_sala();
        let Some(sala) = &mut self.estado.sala else {
            return HECHO;
        };
        if !sala.gente.iter().any(|m| m.id == id) && !sala.invitados.contains(&id) {
            sala.invitados.push(id);
            self.dentro_de(3_500, Accion::Entra(p.id()));
        }
        HECHO
    }

    fn entrar(&mut self, id: Id) -> Resultado {
        let p = self.amigo_despierto(id)?;
        if self.estado.sala.as_ref().is_some_and(|s| s.anfitrion == id) {
            return HECHO;
        }
        let invitado = self.estado.invitaciones.iter().any(|i| i.de == id);
        if !invitado && !self.tiene_burbuja(id) {
            return falla(Codigo::SalaCerrada);
        }
        self.entrar_como_invitado(p, invitado);
        HECHO
    }

    fn contestar_toque(&mut self, de: Id, pasa: bool) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        let antes = sala.tocando.len();
        sala.tocando.retain(|s| s.de != de);
        if sala.tocando.len() == antes {
            return interno("esa persona no está tocando");
        }
        if pasa {
            self.dentro_de(900, Accion::Entra(de));
        }
        HECHO
    }

    fn renovar_enlace(&mut self) -> Resultado {
        if !self
            .estado
            .sala
            .as_ref()
            .is_some_and(|s| s.soy_anfitrion && s.enlace.is_some())
        {
            return interno("no hay enlace que cambiar");
        }
        self.enlaces += 1;
        let enlace = self.enlace_de_sala();
        if let Some(sala) = &mut self.estado.sala {
            sala.enlace = Some(enlace);
        }
        HECHO
    }

    fn reintentar_tarjeta(&mut self) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if sala.fase == Fase::SinTarjeta {
            sala.fase = Fase::Permiso;
            self.estado.problema = None;
            self.dentro_de(1_200, Accion::Abrir);
        }
        HECHO
    }

    fn listo(&mut self, listo: bool) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        sala.listo = listo;
        let espera_al_anfitrion =
            !sala.soy_anfitrion && sala.juego.is_some() && sala.aloja.is_none();
        self.agenda
            .olvidar(|a| matches!(a, Accion::EmpiezaAnfitrion));
        if listo && espera_al_anfitrion {
            self.dentro_de(2_000, Accion::EmpiezaAnfitrion);
        }
        HECHO
    }

    fn decir(&mut self, texto: &str) -> Resultado {
        if self.estado.sala.is_none() {
            return falla(Codigo::SalaCerrada);
        }
        let texto = limpiar(texto, 200);
        if texto.is_empty() {
            return HECHO;
        }
        self.dichos.retain(|t| self.ahora < *t + SEGUIDO);
        if self.dichos.len() >= DE_CORRIDO {
            return falla(Codigo::EsperaUnPoco);
        }
        self.dichos.push(self.ahora);
        self.suceder(Suceso::Dijo {
            de: self.estado.yo.id,
            texto,
        });
        HECHO
    }

    fn pasar_programa(&mut self, programa: &str) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        let mut hubo = false;
        for p in &mut sala.escudo.puertas {
            if p.programa != programa {
                continue;
            }
            if p.motivo == Motivo::Antes {
                (p.abierta, p.motivo) = (true, Motivo::Mano);
            }
            // Un segundo toque, con el programa ya abierto, no es un error.
            hubo |= p.abierta;
        }
        if hubo {
            HECHO
        } else {
            interno("ese programa no tiene puertas por abrir")
        }
    }

    fn puerta(&mut self, puerto: u16, udp: bool, abierta: bool) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if siempre_cerrado(puerto) {
            return if abierta {
                interno("ese puerto está siempre cerrado")
            } else {
                HECHO
            };
        }
        match sala
            .escudo
            .puertas
            .iter_mut()
            .find(|p| p.puerto == puerto && p.udp == udp)
        {
            Some(p) => (p.abierta, p.motivo) = (abierta, Motivo::Mano),
            None => sala.escudo.puertas.push(Puerta {
                puerto,
                udp,
                programa: String::new(),
                abierta,
                motivo: Motivo::Mano,
                tocada: false,
            }),
        }
        HECHO
    }
}
