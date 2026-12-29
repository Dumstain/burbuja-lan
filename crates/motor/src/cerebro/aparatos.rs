//! Lo que la sala pone en esta PC: la tarjeta de red, el cable y el escudo.
use super::{Cerebro, HECHO, azar_u64, capsulas::CapsulaPuesta, falla, interno};
use crate::{
    avisos::{Aviso, DeSala, Responde},
    redes, reparto,
    sistema::PUERTO_SALUDO,
};
use adaptador::{Config, Fallo, Tarjeta};
use comun::api::{Codigo, Problema, Resultado};
use escudo::Marca;
use juegos::Juego;
use red::{Cable, Distancias, Error, OpcionesCable, Senas, mejor_para_los_dos};
#[cfg(test)]
use std::sync::atomic::Ordering::Relaxed;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    sync::oneshot::{self, error::TryRecvError},
    time::timeout,
};

const MTU: u16 = 1400;
/// Redes distintas que se prueban si resulta que ya estaba ocupada.
const INTENTOS_DE_RED: usize = 3;
/// Lo que puede tardar en irse la tarjeta de una sala que se cerró.
const QUITARSE: Duration = Duration::from_secs(10);

/// Cómo va la tarjeta de red.
pub(super) enum Puesta {
    Falta,
    /// `preguntando`: la ventana de permiso del sistema está a la vista.
    Abriendo {
        preguntando: bool,
    },
    Lista(Arc<dyn Tarjeta>),
    /// Dijo que no, falló o se murió.
    No,
}

impl Cerebro {
    // --- Red y tarjeta ---

    pub(super) fn mirar_redes(&self) {
        let (Some(s), equipo) = (&self.sala, self.o.equipo.clone()) else {
            return;
        };
        let n = s.n;
        self.lanzar_pesado(move || Some(Aviso::Sala(n, DeSala::Redes(equipo.redes()))));
    }

    pub(super) fn elegir_red(&mut self, ocupadas: &[redes::Red]) {
        let Some(s) = &mut self.sala else { return };
        if s.soy_anfitrion {
            s.red = Some(redes::elegir(ocupadas, &s.descartadas, azar_u64()));
        } else if s.red.is_some_and(|x| redes::choca(ocupadas, x)) {
            return self.salir(Some(Codigo::RedChoca));
        }
        self.pedir_tarjeta();
    }

    /// Al terminar de revisar la red que me dieron se pide la tarjeta.
    pub(super) fn comprobar_red(&self) {
        self.mirar_redes();
    }

    pub(super) fn pedir_tarjeta(&mut self) {
        let intento = self.otro();
        let Some(s) = &mut self.sala else { return };
        let Some(ip) = s.mi_ip() else { return };
        s.intento = intento;
        s.puesta = Puesta::Abriendo { preguntando: false };
        let grupos = s
            .capsula
            .as_ref()
            .map(CapsulaPuesta::grupos)
            .unwrap_or_default();
        let (n, escudo, turno, cola) = (
            s.n,
            s.escudo.clone(),
            s.turno_tarjeta.take(),
            self.turno_tarjeta.clone(),
        );
        let (equipo, buzon) = (self.o.equipo.clone(), self.buzon.clone());
        let (avisos, mut oye) = tokio::sync::mpsc::unbounded_channel();
        let sala = s.vida.testigo();
        self.lanzar(async move {
            let abrir = async move {
                let turno = match turno {
                    Some(t) => t,
                    None => cola.lock_owned().await,
                };
                // Esperando turno la sala pudo terminar: no se pregunta por una que ya no existe.
                if !sala.vive() {
                    return None;
                }
                let escudo = match escudo {
                    Some(e) => e,
                    None => {
                        let equipo = equipo.clone();
                        Arc::new(
                            tokio::task::spawn_blocking(move || equipo.escudo(ip))
                                .await
                                .ok()?,
                        )
                    }
                };
                let config = Config {
                    ip,
                    mtu: MTU,
                    grupos,
                };
                let mut r = equipo.abrir_tarjeta(config.clone(), avisos.clone()).await;
                for _ in 0..4 {
                    // La de la sala anterior puede estar terminando de limpiarse.
                    if !matches!(r, Err(Fallo::YaHayOtra)) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if !sala.vive() {
                        return None;
                    }
                    r = equipo.abrir_tarjeta(config.clone(), avisos.clone()).await;
                }
                Some(DeSala::Tarjeta {
                    intento,
                    escudo,
                    turno,
                    r,
                })
            };
            tokio::pin!(abrir);
            // En el orden en que pasó: lo que avisó al abrirse, el resultado, y lo que avise después.
            let mandar = |a| drop(buzon.send(Aviso::Sala(n, a)));
            let abierta = loop {
                tokio::select! {
                    biased;
                    Some(a) = oye.recv() => mandar(DeSala::AvisoTarjeta(intento, a)),
                    t = &mut abrir => break t?,
                }
            };
            mandar(abierta);
            while let Some(a) = oye.recv().await {
                mandar(DeSala::AvisoTarjeta(intento, a));
            }
            None
        });
    }

    pub(super) fn aviso_de_tarjeta(&mut self, intento: u64, a: adaptador::Aviso) {
        let Some(s) = self.sala.as_mut().filter(|s| s.intento == intento) else {
            return;
        };
        match a {
            adaptador::Aviso::Murio(f) => self.sin_tarjeta(f),
            // Se adelantó el resultado: lo que pasó al abrirla ya no importa.
            _ if !matches!(s.puesta, Puesta::Abriendo { .. }) => {}
            adaptador::Aviso::PidiendoPermiso => s.puesta = Puesta::Abriendo { preguntando: true },
            adaptador::Aviso::Preparando => s.puesta = Puesta::Abriendo { preguntando: false },
        }
    }

    pub(super) fn tarjeta_lista(&mut self, r: Result<Arc<dyn Tarjeta>, Fallo>) {
        let Some(s) = &mut self.sala else { return };
        match r {
            Ok(t) => {
                let ip = t.ip();
                tokio::spawn(reparto::bombear(t.clone(), s.reparto.clone()));
                s.puesta = Puesta::Lista(t);
                // Al poner la suya, el ayudante quita lo que hubiera de antes.
                self.restos = Some(false);
                self.resuelto(&[Codigo::PermisoNegado, Codigo::TarjetaFallo]);
                self.poner_grupos();
                self.poner_otras();
                self.poner_oreja(ip);
                self.revisar_servidor();
            }
            Err(Fallo::RedOcupada) => {
                let otra = s.soy_anfitrion
                    && s.gente.is_empty()
                    && s.lugares.is_empty()
                    && s.senas.is_none();
                if otra && s.descartadas.len() < INTENTOS_DE_RED {
                    s.descartadas.extend(s.red);
                    // El filtro es de una dirección: con otra red hace falta otro.
                    (s.escudo, s.sabe_mis_juegos) = (None, false);
                    return self.mirar_redes();
                }
                if !s.soy_anfitrion {
                    return self.salir(Some(Codigo::RedChoca));
                }
                s.puesta = Puesta::No;
                self.poner_problema(Problema::nuevo(Codigo::RedChoca));
            }
            Err(f) => self.sin_tarjeta(f),
        }
        self.contar_como_estoy();
        self.rehacer_rutas();
        self.trabajar_escudo();
        self.abrir_cable();
    }

    /// Se queda en la sala, pero los juegos no se ven.
    fn sin_tarjeta(&mut self, f: Fallo) {
        let Some(s) = &mut self.sala else { return };
        s.puesta = Puesta::No;
        s.oreja = None;
        tracing::warn!("sin tarjeta de red: {f}");
        self.poner_problema(match f {
            Fallo::PermisoNegado => Problema::nuevo(Codigo::PermisoNegado),
            f => Problema::con(Codigo::TarjetaFallo, f.to_string()),
        });
        self.contar_como_estoy();
        self.rehacer_rutas();
    }

    pub(super) fn reintentar_tarjeta(&mut self) -> Resultado {
        let Some(s) = &self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if matches!(s.puesta, Puesta::No) && s.red.is_some() {
            self.problema = None;
            self.pedir_tarjeta();
        }
        HECHO
    }

    pub(super) fn poner_grupos(&self) {
        let Some(s) = &self.sala else { return };
        if let Some(t) = s.tarjeta()
            && let Err(e) = t.poner_grupos(
                s.capsula
                    .as_ref()
                    .map(CapsulaPuesta::grupos)
                    .unwrap_or_default(),
            )
        {
            tracing::warn!("la tarjeta no aceptó los grupos de la cápsula: {e}");
        }
    }

    // --- Restos ---

    /// Si un corte dejó algo puesto. Leer el firewall tarda.
    pub(super) fn mirar_restos(&mut self) {
        self.restos = None;
        let equipo = self.o.equipo.clone();
        self.lanzar_pesado(move || Some(Aviso::Restos(equipo.hay_restos())));
    }

    pub(super) fn quitar_restos(&mut self, responde: Responde) {
        let r = if self.sala.is_some() {
            interno("primero hay que salir de la burbuja")
        } else if self.quitando_restos {
            interno("ya se están quitando")
        } else if self.restos == Some(false) {
            HECHO
        } else {
            self.quitando_restos = true;
            let (equipo, turno) = (self.o.equipo.clone(), self.turno_tarjeta.clone());
            // El turno se toma aquí, no en el trabajo: una sala que se abra enseguida lo ganaría y no lo suelta hasta cerrarse.
            let mio = turno.clone().try_lock_owned().ok();
            self.lanzar(async move {
                let _turno = match mio {
                    Some(t) => t,
                    // La tarjeta de la última sala se está quitando.
                    None => match timeout(QUITARSE, turno.lock_owned()).await {
                        Ok(t) => t,
                        Err(_) => {
                            let r = Err(Fallo::Sistema("la tarjeta sigue puesta".into()));
                            return Some(Aviso::RestosQuitados(r, responde));
                        }
                    },
                };
                let r = equipo.quitar_restos().await;
                Some(Aviso::RestosQuitados(r, responde))
            });
            return;
        };
        self.contestar(responde, r);
    }

    pub(super) fn restos_quitados(&mut self, r: Result<(), Fallo>) -> Resultado {
        self.quitando_restos = false;
        match r {
            Ok(()) => {
                self.restos = Some(false);
                HECHO
            }
            Err(Fallo::PermisoNegado) => falla(Codigo::RestosSeQuedan),
            Err(f) => interno(&f.to_string()),
        }
    }

    // --- Cable ---

    /// A cuánto le queda cada puente a esta PC.
    pub(super) fn medir_puentes(&self) -> impl Future<Output = Distancias> + use<> {
        let puentes = self.puentes();
        #[cfg(test)]
        let de_prueba = self.o.clone();
        async move {
            #[cfg(test)]
            if let Some(v) = &de_prueba.distancias {
                de_prueba.medidas.fetch_add(1, Relaxed);
                return v.clone();
            }
            puentes.medir().await
        }
    }

    /// Uno por sala: otro dejaría a media gente con las señas del anterior. Quien lo abre es quien lo cierra, para que la
    /// tarjeta pueda esperar a que ya no exista.
    pub(super) fn abrir_cable(&mut self) {
        let medir = self.medir_puentes();
        let Some(s) = &mut self.sala else { return };
        if s.fin_del_cable.is_some() {
            return;
        }
        let (fin, mut se_acaba) = oneshot::channel();
        s.fin_del_cable = Some(fin);
        s.ocultando_ip = Some(self.ajustes.ocultar_ip);
        // Por el puente donde espera quien entra va todo si alguno de los dos va oculto, y si no, lo que no logre ir directo. Con el cable abierto ya no se
        // cambia: se escoge antes. Si con el escogido no abre, la próxima vez ya no hay lista y es como siempre.
        let suyas = std::mem::take(&mut s.distancias);
        let quien_abrio = s.persona(s.anfitrion);
        let por_puente = self.ajustes.ocultar_ip || quien_abrio.is_some_and(|p| p.senas.sin_ip());
        // Con uno solo no se sabe si el módem cambia de puerto según a quién se llame, y entonces no se ofrece el que se abrió a mano.
        let puerto_fijo = self.ajustes.puerto.is_some_and(|p| p != 0);
        let escoge = !suyas.is_empty() && (por_puente || !puerto_fijo);
        let (mia, medida) = (s.soy_anfitrion, s.medida.take().filter(|_| escoge));
        let (n, buzon, cables) = (s.n, self.buzon.clone(), self.cables.clone());
        let mut o = OpcionesCable {
            puentes: self.puentes(),
            ocultar_ip: self.ajustes.ocultar_ip,
            puerto: self.ajustes.puerto,
            solo_en: None,
        };
        let pases = self.o.pases.clone();
        #[cfg(test)]
        let o_de_prueba = self.o.clone();
        tokio::spawn(async move {
            let _abierto = cables.read_owned().await;
            #[cfg(test)]
            tokio::time::sleep(o_de_prueba.cable_tarda).await;
            // La sala pudo terminar mientras tanto, y con ella el permiso del firewall.
            if se_acaba.try_recv() == Err(TryRecvError::Closed) {
                return;
            }
            if let Some(m) = medida {
                o.solo_en = mejor_para_los_dos(&m.await.unwrap_or_default(), &suyas);
            }
            let mandar = |r| drop(buzon.send(Aviso::Sala(n, DeSala::Cable(r))));
            let cable = match Cable::abrir(o).await {
                Ok(mut c) => {
                    pases.into_iter().for_each(|p| c.usar_faro(p));
                    Arc::new(c)
                }
                Err(e) => return mandar(Err(e)),
            };
            #[cfg(test)]
            cable.atender_tarde(o_de_prueba.cable_atiende_tarde);
            let sirve = async {
                // En cuanto haya cable pasan los que esperaban, y también tienen que saberlo.
                let mide = async { if mia { medir.await } else { vec![] } };
                match tokio::join!(cable.senas(), mide) {
                    (Ok(senas), distancias) => {
                        mandar(Ok((cable.clone(), senas, distancias)));
                        std::future::pending().await
                    }
                    (Err(e), _) => mandar(Err(e)),
                }
            };
            tokio::select! {
                _ = &mut se_acaba => {}
                () = sirve => {}
            }
            #[cfg(test)]
            tokio::time::sleep(o_de_prueba.cable_se_atora).await;
            cable.cerrar().await;
            #[cfg(test)]
            o_de_prueba.cable_cerrado.store(true, Relaxed);
        });
    }

    pub(super) fn cable_listo(&mut self, r: Result<(Arc<Cable>, Senas, Distancias), Error>) {
        let Some(s) = &mut self.sala else { return };
        let (cable, senas, distancias) = match r {
            Ok(x) => x,
            Err(e) => {
                s.fin_del_cable = None;
                tracing::warn!("el cable no abrió: {e}");
                self.poner_problema(Problema::nuevo(Codigo::SinInternet));
                return self.luego_en_sala(Duration::from_secs(5), DeSala::AbrirCable);
            }
        };
        if cable.puerto_ocupado() {
            tracing::warn!("otro programa usa el puerto fijo: se eligió otro");
        }
        let (n, buzon, c) = (s.n, self.buzon.clone(), cable.clone());
        tokio::spawn(async move {
            while let Some(e) = c.contestar().await {
                if buzon
                    .send(Aviso::Sala(n, DeSala::Contesto(Arc::new(e))))
                    .is_err()
                {
                    return;
                }
            }
        });
        s.cable = Some(cable);
        s.senas = Some(senas.clone());
        s.distancias = distancias;
        self.resuelto(&[Codigo::SinInternet]);
        self.rehacer_rutas();
        self.empezar_enlaces();
        if self.sala.as_ref().is_some_and(|s| s.soy_anfitrion) {
            self.pasar_a_los_que_esperan();
        } else {
            self.dar_senas(senas);
        }
    }

    // --- Escudo ---

    /// Lo que es de la sala en esta PC. Nunca sale de algo que haya dicho otra persona.
    fn marcas(&self) -> Vec<Marca> {
        let mut v = vec![Marca::Propio(PUERTO_SALUDO)];
        if let Some(s) = &self.sala {
            v.extend(
                s.capsula
                    .iter()
                    .flat_map(|c| c.marcas(self.capsula_de_mi_juego().as_deref())),
            );
            v.extend(self.marcas_del_juego());
        }
        v
    }

    /// Vuelve a mirar quién escucha y aplica lo pendiente. Lee tablas del sistema: siempre aparte, y uno a la vez.
    pub(super) fn trabajar_escudo(&mut self) {
        let marcas = self.marcas();
        let Some(s) = &mut self.sala else { return };
        let Some(escudo) = s.escudo.clone() else {
            return;
        };
        if s.escudo_ocupado {
            s.escudo_pendiente = true;
            return;
        }
        (s.escudo_ocupado, s.escudo_pendiente) = (true, false);
        let (n, a_mano, pasan) = (
            s.n,
            std::mem::take(&mut s.a_mano),
            std::mem::take(&mut s.pasan),
        );
        let mis_juegos = (!std::mem::replace(&mut s.sabe_mis_juegos, true)).then(|| {
            let v = self.juegos.juegos.iter().map(|g| g.juego.clone());
            v.collect::<Vec<Juego>>()
        });
        self.lanzar_pesado(move || {
            if let Some(v) = mis_juegos {
                // Sigue los enlaces del disco: por eso va aquí y solo cuando la lista cambia.
                escudo.mis_juegos(
                    v.iter().flat_map(Juego::rutas_propias).collect(),
                    v.iter().filter_map(Juego::carpeta_supuesta).collect(),
                );
            }
            for programa in pasan {
                escudo.dejar_pasar(&programa);
            }
            for (puerto, udp, abierta) in a_mano {
                escudo.a_mano(puerto, udp, abierta);
            }
            escudo.marcar(marcas);
            escudo.refrescar(Instant::now());
            Some(Aviso::Sala(n, DeSala::EscudoListo(escudo.vista())))
        });
    }

    pub(super) fn escudo_listo(&mut self, v: comun::api::Escudo) {
        let Some(s) = &mut self.sala else { return };
        s.vista_escudo = v;
        s.escudo_ocupado = false;
        if s.escudo_pendiente {
            self.trabajar_escudo();
        }
        self.mirar_si_contesta();
    }

    /// Mi lista de juegos es otra.
    pub(super) fn cambiaron_mis_juegos(&mut self) {
        if let Some(s) = &mut self.sala {
            s.sabe_mis_juegos = false;
            self.trabajar_escudo();
        }
    }

    /// Que ya no haya nada que abrir no es un error: pasa al tocar dos veces.
    pub(super) fn pasar_programa(&mut self, programa: String) -> Resultado {
        let Some(s) = &mut self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        s.dejar_pasar(programa);
        self.trabajar_escudo();
        HECHO
    }

    pub(super) fn puerta_a_mano(&mut self, puerto: u16, udp: bool, abierta: bool) -> Resultado {
        let Some(s) = &mut self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if puerto == 0 || escudo::siempre_cerrado(puerto) {
            return if abierta {
                interno("ese puerto está siempre cerrado")
            } else {
                HECHO
            };
        }
        s.puerta(puerto, udp, abierta);
        self.trabajar_escudo();
        HECHO
    }
}
