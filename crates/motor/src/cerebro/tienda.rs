//! Las cápsulas que hay en esta PC: enseñarlas, instalarlas y quitarlas, y los programas que la persona les autorizó.
use super::{Cerebro, capsulas::CapsulaPuesta, interno};
use crate::avisos::{Aviso, Responde};
use ::capsulas::{Falla, Paquete, Tienda};
use comun::api::{Codigo, Problema, Respuesta, Resultado};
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
        let mut ficha = p.manifiesto.para_mostrar(self.idioma(), false);
        ficha.programa = self.programa_de(&p);
        let mia = self.tienda.dar(&p.manifiesto.id);
        let ya_la_tengo = mia.is_some_and(|mia| mia.es_igual(&p));
        self.mirada = Some((ruta, p));
        Ok(Respuesta::Capsula {
            capsula: ficha,
            ya_la_tengo,
        })
    }

    /// Instala lo que la persona vio, no lo que haya ahora en el archivo.
    pub(super) fn instalar_capsula(&mut self, ruta: &Path, responde: Responde) {
        let Some((_, p)) = self.mirada.as_ref().filter(|m| m.0 == *ruta) else {
            let r = interno("esa cápsula no se ha mirado");
            return self.contestar(responde, r);
        };
        let (p, idioma) = (Paquete::clone(p), self.idioma());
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
        let quitada = |c: &CapsulaPuesta| c.es_mia() && self.tienda.dar(c.id()).is_none();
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
        respuesta
    }

    /// El programa que la persona ya autorizó para lo que esta cápsula enciende.
    pub(super) fn programa_de(&self, p: &Paquete) -> Option<PathBuf> {
        let a = self.juegos.programas.get(&p.manifiesto.id)?;
        (p.huella_del_programa() == Some(&a.huella)).then(|| a.ruta.clone())
    }

    pub(super) fn mirar_programa(&mut self, id: &str, programa: PathBuf, responde: Responde) {
        let Some(paquete) = self.tienda.dar(id) else {
            return self.contestar(
                responde,
                Err(Problema::con(Codigo::CapsulaNoSirve, "no está instalada")),
            );
        };
        // Sin sala todavía no hay dirección: se enseña con una de muestra.
        let datos = self
            .datos_de_sala()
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
