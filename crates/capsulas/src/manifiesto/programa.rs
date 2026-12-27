//! La sección `[programa]`: un servidor que la persona ya tiene.
use super::{leer_argumentos, leer_texto, nombre_de_archivo};
use crate::{Falla, Resultado, Texto, tabla::Tabla};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct FichaPrograma {
    pub nombre: Texto,
    /// Nombres de archivo que la persona puede elegir.
    pub busca: Vec<String>,
    pub con: Option<Interprete>,
    pub(crate) argumentos: Vec<String>,
    /// Texto que imprime cuando ya funciona.
    pub listo: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Interprete {
    Python,
    Java,
    Node,
    Dotnet,
}
impl Interprete {
    const TODOS: [(&str, Interprete, &[&str]); 4] = [
        ("python", Self::Python, &["py", "pyz"]),
        ("java", Self::Java, &["jar"]),
        ("node", Self::Node, &["js", "mjs", "cjs"]),
        ("dotnet", Self::Dotnet, &["dll"]),
    ];
    pub fn nombre(self) -> &'static str {
        Self::TODOS[self as usize].0
    }
    fn extensiones(self) -> &'static [&'static str] {
        Self::TODOS[self as usize].2
    }
}

pub(super) fn leer_programa(p: &Tabla) -> Resultado<FichaPrograma> {
    p.solo(&["nombre", "busca", "con", "argumentos", "listo"])?;
    let con = match p.opcional("con", 20)? {
        None => None,
        Some(s) => Some(
            Interprete::TODOS
                .iter()
                .find(|i| i.0 == s)
                .map(|i| i.1)
                .ok_or_else(|| Falla::nueva(p.campo("con"), "debe ser python, java, node o dotnet; si el programa se abre solo, quita este campo", "must be python, java, node or dotnet; remove this field if the program runs on its own"))?,
        ),
    };
    let mut busca = Vec::new();
    for (campo, s) in p.textos("busca", 10, 100)? {
        nombre_de_archivo(&campo, s)?;
        extension_correcta(&campo, s, con)?;
        busca.push(s.to_string());
    }
    if busca.is_empty() {
        return Err(Falla::nueva(
            p.campo("busca"),
            "di al menos un nombre de archivo",
            "list at least one file name",
        ));
    }
    Ok(FichaPrograma {
        nombre: leer_texto(
            &p.tabla("nombre")?.ok_or_else(|| p.falta("nombre"))?,
            &[],
            60,
        )?,
        busca,
        con,
        argumentos: leer_argumentos(p, "argumentos")?,
        listo: p.opcional("listo", 100)?.map(String::from),
    })
}

/// Programas que hacen lo que digan sus argumentos, y los argumentos los pone la cápsula: elegir uno de estos como «el
/// servidor» sería dejarla correr cualquier orden.
const OBEDIENTES: [&str; 53] = [
    "ash",
    "awk",
    "bash",
    "bitsadmin",
    "bun",
    "busybox",
    "certutil",
    "cmd",
    "conhost",
    "cscript",
    "csh",
    "curl",
    "dash",
    "deno",
    "dotnet",
    "doas",
    "env",
    "explorer",
    "fish",
    "forfiles",
    "gawk",
    "java",
    "javaw",
    "ksh",
    "lua",
    "msbuild",
    "mshta",
    "msiexec",
    "node",
    "nohup",
    "osascript",
    "perl",
    "php",
    "pkexec",
    "powershell",
    "powershell_ise",
    "pwsh",
    "py",
    "python",
    "pythonw",
    "pyw",
    "regsvr32",
    "ruby",
    "rundll32",
    "setsid",
    "sh",
    "ssh",
    "sudo",
    "wine",
    "wmic",
    "wscript",
    "wsl",
    "zsh",
];
fn es_obediente(archivo: &str) -> bool {
    let nombre = archivo.to_lowercase();
    let nombre = nombre.trim_end_matches(".exe");
    // `python3.12` y `wine64` también son.
    let sin_numero = nombre.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    [nombre, sin_numero].iter().any(|n| OBEDIENTES.contains(n))
}

/// Con intérprete, la extensión que le toca. Sin él, un programa de verdad: un `.bat` o un `.cmd` pasarían por una
/// terminal, que vuelve a leer los argumentos como órdenes.
fn extension_correcta(campo: &str, archivo: &str, con: Option<Interprete>) -> Resultado<()> {
    let extension = archivo
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase());
    let extension = extension.as_deref();
    match con {
        Some(i) if extension.is_some_and(|e| i.extensiones().contains(&e)) => Ok(()),
        Some(i) => {
            let lista = i.extensiones().join(", ");
            Err(Falla::nueva(
                campo,
                format!("con {} el archivo debe terminar en: {lista}", i.nombre()),
                format!("with {} the file must end in: {lista}", i.nombre()),
            ))
        }
        None if es_obediente(archivo) => Err(Falla::nueva(
            campo,
            "debe ser el servidor, no un programa que corre lo que le pidan; si el servidor es un guion, usa «con»",
            "must be the server itself, not a program that runs whatever it is told; if the server is a script, use «con»",
        )),
        None if matches!(
            extension,
            None | Some("exe" | "x86_64" | "x86" | "bin" | "appimage")
        ) =>
        {
            Ok(())
        }
        None => Err(Falla::nueva(
            campo,
            "sin «con», debe ser un programa (.exe o, en Linux, sin extensión)",
            "without «con» it must be a program (.exe or, on Linux, no extension)",
        )),
    }
}
