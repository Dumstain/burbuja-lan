//! `capsule.toml` ya comprobado. Lo que hay en un [`Manifiesto`] cumple docs/capsulas.md.
use crate::{
    DatosSala, Falla, Puerto, Resultado, Texto, puerto::siempre_cerrado, tabla::Tabla,
    texto::marcadores_validos,
};
use comun::{
    api::{Capsula, ClaseCapsula, Emulador, Idioma, Paso, Permiso},
    paquete::PUERTO_SALUDO,
};
use std::{collections::BTreeMap, net::Ipv4Addr, path::Path};

mod programa;
use programa::leer_programa;
pub use programa::{FichaPrograma, Interprete};

/// El 2 es el 1 más `launch.assist` y `steps.by_hand`.
const FORMATOS: std::ops::RangeInclusive<i64> = 1..=2;
/// Lo que se puede escribir en `launch.assist`.
const ASISTENCIAS: [(&str, Emulador); 1] = [("dolphin-netplay", Emulador::Dolphin)];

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
    /// Burbuja maneja ese emulador, y es quien escribe sus argumentos: aquí no viene ninguno.
    pub asistencia: Option<Emulador>,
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
    a_mano: bool,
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
                "capsule.toml",
                format!("línea {linea}: no está bien escrito ({})", e.message()),
                format!("line {linea}: not valid TOML ({})", e.message()),
            )
        })?;
        let t = Tabla::raiz(&datos);
        // El formato va primero: una cápsula de una versión futura tendrá campos que aquí parecerían errores.
        let formato = t.entero("format")?.ok_or_else(|| t.falta("format"))?;
        if !FORMATOS.contains(&formato) {
            return Err(Falla::nueva(
                "format",
                format!(
                    "esta versión de Burbuja solo entiende los formatos 1 y 2, no el {formato}"
                ),
                format!("this version of Burbuja only reads formats 1 and 2, not {formato}"),
            ));
        }
        t.solo(&[
            "format", "id", "name", "author", "version", "license", "kind", "summary", "game",
            "network", "launch", "steps", "server", "program",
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
        if let Some(j) = t.tabla("game")? {
            j.solo(&["executables", "steam"])?;
            for (campo, s) in j.textos("executables", 20, 100)? {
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
        if let Some(r) = t.tabla("network")? {
            r.solo(&["ports", "multicast"])?;
            puertos = leer_puertos(&r, "ports", 32)?;
            for (campo, s) in r.textos("multicast", 8, 15)? {
                grupos.push(leer_grupo(campo, s)?);
            }
        }
        let clase = leer_clase(&t)?;
        let (mut lanzar_anfitrion, mut lanzar_invitado) = (Vec::new(), Vec::new());
        let mut asistencia = None;
        if let Some(l) = t.tabla("launch")? {
            l.solo(&["host", "guest", "assist"])?;
            asistencia = leer_asistencia(&l, formato, &clase)?;
            if let Some(e) = asistencia {
                es_del_emulador(e, &ejecutables, &steam)?;
            }
            lanzar_anfitrion = leer_argumentos(&l, "host")?;
            lanzar_invitado = leer_argumentos(&l, "guest")?;
        }
        let pasos = t
            .lista("steps", 30)?
            .map(|(campo, v)| leer_paso(campo, v, asistencia.is_some()))
            .collect::<Resultado<Vec<_>>>()?;
        Ok(Manifiesto {
            id: leer_id(t.obligatorio("id", 40)?)?,
            nombre: t.obligatorio("name", 60)?.into(),
            autor: t.obligatorio("author", 60)?.into(),
            version: version.into(),
            licencia: t.obligatorio("license", 40)?.into(),
            resumen: leer_idiomas(&t, "summary", 400)?,
            ejecutables,
            steam,
            puertos,
            grupos,
            lanzar_anfitrion,
            lanzar_invitado,
            asistencia,
            pasos,
            clase,
        })
    }

    /// Si dice cuál es su juego.
    pub fn dice_su_juego(&self) -> bool {
        !self.steam.is_empty() || !self.ejecutables.is_empty()
    }

    /// Si el número de Steam de un juego es el del suyo.
    pub fn es_su_numero(&self, steam: Option<u32>) -> bool {
        steam.is_some_and(|n| self.steam.contains(&n))
    }

    /// Si el programa de un juego se llama como el del suyo, sin distinguir mayúsculas.
    pub fn es_su_programa(&self, programa: Option<&Path>) -> bool {
        let Some(archivo) = programa.and_then(Path::file_name) else {
            return false;
        };
        let archivo = archivo.to_string_lossy();
        let igual = |e: &String| minusculas(e).eq(minusculas(&archivo));
        self.ejecutables.iter().any(igual)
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
        permisos.extend(self.asistencia.map(Permiso::Manejar));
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
            directa: self.entra_directo(),
            falta_juego: false,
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
                a_mano: p.a_mano,
            })
            .collect()
    }

    /// Argumentos extra para abrir el juego, uno por elemento: no pasan por una terminal. Con [`Manifiesto::asistencia`] no hay.
    pub fn argumentos(&self, sala: &DatosSala) -> Vec<String> {
        let lista = if sala.soy_anfitrion {
            &self.lanzar_anfitrion
        } else {
            &self.lanzar_invitado
        };
        lista.iter().map(|a| sala.llenar_argumento(a)).collect()
    }

    /// Quien aloja lo es desde que abre su juego. Si la partida la lleva un servidor, da igual cuándo lo abra.
    pub fn aloja_al_abrir(&self) -> bool {
        let se_le_dice = !self.lanzar_anfitrion.is_empty() || self.asistencia.is_some();
        matches!(self.clase, Clase::Receta) && se_le_dice
    }

    /// Al abrir el juego, un invitado queda en la partida del anfitrión: sus argumentos llevan la dirección, o lo mete Burbuja.
    pub fn entra_directo(&self) -> bool {
        self.asistencia.is_some() || self.lanzar_invitado.iter().any(|a| a.contains("{host_ip}"))
    }
}

fn minusculas(s: &str) -> impl Iterator<Item = char> {
    s.chars().flat_map(char::to_lowercase)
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
                format!("el Escudo nunca abre el puerto {}", p.numero),
                format!("the Shield never opens port {}", p.numero),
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

fn leer_asistencia(t: &Tabla, formato: i64, clase: &Clase) -> Resultado<Option<Emulador>> {
    let Some(nombre) = t.opcional("assist", 40)? else {
        return Ok(None);
    };
    let campo = t.campo("assist");
    if formato < 2 {
        return Err(Falla::nueva(
            campo,
            "necesita format = 2",
            "needs format = 2",
        ));
    }
    if !matches!(clase, Clase::Receta) {
        return Err(Falla::nueva(
            campo,
            "solo va con kind = \"recipe\"",
            "only goes with kind = \"recipe\"",
        ));
    }
    if let Some(sobra) = ["host", "guest"].into_iter().find(|c| t.tiene(c)) {
        return Err(Falla::nueva(
            t.campo(sobra),
            "sobra: con assist, los argumentos los escribe Burbuja",
            "remove it: with assist, Burbuja writes the arguments",
        ));
    }
    match ASISTENCIAS.iter().find(|(n, _)| *n == nombre) {
        Some((_, emulador)) => Ok(Some(*emulador)),
        None => {
            let lista = ASISTENCIAS.map(|(n, _)| n).join(", ");
            Err(Falla::nueva(
                campo,
                format!("esta versión de Burbuja no conoce «{nombre}»; se puede usar {lista}"),
                format!("this version of Burbuja doesn't know \"{nombre}\"; you can use {lista}"),
            ))
        }
    }
}

/// Lo que Burbuja abre y toca es ese emulador, y no otro programa que diga la cápsula.
fn es_del_emulador(e: Emulador, ejecutables: &[String], steam: &[u32]) -> Resultado<()> {
    let suyos = e.programas();
    let suyo = |x: &String| suyos.iter().any(|s| s.eq_ignore_ascii_case(x));
    if steam.is_empty() && !ejecutables.is_empty() && ejecutables.iter().all(suyo) {
        return Ok(());
    }
    let lista = suyos.join(", ");
    Err(Falla::nueva(
        "game",
        format!(
            "con launch.assist, el juego es {}: solo lleva executables, y ahí se puede poner {lista}",
            e.nombre()
        ),
        format!(
            "with launch.assist the game is {}: use only executables, with any of {lista}",
            e.nombre()
        ),
    ))
}

/// `[summary]` o `name = { en = "…" }`: una tabla que solo lleva idiomas.
fn leer_idiomas(t: &Tabla, clave: &str, tope: usize) -> Resultado<Texto> {
    let suya = t.tabla(clave).map_err(|e| {
        Falla::nueva(
            e.campo,
            "lleva un texto por idioma, como { en = \"Hello\" }",
            "needs one text per language, like { en = \"Hello\" }",
        )
    })?;
    leer_texto(&suya.ok_or_else(|| t.falta(clave))?, &[], tope)
}

/// Una tabla de idiomas. `otras` son las llaves de la misma tabla que no son idiomas.
fn leer_texto(t: &Tabla, otras: &[&str], tope: usize) -> Resultado<Texto> {
    let mut idiomas = BTreeMap::new();
    for clave in t.claves().filter(|c| !otras.contains(c)) {
        // `sp` no es el código de ningún idioma: siempre es `es` mal escrito.
        if clave.len() != 2 || !clave.bytes().all(|b| b.is_ascii_lowercase()) || clave == "sp" {
            let clave: String = clave.chars().take(40).collect();
            return Err(Falla::nueva(
                t.campo(&clave),
                "no se conoce este campo; los idiomas llevan dos letras, como en o es",
                "unknown field; languages use two letters, like en or es",
            ));
        }
        idiomas.insert(clave.to_string(), t.obligatorio(clave, tope)?.to_string());
    }
    if !["en", "es"].iter().any(|i| idiomas.contains_key(*i)) {
        return Err(Falla::nueva(
            &t.ruta,
            "necesita su texto en inglés (en) o en español (es)",
            "needs its text in English (en) or in Spanish (es)",
        ));
    }
    Ok(Texto(idiomas))
}

fn leer_paso(campo: String, v: &toml::Value, asistida: bool) -> Resultado<PasoEscrito> {
    let t = Tabla::de(campo, v)?;
    let (anfitrion, invitado) = match t.obligatorio("who", 20)? {
        "host" => (true, false),
        "guest" => (false, true),
        "everyone" => (true, true),
        _ => {
            return Err(Falla::nueva(
                t.campo("who"),
                "debe ser host, guest o everyone",
                "must be host, guest or everyone",
            ));
        }
    };
    let texto = leer_texto(&t, &["who", "copy", "by_hand"], 400)?;
    for (idioma, s) in texto.todos() {
        marcadores_validos(&t.campo(idioma), s)?;
    }
    let copiar = t.opcional("copy", 200)?;
    if let Some(c) = copiar {
        marcadores_validos(&t.campo("copy"), c)?;
    }
    let a_mano = t.si_o_no("by_hand")?;
    if a_mano && !asistida {
        return Err(Falla::nueva(
            t.campo("by_hand"),
            "solo va con launch.assist",
            "only goes with launch.assist",
        ));
    }
    Ok(PasoEscrito {
        anfitrion,
        invitado,
        texto,
        copiar: copiar.map(String::from),
        a_mano,
    })
}

fn leer_clase(t: &Tabla) -> Resultado<Clase> {
    let clase = t.obligatorio("kind", 20)?;
    // Cada sección se llama como su clase.
    for seccion in ["server", "program"] {
        if t.tiene(seccion) && clase != seccion {
            return Err(Falla::nueva(
                seccion,
                format!("esta sección solo va con kind = \"{seccion}\""),
                format!("this section only goes with kind = \"{seccion}\""),
            ));
        }
    }
    match clase {
        "recipe" => Ok(Clase::Receta),
        "server" => leer_servidor(&t.tabla("server")?.ok_or_else(|| t.falta("server"))?)
            .map(Clase::Servidor),
        "program" => leer_programa(&t.tabla("program")?.ok_or_else(|| t.falta("program"))?)
            .map(Clase::Programa),
        _ => Err(Falla::nueva(
            "kind",
            "debe ser recipe, server o program",
            "must be recipe, server or program",
        )),
    }
}

fn leer_servidor(s: &Tabla) -> Resultado<FichaServidor> {
    s.solo(&["file", "listen", "memory_mb"])?;
    let archivo = s.obligatorio("file", 100)?;
    if !archivo.ends_with(".js") {
        return Err(Falla::nueva(
            s.campo("file"),
            "debe ser un archivo .js de la cápsula",
            "must be a .js file inside the capsule",
        ));
    }
    let escucha = leer_puertos(s, "listen", 16)?;
    if escucha.is_empty() {
        return Err(Falla::nueva(
            s.campo("listen"),
            "hace falta al menos un puerto",
            "at least one port is needed",
        ));
    }
    let memoria_mb = match s.entero("memory_mb")? {
        None => 64,
        Some(n @ 16..=256) => n as u32,
        Some(_) => {
            return Err(Falla::nueva(
                s.campo("memory_mb"),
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
            "server.file",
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
