//! Entrar a la burbuja de otra persona, y volver si se corta.
use super::{Cerebro, HECHO, falla, sala::Etapa};
use crate::{
    avisos::{Aviso, DeSala},
    firma::Firma,
    mensajes::{Ficha, MsjPuerta, Negativa, Pasa},
};
use comun::{
    Id,
    api::{Codigo, Conexion, Presencia, Resultado},
    enlace::Pase,
};
use red::{Distancias, Puentes, Senas};
use std::time::{Duration, Instant};

/// Entre un «¿sigues ahí?» y otro.
const ENTRE_TOQUES: Duration = Duration::from_secs(4);
/// Llamadas al anfitrión sin contestar antes de rendirse.
const LLAMADAS: u32 = 2;

impl Cerebro {
    pub(super) fn entrar(&mut self, id: Id) -> Resultado {
        if !self.es_amigo(id) {
            return super::interno("esa persona no es un amigo");
        }
        if self.sala.as_ref().is_some_and(|s| s.anfitrion == id) {
            return HECHO;
        }
        let invitado = self.invitaciones.iter().any(|i| i.de == id);
        match self
            .contactos
            .get(&id)
            .map(|c| (&c.presencia, c.conversa.is_some()))
        {
            None | Some((Presencia::Dormido, _)) => {
                self.llamar_ya(id);
                return Err(super::sobre_alguien(
                    Codigo::AmigoDormido,
                    self.nombre_de(id),
                ));
            }
            Some((Presencia::Anfitrion { .. }, _)) => {}
            Some(_) if invitado => {}
            Some(_) => return falla(Codigo::SalaCerrada),
        }
        self.empezar_a_entrar(
            id,
            None,
            if invitado {
                Etapa::Entrando
            } else {
                Etapa::Tocando
            },
        )
    }

    pub(super) fn entrar_con_pase(&mut self, id: Id, pase: Pase) -> Resultado {
        if id == self.yo {
            return falla(Codigo::EresTu);
        }
        if self
            .sala
            .as_ref()
            .is_some_and(|s| s.anfitrion == id && s.etapa == Etapa::Dentro)
        {
            return HECHO;
        }
        self.empezar_a_entrar(id, Some(pase), Etapa::Entrando)
    }

    fn empezar_a_entrar(&mut self, id: Id, pase: Option<Pase>, etapa: Etapa) -> Resultado {
        self.salir(None);
        self.quitar_invitacion(id);
        self.estrenar_sala(id, self.nombre_de(id), false, etapa);
        let medida = tokio::spawn(self.medir_puentes());
        if let Some(s) = &mut self.sala {
            s.medida = Some(medida);
            s.mi_pase = pase;
            s.espero_desde = Some(Instant::now());
        }
        // Su lista de gente no cabe en el mensaje de un desconocido.
        self.poner_conocidos();
        if self
            .contactos
            .get(&id)
            .is_some_and(|c| c.conversa.is_some())
        {
            self.pedir_entrar();
        } else {
            self.llamar_ya(id);
        }
        HECHO
    }

    /// Todavía necesito hablar por la puerta con quien abrió la burbuja.
    pub(super) fn busco_al_anfitrion(&self, id: Id) -> bool {
        self.sala.as_ref().is_some_and(|s| {
            !s.soy_anfitrion
                && s.anfitrion == id
                && (s.etapa != Etapa::Dentro || !s.veo_al_anfitrion())
        })
    }

    /// Dice qué quiero, según por dónde vaya: tocar por primera vez, o volver a donde estaba.
    pub(super) fn pedir_entrar(&mut self) {
        let Some(s) = self.sala.as_mut().filter(|s| !s.soy_anfitrion) else {
            return;
        };
        (s.ultimo_toque, s.intentos) = (Instant::now(), 0);
        let vuelvo = s.red.map(|_| s.clave);
        let (anfitrion, pase) = (s.anfitrion, s.mi_pase);
        self.decir(anfitrion, MsjPuerta::QuieroEntrar { pase, vuelvo });
    }

    pub(super) fn buscar_al_anfitrion(&mut self) {
        let Some(id) = self
            .sala
            .as_ref()
            .map(|s| s.anfitrion)
            .filter(|id| self.busco_al_anfitrion(*id))
        else {
            return;
        };
        if self
            .contactos
            .get(&id)
            .is_some_and(|c| c.conversa.is_some())
        {
            self.pedir_entrar();
        } else {
            self.llamar_ya(id);
        }
    }

    /// `sin_anunciar`: nadie sabe todavía dónde está. Quien comparte su enlace en cuanto abre tarda unos segundos en aparecer en
    /// el directorio, así que por eso solo no se rinde nadie enseguida.
    pub(super) fn anfitrion_no_contesta(&mut self, id: Id, sin_anunciar: bool) {
        let paciencia = self.o.tiempos.respuesta / 2;
        let Some(s) = self
            .sala
            .as_mut()
            .filter(|s| s.anfitrion == id && !s.soy_anfitrion && s.red.is_none())
        else {
            return;
        };
        s.intentos += 1;
        let recien = |desde: Instant| desde.elapsed() < paciencia;
        let puede_aparecer = sin_anunciar && s.espero_desde.is_some_and(recien);
        if s.intentos >= LLAMADAS && !puede_aparecer {
            self.no_se_pudo_entrar();
        }
    }

    fn no_se_pudo_entrar(&mut self) {
        let Some(id) = self.sala.as_ref().map(|s| s.anfitrion) else {
            return;
        };
        let codigo = match self.red {
            Conexion::Lista if self.es_amigo(id) => Codigo::AmigoDormido,
            Conexion::Lista => Codigo::SalaCerrada,
            _ => Codigo::SinInternet,
        };
        self.salir(Some(codigo));
    }

    pub(super) fn otra_version(&mut self, de: Id, nombre: &str) {
        if self.busco_al_anfitrion(de) {
            if let Some(s) = &mut self.sala {
                s.nombre_anfitrion = nombre.into();
            }
            self.salir(Some(Codigo::VersionDistinta));
        }
    }

    pub(super) fn se_supo_el_nombre(&mut self, de: Id) {
        let nombre = self.nombre_de(de);
        if let Some(s) = self.sala.as_mut().filter(|s| s.anfitrion == de) {
            s.nombre_anfitrion = nombre;
        }
    }

    pub(super) fn me_piden_esperar(&mut self, de: Id) {
        if let Some(s) = self
            .sala
            .as_mut()
            .filter(|s| !s.soy_anfitrion && s.anfitrion == de && s.red.is_none())
        {
            s.etapa = Etapa::Tocando;
            // Ahora depende de una persona: puede tardar lo que quiera.
            s.espero_desde = None;
        }
    }

    pub(super) fn no_me_dejan(&mut self, de: Id, n: Negativa) {
        // Perdió su burbuja, pero la partida no pasa por su PC.
        let sala = self.sala.as_ref();
        if n == Negativa::Cerrada && sala.is_some_and(|s| s.se_juega_sin_quien_abrio()) {
            return;
        }
        if self.busco_al_anfitrion(de) {
            self.salir(Some(match n {
                Negativa::Cerrada => Codigo::SalaCerrada,
                Negativa::Llena => Codigo::SalaLlena,
                Negativa::No => Codigo::NoTeDejaronPasar,
                Negativa::PaseViejo => Codigo::EnlaceNoSirve,
            }));
        }
    }

    pub(super) fn me_dicen_distancias(&mut self, de: Id, v: Distancias) {
        if !self.busco_al_anfitrion(de) {
            return;
        }
        let v = self.puentes().limpias(v);
        if let Some(s) = &mut self.sala {
            s.distancias = v;
        }
    }

    pub(super) fn me_dejan_pasar(&mut self, de: Id, p: Pasa) {
        if !self.busco_al_anfitrion(de) || !(2..=254).contains(&p.lugar) {
            return;
        }
        let Some(s) = &mut self.sala else { return };
        let ya = |_: &Ficha| false;
        let Some(lista) = p.lista.comprobar(de, &p.sala, ya) else {
            tracing::warn!("{} mandó una lista de gente que no cuadra", de.corta());
            return;
        };
        // El pase ya cumplió: para volver basta decir de qué sala vengo.
        s.mi_pase = None;
        match s.red {
            None => {
                (s.clave, s.red, s.lugar) = (p.sala, Some(p.red), p.lugar);
                // Llego después de todos los de la lista.
                s.mi_turno = u32::MAX;
                s.etapa = Etapa::Entrando;
                s.espero_desde = None;
                self.aplicar_lista(lista);
                self.comprobar_red();
            }
            // Vuelvo a donde estaba, con mi misma dirección.
            Some(red) if (s.clave, red, s.lugar) == (p.sala, p.red, p.lugar) => {
                self.aplicar_lista(lista);
                self.traer_senas();
            }
            Some(_) => self.salir(Some(Codigo::SalaCerrada)),
        }
    }

    /// Tras un corte la red pudo cambiar: se preguntan de nuevo antes de darlas. Sin cable todavía, ya se darán al abrirlo.
    fn traer_senas(&self) {
        let Some(s) = &self.sala else { return };
        if let Some(cable) = s.cable.clone() {
            let n = s.n;
            self.lanzar(
                async move { Some(Aviso::Sala(n, DeSala::Senas(cable.senas().await.ok()?))) },
            );
        }
    }

    /// Listo por mi lado: el anfitrión me va a llamar al cable.
    pub(super) fn dar_senas(&mut self, senas: Senas) {
        let Some(s) = self.sala.as_mut().filter(|s| !s.soy_anfitrion) else {
            return;
        };
        s.senas = Some(senas.clone());
        s.espero_desde.get_or_insert_with(Instant::now);
        let (anfitrion, sala) = (s.anfitrion, s.clave);
        let firma = Firma::nueva(&self.llave, &sala, anfitrion, senas.id());
        self.decir(anfitrion, MsjPuerta::Aqui { sala, senas, firma });
    }

    /// Es volver sin haberme ido: quien abrió la burbuja me da el lugar que ya tengo, apunta las señas nuevas y reparte la lista. Si ahora no
    /// hay cómo decírselo, será en otro pulso.
    fn avisar_si_me_mude(&mut self) {
        let Some(s) = self.sala.as_ref().filter(|s| s.ocultando_ip != Some(true)) else {
            return;
        };
        let Some(senas) = s.me_mude() else { return };
        let (anfitrion, vuelvo) = (s.anfitrion, Some(s.clave));
        // Quien puso su propio faro no usa el cercano.
        let propio = matches!(self.puentes(), Puentes::Propio(_));
        if !propio && self.decir(anfitrion, MsjPuerta::QuieroEntrar { pase: None, vuelvo }) {
            tracing::info!(
                "cambié de faro o de dirección de internet: se le dice a quien abrió la burbuja"
            );
            self.dar_senas(senas);
        }
    }

    /// Insiste, y se rinde cuando ya no tiene sentido.
    pub(super) fn pulso_de_invitado(&mut self) {
        let t = &self.o.tiempos;
        let (respuesta, sin_anfitrion, lugar) = (t.respuesta, t.sin_anfitrion, t.lugar);
        let Some(s) = self.sala.as_mut().filter(|s| !s.soy_anfitrion) else {
            return;
        };
        let ve = s.veo_al_anfitrion();
        if s.etapa == Etapa::Dentro {
            if ve {
                (s.espero_desde, s.con_red_desde) = (None, None);
                return self.avisar_si_me_mude();
            }
            let desde = *s.espero_desde.get_or_insert_with(Instant::now);
            if s.se_juega_sin_quien_abrio() {
                // Se le espera lo que dure la partida: rendirse la cortaría.
                (s.espero_desde, s.con_red_desde) = (None, None);
            } else if self.red == Conexion::Lista {
                // Volver a tener internet empieza la cuenta otra vez: antes no había cómo encontrarlo.
                let con_red = *s.con_red_desde.get_or_insert_with(Instant::now);
                if con_red.elapsed() >= sin_anfitrion {
                    return self.salir(Some(Codigo::SalaCerrada));
                }
            } else {
                s.con_red_desde = None;
                // El que falla soy yo: se insiste mientras pueda guardar mi lugar.
                if desde.elapsed() >= lugar.max(sin_anfitrion) {
                    return self.salir(Some(Codigo::SinInternet));
                }
            }
        } else {
            match s.espero_desde {
                Some(d) if d.elapsed() >= respuesta && s.red.is_none() => {
                    return self.no_se_pudo_entrar();
                }
                // Me dejó pasar, tiene mis señas y aun así no hay forma de unir las dos computadoras.
                Some(d) if d.elapsed() >= respuesta * 2 => {
                    return self.salir(Some(Codigo::NoHayCamino));
                }
                // Espera a una persona, o a la ventana de permiso.
                None => return,
                Some(_) => {}
            }
        }
        if s.ultimo_toque.elapsed() >= ENTRE_TOQUES {
            s.ultimo_toque = Instant::now();
            self.buscar_al_anfitrion();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{
        Opciones,
        guardado::{Escritor, Recuerdos},
        hilos::Hilos,
        imagenes::Album,
        pruebas::Carpeta,
    };
    use comun::api::Suceso;
    use red::{Cable, Escenario, Llave, OpcionesCable, OpcionesPuerta, Puerta};
    use std::sync::Arc;
    use tokio::{
        sync::mpsc::unbounded_channel,
        time::{sleep, timeout},
    };

    fn cerebro(c: &Carpeta) -> Cerebro {
        Cerebro::nuevo(
            Opciones::nuevas(c.ruta()),
            Recuerdos::leer(c.ruta()).unwrap(),
            Escritor::nuevo(c.ruta().into(), Duration::ZERO, |_| {}).unwrap(),
            Arc::new(Album::abrir(c.ruta())),
            Arc::default(),
            Hilos::default(),
            unbounded_channel().0,
        )
    }

    /// A Ana se le va el internet más de lo que guarda los lugares. El que falla es ella.
    #[tokio::test]
    async fn sin_internet_nadie_pierde_su_lugar() {
        let carpeta = Carpeta::nueva("Ana");
        let mut ana = cerebro(&carpeta);
        let guarda = Duration::from_millis(200);
        Arc::get_mut(&mut ana.o).unwrap().tiempos.lugar = guarda;
        ana.estrenar_sala(ana.yo, "Ana".into(), true, Etapa::Dentro);
        let a = ana.sala.as_mut().unwrap();
        (a.red, a.senas) = (Some(7), Some(Senas::inventadas(ana.yo, None, vec![])));
        let (clave, pase) = (a.clave, a.pase);
        let [beto, caro] = [Llave::nueva(), Llave::nueva()];
        for llave in [&beto, &caro] {
            ana.quiere_entrar(llave.id(), Some(pase), None);
        }
        // Caro todavía no trae sus señas: solo tiene el lugar apartado.
        let senas = Senas::inventadas(Llave::nueva().id(), None, vec![]);
        let firma = Firma::nueva(&beto, &clave, ana.yo, senas.id());
        ana.trajo_senas(beto.id(), clave, senas, firma);
        let mut quedan = |red: Conexion| {
            ana.red = red;
            ana.pulso_de_anfitrion();
            let s = ana.sala.as_ref().unwrap();
            (s.gente.len(), s.lugares.len())
        };
        for red in [Conexion::SinInternet, Conexion::Buscando] {
            sleep(guarda * 2).await;
            assert_eq!(quedan(red), (1, 1), "{red:?}");
        }
        assert_eq!(quedan(Conexion::Lista), (1, 1), "ahora sí empieza a contar");
        sleep(guarda * 2).await;
        assert_eq!(quedan(Conexion::Lista), (0, 0));
    }

    /// Beto ya juega en la burbuja de Ana cuando su módem le da otra IP.
    #[tokio::test(flavor = "multi_thread")]
    async fn si_me_mudo_se_sabe_una_vez_y_sigo_en_mi_lugar() {
        let prueba = async {
            let mundo = Escenario::nuevo().await;
            let carpetas = ["Ana", "Beto"].map(Carpeta::nueva);
            let [mut ana, mut beto] = carpetas.each_ref().map(cerebro);
            let puerta = async |de: &Cerebro, otro: Id| {
                let mut o =
                    OpcionesPuerta::nuevas(de.llave.clone(), mundo.puentes(), [otro].into());
                o.anunciar_numero = false;
                Puerta::abrir(o).await.unwrap()
            };
            let (pa, pb) = (puerta(&ana, beto.yo).await, puerta(&beto, ana.yo).await);
            let hilo = loop {
                match pb.llamar(ana.yo).await {
                    Ok(h) => break h,
                    Err(_) => sleep(Duration::from_millis(100)).await,
                }
            };
            let oye = pa.contestar().await.unwrap();
            beto.adoptar(Arc::new(hilo));

            let o = OpcionesCable {
                puentes: mundo.puentes(),
                ..OpcionesCable::default()
            };
            let cable = Arc::new(Cable::abrir(o).await.unwrap());
            // Lo que dijo al entrar, sin la IP de ahora.
            let de_antes = Senas::inventadas(cable.id(), None, vec![]);
            ana.estrenar_sala(ana.yo, "Ana".into(), true, Etapa::Dentro);
            let a = ana.sala.as_mut().unwrap();
            (a.red, a.senas) = (Some(7), Some(Senas::inventadas(ana.yo, None, vec![])));
            let (clave, pase) = (a.clave, a.pase);
            ana.quiere_entrar(beto.yo, Some(pase), None);
            let firma = Firma::nueva(&beto.llave, &clave, ana.yo, de_antes.id());
            ana.trajo_senas(beto.yo, clave, de_antes.clone(), firma);
            let version = ana.sala.as_ref().unwrap().version;
            beto.estrenar_sala(ana.yo, "Ana".into(), false, Etapa::Dentro);
            let b = beto.sala.as_mut().unwrap();
            (b.clave, b.red, b.lugar) = (clave, Some(7), 2);
            (b.cable, b.senas) = (Some(cable.clone()), Some(de_antes.clone()));
            while cable.senas_si_cambio(&de_antes).is_none_or(|s| s.sin_ip()) {
                sleep(Duration::from_millis(50)).await;
            }

            let mut avisa = |oculta, faro: Option<&str>| {
                beto.sala.as_mut().unwrap().ocultando_ip = Some(oculta);
                beto.ajustes.puente = faro.map(Into::into);
                beto.avisar_si_me_mude();
                beto.sala.as_ref().unwrap().senas.clone().unwrap()
            };
            assert_eq!(avisa(true, None), de_antes, "va en Oculta");
            let propio = Some("https://faro.ejemplo.org");
            assert_eq!(avisa(false, propio), de_antes, "tiene su propio faro");
            let nuevas = avisa(false, None);
            assert!(!nuevas.sin_ip());
            assert_eq!(avisa(false, None), nuevas);
            beto.decir(ana.yo, MsjPuerta::YaNoQuiero);

            let mut dichos = 0;
            loop {
                match oye.recibir::<MsjPuerta>().await.unwrap() {
                    MsjPuerta::YaNoQuiero => break,
                    m => ana.por_la_puerta(beto.yo, m),
                }
                dichos += 1;
            }
            assert_eq!(dichos, 3, "hola, quiero volver y aquí estoy");
            let s = ana.sala.as_ref().unwrap();
            let p = s.persona(beto.yo).unwrap();
            assert_eq!((s.gente.len(), p.lugar, &p.senas), (1, 2, &nuevas));
            assert!(s.version > version && s.lugares.is_empty());
            assert_eq!(ana.sucesos, [Suceso::Entro(beto.yo)], "no entró otra vez");
        };
        timeout(Duration::from_secs(90), prueba)
            .await
            .expect("tardó demasiado");
    }
}
