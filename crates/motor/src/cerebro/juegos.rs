//! Mis juegos, y el que se propone en la sala.
use super::{
    Cerebro, HECHO, falla, hora, interno,
    reconocer::{
        Indicio, PARA_TODO, con_imagen, el_de_la_capsula, ficha_de, ficha_de_la_capsula, indicio,
        reconocer,
    },
    sala::SalaViva,
};
use crate::{
    avisos::{Aviso, DeSala, Responde},
    guardado::JuegoGuardado,
    mensajes::{FichaJuego, MsjSala},
    texto::{esencia, se_parecen},
};
use ::capsulas::Manifiesto;
use ::juegos::{ErrorAbrir, ErrorAgregar, Juego, Origen};
use comun::api::{Codigo, Hora, Problema, Respuesta, Resultado};
use escudo::Marca;
use std::{
    cmp::Reverse,
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Un juego que se reinicia, o cuyo lanzador le deja su lugar, vuelve enseguida.
const SE_REINICIA: Duration = Duration::from_secs(15);
/// El que tarda más que la paciencia: se está actualizando, o la PC va lenta.
const TARDA: Duration = Duration::from_secs(300);

/// El juego de la sala.
pub(super) struct JuegoPuesto {
    pub ficha: FichaJuego,
    /// Cuál de los míos es.
    pub mio: Option<String>,
    /// Lo puso la cápsula y la persona no lo ha elegido: se va con ella.
    pub de_la_capsula: bool,
    pub abierto: bool,
    /// El proceso, si lo abrí yo y se sabe cuál es.
    proceso: Option<u32>,
    /// Cuándo se mandó abrir, mientras no se le haya visto abierto.
    abriendo: Option<Instant>,
    /// Ya se cerró: hasta que se abra otra vez, el Escudo no tiene nada que dejar pasar.
    termino: bool,
    /// Alojaba la partida con él. Si aparece antes de esta hora, es la misma.
    esperado: Option<Instant>,
    mirado: Option<Instant>,
}
impl JuegoPuesto {
    fn nuevo(ficha: FichaJuego, mio: Option<String>) -> Self {
        JuegoPuesto {
            ficha,
            mio,
            de_la_capsula: false,
            abierto: false,
            proceso: None,
            abriendo: None,
            termino: false,
            esperado: None,
            mirado: None,
        }
    }
    pub fn abriendo(&self) -> bool {
        self.abriendo.is_some()
    }
    /// Abierto, o en eso.
    pub fn en_curso(&self) -> bool {
        self.abierto || self.abriendo()
    }
    /// Era el que se esperaba para seguir alojando.
    pub fn sigue(&mut self) -> bool {
        self.esperado.take().is_some_and(|t| Instant::now() < t)
    }
}

/// Mis juegos mientras nadie ha elegido el de mi burbuja: el que abra será ese.
#[derive(Default)]
pub(super) struct SinElegir {
    mirado: Option<Instant>,
    /// Los que se han visto cerrados desde que la burbuja no tiene juego. Lo que ya corría, o se quitó sin cerrarlo, no lo acaba de
    /// abrir la persona.
    cerrados: HashSet<String>,
}

/// Ya pasó el rato entre dos miradas.
fn toca_mirar(mirado: &mut Option<Instant>, cada: Duration) -> bool {
    let toca = mirado.is_none_or(|m| m.elapsed() + Duration::from_millis(100) >= cada);
    if toca {
        *mirado = Some(Instant::now());
    }
    toca
}

impl Cerebro {
    pub(super) fn buscar_juegos(&mut self, responde: Option<Responde>) {
        let (l, iconos) = (self.o.ludoteca.clone(), self.o.datos.join("iconos"));
        self.lanzar_pesado(move || {
            let v = l
                .buscar()
                .into_iter()
                .map(|j| con_imagen(&*l, j, &iconos))
                .collect();
            Some(Aviso::Encontrados(v, responde))
        });
    }

    /// Los de tienda quedan como se acaban de encontrar; los puestos a mano no se tocan.
    pub(super) fn juegos_encontrados(&mut self, v: Vec<(Juego, Option<PathBuf>)>) {
        let g = &mut self.juegos;
        let antes = std::mem::take(&mut g.juegos);
        let usado = |id: &str| {
            antes
                .iter()
                .find(|a| a.juego.id == id)
                .and_then(|a| a.usado)
        };
        g.juegos = v
            .into_iter()
            .filter(|(j, _)| !g.olvidados.contains(&j.id))
            .map(|(juego, imagen)| JuegoGuardado {
                usado: usado(&juego.id),
                juego,
                imagen,
            })
            .collect();
        g.juegos
            .extend(antes.into_iter().filter(|a| a.juego.origen == Origen::Mano));
        self.guardar_juegos();
        self.cambiaron_mis_juegos();
        self.reconocer_el_de_la_sala();
    }

    pub(super) fn agregar_juego(
        &mut self,
        programa: PathBuf,
        nombre: Option<String>,
        linea: Option<String>,
        responde: Responde,
    ) {
        let (l, iconos) = (self.o.ludoteca.clone(), self.o.datos.join("iconos"));
        self.lanzar_pesado(move || {
            let r = l.agregar(&programa, nombre.as_deref());
            // Los argumentos los escribió quien hizo el acceso directo: valen solo si la persona ya vio exactamente esos.
            if let Ok(Some(ajenos)) = r.as_ref().map(Juego::argumentos_ajenos)
                && linea.as_deref() != Some(ajenos)
            {
                let linea = ajenos.to_string();
                let _ = responde.send(Ok(Respuesta::Argumentos { linea }));
                return None;
            }
            let r = r.map(|j| con_imagen(&*l, j, &iconos));
            Some(Aviso::Agregado(r, responde))
        });
    }

    pub(super) fn juego_agregado(
        &mut self,
        r: Result<(Juego, Option<PathBuf>), ErrorAgregar>,
    ) -> Resultado {
        let (juego, imagen) = r.map_err(|_| Problema::nuevo(Codigo::JuegoNoEsta))?;
        let id = juego.id.clone();
        self.juegos.olvidados.remove(&id);
        self.juegos.juegos.retain(|g| g.juego.id != juego.id);
        self.juegos.juegos.push(JuegoGuardado {
            juego,
            usado: None,
            imagen,
        });
        self.guardar_juegos();
        self.cambiaron_mis_juegos();
        self.reconocer_el_de_la_sala();
        Ok(Respuesta::Agregado(id))
    }

    pub(super) fn olvidar_juego(&mut self, id: &str) -> Resultado {
        let g = &mut self.juegos;
        if let Some(i) = g.juegos.iter().position(|j| j.juego.id == id) {
            let j = g.juegos.remove(i);
            // Los de tienda volverían solos en la siguiente búsqueda.
            if j.juego.origen != Origen::Mano {
                g.olvidados.insert(id.into());
            }
            g.elegidos.retain(|_, mio| mio != id);
        }
        self.guardar_juegos();
        self.cambiaron_mis_juegos();
        if let Some(j) = self.puesto_mio(id) {
            (j.mio, j.abierto, j.abriendo) = (None, false, None);
        }
        self.revisar_si_alojo();
        self.contar_como_estoy();
        HECHO
    }

    pub(super) fn mi_juego(&self, id: &str) -> Option<&Juego> {
        self.juegos
            .juegos
            .iter()
            .map(|g| &g.juego)
            .find(|j| j.id == id)
    }
    /// El de la sala, si lo tengo.
    pub(super) fn mio_en_sala(&self) -> Option<&Juego> {
        self.mi_juego(self.sala.as_ref()?.juego.as_ref()?.mio.as_deref()?)
    }

    /// El de la sala, si es ese de los míos.
    fn puesto_mio(&mut self, id: &str) -> Option<&mut JuegoPuesto> {
        let puesto = self.sala.as_mut()?.juego.as_mut();
        puesto.filter(|j| j.mio.as_deref() == Some(id))
    }

    // --- En la sala ---

    /// En mi burbuja, el que se va a jugar. En otra, cuál de los míos es el que ya proponen; y también en la mía, si lo puso una cápsula y
    /// aquí no se supo cuál era.
    pub(super) fn elegir_juego(&mut self, id: &str) -> Resultado {
        let Some(juego) = self.mi_juego(id) else {
            return falla(Codigo::JuegoNoEsta);
        };
        let ficha = ficha_de(juego);
        let (programa, steam) = (juego.programa.clone(), juego.steam);
        // El que tiene su propia cápsula es otro juego.
        let tiene_otra = self.tienda.para_juego(programa.as_deref(), steam).is_some();
        let Some(s) = &mut self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        let sin_saber = |j: &JuegoPuesto| j.de_la_capsula && j.mio.is_none();
        let lo_busca = !tiene_otra && s.juego.as_ref().is_some_and(sin_saber);
        if s.soy_anfitrion && !lo_busca {
            // Elegir el que ya está no le quita a nadie su «listo».
            let ya = s
                .juego
                .as_mut()
                .filter(|j| j.mio.as_deref() == Some(id) && j.ficha.es_el_mismo(&ficha));
            if let Some(j) = ya {
                j.de_la_capsula = false;
            } else {
                s.juego = Some(JuegoPuesto::nuevo(ficha, Some(id.into())));
                self.cambio_el_juego();
            }
            self.capsula_sola(id);
        } else {
            let Some(j) = &mut s.juego else {
                return interno("todavía no hay juego en la sala");
            };
            let cual = esencia(&j.ficha.nombre);
            if j.mio.as_deref() != Some(id) {
                *j = JuegoPuesto {
                    de_la_capsula: j.de_la_capsula,
                    ..JuegoPuesto::nuevo(j.ficha.clone(), Some(id.into()))
                };
            }
            self.juegos.elegir(cual, id.into());
            self.guardar_juegos();
            self.revisar_si_alojo();
        }
        self.contar_como_estoy();
        self.trabajar_escudo();
        self.vigilar_juego();
        HECHO
    }

    /// Cuál de los míos dijo la persona que es el que se llama así.
    fn dicho(&self, nombre: &str) -> Option<&String> {
        self.juegos.elegidos.get(&esencia(nombre))
    }
    /// Por qué ese juego mío sería el de esa cápsula.
    pub(super) fn indicio(&self, juego: &Juego, m: &Manifiesto) -> Option<Indicio> {
        indicio(juego, m, self.dicho(&m.nombre))
    }
    fn el_de_la_capsula(&self, m: &Manifiesto) -> Option<(Indicio, &Juego)> {
        el_de_la_capsula(&self.juegos.juegos, m, self.dicho(&m.nombre))
    }

    /// El de una cápsula, aunque no esté en mi lista. El que ya hay se queda si también es de ella, o si lo eligió la persona y la cápsula
    /// no dice cuál es el suyo.
    pub(super) fn poner_juego_de_capsula(&mut self, m: &Manifiesto) {
        let suyo = self.el_de_la_capsula(m);
        let ficha = match suyo {
            Some((i, mio)) if i.seguro() => ficha_de(mio),
            // Cómo se llama el mío no les sirve a los demás para encontrar el suyo.
            _ => ficha_de_la_capsula(m),
        };
        if let Some(j) = self.sala.as_ref().and_then(|s| s.juego.as_ref()) {
            let elegido = !j.de_la_capsula && !m.dice_su_juego();
            let este = self.mio_en_sala().and_then(|mio| self.indicio(mio, m));
            let es_suyo = este.is_some() && este == suyo.map(|(i, _)| i);
            if elegido || es_suyo || j.ficha.es_el_mismo(&ficha) {
                return;
            }
        }
        let mio = suyo.map(|(_, mio)| mio.id.clone());
        if let Some(s) = &mut self.sala {
            s.juego = Some(JuegoPuesto {
                de_la_capsula: true,
                ..JuegoPuesto::nuevo(ficha, mio)
            });
        }
        self.cambio_el_juego();
    }

    pub(super) fn quitar_juego_de_capsula(&mut self) {
        if let Some(s) = &mut self.sala
            && s.juego.take_if(|j| j.de_la_capsula).is_some()
        {
            self.cambio_el_juego();
        }
    }

    pub(super) fn quitar_juego(&mut self) -> Resultado {
        let Some(s) = &mut self.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if !s.soy_anfitrion {
            return interno("el juego lo elige quien abrió la burbuja");
        }
        s.juego = None;
        self.cambio_el_juego();
        self.soltar_capsula();
        self.vigilar_juego();
        HECHO
    }

    /// Anfitrión: con otro juego nadie está listo todavía, ni aloja nada.
    fn cambio_el_juego(&mut self) {
        self.queda_libre();
        if let Some(s) = &mut self.sala {
            (s.como.listo, s.como.jugando) = (false, false);
            for p in &mut s.gente {
                let pendiente = p.quiere.iter_mut();
                for como in pendiente.chain([&mut p.como]) {
                    (como.listo, como.jugando) = (false, false);
                }
            }
        }
        let j = self.juego_para_contar();
        self.a_todos(&MsjSala::Juego(j), None);
        self.repartir_lista();
        self.trabajar_escudo();
    }

    pub(super) fn juego_para_contar(&self) -> Option<FichaJuego> {
        let s = self.sala.as_ref()?;
        Some(FichaJuego {
            en_marcha: s.aloja().is_some(),
            ..s.juego.as_ref()?.ficha.clone()
        })
    }

    /// Invitado: el anfitrión puso, cambió o quitó el juego.
    pub(super) fn proponen_juego(&mut self, f: Option<FichaJuego>) {
        self.dicen_en_marcha(f.as_ref().is_some_and(|f| f.en_marcha));
        let Some(s) = &mut self.sala else { return };
        let puesto = s.juego.as_ref().map(|j| &j.ficha);
        if let (Some(f), Some(puesto)) = (&f, puesto)
            && puesto.es_el_mismo(f)
        {
            return;
        }
        s.juego = f.map(|f| JuegoPuesto::nuevo(f, None));
        self.dejar_de_pedir(Problema::con(Codigo::Interno, "se cambió de juego"));
        let _ = self.listo(false);
        self.reconocer_el_de_la_sala();
        self.contar_como_estoy();
        self.trabajar_escudo();
        self.vigilar_juego();
    }

    pub(super) fn reconocer_el_de_la_sala(&mut self) {
        let Some(j) = self
            .sala
            .as_ref()
            .and_then(|s| s.juego.as_ref())
            .filter(|j| j.mio.is_none())
        else {
            return;
        };
        let elegido = self.dicho(&j.ficha.nombre).and_then(|id| self.mi_juego(id));
        let mio = elegido
            .or_else(|| reconocer(&self.juegos.juegos, &j.ficha))
            .or_else(|| self.por_la_capsula(&j.ficha))
            .map(|j| j.id.clone());
        if let Some(j) = self.sala.as_mut().and_then(|s| s.juego.as_mut()) {
            j.mio = mio;
        }
    }

    /// El mío, si el que proponen y él son el de la cápsula de la sala: un mismo juego no se llama igual en Windows que en Linux.
    fn por_la_capsula(&self, f: &FichaJuego) -> Option<&Juego> {
        let puesta = self.sala.as_ref()?.capsula.as_ref()?;
        let m = &self.tienda.dar(puesta.id())?.manifiesto;
        let programa = f.ejecutable.as_deref().map(Path::new);
        let es_suyo = m.es_su_numero(f.steam)
            || m.es_su_programa(programa)
            || se_parecen(&f.nombre, &m.nombre);
        let (_, mio) = self.el_de_la_capsula(m).filter(|_| es_suyo)?;
        Some(mio)
    }

    /// El juego de la sala en mi PC, o por qué no se puede abrir.
    pub(super) fn el_mio(&self) -> Result<Juego, Problema> {
        let Some(s) = &self.sala else {
            return Err(Problema::nuevo(Codigo::SalaCerrada));
        };
        if s.juego.is_none() {
            return Err(Problema::con(Codigo::Interno, "no hay juego elegido"));
        }
        let mio = self.mio_en_sala().cloned();
        mio.ok_or_else(|| Problema::nuevo(Codigo::JuegoNoEsta))
    }

    /// Con lo que diga la cápsula, según me toque alojar la partida o entrar a ella.
    pub(super) fn abrir_el_mio(&mut self, responde: Responde) {
        let juego = match self.el_mio() {
            Ok(j) => j,
            Err(p) => return self.contestar(responde, Err(p)),
        };
        let Some(s) = &mut self.sala else { return };
        let Some(puesto) = s.juego.as_mut().filter(|j| !j.en_curso()) else {
            return self.contestar(responde, HECHO);
        };
        (puesto.abriendo, puesto.esperado) = (Some(Instant::now()), None);
        let n = s.n;
        let (extra, l) = (self.argumentos_de_la_capsula(), self.o.ludoteca.clone());
        self.lanzar_pesado(move || {
            let mut r = l.abrir(&juego, &extra);
            // Por su tienda no se le pueden pasar: los pasos de la cápsula dicen qué hacer a mano.
            if matches!(r, Err(ErrorAbrir::SinArgumentos)) {
                r = l.abrir(&juego, &[]);
            }
            Some(Aviso::Sala(
                n,
                DeSala::Abrio {
                    juego: juego.id,
                    r,
                    hora: hora(),
                    responde,
                },
            ))
        });
    }

    pub(super) fn juego_abrio(
        &mut self,
        id: &str,
        r: Result<Option<u32>, ErrorAbrir>,
        hora: Hora,
    ) -> Resultado {
        let proceso = match r {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!("el juego no abrió: {e}");
                // Pudo abrirlo por fuera mientras Windows preguntaba: entonces la partida sigue.
                if let Some(j) = self.puesto_mio(id) {
                    j.abriendo = None;
                    self.revisar_si_alojo();
                }
                let nombre = self.mi_juego(id).map(|j| j.nombre.clone());
                let codigo = match e {
                    ErrorAbrir::NoEsta => Codigo::JuegoNoEsta,
                    ErrorAbrir::Cancelado => Codigo::JuegoSinPermiso,
                    ErrorAbrir::SinArgumentos | ErrorAbrir::NoSirve | ErrorAbrir::Fallo(_) => {
                        Codigo::JuegoNoAbrio
                    }
                };
                return Err(Problema {
                    codigo,
                    dato: nombre,
                });
            }
        };
        if let Some(g) = self.juegos.juegos.iter_mut().find(|g| g.juego.id == id) {
            g.usado = Some(hora);
            self.guardar_juegos();
        }
        if let Some(j) = self.puesto_mio(id) {
            (j.proceso, j.mirado, j.termino) = (proceso, None, false);
            // Si la persona tardó en dar el permiso, pudo verse antes que esta respuesta.
            j.abriendo = (!j.abierto).then(Instant::now);
        }
        self.trabajar_escudo();
        self.vigilar_juego();
        HECHO
    }

    pub(super) fn vigilar_juego(&mut self) {
        let mio = self.mio_en_sala().cloned();
        let cada = self.o.tiempos.vigia;
        let Some(s) = &mut self.sala else { return };
        let Some(j) = &mut s.juego else {
            return self.vigilar_los_mios();
        };
        s.sin_elegir = SinElegir::default();
        let Some(juego) = mio.filter(|_| toca_mirar(&mut j.mirado, cada)) else {
            return;
        };
        let (n, l) = (s.n, self.o.ludoteca.clone());
        self.lanzar_pesado(move || {
            let abierto = l.abierto(&juego);
            Some(Aviso::Sala(
                n,
                DeSala::Abierto {
                    juego: juego.id,
                    abierto,
                },
            ))
        });
    }

    /// Un invitado no elige: lo que abra no es asunto de la sala, y no se mira.
    fn vigilar_los_mios(&mut self) {
        let cada = self.o.tiempos.vigia;
        let Some(s) = self.sala.as_mut().filter(|s| s.soy_anfitrion) else {
            return;
        };
        if self.juegos.juegos.is_empty() || !toca_mirar(&mut s.sin_elegir.mirado, cada) {
            return;
        }
        let (n, l) = (s.n, self.o.ludoteca.clone());
        let mios = self.juegos.juegos.iter().map(|g| g.juego.clone());
        let mios: Vec<Juego> = mios.collect();
        self.lanzar_pesado(move || {
            let abiertos = l.abiertos(&mios);
            let como = |j: Juego| {
                let abierto = abiertos.contains(&j.id);
                (j.id, abierto)
            };
            let v = mios.into_iter().map(como).collect();
            Some(Aviso::Sala(n, DeSala::Mirados(v)))
        });
    }

    /// El que se acaba de abrir es el de la sala, como si la persona lo hubiera elegido. Si son varios, el último que jugó.
    pub(super) fn mis_juegos_mirados(&mut self, v: Vec<(String, bool)>) {
        let sin_elegir = |s: &&mut SalaViva| s.soy_anfitrion && s.juego.is_none();
        let Some(s) = self.sala.as_mut().filter(sin_elegir) else {
            return;
        };
        let (abiertos, cerrados): (Vec<_>, Vec<_>) =
            v.into_iter().partition(|(_, abierto)| *abierto);
        let cerrados = cerrados.into_iter().map(|(id, _)| id).collect();
        let antes = std::mem::replace(&mut s.sin_elegir.cerrados, cerrados);
        let recien = |g: &&JuegoGuardado| {
            antes.contains(&g.juego.id) && abiertos.iter().any(|(id, _)| *id == g.juego.id)
        };
        let recientes = self.juegos.juegos.iter().filter(recien);
        let Some(g) = recientes.min_by_key(|g| Reverse(g.usado)) else {
            return;
        };
        let id = g.juego.id.clone();
        let _ = self.elegir_juego(&id);
        self.juego_abierto(&id, true);
    }

    pub(super) fn juego_abierto(&mut self, id: &str, abierto: bool) {
        let paciencia = self.o.tiempos.arranque;
        let alojo = self.sala.as_ref().is_some_and(SalaViva::alojo);
        let hasta = |rato| alojo.then(|| Instant::now() + rato);
        let Some(j) = self.puesto_mio(id) else { return };
        if j.abierto == abierto {
            // Se murió antes de que nadie lo viera, o le falta mucho.
            if !abierto && j.abriendo.is_some_and(|t| t.elapsed() >= paciencia) {
                (j.proceso, j.abriendo, j.termino) = (None, None, true);
                j.esperado = hasta(TARDA);
                if alojo {
                    let dato = self.mi_juego(id).map(|j| j.nombre.clone());
                    self.poner_problema(Problema {
                        codigo: Codigo::JuegoTarda,
                        dato,
                    });
                }
                self.revisar_si_alojo();
                self.trabajar_escudo();
            }
            return;
        }
        (j.abierto, j.abriendo, j.termino) = (abierto, None, !abierto);
        if abierto {
            self.resuelto(&[Codigo::JuegoTarda]);
            self.se_vio_abierto();
        } else {
            (j.proceso, j.esperado) = (None, hasta(SE_REINICIA));
            self.revisar_si_alojo();
        }
        self.contar_como_estoy();
        self.trabajar_escudo();
    }

    /// Las marcas mueren con el juego: si se vuelve a abrir, vuelven.
    pub(super) fn marcas_del_juego(&self) -> Vec<Marca> {
        let puesto = self.sala.as_ref().and_then(|s| s.juego.as_ref());
        if puesto.is_some_and(|j| j.termino) {
            return vec![];
        }
        let proceso = puesto.and_then(|j| j.proceso).map(Marca::Proceso);
        let programa = self
            .mio_en_sala()
            .and_then(|j| j.programa.clone())
            .filter(|p| {
                let base = p
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                !PARA_TODO.contains(&base.as_str())
            });
        proceso
            .into_iter()
            .chain(programa.map(Marca::Programa))
            .collect()
    }
}
