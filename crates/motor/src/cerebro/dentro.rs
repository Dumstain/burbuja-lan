//! Lo que se dicen los de la sala por el control del cable, y lo que se hace una vez por segundo.
use super::{
    Cerebro, HECHO, falla, interno,
    sala::{Etapa, SalaViva, SaludoEnCurso},
};
use crate::{
    Oreja,
    avisos::{Aviso, DeSala, Responde},
    mensajes::{
        ANFITRION, CapsulaContada, Como, FichaJuego, MsjSala, otras_limpias, todas_limpias,
    },
    texto::{DICHO, limpiar},
};
use comun::{
    Id,
    api::{Codigo, Resultado, Suceso},
};
use std::{
    net::Ipv4Addr,
    sync::Arc,
    time::{Duration, Instant},
};

/// Con esto empieza el saludo de «Probar la red»; sigue su número.
const SALUDO: &[u8; 8] = b"BURBUJA?";
const GRITOS: u32 = 3;
const PASOS_POR_TRAMOS: u64 = 3;
/// Dichos míos que esperan turno.
const POR_DECIR: usize = 10;

impl SalaViva {
    /// Estoy dentro y, si no la abrí yo, tengo cómo llegarle a quien reparte lo que se dice.
    fn puedo_hablar(&self) -> bool {
        let reparte = self.persona(self.anfitrion);
        self.etapa == Etapa::Dentro
            && (self.soy_anfitrion || reparte.is_some_and(|p| p.enlace.is_some()))
    }
}

impl Cerebro {
    /// Lo primero al abrirse un enlace: contarle todo lo que debe saber. Se repite entero en cada enlace nuevo.
    pub(super) fn al_enlazar(&mut self, id: Id) {
        let Some(s) = &mut self.sala else { return };
        if s.soy_anfitrion {
            self.repartir_lista();
            // Antes que lo demás: con esto sabe si en esta burbuja puede alojar cualquiera.
            let aloja = self.sala.as_ref().and_then(SalaViva::aloja);
            self.decir_en_sala(id, MsjSala::Aloja(aloja));
            let juego = self.juego_para_contar();
            self.decir_en_sala(id, MsjSala::Juego(juego));
            let capsula = self.capsula_para(id);
            self.decir_en_sala(id, MsjSala::Capsula(capsula));
            self.ofrecer_a(id);
            self.contar_tramos();
            self.contar_direcciones(Some(id));
            self.repartir_lo_que_traen(Some(id));
        } else if s.anfitrion == id {
            s.espero_desde = None;
            s.partida.otro_enlace();
            s.compartida.otro_enlace();
            let como = s.como;
            self.decir_en_sala(id, MsjSala::Yo(como));
            self.retar_a_los_que_faltan();
            self.decir_mis_direcciones();
            self.contar_otra_vez_lo_que_traigo();
        }
        self.pedir_foto_en_sala(id);
    }

    pub(super) fn por_el_control(&mut self, enlace: u64, m: MsjSala) {
        let Some(s) = &self.sala else { return };
        let Some((de, lugar)) = s.de_enlace(enlace) else {
            return;
        };
        let del_anfitrion = !s.soy_anfitrion && de == s.anfitrion;
        let soy = s.soy_anfitrion;
        match m {
            MsjSala::Lista(l) if del_anfitrion => {
                if l.version <= s.version && s.etapa == Etapa::Dentro {
                    return;
                }
                let Some(l) = s.comprobar_lista(l) else {
                    return tracing::warn!("{} mandó una lista de gente que no cuadra", de.corta());
                };
                if !l.gente.iter().any(|f| f.id == self.yo) {
                    return self.ya_no_estoy();
                }
                self.aplicar_lista(l);
                if let Some(s) = &mut self.sala {
                    s.etapa = Etapa::Dentro;
                }
            }
            MsjSala::Juego(j) if del_anfitrion => {
                self.proponen_juego(j.and_then(FichaJuego::comprobar))
            }
            MsjSala::Capsula(c) if del_anfitrion => {
                self.cuentan_capsula(c.and_then(CapsulaContada::comprobar))
            }
            MsjSala::AJugar if del_anfitrion => self.dicen_a_jugar(),
            MsjSala::Aloja(a) if del_anfitrion => self.dicen_quien_aloja(a),
            MsjSala::Ofrece(o) if del_anfitrion => {
                if let Some(o) = o.comprobar() {
                    self.me_ofrecen(o);
                }
            }
            MsjSala::Llevate(h, zip) if del_anfitrion => self.llego_la_compartida(h, zip),
            MsjSala::Tramos(v) if del_anfitrion => {
                if let Some(s) = &mut self.sala {
                    s.tramos = v.into_iter().take(16).map(|t| (t.lugar, t)).collect();
                }
            }
            MsjSala::Tambien(v) if del_anfitrion => {
                if let Some(v) = todas_limpias(v) {
                    self.cuentan_direcciones(v);
                }
            }
            MsjSala::Dijo { lugar, texto } if del_anfitrion => {
                let gente = self.sala.iter_mut().flat_map(|s| &mut s.gente);
                let Some(p) = gente.into_iter().find(|p| p.lugar == lugar) else {
                    return;
                };
                if p.oidos.cabe(Instant::now()) {
                    let id = p.id;
                    if let Some(texto) = p.presencia.oir(texto) {
                        self.suena_dicho(id, &texto);
                    }
                }
            }
            MsjSala::Traen(v) if del_anfitrion => self.cuentan_lo_que_traen(v),
            MsjSala::Fuera if del_anfitrion => self.salir(Some(Codigo::TeSacaron)),
            MsjSala::Revento if del_anfitrion => self.salir(Some(Codigo::SalaCerrada)),
            MsjSala::Yo(como) if soy => {
                let Some(p) = self.sala.as_mut().and_then(|s| s.persona_mut(de)) else {
                    return;
                };
                p.quiere = Some(como);
                self.contar_como_estan();
            }
            MsjSala::TambienSoy(v) if soy => {
                let p = self.sala.as_mut().and_then(|s| s.persona_mut(de));
                if let Some((p, v)) = p.zip(otras_limpias(v)) {
                    p.otras = v;
                }
            }
            MsjSala::Digo(texto) if soy => {
                let cabe = |p: &mut super::gente::Persona| p.dichos.cabe(Instant::now());
                let texto = limpiar(&texto, DICHO);
                if !texto.is_empty()
                    && self
                        .sala
                        .as_mut()
                        .and_then(|s| s.persona_mut(de))
                        .is_some_and(cabe)
                {
                    self.suena_dicho(de, &texto);
                    self.a_todos(&MsjSala::Dijo { lugar, texto }, Some(de));
                }
            }
            MsjSala::Adios if soy => self.quitar_de_la_sala(de, true),
            MsjSala::Alojo(dice) if soy => self.dice_de_alojar(de, dice),
            MsjSala::Traigo(t) if soy => self.dice_lo_que_trae(de, t),
            MsjSala::DameCapsula(h) if soy => self.dar_capsula(de, h),
            MsjSala::YaLaTengo(h) if soy => self.dice_que_la_tiene(de, h),
            MsjSala::Oi {
                de: quien,
                para,
                numero,
            } => self.me_oyo(lugar, quien, para, numero),
            MsjSala::Reto {
                de: quien,
                para,
                reto,
            } => self.me_retan(lugar, quien, para, reto),
            MsjSala::SigoAqui {
                de: quien,
                para,
                firma,
            } => self.contesto_el_reto(lugar, quien, para, firma),
            #[cfg(test)]
            MsjSala::Atajo(_) if self.o.sin_atajos => {}
            MsjSala::Atajo(llave) => self.me_anuncian_un_atajo(de, llave),
            MsjSala::PorElFaro(faro) => self.me_dicen_por_donde(de, faro),
            MsjSala::DameImagen(h) => self.dar_mi_foto_en_sala(de, h),
            MsjSala::Imagen(h, datos) => self.llego_imagen(h, datos),
            // De quien no le toca decirlo.
            _ => {}
        }
    }

    pub(super) fn suena_dicho(&mut self, de: Id, texto: &str) {
        let texto = limpiar(texto, DICHO);
        if !texto.is_empty() {
            self.suceder(Suceso::Dijo { de, texto });
        }
    }

    pub(super) fn decir_a_la_sala(&mut self, texto: &str) -> Resultado {
        let Some(s) = &mut self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if s.etapa == Etapa::Tocando {
            return interno("todavía no estás dentro");
        }
        let texto = limpiar(texto, DICHO);
        if texto.is_empty() {
            return HECHO;
        }
        if s.etapa == Etapa::Dentro && !s.puedo_hablar() {
            return falla(Codigo::NoHayCamino);
        }
        if s.por_decir.len() >= POR_DECIR {
            return falla(Codigo::EsperaUnPoco);
        }
        s.por_decir.push_back(texto);
        self.decir_lo_pendiente();
        HECHO
    }

    /// Lo que quepa. El resto sale solo, uno por segundo.
    fn decir_lo_pendiente(&mut self) {
        let yo = self.yo;
        while let Some(s) = self.sala.as_mut().filter(|s| s.puedo_hablar()) {
            if s.por_decir.is_empty() || !s.dichos.cabe(Instant::now()) {
                return;
            }
            let (soy, anfitrion) = (s.soy_anfitrion, s.anfitrion);
            let Some(texto) = s.por_decir.pop_front() else {
                return;
            };
            if soy {
                let dijo = MsjSala::Dijo {
                    lugar: ANFITRION,
                    texto: texto.clone(),
                };
                self.a_todos(&dijo, None);
            } else {
                self.decir_en_sala(anfitrion, MsjSala::Digo(texto.clone()));
            }
            self.suena_dicho(yo, &texto);
        }
    }

    /// Mi parte de la lista: tarjeta, listo y jugando.
    pub(super) fn contar_como_estoy(&mut self) {
        let Some(s) = &mut self.sala else { return };
        let ahora = Como {
            con_tarjeta: s.tarjeta().is_some(),
            jugando: s.juego.as_ref().is_some_and(|j| j.abierto),
            ..s.como
        };
        if ahora == s.como {
            return;
        }
        s.como = ahora;
        self.repetir_como_estoy();
    }
    pub(super) fn listo(&mut self, listo: bool) -> Resultado {
        let Some(s) = &mut self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        s.como.listo = listo;
        self.repetir_como_estoy();
        HECHO
    }
    fn repetir_como_estoy(&mut self) {
        let Some(s) = &self.sala else { return };
        let (soy, anfitrion, como) = (s.soy_anfitrion, s.anfitrion, s.como);
        if soy {
            self.repartir_lista();
        } else {
            self.decir_en_sala(anfitrion, MsjSala::Yo(como));
        }
    }

    // --- Probar la red ---

    pub(super) fn poner_oreja(&self, ip: Ipv4Addr) {
        let Some(s) = &self.sala else { return };
        let (n, equipo) = (s.n, self.o.equipo.clone());
        self.lanzar(async move {
            match equipo.oreja(ip).await {
                Ok(o) => Some(Aviso::Sala(n, DeSala::Oreja(o))),
                Err(e) => {
                    tracing::warn!("no se puede escuchar el saludo de prueba: {:?}", e.kind());
                    None
                }
            }
        });
    }

    pub(super) fn oreja_lista(&mut self, o: Arc<dyn Oreja>) {
        let Some(s) = self.sala.as_mut().filter(|s| s.tarjeta().is_some()) else {
            return;
        };
        s.oreja = Some(o.clone());
        let (n, buzon) = (s.n, self.buzon.clone());
        // Se guarda débil: al soltarla la sala, esta tarea no debe mantener abierto el puerto.
        let debil = Arc::downgrade(&o);
        drop(o);
        tokio::spawn(async move {
            while let Some(o) = debil.upgrade() {
                let oido = tokio::time::timeout(Duration::from_secs(1), o.oir()).await;
                match oido {
                    Ok(Ok((de, datos))) => {
                        if buzon.send(Aviso::Sala(n, DeSala::Oido(de, datos))).is_err() {
                            return;
                        }
                    }
                    Ok(Err(_)) => return,
                    Err(_) => {}
                }
            }
        });
    }

    pub(super) fn probar_red(&mut self, responde: Responde) {
        let numero = super::azar_u64();
        let Some(s) = &mut self.sala else {
            return self.contestar(responde, falla(Codigo::SalaCerrada));
        };
        let (Some(oreja), None) = (s.oreja.clone(), &s.saludo) else {
            let r = if s.saludo.is_some() {
                interno("ya se está probando")
            } else {
                falla(Codigo::TarjetaFallo)
            };
            return self.contestar(responde, r);
        };
        s.saludo = Some(SaludoEnCurso {
            numero,
            oyeron: vec![],
            responde,
        });
        let sala = s.n;
        let plazo = self.o.tiempos.saludo;
        self.lanzar(async move {
            let saludo = [SALUDO.as_slice(), &numero.to_le_bytes()].concat();
            for _ in 0..GRITOS {
                if let Err(e) = oreja.gritar(&saludo).await {
                    tracing::warn!("no se pudo saludar a la burbuja: {:?}", e.kind());
                }
                tokio::time::sleep(plazo / (GRITOS + 1)).await;
            }
            tokio::time::sleep(plazo / (GRITOS + 1)).await;
            Some(Aviso::Sala(sala, DeSala::FinDelSaludo(numero)))
        });
    }

    /// Un saludo que entró por la tarjeta. Se contesta por el control, así se sabe que llegó aunque la vuelta falle.
    pub(super) fn se_oyo(&mut self, de: Ipv4Addr, datos: &[u8]) {
        let Some(numero) = datos
            .strip_prefix(SALUDO)
            .and_then(|n| n.try_into().ok())
            .map(u64::from_le_bytes)
        else {
            return;
        };
        let Some(s) = &mut self.sala else { return };
        let lugar = de.octets()[3];
        let Some(quien) = s
            .presentes()
            .find(|p| p.lugar == lugar)
            .map(|p| p.id)
            .filter(|_| s.ip(lugar) == Some(de))
        else {
            return;
        };
        if !s.oidos.cabe(Instant::now()) {
            return;
        }
        let (oi, anfitrion) = (
            MsjSala::Oi {
                de: s.lugar,
                para: lugar,
                numero,
            },
            s.anfitrion,
        );
        if !self.decir_en_sala(quien, oi.clone()) {
            self.decir_en_sala(anfitrion, oi);
        }
    }

    /// `por`: el lugar de quien lo dice; solo el anfitrión habla por otros.
    fn me_oyo(&mut self, por: u8, quien: u8, para: u8, numero: u64) {
        let Some(s) = &mut self.sala else { return };
        if quien != por && (s.soy_anfitrion || por != ANFITRION) {
            return;
        }
        if para != s.lugar {
            if let Some(id) = s.por_lugar(para).map(|p| p.id).filter(|_| s.soy_anfitrion) {
                self.decir_en_sala(
                    id,
                    MsjSala::Oi {
                        de: quien,
                        para,
                        numero,
                    },
                );
            }
            return;
        }
        let Some(id) = s.presentes().find(|p| p.lugar == quien).map(|p| p.id) else {
            return;
        };
        let esperados = s.presentes().filter(|p| p.como.con_tarjeta).count();
        let Some(saludo) = s.saludo.as_mut().filter(|x| x.numero == numero) else {
            return;
        };
        if !saludo.oyeron.contains(&id) {
            saludo.oyeron.push(id);
        }
        if saludo.oyeron.len() >= esperados {
            self.fin_del_saludo(numero);
        }
    }

    pub(super) fn fin_del_saludo(&mut self, numero: u64) {
        if let Some(x) = self
            .sala
            .as_mut()
            .and_then(|s| s.saludo.take_if(|x| x.numero == numero))
        {
            self.contestar(x.responde, Ok(comun::api::Respuesta::Oyeron(x.oyeron)));
        }
    }

    // --- Cada segundo ---

    pub(super) fn pulso_de_sala(&mut self) {
        if self.sala.is_none() {
            return;
        }
        self.pulso_de_anfitrion();
        self.pulso_de_invitado();
        self.pulso_de_partida();
        self.pulso_de_la_compartida();
        self.pulso_del_emulador();
        let Some(s) = &mut self.sala else { return };
        let paso = s.ultimo_pulso.elapsed();
        s.ultimo_pulso = Instant::now();
        s.pulsos += 1;
        let (soy, toca) = (s.soy_anfitrion, s.pulsos.is_multiple_of(PASOS_POR_TRAMOS));
        // Si alguien calló, quien le mandaba sus paquetes por mí tiene que saberlo ya.
        if self.medir(paso) | toca && soy {
            self.contar_tramos();
        }
        self.pulso_de_direcciones();
        self.retar_a_los_que_faltan();
        self.decir_lo_pendiente();
        self.trabajar_escudo();
        self.vigilar_juego();
        // Un disco puede volver en cualquier momento.
        if self.el_que_falta().is_some() {
            self.revisar_juegos();
        }
    }
}
