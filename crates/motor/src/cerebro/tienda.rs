//! Las cápsulas que hay en esta PC: enseñarlas, instalarlas y quitarlas, y los programas que la persona les autorizó.
use super::{Cerebro, capsulas::CapsulaPuesta, interno};
use crate::avisos::{Aviso, Responde};
use ::capsulas::{Falla, Paquete, Tienda};
use ::juegos::Juego;
use comun::api::{Capsula, Codigo, ParaJuego, Problema, Respuesta, Resultado};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl Cerebro {
    pub(super) fn mirar_capsula(&self, ruta: PathBuf, responde: Responde) {
        let tienda = self.tienda.clone();
        self.lanzar_pesado(move || {
            let r = tienda.revisar(&ruta).map(Box::new);
            Some(Aviso::Mirada(ruta, r, responde))
        });
    }

    pub(super) fn capsula_mirada(
        &mut self,
        ruta: PathBuf,
        r: Result<Box<Paquete>, Falla>,
    ) -> Resultado {
        let p = r.map_err(|f| self.no_sirve(&f))?;
        let ficha = self.ensenar(&p);
        self.mirada = Some((ruta, p));
        Ok(ficha)
    }

    /// Lo que ve la persona antes de instalar una.
    pub(super) fn ensenar(&self, p: &Paquete) -> Respuesta {
        let ficha = p.manifiesto.para_mostrar(self.idioma(), false);
        let mia = self.tienda.dar(&p.manifiesto.id);
        Respuesta::Capsula {
            capsula: self.en_esta_pc(p, ficha),
            ya_la_tengo: mia.is_some_and(|mia| mia.es_igual(p)),
            juegos: self.para_mis_juegos(p),
        }
    }

    /// Le pone a la ficha de una cápsula lo que solo sabe esta PC: qué programa le autoricé y si me falta su juego. Aquí basta que el
    /// programa se llame igual, aunque el número de Steam sea de otra: dos cápsulas de un mismo emulador no se quitan el suyo.
    pub(super) fn en_esta_pc(&self, p: &Paquete, ficha: Capsula) -> Capsula {
        let (m, mut mios) = (&p.manifiesto, self.juegos.juegos.iter().map(|g| &g.juego));
        let lo_tengo =
            mios.any(|j| m.es_su_numero(j.steam) || m.es_su_programa(j.ejecutable().as_deref()));
        Capsula {
            falta_juego: m.dice_su_juego() && !lo_tengo,
            programa: self.programa_de(p),
            ..ficha
        }
    }

    /// En cuáles de mis juegos se usaría sola, y a cuál le quitaría el lugar.
    fn para_mis_juegos(&self, p: &Paquete) -> Vec<ParaJuego> {
        let (id, con_ella) = (p.manifiesto.id.as_str(), self.tienda.con(p));
        let usa = |t: &Tienda, j: &Juego| {
            let suya = t.para_juego(j.ejecutable().as_deref(), j.steam)?;
            t.dar(suya)
        };
        let mios = self.juegos.juegos.iter().map(|g| &g.juego);
        let suyos = mios.filter(|j| usa(&con_ella, j).is_some_and(|c| c.manifiesto.id == id));
        let para = |j: &Juego| ParaJuego {
            juego: j.nombre.clone(),
            quita: usa(&self.tienda, j)
                .filter(|c| c.manifiesto.id != id)
                .map(|c| c.manifiesto.nombre.clone()),
        };
        suyos.map(para).collect()
    }

    /// Instala lo que la persona vio, no lo que haya ahora en el archivo.
    pub(super) fn instalar_capsula(&mut self, ruta: &Path, responde: Responde) {
        let Some((_, p)) = self.mirada.as_ref().filter(|m| m.0 == *ruta) else {
            let r = interno("esa cápsula no se ha mirado");
            return self.contestar(responde, r);
        };
        self.instalar(Paquete::clone(p), responde);
    }
    pub(super) fn instalar(&self, p: Paquete, responde: Responde) {
        let idioma = self.idioma();
        self.cambiar_tienda(responde, move |t| {
            t.instalar_revisada(p, idioma).map(|_| Respuesta::Hecho)
        });
    }

    /// Cambia la tienda aparte, sobre una copia recién leída, y la devuelve entera: el cerebro nunca espera al disco.
    pub(super) fn cambiar_tienda(
        &self,
        responde: Responde,
        cambio: impl FnOnce(&mut Tienda) -> Result<Respuesta, Falla> + Send + 'static,
    ) {
        let (turno, carpeta) = (self.turno_tienda.clone(), self.o.datos.join("capsulas"));
        self.lanzar(async move {
            let _turno = turno.lock().await;
            let hacer = move || {
                let mut t = Tienda::abrir(carpeta);
                let r = cambio(&mut t)?;
                Ok((t, Ok(r)))
            };
            let r = tokio::task::spawn_blocking(hacer).await.ok()?;
            Some(Aviso::TiendaCambio(r, responde))
        });
    }

    pub(super) fn tienda_cambio(&mut self, r: Result<(Tienda, Resultado), Falla>) -> Resultado {
        let (tienda, respuesta) = r.map_err(|f| self.no_sirve(&f))?;
        self.tienda = Arc::new(tienda);
        let quitada = |c: &CapsulaPuesta| c.mia().is_some() && self.tienda.dar(c.id()).is_none();
        if self
            .sala
            .as_ref()
            .and_then(|s| s.capsula.as_ref())
            .is_some_and(quitada)
        {
            self.soltar_capsula();
        }
        self.juegos
            .programas
            .retain(|id, _| self.tienda.dar(id).is_some());
        self.guardar_juegos();
        // Si es la de la burbuja en la que estoy, vale desde ahora.
        self.reconocer_el_de_la_sala();
        self.revisar_la_compartida();
        self.trabajar_escudo();
        respuesta
    }

    /// El programa que la persona ya autorizó para lo que esta cápsula enciende.
    pub(super) fn programa_de(&self, p: &Paquete) -> Option<PathBuf> {
        let a = self.juegos.programas.get(&p.manifiesto.id)?;
        (p.huella_del_programa() == Some(&a.huella)).then(|| a.ruta.clone())
    }

    pub(super) fn mirar_programa(&mut self, id: &str, programa: PathBuf, responde: Responde) {
        let Some(paquete) = self.tienda.dar(id) else {
            return self.contestar(responde, Err(self.no_instalada()));
        };
        // Sin sala todavía no hay dirección: se enseña con una de muestra.
        let datos = self
            .datos_de_quien_abrio()
            .unwrap_or_else(|| self.datos_de_muestra());
        let idioma = self.idioma();
        self.lanzar_pesado(move || {
            let r =
                ::capsulas::preparar(&paquete, &programa, &datos).map(|o| Respuesta::Programa {
                    orden: o.to_string(),
                });
            let _ = responde
                .send(r.map_err(|f| Problema::con(Codigo::CapsulaNoSirve, f.texto(idioma))));
            None
        });
    }
}
