//! Encender un servidor que la persona ya tiene. Corre con todos sus permisos, así que la orden se enseña completa
//! antes de usarla, no pasa por ninguna terminal y muere con la sala.
use crate::{
    Clase, DatosSala, Falla, Interprete, Paquete, Resultado,
    encierro::{Orden, Proceso},
    marcha::{Diario, Marcha, Motivo},
};
use comun::api::EstadoServidor;
use std::{
    fmt,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{sleep, timeout},
};

/// Si la cápsula no dice cómo reconocer que ya funciona, se da por bueno al aguantar este rato encendido.
const SIN_AVISO: Duration = Duration::from_secs(1);
/// Lo que se espera, ya cerrado el programa, a leer lo último que dijo: ahí suele estar el porqué. Con tope, porque un hijo
/// que haya dejado vivo tiene abierta la misma salida.
const LO_ULTIMO: Duration = Duration::from_millis(500);

/// La orden exacta. Escrita con `{}` es lo que la persona debe ver antes de decir que sí.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdenPrograma {
    pub programa: PathBuf,
    pub argumentos: Vec<String>,
    /// La del archivo elegido.
    pub carpeta: PathBuf,
    listo: Option<String>,
    interprete: Option<Interprete>,
}

impl fmt::Display for OrdenPrograma {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let citar = |s: &str| {
            if s.is_empty() || s.contains([' ', '"', '\t']) {
                format!("\"{}\"", s.replace('"', "\\\""))
            } else {
                s.to_string()
            }
        };
        f.write_str(&citar(&self.programa.to_string_lossy()))?;
        self.argumentos
            .iter()
            .try_for_each(|a| write!(f, " {}", citar(a)))
    }
}

/// Arma la orden con el archivo que eligió la persona. No abre nada.
pub fn preparar(paquete: &Paquete, elegido: &Path, sala: &DatosSala) -> Resultado<OrdenPrograma> {
    let Clase::Programa(ficha) = &paquete.manifiesto.clase else {
        return Err(Falla::nueva(
            "clase",
            "esta cápsula no enciende un programa",
            "this capsule does not start a program",
        ));
    };
    let nombre = elegido
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let es_ese = |b: &String| {
        if cfg!(windows) {
            b.to_lowercase() == nombre.to_lowercase()
        } else {
            *b == nombre
        }
    };
    if !ficha.busca.iter().any(es_ese) {
        let lista = ficha.busca.join(", ");
        return Err(Falla::nueva(
            "programa",
            format!("hay que elegir uno de estos archivos: {lista}"),
            format!("pick one of these files: {lista}"),
        ));
    }
    if !elegido.is_absolute() || !elegido.is_file() {
        return Err(Falla::nueva(
            "programa",
            format!("no existe {nombre}"),
            format!("{nombre} does not exist"),
        ));
    }
    if es_de_windows(elegido) {
        return Err(Falla::nueva(
            "programa",
            format!("{nombre} es una herramienta de Windows, no un servidor"),
            format!("{nombre} is a Windows tool, not a server"),
        ));
    }
    let mut argumentos = Vec::new();
    let programa = match ficha.con {
        None => elegido.to_path_buf(),
        Some(i) => {
            if i == Interprete::Java {
                argumentos.push("-jar".to_string());
            }
            let archivo = elegido.to_str().ok_or_else(|| {
                Falla::nueva(
                    "programa",
                    "la ruta tiene letras ilegibles",
                    "the path has unreadable characters",
                )
            })?;
            argumentos.push(archivo.into());
            buscar(i).ok_or_else(|| {
                Falla::nueva(
                    "programa.con",
                    format!("hace falta tener instalado {}", i.nombre()),
                    format!("{} must be installed", i.nombre()),
                )
            })?
        }
    };
    argumentos.extend(ficha.argumentos.iter().map(|a| sala.llenar_argumento(a)));
    Ok(OrdenPrograma {
        programa,
        argumentos,
        carpeta: elegido.parent().unwrap_or(elegido).into(),
        listo: ficha.listo.clone(),
        interprete: ficha.con,
    })
}

/// Lo que viene con Windows sirve para casi cualquier cosa según sus argumentos, y esos los pone la cápsula.
fn es_de_windows(elegido: &Path) -> bool {
    let real = |r: &Path| r.canonicalize().unwrap_or_else(|_| r.to_path_buf());
    let raiz = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    cfg!(windows) && real(elegido).starts_with(real(raiz.as_ref()))
}

/// El intérprete, buscado en el PATH. Solo carpetas con ruta completa: «.» dejaría colar uno junto al servidor.
fn buscar(i: Interprete) -> Option<PathBuf> {
    let nombres: &[&str] = match (i, cfg!(windows)) {
        (Interprete::Python, true) => &["python.exe"],
        (Interprete::Java, true) => &["java.exe"],
        (Interprete::Node, true) => &["node.exe"],
        (Interprete::Dotnet, true) => &["dotnet.exe"],
        (Interprete::Python, false) => &["python3", "python"],
        (Interprete::Java, false) => &["java"],
        (Interprete::Node, false) => &["node"],
        (Interprete::Dotnet, false) => &["dotnet"],
    };
    let path = std::env::var_os("PATH")?;
    let carpetas: Vec<PathBuf> = std::env::split_paths(&path)
        .filter(|c| c.is_absolute())
        .collect();
    nombres
        .iter()
        .flat_map(|n| carpetas.iter().map(move |c| c.join(n)))
        .find(|p| p.is_file() && !es_anzuelo(p))
}

/// Windows trae un `python.exe` de mentira que solo abre la tienda. Pesa cero, igual que el de verdad de la tienda;
/// se distinguen porque ese otro deja su carpeta al lado.
fn es_anzuelo(p: &Path) -> bool {
    if !cfg!(windows) || p.metadata().is_ok_and(|m| m.len() > 0) {
        return false;
    }
    let instalado = p
        .parent()
        .and_then(|c| c.read_dir().ok())
        .is_some_and(|mut d| {
            d.any(|e| {
                e.is_ok_and(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with("PythonSoftwareFoundation.Python")
                })
            })
        });
    !instalado
}

impl OrdenPrograma {
    /// Lo enciende dentro de un grupo que muere con la [`Marcha`]. Se llama dentro de tokio, y solo si la persona ya
    /// dijo que sí a esta orden.
    pub async fn encender(self) -> Resultado<Marcha> {
        let falla = |e: io::Error| {
            if e.raw_os_error() == Some(740) && cfg!(windows) {
                return Falla::nueva(
                    "programa",
                    "pide permisos de administrador; Burbuja no los da",
                    "asks for administrator rights; Burbuja does not grant them",
                );
            }
            Falla::nueva(
                "programa",
                format!("no se pudo abrir ({:?})", e.kind()),
                format!("could not be opened ({:?})", e.kind()),
            )
        };
        let (mut salida, salida_hijo) = io::pipe().map_err(falla)?;
        let proceso = Proceso::crear(Orden {
            programa: self.programa,
            argumentos: self.argumentos.into_iter().map(Into::into).collect(),
            carpeta: self.carpeta,
            // Sin esto, Python se guarda lo que imprime y el texto de «listo» llegaría tarde o nunca.
            ambiente: if self.interprete == Some(Interprete::Python) {
                vec![("PYTHONUNBUFFERED", "1")]
            } else {
                vec![]
            },
            entrada: None,
            salida: salida_hijo,
            encierro: None,
            caja_comun: false,
        })
        .await
        .map_err(falla)?;
        let diario = Arc::new(Diario::default());
        let (avisa_listo, listo) = oneshot::channel();
        let sin_aviso = self.listo.is_none();
        let mut oido = Oido {
            busca: self.listo.map(String::into_bytes),
            cola: Vec::new(),
            renglon: Vec::new(),
        };
        let suyo = diario.clone();
        let (oyendo, callado) = oneshot::channel::<()>();
        thread::Builder::new()
            .name("programa-oye".into())
            .spawn(move || {
                let _oyendo = oyendo;
                let mut avisa_listo = Some(avisa_listo);
                let mut lugar = [0u8; 4096];
                // Se lee siempre, aunque ya no interese: si la tubería se llena, el programa se queda trabado.
                while let Ok(n @ 1..) = salida.read(&mut lugar) {
                    if oido.oir(&lugar[..n], &suyo)
                        && let Some(a) = avisa_listo.take()
                    {
                        let _ = a.send(());
                    }
                }
                oido.fin(&suyo);
            })
            .map_err(falla)?;
        let (avisa, estado) = watch::channel(EstadoServidor::Encendiendo);
        let (gente, cambios) = mpsc::unbounded_channel();
        let listo = async move {
            if sin_aviso {
                sleep(SIN_AVISO).await;
            } else if listo.await.is_err() {
                std::future::pending::<()>().await;
            }
        };
        let tarea = tokio::spawn(cuidar(
            proceso,
            listo,
            callado,
            cambios,
            avisa,
            diario.clone(),
        ));
        Ok(Marcha {
            estado,
            diario,
            gente: Some(gente),
            tarea: Some(tarea),
        })
    }
}

async fn cuidar(
    mut proceso: Proceso,
    listo: impl Future<Output = ()>,
    callado: oneshot::Receiver<()>,
    mut cambios: mpsc::UnboundedReceiver<Vec<crate::Persona>>,
    estado: watch::Sender<EstadoServidor>,
    diario: Arc<Diario>,
) {
    tokio::pin!(listo);
    let mut funciona = false;
    loop {
        tokio::select! {
            fin = &mut proceso.fin => {
                let _ = timeout(LO_ULTIMO, callado).await;
                if let Some(codigo) = fin.ok().and_then(|f| f.codigo) {
                    diario.anotar(&format!("(terminó con el código {codigo})"));
                }
                diario.poner_motivo(Motivo::Cayo);
                estado.send_replace(EstadoServidor::Cayo);
                return;
            }
            () = &mut listo, if !funciona => {
                funciona = true;
                estado.send_replace(EstadoServidor::Listo);
            }
            // La gente de la sala no le interesa a un programa ajeno; el cierre del canal es la señal de apagar.
            g = cambios.recv() => if g.is_none() {
                proceso.terminar().await;
                return;
            }
        }
    }
}

/// Junta renglones y busca el texto de «listo», que puede venir partido entre dos lecturas o sin salto de línea.
struct Oido {
    busca: Option<Vec<u8>>,
    cola: Vec<u8>,
    renglon: Vec<u8>,
}
impl Oido {
    /// `true` la primera vez que aparece el texto.
    fn oir(&mut self, datos: &[u8], diario: &Diario) -> bool {
        for trozo in datos.split_inclusive(|b| *b == b'\n') {
            self.renglon.extend_from_slice(trozo);
            if trozo.ends_with(b"\n") || self.renglon.len() > 4096 {
                self.fin(diario);
            }
        }
        let Some(busca) = &self.busca else {
            return false;
        };
        self.cola.extend_from_slice(datos);
        let aparece = self.cola.windows(busca.len()).any(|v| v == busca);
        if aparece {
            self.busca = None;
            self.cola = Vec::new();
        } else {
            let sobra = self.cola.len().saturating_sub(busca.len() - 1);
            self.cola.drain(..sobra);
        }
        aparece
    }
    fn fin(&mut self, diario: &Diario) {
        diario.anotar(&String::from_utf8_lossy(&self.renglon));
        self.renglon.clear();
    }
}

#[cfg(test)]
#[path = "programa_pruebas.rs"]
mod pruebas;
