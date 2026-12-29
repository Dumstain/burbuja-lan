//! Las órdenes sobre juegos y cápsulas.
use crate::{
    agenda::Accion,
    capsulas, datos,
    mundo::{Mundo, puedo_alojar},
    ordenes::{HECHO, falla, interno, limpiar},
};
use comun::{
    Id,
    api::{
        Capsula, ClaseCapsula, Codigo, Juego, Origen, ParaJuego, Permiso, Problema, Respuesta,
        Resultado,
    },
};
use std::path::{Path, PathBuf};

impl Mundo {
    pub(crate) fn agregar_juego(
        &mut self,
        programa: &Path,
        nombre: Option<String>,
        aprobada: Option<&str>,
    ) -> Resultado {
        if !programa.is_file() {
            return falla(Codigo::JuegoNoEsta);
        }
        // Aquí todos los accesos directos traen instrucciones, para poder verlo.
        if es_atajo(programa) && aprobada != Some(LINEA_DE_ATAJO) {
            return Ok(Respuesta::Argumentos {
                linea: LINEA_DE_ATAJO.into(),
            });
        }
        let archivo = || {
            programa
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let nombre = limpiar(
            &nombre
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(archivo),
            60,
        );
        if nombre.is_empty() {
            return falla(Codigo::JuegoNoEsta);
        }
        let mut juego = datos::juego(&nombre, Origen::Mano);
        // El de una cápsula se reconoce por el nombre: aquí no se abre el archivo.
        let mut mias = self.estado.capsulas.iter();
        let suya = mias.find(|c| datos::clave(&c.nombre) == juego.id);
        juego.capsula = suya.map(|c| c.id.clone());
        self.estado.juegos.retain(|j| j.id != juego.id);
        if let Some(j) = self.estado.sala.as_mut().and_then(|s| s.juego.as_mut())
            && j.mio.is_none()
            && j.nombre == nombre
        {
            j.mio = Some(juego.id.clone());
        }
        let id = juego.id.clone();
        self.estado.juegos.push(juego);
        Ok(Respuesta::Agregado(id))
    }

    pub(crate) fn olvidar_juego(&mut self, id: &str) -> Resultado {
        self.estado.juegos.retain(|j| j.id != id);
        if let Some(j) = self.estado.sala.as_mut().and_then(|s| s.juego.as_mut())
            && j.mio.as_deref() == Some(id)
        {
            j.mio = None;
        }
        HECHO
    }

    pub(crate) fn elegir_juego(&mut self, id: &str) -> Resultado {
        let hora = self.hora();
        let Some(juego) = self.estado.juegos.iter_mut().find(|j| j.id == id) else {
            return falla(Codigo::JuegoNoEsta);
        };
        let (nombre, capsula) = (juego.nombre.clone(), juego.capsula.clone());
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        juego.usado = Some(hora);
        if sala.soy_anfitrion {
            let gente: Vec<Id> = sala.gente.iter().map(|m| m.id).collect();
            self.juego_de_sala(&nombre);
            self.soltar_capsula();
            // La cápsula que le corresponde se usa sola, menos las que piden elegir un programa.
            if let Some(c) = capsula
                && self
                    .estado
                    .capsulas
                    .iter()
                    .any(|x| x.id == c && x.clase != ClaseCapsula::Programa)
            {
                self.poner_capsula(&c);
            }
            for (i, id) in gente.into_iter().enumerate() {
                self.dentro_de(2_000 + 1_300 * i as u64, Accion::Listo(id));
            }
        } else {
            let Some(j) = &mut sala.juego else {
                return interno("todavía no hay juego en la sala");
            };
            j.mio = Some(id.into());
            j.capsula = capsula;
        }
        HECHO
    }

    pub(crate) fn quitar_juego(&mut self) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if !sala.soy_anfitrion {
            return interno("el juego lo elige quien abrió la burbuja");
        }
        (sala.juego, sala.aloja, sala.listo) = (None, None, false);
        for m in &mut sala.gente {
            (m.listo, m.jugando) = (false, false);
        }
        self.agenda.olvidar(Accion::de_partida);
        self.juego_de_capsula = false;
        self.soltar_capsula();
        HECHO
    }

    /// Abre el mío. Si nadie aloja y la burbuja la abrí yo, además la alojo.
    pub(crate) fn jugar(&mut self) -> Resultado {
        match &self.estado.sala {
            Some(s) if s.soy_anfitrion && s.aloja.is_none() => self.alojar(),
            _ => self.abrir_el_mio(),
        }
    }

    pub(crate) fn alojar(&mut self) -> Resultado {
        let yo = self.estado.yo.id;
        if let Some(sala) = &self.estado.sala {
            if let Some(a) = sala.aloja.filter(|a| a.quien != yo) {
                let suyo = sala.gente.iter().find(|m| m.id == a.quien);
                return Err(Problema {
                    codigo: Codigo::YaAlojan,
                    dato: suyo.map(|m| m.nombre.clone()),
                });
            }
            let lo_tengo = sala.juego.as_ref().is_some_and(|j| j.mio.is_some());
            if sala.aloja.is_none() && lo_tengo && !puedo_alojar(sala) {
                return interno("esta partida solo la aloja quien abrió la burbuja");
            }
        }
        let r = self.abrir_el_mio()?;
        self.aloja(yo);
        Ok(r)
    }

    fn abrir_el_mio(&mut self) -> Resultado {
        let Some(sala) = &mut self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        let Some(juego) = &mut sala.juego else {
            return interno("no hay juego elegido");
        };
        if juego.mio.is_none() {
            return falla(Codigo::JuegoNoEsta);
        }
        // Si ya se está abriendo, no se lanza dos veces.
        if !juego.abriendo {
            juego.abriendo = !juego.abierto;
            self.dentro_de(1_200, Accion::AbrirJuego);
        }
        HECHO
    }

    pub(crate) fn mirar_capsula(&mut self, ruta: PathBuf) -> Resultado {
        let capsula = leer_capsula(&ruta, self.en_ingles())?;
        self.ensenar(Some(ruta), capsula)
    }

    /// Llegó entera la que me ofrecen. Instalarla es otra orden.
    pub(crate) fn mirar_oferta(&mut self) -> Resultado {
        let hay = self
            .estado
            .sala
            .as_ref()
            .is_some_and(|s| s.oferta.is_some());
        match self.capsula.clone().filter(|_| hay) {
            Some(capsula) => self.ensenar(None, capsula),
            None => interno("nadie comparte una cápsula"),
        }
    }

    fn ensenar(&mut self, ruta: Option<PathBuf>, mut capsula: Capsula) -> Resultado {
        capsula.falta_juego = capsulas::falta_juego(&capsula, &self.estado.juegos);
        self.mirada = Some((ruta, capsula.clone()));
        let (mias, juegos) = (&self.estado.capsulas, &self.estado.juegos);
        // El de una cápsula se reconoce por el nombre.
        let suyos = juegos.iter().filter(|j| j.nombre == capsula.nombre);
        let para = |j: &Juego| {
            let suya = mias.iter().find(|c| Some(&c.id) == j.capsula.as_ref());
            let otra = suya.filter(|c| c.id != capsula.id);
            ParaJuego {
                juego: j.nombre.clone(),
                quita: otra.map(|c| c.nombre.clone()),
            }
        };
        Ok(Respuesta::Capsula {
            ya_la_tengo: self.estado.capsulas.contains(&capsula),
            juegos: suyos.map(para).collect(),
            capsula,
        })
    }

    /// Se la ofrezco a todos. Cada quien tarda lo suyo en decir que sí.
    pub(crate) fn compartir_capsula(&mut self) -> Resultado {
        let gente = match &self.estado.sala {
            None => return falla(Codigo::SalaCerrada),
            Some(s) => s.gente.iter().map(|m| m.id).collect::<Vec<Id>>(),
        };
        let Some(reparto) = self.reparto() else {
            return interno("aquí no hay una cápsula que compartir");
        };
        if !std::mem::replace(&mut reparto.ofrecida, true) {
            for (i, id) in gente.into_iter().enumerate() {
                self.dentro_de(2_500 + 1_500 * i as u64, Accion::Instala(id));
            }
        }
        HECHO
    }

    /// Instala la que se miró, no lo que haya ahora en el archivo. Sin ruta, la que me ofrecen.
    pub(crate) fn instalar_capsula(&mut self, ruta: Option<&Path>) -> Resultado {
        let Some((_, nueva)) = self.mirada.clone().filter(|m| m.0.as_deref() == ruta) else {
            return interno("esa cápsula no se ha mirado");
        };
        if self
            .estado
            .capsulas
            .iter()
            .any(|c| c.id == nueva.id && c.incluida)
        {
            return Err(Problema::con(
                Codigo::CapsulaNoSirve,
                "ya viene con Burbuja",
            ));
        }
        // La lista va por id: la que reemplaza a otra queda en su lugar.
        match self.estado.capsulas.iter_mut().find(|c| c.id == nueva.id) {
            Some(mia) => *mia = nueva,
            None => self.estado.capsulas.push(nueva),
        }
        HECHO
    }

    pub(crate) fn quitar_capsula(&mut self, id: &str) -> Resultado {
        match self.estado.capsulas.iter().find(|c| c.id == id) {
            None => interno("esa cápsula no está instalada"),
            Some(c) if c.incluida => interno("las que vienen con Burbuja no se quitan"),
            Some(_) => {
                // Un invitado que la quita sigue en la burbuja, y la de la burbuja no cambia.
                let mia = self.estado.sala.as_ref().filter(|s| s.soy_anfitrion);
                if mia
                    .and_then(|s| s.capsula.as_ref())
                    .is_some_and(|c| c.id == id)
                {
                    self.soltar_capsula();
                }
                self.estado.capsulas.retain(|c| c.id != id);
                HECHO
            }
        }
    }

    pub(crate) fn mirar_programa(&self, id: &str, programa: &Path) -> Resultado {
        let suyas = self.estado.capsulas.iter().filter(|c| c.id == id);
        let linea = suyas.flat_map(|c| &c.permisos).find_map(|p| match p {
            Permiso::AbrirPrograma { linea, .. } => Some(linea.as_deref().unwrap_or_default()),
            _ => None,
        });
        let Some(linea) = linea else {
            return Err(Problema::con(
                Codigo::CapsulaNoSirve,
                "no enciende un programa",
            ));
        };
        let linea = linea.replace("{my_ip}", &Self::ip(1).to_string());
        let orden = format!("\"{}\" {linea}", programa.display());
        Ok(Respuesta::Programa { orden })
    }

    pub(crate) fn usar_capsula(&mut self, id: &str, programa: Option<PathBuf>) -> Resultado {
        let Some(sala) = &self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if !sala.soy_anfitrion {
            return interno("la cápsula la pone quien abrió la burbuja");
        }
        let mut mios = self.estado.juegos.iter();
        let suyo = mios.find(|j| j.capsula.as_deref() == Some(id));
        // El que eligió la persona se queda, si no se sabe que la cápsula es de otro.
        let suelto = sala.juego.is_none() || self.juego_de_capsula || suyo.is_some();
        let suyo = suyo.map(|j| j.nombre.clone());
        let puesto = sala.juego.as_ref().map(|j| j.nombre.clone());
        let Some(capsula) = self.estado.capsulas.iter_mut().find(|c| c.id == id) else {
            return Err(Problema::con(Codigo::CapsulaNoSirve, "no está instalada"));
        };
        if capsula.clase == ClaseCapsula::Programa {
            capsula.programa = programa.or(capsula.programa.take());
            if capsula.programa.is_none() {
                return Err(Problema::con(
                    Codigo::CapsulaNoSirve,
                    "falta elegir el programa",
                ));
            }
        }
        let nombre = suyo.unwrap_or_else(|| capsula.nombre.clone());
        if suelto && puesto.as_ref() != Some(&nombre) {
            self.juego_de_sala(&nombre);
            self.juego_de_capsula = true;
        }
        self.poner_capsula(id);
        HECHO
    }

    fn poner_capsula(&mut self, id: &str) {
        let Some(capsula) = self.estado.capsulas.iter().find(|c| c.id == id) else {
            return;
        };
        let (capsula, encender) = (capsula.clone(), capsula.clase != ClaseCapsula::Receta);
        self.agenda.olvidar(Accion::de_capsula);
        self.poner_en_sala(capsula);
        if encender {
            self.dentro_de(1_500, Accion::ServidorListo);
        }
    }

    pub(crate) fn soltar_capsula(&mut self) {
        self.agenda.olvidar(Accion::de_capsula);
        self.capsula = None;
        if let Some(sala) = &mut self.estado.sala {
            sala.capsula = None;
            if let Some(j) = &mut sala.juego {
                j.capsula = None;
            }
        }
        // El que puso ella se va con ella.
        if std::mem::take(&mut self.juego_de_capsula) {
            let _ = self.quitar_juego();
        }
    }
}

const LINEA_DE_ATAJO: &str = "-lan -perfil \"Noche de carreras\" -sinintro";

fn es_atajo(ruta: &Path) -> bool {
    let extension = ruta.extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| ["lnk", "desktop"].iter().any(|a| e.eq_ignore_ascii_case(a)))
}

/// No abre el archivo: con que exista y se llame como una cápsula, inventa lo que traería.
fn leer_capsula(ruta: &Path, en: bool) -> Result<Capsula, Problema> {
    let nombre = ruta
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let corte = nombre.len().saturating_sub(".burbuja".len());
    let stem = nombre
        .split_at_checked(corte)
        .filter(|(_, fin)| fin.eq_ignore_ascii_case(".burbuja"))
        .map(|(stem, _)| stem)
        .or_else(|| (nombre == "capsule.toml").then_some("capsule"));
    let Some(stem) = stem.filter(|s| !s.is_empty() && ruta.is_file()) else {
        return Err(Problema::con(
            Codigo::CapsulaNoSirve,
            "no es un archivo .burbuja",
        ));
    };
    let stem = limpiar(stem, 40);
    // Con el nombre o el id de una de las de ejemplo, es ella: así se ve cada clase de permiso.
    let mut todas = capsulas::todas(en).into_iter();
    if let Some(c) = todas.find(|c| c.nombre == stem || c.id == stem) {
        return Ok(Capsula {
            incluida: false,
            ..c
        });
    }
    let resumen = if en {
        "Starts a sample server on your PC."
    } else {
        "Enciende un servidor de ejemplo en tu PC."
    };
    let corre = Some(Permiso::CodigoEncerrado);
    Ok(capsulas::capsula(
        &stem,
        resumen,
        &["udp/27900"],
        corre,
        &[],
    ))
}
