//! Una cápsula en el disco: carpeta o `.burbuja`. Se lee entera a la memoria, con topes, antes de creerle nada.
use crate::{
    Clase, Falla, Manifiesto, Resultado,
    manifiesto::{comprobar_guion, reservado_en_windows},
};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Cursor, Read, Write},
    path::Path,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TOPE_COMPRIMIDA: u64 = 2 << 20;
const TOPE_ABIERTA: usize = 8 << 20;
const TOPE_ARCHIVOS: usize = 64;
const TOPE_NIVELES: usize = 2;
const TOPE_MANIFIESTO: usize = 64 << 10;
const MANIFIESTO: &str = "capsule.toml";
/// El del formato viejo, en español. Ya no se lee: solo se reconoce para decirlo.
const MANIFIESTO_VIEJO: &str = "capsula.toml";
/// Lo que tiene sentido en una cápsula. Todo lo demás (programas, instaladores, archivos de juegos) se rechaza.
const EXTENSIONES: [&str; 11] = [
    "toml", "js", "json", "md", "txt", "png", "jpg", "jpeg", "webp", "svg", "csv",
];

/// Una cápsula completa y comprobada.
#[derive(Clone, Debug)]
pub struct Paquete {
    pub manifiesto: Manifiesto,
    /// Ruta con `/` → contenido.
    archivos: BTreeMap<String, Vec<u8>>,
    huella: [u8; 32],
    huella_del_programa: Option<String>,
}

/// Lee y comprueba una carpeta con `capsule.toml` o un archivo `.burbuja`. No escribe nada.
pub fn leer(ruta: &Path) -> Resultado<Paquete> {
    let nombre = nombre_visible(ruta);
    let datos = fs::metadata(ruta).map_err(|e| no_se_pudo(&nombre, &e))?;
    if datos.is_dir() {
        return Paquete::nuevo(leer_carpeta(ruta)?);
    }
    if datos.len() > TOPE_COMPRIMIDA {
        return Err(pesada(&nombre));
    }
    let mut zip = Vec::new();
    File::open(ruta)
        .and_then(|f| f.take(TOPE_COMPRIMIDA + 1).read_to_end(&mut zip))
        .map_err(|e| no_se_pudo(&nombre, &e))?;
    leer_comprimida(&nombre, &zip)
}

/// Lo mismo con un `.burbuja` que ya está en la memoria.
pub(crate) fn leer_comprimida(nombre: &str, zip: &[u8]) -> Resultado<Paquete> {
    if zip.len() as u64 > TOPE_COMPRIMIDA {
        return Err(pesada(nombre));
    }
    Paquete::nuevo(leer_zip(nombre, zip)?)
}

impl Paquete {
    pub(crate) fn nuevo(archivos: BTreeMap<String, Vec<u8>>) -> Resultado<Self> {
        let toml = archivos.get(MANIFIESTO).ok_or_else(|| {
            if archivos.contains_key(MANIFIESTO_VIEJO) {
                return Falla::nueva(
                    MANIFIESTO_VIEJO,
                    "Es del formato viejo, en español. Pídele la versión nueva a quien la hizo",
                    "It uses the old Spanish format. Ask its author for the new version",
                );
            }
            Falla::nueva(
                MANIFIESTO,
                "la cápsula no trae este archivo",
                "the capsule does not have this file",
            )
        })?;
        if toml.len() > TOPE_MANIFIESTO {
            return Err(Falla::nueva(
                MANIFIESTO,
                "pesa más de 64 KB",
                "is larger than 64 KB",
            ));
        }
        let toml = std::str::from_utf8(toml).map_err(|_| {
            Falla::nueva(
                MANIFIESTO,
                "debe estar guardado como UTF-8",
                "must be saved as UTF-8",
            )
        })?;
        // Algunos editores de Windows guardan una marca invisible al principio.
        let manifiesto = Manifiesto::leer(toml.strip_prefix('\u{feff}').unwrap_or(toml))?;
        if let Clase::Servidor(s) = &manifiesto.clase {
            comprobar_guion(s, archivos.get(&s.archivo))?;
        }
        Ok(Paquete {
            huella: huella(&archivos),
            huella_del_programa: huella_del_programa(&manifiesto, &archivos),
            manifiesto,
            archivos,
        })
    }

    pub fn archivo(&self, ruta: &str) -> Option<&[u8]> {
        self.archivos.get(ruta).map(Vec::as_slice)
    }

    /// Traen exactamente lo mismo.
    pub fn es_igual(&self, otro: &Paquete) -> bool {
        self.archivos == otro.archivos
    }

    /// BLAKE3 de lo que trae, archivo por archivo: comprimida en otra computadora sigue siendo la misma. Con ella se nombran las cápsulas
    /// entre Burbujas de distinta versión, así que la cuenta no puede cambiar.
    pub fn huella(&self) -> [u8; 32] {
        self.huella
    }

    /// Solo en la clase `program`: a qué dice que sí la persona. Es la sección `[program]` con los archivos que trae la cápsula;
    /// los pasos, la versión o el autor pueden cambiar sin que cambie.
    pub fn huella_del_programa(&self) -> Option<&str> {
        self.huella_del_programa.as_deref()
    }

    /// El código del servidor, si es de esa clase.
    pub(crate) fn guion(&self) -> Option<&str> {
        match &self.manifiesto.clase {
            Clase::Servidor(s) => std::str::from_utf8(self.archivo(&s.archivo)?).ok(),
            _ => None,
        }
    }

    /// La vuelve a comprimir solo con lo que se comprobó: nada raro del archivo original llega a la tienda ni a otra computadora.
    pub fn comprimir(&self) -> io::Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (ruta, datos) in &self.archivos {
            zip.start_file(ruta.as_str(), SimpleFileOptions::default())?;
            zip.write_all(datos)?;
        }
        Ok(zip.finish()?.into_inner())
    }
}

fn huella(archivos: &BTreeMap<String, Vec<u8>>) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    for (ruta, datos) in archivos {
        for parte in [ruta.as_bytes(), datos] {
            // Con el largo por delante, mover un pedazo de un archivo a otro da otra huella.
            h.update(&(parte.len() as u64).to_le_bytes()).update(parte);
        }
    }
    h.finalize().into()
}

fn huella_del_programa(m: &Manifiesto, archivos: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    let Clase::Programa(ficha) = &m.clase else {
        return None;
    };
    let demas = archivos.iter().filter(|(r, _)| *r != MANIFIESTO);
    let datos = postcard::to_stdvec(&(ficha, demas.collect::<Vec<_>>())).ok()?;
    Some(blake3::hash(&datos).to_hex().to_string())
}

fn nombre_visible(ruta: &Path) -> String {
    ruta.file_name().map_or_else(
        || "…".into(),
        |n| {
            n.to_string_lossy()
                .chars()
                .filter(|c| !c.is_control())
                .take(80)
                .collect()
        },
    )
}
fn no_se_pudo(campo: &str, e: &io::Error) -> Falla {
    if e.kind() == io::ErrorKind::NotFound {
        return Falla::nueva(campo, "no existe", "does not exist");
    }
    Falla::nueva(
        campo,
        format!("no se pudo leer ({:?})", e.kind()),
        format!("could not be read ({:?})", e.kind()),
    )
}
fn pesada(campo: &str) -> Falla {
    Falla::nueva(campo, "pesa más de 2 MB", "is larger than 2 MB")
}

/// Junta archivos contando lo que llevan entre todos.
#[derive(Default)]
struct Bolsa {
    archivos: BTreeMap<String, Vec<u8>>,
    total: usize,
}
impl Bolsa {
    fn meter(&mut self, ruta: String, origen: impl Read) -> Resultado<()> {
        if self.archivos.len() >= TOPE_ARCHIVOS {
            return Err(muchos());
        }
        // Se cuenta lo que de verdad sale, no lo que el archivo dice que pesa: así se frenan las bombas.
        let queda = TOPE_ABIERTA - self.total;
        let mut datos = Vec::new();
        origen
            .take(queda as u64 + 1)
            .read_to_end(&mut datos)
            .map_err(|e| {
                Falla::nueva(
                    &ruta,
                    format!("está dañado ({:?})", e.kind()),
                    format!("is damaged ({:?})", e.kind()),
                )
            })?;
        if datos.len() > queda {
            return Err(Falla::nueva(
                ruta,
                "la cápsula abierta pasa de 8 MB",
                "the capsule is over 8 MB once opened",
            ));
        }
        self.total += datos.len();
        // Windows y Linux no están de acuerdo en si «A.js» y «a.js» son lo mismo: aquí no puede haber los dos.
        if let Some(otra) = self.archivos.keys().find(|k| k.eq_ignore_ascii_case(&ruta)) {
            return Err(Falla::nueva(
                ruta.clone(),
                format!("está repetido (también viene {otra})"),
                format!("is repeated ({otra} is also there)"),
            ));
        }
        self.archivos.insert(ruta, datos);
        Ok(())
    }
}
fn muchos() -> Falla {
    Falla::nueva(
        "…",
        format!("la cápsula trae más de {TOPE_ARCHIVOS} archivos"),
        format!("the capsule has more than {TOPE_ARCHIVOS} files"),
    )
}

/// Una ruta de dentro de la cápsula. Lista corta de lo permitido en vez de larga de lo prohibido: así no hay que
/// adivinar qué hace cada sistema con dos puntos, espacios al final, acentos combinados o letras de unidad.
fn ruta_segura(ruta: &str) -> Resultado<()> {
    let visible: String = ruta.chars().filter(|c| !c.is_control()).take(80).collect();
    let mala = |es: &str, en: &str| Err(Falla::nueva(visible.clone(), es, en));
    let partes: Vec<&str> = ruta.split('/').collect();
    for p in &partes {
        if p.is_empty() || *p == "." || *p == ".." {
            return mala(
                "esa ruta se sale de la cápsula",
                "that path leaves the capsule",
            );
        }
        if !p
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-()".contains(&b))
            || p.starts_with(['.', ' '])
            || p.ends_with(['.', ' '])
            || p.len() > 80
        {
            return mala(
                "los nombres de archivo solo llevan letras sin acento, números, espacios, puntos, guiones y paréntesis",
                "file names may only use unaccented letters, digits, spaces, dots, hyphens and parentheses",
            );
        }
        if reservado_en_windows(p) {
            return mala(
                "Windows reserva ese nombre",
                "that name is reserved by Windows",
            );
        }
    }
    if partes.len() > TOPE_NIVELES + 1 {
        return mala(
            "está a más de 2 carpetas de profundidad",
            "is more than 2 folders deep",
        );
    }
    let archivo = partes.last().copied().unwrap_or("");
    let extension = archivo
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase());
    if !extension.map_or(archivo.eq_ignore_ascii_case("license"), |e| {
        EXTENSIONES.contains(&e.as_str())
    }) {
        return mala(
            "una cápsula no lleva archivos de este tipo",
            "a capsule cannot contain this kind of file",
        );
    }
    Ok(())
}

fn leer_carpeta(raiz: &Path) -> Resultado<BTreeMap<String, Vec<u8>>> {
    let mut bolsa = Bolsa::default();
    let mut vistas = 0;
    let mut faltan = vec![(raiz.to_path_buf(), String::new())];
    while let Some((carpeta, prefijo)) = faltan.pop() {
        for entrada in fs::read_dir(&carpeta).map_err(|e| no_se_pudo(&prefijo, &e))? {
            let entrada = entrada.map_err(|e| no_se_pudo(&prefijo, &e))?;
            vistas += 1;
            if vistas > TOPE_ARCHIVOS * 4 {
                return Err(muchos());
            }
            let nombre = entrada.file_name().to_string_lossy().into_owned();
            // Restos del sistema o del control de versiones de quien la escribe; en el .burbuja no se toleran.
            if nombre.starts_with('.')
                || nombre.eq_ignore_ascii_case("thumbs.db")
                || nombre.eq_ignore_ascii_case("desktop.ini")
            {
                continue;
            }
            let ruta = format!("{prefijo}{nombre}");
            // Sin seguir enlaces: uno podría meter en la cápsula archivos ajenos a la carpeta.
            let tipo = entrada.file_type().map_err(|e| no_se_pudo(&ruta, &e))?;
            if tipo.is_dir() {
                if ruta.split('/').count() > TOPE_NIVELES {
                    return Err(Falla::nueva(
                        ruta,
                        "está a más de 2 carpetas de profundidad",
                        "is more than 2 folders deep",
                    ));
                }
                faltan.push((entrada.path(), ruta + "/"));
            } else if tipo.is_file() {
                ruta_segura(&ruta)?;
                let f = File::open(entrada.path()).map_err(|e| no_se_pudo(&ruta, &e))?;
                bolsa.meter(ruta, f)?;
            } else {
                return Err(enlace(&ruta));
            }
        }
    }
    Ok(bolsa.archivos)
}
fn enlace(ruta: &str) -> Falla {
    Falla::nueva(
        ruta,
        "es un enlace o un archivo especial; solo se admiten archivos normales",
        "is a link or special file; only regular files are allowed",
    )
}

fn leer_zip(nombre: &str, zip: &[u8]) -> Resultado<BTreeMap<String, Vec<u8>>> {
    let danado = |e: zip::result::ZipError| {
        Falla::nueva(
            nombre,
            format!("no es un .burbuja válido ({e})"),
            format!("is not a valid .burbuja file ({e})"),
        )
    };
    let mut z = ZipArchive::new(Cursor::new(zip)).map_err(danado)?;
    if z.len() > TOPE_ARCHIVOS * 2 {
        return Err(muchos());
    }
    if entradas_declaradas(zip, z.comment().len()) != Some(z.len()) {
        // El lector se queda con la última de dos entradas con el mismo nombre; otro programa enseñaría la primera.
        return Err(Falla::nueva(
            nombre,
            "trae archivos repetidos o datos de más",
            "has repeated files or extra data",
        ));
    }
    let mut rutas = Vec::new();
    for i in 0..z.len() {
        let f = z.by_index_raw(i).map_err(danado)?;
        let ruta = std::str::from_utf8(f.name_raw()).map_err(|_| {
            Falla::nueva(
                nombre,
                "trae un nombre de archivo ilegible",
                "has an unreadable file name",
            )
        })?;
        let ruta = ruta.to_string();
        let tipo = f.unix_mode().map_or(0, |m| m & 0o170000);
        if f.is_symlink() || !matches!(tipo, 0 | 0o100000 | 0o040000) {
            return Err(enlace(&ruta));
        }
        if f.encrypted() {
            return Err(Falla::nueva(
                ruta,
                "tiene contraseña",
                "is password protected",
            ));
        }
        rutas.push(ruta);
    }
    let raiz = carpeta_comun(&rutas);
    let mut bolsa = Bolsa::default();
    for (i, ruta) in rutas.iter().enumerate() {
        let corta = &ruta[raiz..];
        if let Some(carpeta) = corta.strip_suffix('/') {
            // Las carpetas no guardan nada, pero una con «..» delata un archivo hecho con mala intención.
            ruta_segura(&format!("{carpeta}/x.txt"))?;
            continue;
        }
        if corta.is_empty() {
            continue;
        }
        ruta_segura(corta)?;
        bolsa.meter(corta.into(), z.by_index(i).map_err(danado)?)?;
    }
    Ok(bolsa.archivos)
}

/// Mucha gente comprime la carpeta y no lo que lleva dentro: `cometa/capsule.toml`. Devuelve cuánto hay que quitar.
fn carpeta_comun(rutas: &[String]) -> usize {
    let Some((primera, _)) = rutas.first().and_then(|r| r.split_once('/')) else {
        return 0;
    };
    let raiz = format!("{primera}/");
    let sirve = !matches!(primera, "" | "." | "..")
        && rutas.iter().all(|r| r.starts_with(&raiz))
        && [MANIFIESTO, MANIFIESTO_VIEJO]
            .iter()
            .any(|m| rutas.contains(&format!("{raiz}{m}")));
    if sirve { raiz.len() } else { 0 }
}

/// Cuántas entradas dice tener el zip en su cierre, que debe estar justo al final.
fn entradas_declaradas(zip: &[u8], comentario: usize) -> Option<usize> {
    let cierre = zip.get(zip.len().checked_sub(22 + comentario)?..)?;
    if !cierre.starts_with(b"PK\x05\x06") {
        return None;
    }
    Some(u16::from_le_bytes([*cierre.get(10)?, *cierre.get(11)?]) as usize)
}

#[cfg(test)]
#[path = "paquete_pruebas.rs"]
mod pruebas;
