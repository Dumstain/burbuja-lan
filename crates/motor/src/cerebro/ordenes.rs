//! Lo que pide la persona. Las que tardan se quedan con `responde` y contestan cuando terminan.
use super::{Cerebro, HECHO, falla};
use crate::{
    avisos::{Aviso, Responde},
    imagenes::Huella,
    mensajes::{MsjPuerta, PROTOCOLO},
    texto::{NOMBRE, limpiar},
};
use comun::{
    Id,
    api::{Ajustes, Codigo, Foto, Orden, Problema, Respuesta, Resultado},
    enlace::{Enlace, EnlaceMalo},
};
use red::Puentes;

impl Cerebro {
    pub(super) fn obedecer(&mut self, orden: Orden, responde: Responde) {
        let r = match orden {
            // Contestan después.
            Orden::PonerFoto(ruta) => {
                let album = self.album.clone();
                return self
                    .lanzar_pesado(move || Some(Aviso::MiFoto(album.poner_mia(&ruta), responde)));
            }
            Orden::BuscarJuegos => return self.buscar_juegos(Some(responde)),
            Orden::AgregarJuego {
                programa,
                nombre,
                linea,
            } => return self.agregar_juego(programa, nombre, linea, responde),
            Orden::MoverJuego {
                id,
                programa,
                linea,
            } => return self.mover_juego(&id, programa, linea, responde),
            Orden::Jugar => return self.jugar(responde),
            Orden::Alojar => return self.alojar(responde),
            Orden::ElegirArchivo(ruta) => return self.elegir_archivo(ruta, responde),
            Orden::ProbarRed => return self.probar_red(responde),
            Orden::LimpiarRestos => return self.quitar_restos(responde),
            Orden::MirarCapsula(ruta) => return self.mirar_capsula(ruta, responde),
            Orden::InstalarCapsula(ruta) => return self.instalar_capsula(&ruta, responde),
            Orden::QuitarCapsula(id) => {
                return self
                    .cambiar_tienda(responde, move |t| t.quitar(&id).map(|()| Respuesta::Hecho));
            }
            Orden::MirarPrograma { id, programa } => {
                return self.mirar_programa(&id, programa, responde);
            }
            Orden::CompartirCapsula => return self.compartir_capsula(responde),
            Orden::MirarOferta => return self.mirar_oferta(responde),
            Orden::InstalarOferta => return self.instalar_oferta(responde),

            Orden::PonerNombre(n) => self.poner_nombre(&n),
            Orden::PonerFigura(f) => self.poner_foto(Foto::Figura(f)),
            Orden::Ajustar(a) => self.ajustar(a),
            Orden::OlvidarProblema => {
                (self.problema, self.sin_guardar) = (None, false);
                HECHO
            }
            Orden::AbrirEnlace(texto) => self.abrir_enlace(&texto),
            Orden::ContestarSolicitud { de, acepta } => self.contestar_solicitud(de, acepta),
            Orden::CancelarEnviada(clave) => self.cancelar_enviada(&clave),
            Orden::QuitarAmigo(id) => self.quitar_amigo(id),
            Orden::AbrirSala => self.abrir_sala(),
            Orden::Invitar(id) => self.invitar(id),
            Orden::Entrar(id) => self.entrar(id),
            Orden::RechazarInvitacion(id) => self.rechazar_invitacion(id),
            Orden::ContestarToque { de, pasa } => self.contestar_toque(de, pasa),
            Orden::RenovarEnlace => self.renovar_enlace(),
            Orden::Sacar(id) => self.sacar(id),
            Orden::Salir => {
                self.salir(None);
                HECHO
            }
            Orden::ReintentarTarjeta => self.reintentar_tarjeta(),
            Orden::Listo(l) => self.listo(l),
            Orden::Decir(texto) => self.decir_a_la_sala(&texto),
            Orden::RevisarJuegos => {
                self.revisar_juegos();
                HECHO
            }
            Orden::OlvidarJuego(id) => self.olvidar_juego(&id),
            Orden::ElegirJuego(id) => self.elegir_juego(&id),
            Orden::QuitarJuego => self.quitar_juego(),
            Orden::Puerta {
                puerto,
                udp,
                abierta,
            } => self.puerta_a_mano(puerto, udp, abierta),
            Orden::PasarPrograma { programa } => self.pasar_programa(programa),
            Orden::UsarCapsula { id, programa } => self.usar_capsula(&id, programa),
            Orden::SoltarCapsula => {
                if self.sala.as_ref().is_some_and(|s| s.soy_anfitrion) {
                    self.soltar_capsula();
                }
                HECHO
            }
            Orden::Empezar { vistos } => self.empezar(vistos),
            Orden::Detener => self.detener(),
            Orden::RechazarOferta => self.rechazar_oferta(),
        };
        self.contestar(responde, r);
    }

    fn poner_nombre(&mut self, nombre: &str) -> Resultado {
        let nombre = limpiar(nombre, NOMBRE);
        if nombre.is_empty() {
            return falla(Codigo::NombreVacio);
        }
        (self.perfil.nombre, self.perfil.nacido) = (nombre, true);
        self.cambie();
        HECHO
    }

    fn poner_foto(&mut self, f: Foto) -> Resultado {
        self.perfil.foto = f;
        self.cambie();
        self.limpiar_album();
        HECHO
    }
    pub(super) fn mi_foto_lista(&mut self, h: Option<Huella>) -> Resultado {
        match h {
            Some(h) => self.poner_foto(Foto::Imagen(h)),
            None => falla(Codigo::FotoNoSirve),
        }
    }

    /// Mi nombre o mi foto son otros: que lo sepan todos.
    fn cambie(&mut self) {
        self.perfil.edicion += 1;
        self.guardar_perfil();
        let hola = MsjPuerta::Hola {
            protocolo: PROTOCOLO,
            tarjeta: self.mi_tarjeta(),
        };
        for id in self.contactos.keys().copied().collect::<Vec<Id>>() {
            self.decir(id, hola.clone());
        }
        let nombre = self.perfil.nombre.clone();
        if let Some(s) = self.sala.as_mut().filter(|s| s.soy_anfitrion) {
            s.nombre_anfitrion = nombre;
            self.repartir_lista();
            self.contar_capsula();
        }
    }

    fn ajustar(&mut self, nuevos: Ajustes) -> Resultado {
        if Puentes::de_ajuste(nuevos.puente.as_deref()).is_err() {
            return falla(Codigo::PuenteNoSirve);
        }
        let otro_puente = nuevos.puente != self.ajustes.puente;
        let nacio = self.sala.as_ref().and_then(|s| s.ocultando_ip);
        if nacio.is_some_and(|o| o != nuevos.ocultar_ip) {
            // El cable abierto ya le dijo a la sala por dónde llegar.
            tracing::info!(
                "la conexión cambió entre rápida y oculta: vale desde la siguiente burbuja"
            );
        }
        self.ajustes = nuevos;
        self.escritor.guardar("ajustes", &self.ajustes);
        if otro_puente {
            self.cambiar_de_puerta();
        }
        HECHO
    }

    fn abrir_enlace(&mut self, texto: &str) -> Resultado {
        match Enlace::leer(texto) {
            Ok(Enlace::Amistad(id)) => self.agregar_por_llave(id),
            Ok(Enlace::Numero(cifras)) => self.agregar_por_numero(cifras),
            Ok(Enlace::Burbuja { de, pase }) => self.entrar_con_pase(de, pase),
            Err(EnlaceMalo::Numero) => Err(Problema::nuevo(Codigo::NumeroMalEscrito)),
            Err(EnlaceMalo::NoSirve) => falla(Codigo::EnlaceNoSirve),
        }
    }

    /// Cuesta décimas de segundo y sale siempre igual: se calcula una vez.
    pub(super) fn averiguar_mi_numero(&mut self) {
        let yo = self.yo;
        if self.o.anunciar_numero && self.perfil.numero.as_ref().is_none_or(|n| n.0 != yo) {
            self.lanzar(
                async move { Some(Aviso::MiNumero(red::Numero::de(&yo).await.to_string())) },
            );
        }
    }
}
