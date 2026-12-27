//! `capsula.toml` ya comprobado. Lo que hay en un [`Manifiesto`] cumple docs/capsulas.md.
use crate::{
    DatosSala, Falla, Puerto, Resultado, Texto, puerto::siempre_cerrado, tabla::Tabla,
    texto::marcadores_validos,
};
use comun::{
    api::{Capsula, ClaseCapsula, Idioma, Paso, Permiso},
    paquete::PUERTO_SALUDO,
};
use std::{collections::BTreeMap, net::Ipv4Addr};

mod programa;
use programa::leer_programa;
pub use programa::{FichaPrograma, Interprete};

pub const FORMATO: i64 = 1;

#[derive(Clone, Debug)]
pub struct Manifiesto {
    pub id: String,
    pub nombre: String,
    pub autor: String,
    pub version: String,
    pub licencia: String,
    pub resumen: Texto,
    /// Nombres de archivo del juego, sin carpeta.
    pub ejecutables: Vec<String>,
    pub steam: Vec<u32>,
    pub puertos: Vec<Puerto>,
    /// Grupos de multidifusión que la tarjeta debe llevar.
    pub grupos: Vec<Ipv4Addr>,
    lanzar_anfitrion: Vec<String>,
    lanzar_invitado: Vec<String>,
    pasos: Vec<PasoEscrito>,
    pub clase: Clase,
}

#[derive(Clone, Debug)]
pub enum Clase {
    Receta,
    Servidor(FichaServidor),
    Programa(FichaPrograma),
}

#[derive(Clone, Debug)]
pub struct FichaServidor {
    pub archivo: String,
    pub escucha: Vec<Puerto>,
    pub memoria_mb: u32,
}

#[derive(Clone, Debug)]
struct PasoEscrito {
    anfitrion: bool,
    invitado: bool,
    texto: Texto,
    copiar: Option<String>,
}

impl Manifiesto {
    pub fn leer(toml: &str) -> Resultado<Self> {
        let datos: toml::Table = toml.parse().map_err(|e: toml::de::Error| {
            let linea = e.span().map_or(1, |s| {
                toml.as_bytes()
                    .iter()
                    .take(s.start)
                    .filter(|b| **b == b'\n')
                    .count()
                    + 1
            });
            Falla::nueva(
                "capsula.toml",
                format!("línea {linea}: no está bien escrito ({})", e.message()),
                format!("line {linea}: not valid TOML ({})", e.message()),
            )
        })?;
        let t = Tabla::raiz(&datos);
        // El formato va primero: una cápsula de una versión futura tendrá campos que aquí parecerían errores.
        match t.entero("formato")? {
            Some(FORMATO) => {}
            None => return Err(t.falta("formato")),
            Some(n) => {
                return Err(Falla::nueva(
                    "formato",
                    format!(
                        "esta versión de Burbuja solo entiende el formato {FORMATO}, no el {n}"
                    ),
                    format!("this version of Burbuja only reads format {FORMATO}, not {n}"),
                ));
            }
        }
        t.solo(&[
            "formato", "id", "nombre", "autor", "version", "licencia", "clase", "resumen", "juego",
            "red", "lanzar", "pasos", "servidor", "programa",
        ])?;

        let version = t.obligatorio("version", 20)?;
        if !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
        {
            return Err(Falla::nueva(
                "version",
                "solo letras, números, puntos y guiones, como 1.0.0",
                "only letters, digits, dots and hyphens, like 1.0.0",
            ));
        }
        let (mut ejecutables, mut steam) = (Vec::new(), Vec::new());
        if let Some(j) = t.tabla("juego")? {
            j.solo(&["ejecutables", "steam"])?;
            for (campo, s) in j.textos("ejecutables", 20, 100)? {
                nombre_de_archivo(&campo, s)?;
                ejecutables.push(s.to_string());
            }
            for (campo, v) in j.lista("steam", 20)? {
                let n = v
                    .as_integer()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0);
                steam.push(n.ok_or_else(|| {
                    Falla::nueva(
                        campo,
                        "debe ser un número de aplicación de Steam, sin comillas",
                        "must be a Steam app number, without quotes",
                    )
                })?);
            }
        }
        let (mut puertos, mut grupos) = (Vec::new(), Vec::new());
        if let Some(r) = t.tabla("red")? {
            r.solo(&["puertos", "grupos"])?;
            puertos = leer_puertos(&r, "puertos", 32)?;
            for (campo, s) in r.textos("grupos", 8, 15)? {
                grupos.push(leer_grupo(campo, s)?);
            }
        }
        let (mut lanzar_anfitrion, mut lanzar_invitado) = (Vec::new(), Vec::new());
        if let Some(l) = t.tabla("lanzar")? {
            l.solo(&["anfitrion", "invitado"])?;
            lanzar_anfitrion = leer_argumentos(&l, "anfitrion")?;
            lanzar_invitado = leer_argumentos(&l, "invitado")?;
        }
        let pasos = t
            .lista("pasos", 30)?
            .map(|(campo, v)| leer_paso(campo, v))
            .collect::<Resultado<Vec<_>>>()?;
        Ok(Manifiesto {
            id: leer_id(t.obligatorio("id", 40)?)?,
            nombre: t.obligatorio("nombre", 60)?.into(),
            autor: t.obligatorio("autor", 60)?.into(),
            version: version.into(),
            licencia: t.obligatorio("licencia", 40)?.into(),
            resumen: leer_texto(
                &t.tabla("resumen")?.ok_or_else(|| t.falta("resumen"))?,
                &[],
                400,
            )?,
            ejecutables,
            steam,
            puertos,
            grupos,
            lanzar_anfitrion,
            lanzar_invitado,
            pasos,
            clase: leer_clase(&t)?,
        })
    }

    pub fn clase_api(&self) -> ClaseCapsula {
        match self.clase {
            Clase::Receta => ClaseCapsula::Receta,
            Clase::Servidor(_) => ClaseCapsula::Servidor,
            Clase::Programa(_) => ClaseCapsula::Programa,
        }
    }

    pub fn para_mostrar(&self, idioma: Idioma, incluida: bool) -> Capsula {
        let mut puertos = self.puertos.clone();
        let mut permisos = Vec::new();
        match &self.clase {
            Clase::Receta => {}
            Clase::Servidor(s) => {
                puertos.extend(&s.escucha);
                permisos.push(Permiso::CodigoEncerrado);
            }
            Clase::Programa(p) => permisos.push(Permiso::AbrirPrograma {
                nombre: p.nombre.en(idioma).into(),
                busca: p.busca.clone(),
                linea: Some(p.argumentos.join(" ")).filter(|l| !l.is_empty()),
            }),
        }
        let mut lineas: Vec<_> = [&self.lanzar_anfitrion, &self.lanzar_invitado]
            .into_iter()
            .filter(|l| !l.is_empty())
            .map(|l| l.join(" "))
            .collect();
        lineas.dedup();
        if !lineas.is_empty() {
            permisos.push(Permiso::Argumentos { lineas });
        }
        puertos.sort_by_key(|p| (p.numero, p.udp));
        puertos.dedup();
        if !puertos.is_empty() {
            permisos.insert(
                0,
                Permiso::Escuchar {
                    puertos: puertos.iter().map(Puerto::to_string).collect(),
                },
            );
        }
        Capsula {
            id: self.id.clone(),
            nombre: self.nombre.clone(),
            autor: self.autor.clone(),
            version: self.version.clone(),
            resumen: self.resumen.en(idioma).into(),
            clase: self.clase_api(),
            permisos,
            incluida,
            programa: None,
        }
    }

    /// Qué hacer en el juego, según me toque abrir la partida o entrar a ella.
    pub fn pasos(&self, sala: &DatosSala, idioma: Idioma) -> Vec<Paso> {
        self.pasos
            .iter()
            .filter(|p| {
                if sala.soy_anfitrion {
                    p.anfitrion
                } else {
                    p.invitado
                }
            })
            .map(|p| Paso {
                texto: sala.llenar(p.texto.en(idioma)),
                copiar: p.copiar.as_deref().map(|c| sala.llenar(c)),
            })
            .collect()
    }

    /// Argumentos extra para abrir el juego, uno por elemento: no pasan por una terminal.
    pub fn argumentos(&self, sala: &DatosSala) -> Vec<String> {
        let lista = if sala.soy_anfitrion {
            &self.lanzar_anfitrion
        } else {
            &self.lanzar_invitado
        };
        lista.iter().map(|a| sala.llenar_argumento(a)).collect()
    }

    /// Al abrir el juego, un invitado queda en la partida del anfitrión: sus argumentos llevan la dirección.
    pub fn entra_directo(&self) -> bool {
        self.lanzar_invitado
            .iter()
            .any(|a| a.contains("{ip_anfitrion}"))
    }
}

fn leer_id(id: &str) -> Resultado<String> {
    let bien = id.len() >= 2
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-');
    if !bien {
        return Err(Falla::nueva(
            "id",
            "de 2 a 40 letras minúsculas sin acento, números o guiones, sin guion en las orillas",
            "2 to 40 lowercase letters, digits or hyphens, not starting or ending with a hyphen",
        ));
    }
    if reservado_en_windows(id) {
        return Err(Falla::nueva(
            "id",
            "Windows reserva ese nombre; elige otro",
            "that name is reserved by Windows; pick another",
        ));
    }
    Ok(id.into())
}

/// `CON`, `nul.txt`, `COM1`…: en Windows no son archivos sino aparatos, en cualquier carpeta y con cualquier extensión.
pub(crate) fn reservado_en_windows(nombre: &str) -> bool {
    let base = nombre
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_lowercase();
    match base.as_str() {
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$" => true,
        b => {
            b.len() == 4
                && (b.starts_with("com") || b.starts_with("lpt"))
                && b.as_bytes()[3].is_ascii_digit()
        }
    }
}

fn nombre_de_archivo(campo: &str, s: &str) -> Resultado<()> {
    if s.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || s.ends_with(['.', ' '])
        || s.starts_with('.')
        || reservado_en_windows(s)
    {
        return Err(Falla::nueva(
            campo,
            "debe ser solo el nombre del archivo, como Juego.exe",
            "must be just the file name, like Game.exe",
        ));
    }
    Ok(())
}

fn leer_puertos(t: &Tabla, clave: &str, tope: usize) -> Resultado<Vec<Puerto>> {
    let mut v: Vec<Puerto> = Vec::new();
    for (campo, s) in t.textos(clave, tope, 20)? {
        let p: Puerto = s.parse().map_err(|()| {
            Falla::nueva(
                campo.clone(),
                "se escribe udp/50001 o tcp/3074",
                "must look like udp/50001 or tcp/3074",
            )
        })?;
        if siempre_cerrado(p.numero) {
            return Err(Falla::nueva(
                campo,
                format!("el escudo nunca abre el puerto {}", p.numero),
                format!("the shield never opens port {}", p.numero),
            ));
        }
        if p.udp && p.numero == PUERTO_SALUDO {
            return Err(Falla::nueva(
                campo,
                format!("{p} es de Burbuja"),
                format!("{p} belongs to Burbuja"),
            ));
        }
        if v.contains(&p) {
            return Err(Falla::nueva(
                campo,
                format!("{p} está repetido"),
                format!("{p} is repeated"),
            ));
        }
        v.push(p);
    }
    Ok(v)
}

fn leer_grupo(campo: String, s: &str) -> Resultado<Ipv4Addr> {
    let ip = s.parse::<Ipv4Addr>().ok().filter(Ipv4Addr::is_multicast);
    let ip = ip.ok_or_else(|| {
        Falla::nueva(
            campo.clone(),
            "debe ser una dirección de multidifusión, como 224.0.2.60",
            "must be a multicast address, like 224.0.2.60",
        )
    })?;
    // 224.0.0.x es del propio sistema (mDNS, LLMNR, enrutadores) y 239.255.255.250 es SSDP: contarían qué aparatos hay en la casa.
    if ip.octets()[..3] == [224, 0, 0] || ip == Ipv4Addr::new(239, 255, 255, 250) {
        return Err(Falla::nueva(
            campo,
            "ese grupo es del sistema, no de un juego",
            "that group belongs to the system, not to a game",
        ));
    }
    Ok(ip)
}

fn leer_argumentos(t: &Tabla, clave: &str) -> Resultado<Vec<String>> {
    t.textos(clave, 30, 300)?
        .into_iter()
        .map(|(campo, s)| {
            marcadores_validos(&campo, s)?;
            Ok(s.to_string())
        })
        .collect()
}

/// Una tabla de idiomas. `otras` son las llaves de la misma tabla que no son idiomas.
fn leer_texto(t: &Tabla, otras: &[&str], tope: usize) -> Resultado<Texto> {
    let mut idiomas = BTreeMap::new();
    for clave in t.claves().filter(|c| !otras.contains(c)) {
        if clave.len() != 2 || !clave.bytes().all(|b| b.is_ascii_lowercase()) {
            let clave: String = clave.chars().take(40).collect();
            return Err(Falla::nueva(
                t.campo(&clave),
                "no se conoce este campo; los idiomas llevan dos letras, como es o en",
                "unknown field; languages use two letters, like es or en",
            ));
        }
        idiomas.insert(clave.to_string(), t.obligatorio(clave, tope)?.to_string());
    }
    if !idiomas.contains_key("es") {
        return Err(t.falta("es"));
    }
    Ok(Texto(idiomas))
}

fn leer_paso(campo: String, v: &toml::Value) -> Resultado<PasoEscrito> {
    let t = Tabla::de(campo, v)?;
    let (anfitrion, invitado) = match t.obligatorio("quien", 20)? {
        "anfitrion" => (true, false),
        "invitado" => (false, true),
        "todos" => (true, true),
        _ => {
            return Err(Falla::nueva(
                t.campo("quien"),
                "debe ser anfitrion, invitado o todos",
                "must be anfitrion, invitado or todos",
            ));
        }
    };
    let texto = leer_texto(&t, &["quien", "copiar"], 400)?;
    for (idioma, s) in texto.todos() {
        marcadores_validos(&t.campo(idioma), s)?;
    }
    let copiar = t.opcional("copiar", 200)?;
    if let Some(c) = copiar {
        marcadores_validos(&t.campo("copiar"), c)?;
    }
    Ok(PasoEscrito {
        anfitrion,
        invitado,
        texto,
        copiar: copiar.map(String::from),
    })
}

fn leer_clase(t: &Tabla) -> Resultado<Clase> {
    let clase = t.obligatorio("clase", 20)?;
    for (seccion, de) in [("servidor", "servidor"), ("programa", "programa")] {
        if t.tiene(seccion) && clase != de {
            return Err(Falla::nueva(
                seccion,
                format!("esta sección solo va con clase = \"{de}\""),
                format!("this section only goes with clase = \"{de}\""),
            ));
        }
    }
    match clase {
        "receta" => Ok(Clase::Receta),
        "servidor" => leer_servidor(&t.tabla("servidor")?.ok_or_else(|| t.falta("servidor"))?)
            .map(Clase::Servidor),
        "programa" => leer_programa(&t.tabla("programa")?.ok_or_else(|| t.falta("programa"))?)
            .map(Clase::Programa),
        _ => Err(Falla::nueva(
            "clase",
            "debe ser receta, servidor o programa",
            "must be receta, servidor or programa",
        )),
    }
}

fn leer_servidor(s: &Tabla) -> Resultado<FichaServidor> {
    s.solo(&["archivo", "escucha", "memoria_mb"])?;
    let archivo = s.obligatorio("archivo", 100)?;
    if !archivo.ends_with(".js") {
        return Err(Falla::nueva(
            s.campo("archivo"),
            "debe ser un archivo .js de la cápsula",
            "must be a .js file inside the capsule",
        ));
    }
    let escucha = leer_puertos(s, "escucha", 16)?;
    if escucha.is_empty() {
        return Err(Falla::nueva(
            s.campo("escucha"),
            "hace falta al menos un puerto",
            "at least one port is needed",
        ));
    }
    let memoria_mb = match s.entero("memoria_mb")? {
        None => 64,
        Some(n @ 16..=256) => n as u32,
        Some(_) => {
            return Err(Falla::nueva(
                s.campo("memoria_mb"),
                "debe estar entre 16 y 256",
                "must be between 16 and 256",
            ));
        }
    };
    Ok(FichaServidor {
        archivo: archivo.into(),
        escucha,
        memoria_mb,
    })
}

/// El guion que dice el manifiesto viene en la cápsula y se puede leer como texto.
pub(crate) fn comprobar_guion(ficha: &FichaServidor, datos: Option<&Vec<u8>>) -> Resultado<()> {
    let guion = datos.ok_or_else(|| {
        Falla::nueva(
            "servidor.archivo",
            format!("la cápsula no trae {}", ficha.archivo),
            format!("the capsule has no {}", ficha.archivo),
        )
    })?;
    match std::str::from_utf8(guion) {
        Ok(s) if !s.trim().is_empty() => Ok(()),
        Ok(_) => Err(Falla::nueva(&ficha.archivo, "está vacío", "is empty")),
        Err(_) => Err(Falla::nueva(
            &ficha.archivo,
            "debe estar guardado como UTF-8",
            "must be saved as UTF-8",
        )),
    }
}

#[cfg(test)]
#[path = "manifiesto_pruebas.rs"]
mod pruebas;
