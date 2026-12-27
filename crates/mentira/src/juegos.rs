//! Las órdenes sobre juegos y cápsulas.
use crate::{
    agenda::Accion,
    datos,
    mundo::Mundo,
    ordenes::{HECHO, falla, interno, limpiar},
};
use comun::{
    Id,
    api::{Capsula, ClaseCapsula, Codigo, Origen, Permiso, Problema, Respuesta, Resultado},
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
        let juego = datos::juego(&nombre, Origen::Mano);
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
        (sala.juego, sala.listo) = (None, false);
        for m in &mut sala.gente {
            (m.listo, m.jugando) = (false, false);
        }
        self.agenda.olvidar(Accion::de_partida);
        self.juego_de_capsula = false;
        self.soltar_capsula();
        HECHO
    }

    pub(crate) fn jugar(&mut self) -> Resultado {
        let Some(sala) = &self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        let Some(juego) = &sala.juego else {
            return interno("no hay juego elegido");
        };
        if juego.mio.is_none() {
            return falla(Codigo::JuegoNoEsta);
        }
        // Ya se está abriendo: no se lanza dos veces.
        if juego.abriendo {
            return HECHO;
        }
        if sala.soy_anfitrion && !juego.en_marcha {
            self.a_jugar();
        }
        if let Some(j) = self.estado.sala.as_mut().and_then(|s| s.juego.as_mut()) {
            j.abriendo = !j.abierto;
        }
        self.dentro_de(1_200, Accion::AbrirJuego);
        HECHO
    }

    pub(crate) fn mirar_capsula(&mut self, ruta: PathBuf) -> Resultado {
        let capsula = leer_capsula(&ruta, self.en_ingles())?;
        self.mirada = Some((ruta, capsula.clone()));
        Ok(Respuesta::Capsula {
            ya_la_tengo: self.estado.capsulas.contains(&capsula),
            capsula,
        })
    }

    /// Instala la que se miró, no lo que haya ahora en el archivo.
    pub(crate) fn instalar_capsula(&mut self, ruta: &Path) -> Resultado {
        let Some((_, nueva)) = self.mirada.clone().filter(|m| m.0 == ruta) else {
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
        self.estado.capsulas.retain(|c| c.id != nueva.id);
        self.estado.capsulas.push(nueva);
        HECHO
    }

    pub(crate) fn quitar_capsula(&mut self, id: &str) -> Resultado {
        match self.estado.capsulas.iter().find(|c| c.id == id) {
            None => interno("esa cápsula no está instalada"),
            Some(c) if c.incluida => interno("las que vienen con Burbuja no se quitan"),
            Some(_) => {
                if self
                    .estado
                    .sala
                    .as_ref()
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
        match self.estado.capsulas.iter().find(|c| c.id == id) {
            Some(c) if c.clase == ClaseCapsula::Programa => Ok(Respuesta::Programa {
                orden: format!("\"{}\" --host 192.168.213.1", programa.display()),
            }),
            _ => Err(Problema::con(
                Codigo::CapsulaNoSirve,
                "no enciende un programa",
            )),
        }
    }

    pub(crate) fn usar_capsula(&mut self, id: &str, programa: Option<PathBuf>) -> Resultado {
        let Some(sala) = &self.estado.sala else {
            return falla(Codigo::SalaCerrada);
        };
        if !sala.soy_anfitrion {
            return interno("la cápsula la pone quien abrió la burbuja");
        }
        let suelto = sala.juego.is_none() || self.juego_de_capsula;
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
        let nombre = capsula.nombre.clone();
        if suelto && puesto.as_ref() != Some(&nombre) {
            self.juego_de_sala(&nombre);
            self.juego_de_capsula = true;
        }
        self.poner_capsula(id);
        HECHO
    }

    fn poner_capsula(&mut self, id: &str) {
        let puesta = self.capsula_de_sala(id);
        let encender = puesta.as_ref().is_some_and(|c| c.servidor.is_some());
        if let Some(sala) = &mut self.estado.sala {
            sala.capsula = puesta;
            if let Some(j) = &mut sala.juego {
                j.capsula = Some(id.into());
            }
        }
        if encender {
            self.dentro_de(1_500, Accion::ServidorListo);
        }
    }

    pub(crate) fn soltar_capsula(&mut self) {
        self.agenda.olvidar(|a| matches!(a, Accion::ServidorListo));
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
        .or_else(|| (nombre == "capsula.toml").then_some("capsula"));
    let Some(stem) = stem.filter(|s| !s.is_empty() && ruta.is_file()) else {
        return Err(Problema::con(
            Codigo::CapsulaNoSirve,
            "no es un archivo .burbuja",
        ));
    };
    let stem = limpiar(stem, 40);
    // Con el nombre de una de las de siempre, pide lo mismo que ella: así se ve cada clase de permiso.
    if let Some(c) = datos::capsulas(en).into_iter().find(|c| c.nombre == stem) {
        return Ok(Capsula {
            incluida: false,
            ..c
        });
    }
    Ok(Capsula {
        id: datos::clave(&stem),
        nombre: stem,
        autor: "Comunidad de ejemplo".into(),
        version: "1.0.0".into(),
        resumen: if en {
            "Starts a sample server on your PC."
        } else {
            "Enciende un servidor de ejemplo en tu PC."
        }
        .into(),
        clase: ClaseCapsula::Servidor,
        permisos: vec![
            Permiso::Escuchar {
                puertos: vec!["udp/27900".into()],
            },
            Permiso::CodigoEncerrado,
        ],
        incluida: false,
        programa: None,
    })
}
