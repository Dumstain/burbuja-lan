//! Las manos en Linux: AT-SPI, la puerta de los lectores de pantalla. Todo son preguntas por D-Bus que contesta el propio programa.
use crate::{
    Tropiezo,
    manos::{Cosa, Manos, Papel, TROZO, Ventana},
};
use async_io::Timer;
use atspi::{
    ObjectRef, ObjectRefOwned, Role, State,
    proxy::{
        accessible::AccessibleProxy, action::ActionProxy, application::ApplicationProxy,
        bus::BusProxy, table::TableProxy, text::TextProxy, value::ValueProxy,
    },
};
use futures_lite::future::{block_on, or};
use std::{
    fs, io, iter,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zbus::{
    Connection, DBusError, Proxy, connection,
    fdo::DBusProxy,
    names::BusName,
    proxy::{Builder, CacheProperties, Defaults},
    zvariant::ObjectPath,
};

/// Lo más que se espera una respuesta: mientras abre la sala o busca a quien aloja, el programa no contesta.
const TOPE: Duration = Duration::from_secs(3);
/// A quien no se asome al canal en este tiempo no le llega la accesibilidad.
const ASOMARSE: Duration = Duration::from_secs(25);
/// Una sala no tiene más personas que esto.
const RENGLONES: i32 = 64;

/// Quién tiene la cosa y cuál es.
type Mano = ObjectRefOwned;

pub struct DeLinux {
    canal: Connection,
    proceso: u32,
    nacio: u64,
    desde: Instant,
    programa: Option<Programa>,
    puertos: Box<dyn escudo::Origen>,
}

/// El programa, ya encontrado en el canal.
struct Programa {
    /// De aquí cuelgan sus ventanas. Lleva el nombre de su conexión, que el canal no le vuelve a dar a nadie: lo que se le pide solo
    /// le puede llegar a él.
    raiz: Mano,
    ruta: PathBuf,
    /// En Flatpak no es el que se abrió, ni el que habla en el canal.
    numero: u32,
}

impl Manos for DeLinux {
    type Mano = Mano;

    fn tomar(proceso: u32) -> Result<Self, Tropiezo> {
        let nacio = Proceso::leer(proceso).ok_or(Tropiezo::SeCerro)?.nacio;
        let canal = esperar("el canal", ASOMARSE, abrir_canal());
        Ok(DeLinux {
            canal: canal.map_err(|_| Tropiezo::SinPermiso)?,
            proceso,
            nacio,
            desde: Instant::now(),
            programa: None,
            puertos: escudo::del_sistema(),
        })
    }

    fn vive(&mut self) -> bool {
        Proceso::leer(self.proceso).is_some_and(|p| p.nacio == self.nacio)
    }

    fn textos(&self) -> Vec<PathBuf> {
        let Some(programa) = &self.programa else {
            return Vec::new();
        };
        // Se llega por la raíz que ve ese proceso: la de un Flatpak no es la de esta PC.
        let raiz = PathBuf::from(format!("/proc/{}/root", programa.numero));
        let carpeta = programa.ruta.parent().unwrap_or(Path::new("/"));
        let carpeta = raiz.join(carpeta.strip_prefix("/").unwrap_or(carpeta));
        vec![carpeta.join("Languages"), carpeta.join("../share/locale")]
    }

    fn ventanas(&mut self) -> Result<Vec<Ventana<Mano>>, Tropiezo> {
        if self.programa.is_none() {
            self.programa = esperar("buscarlo", TOPE, self.buscar())?;
        }
        let Some(programa) = &self.programa else {
            return Err(if self.desde.elapsed() < ASOMARSE {
                Tropiezo::Tardo("asomarse".into())
            } else {
                Tropiezo::SinPermiso
            });
        };
        esperar("ventanas", TOPE, async {
            let mut ventanas = Vec::new();
            for mut cosa in self.dentro(&programa.raiz, false).await? {
                if cosa.papel != Papel::Aviso {
                    cosa.papel = Papel::Ventana;
                }
                let suya: AccessibleProxy = self.ver(&cosa.mano).await?;
                // Viene con las de quien la contiene: `QApplication.NetPlayDialog`. Los Qt viejos no la dicen.
                let clases = suya.accessible_id().await.unwrap_or_default();
                // Qt le pone a cada cosa un número y no lo repite.
                let (_, numero) = cosa.mano.path_as_str().rsplit_once('/').unwrap_or_default();
                if let Ok(numero) = numero.parse() {
                    let clase = clases.rsplit('.').next().unwrap_or_default().into();
                    ventanas.push(Ventana {
                        numero,
                        clase,
                        cosa,
                    });
                }
            }
            Ok(ventanas)
        })
    }

    fn hijos(&mut self, de: &Mano) -> Result<Vec<Cosa<Mano>>, Tropiezo> {
        esperar("hijos", TOPE, self.dentro(de, false))
    }

    fn opciones(&mut self, menu: &Mano) -> Result<Vec<Cosa<Mano>>, Tropiezo> {
        // Dentro del menú está la lista que se despliega, y se deja leer aunque esté cerrada.
        esperar("opciones", TOPE, async {
            let mut opciones = Vec::new();
            for lista in self.dentro(menu, true).await? {
                opciones.extend(self.dentro(&lista.mano, true).await?);
            }
            Ok(opciones)
        })
    }

    fn celdas(&mut self, tabla: &Mano) -> Result<Vec<[String; 2]>, Tropiezo> {
        esperar("celdas", TOPE, async {
            let tabla: TableProxy = self.ver(tabla).await?;
            // `tabla.nrows()` pregunta por «Nrows», que no existe.
            let cuantos: i32 = tabla.inner().get_property("NRows").await?;
            let mut renglones = Vec::new();
            for renglon in 0..cuantos.min(RENGLONES) {
                let mut dicen = <[String; 2]>::default();
                for (columna, dice) in (0..).zip(&mut dicen) {
                    let celda = tabla.get_accessible_at(renglon, columna).await?;
                    let celda: AccessibleProxy = self.ver(&celda).await?;
                    *dice = celda.name().await?;
                }
                renglones.push(dicen);
            }
            Ok(renglones)
        })
    }

    fn texto(&mut self, de: &Mano) -> String {
        let leer = async {
            let suyo: TextProxy = self.ver(de).await?;
            let fin = suyo.character_count().await?;
            suyo.get_text((fin - TROZO).max(0), fin).await
        };
        esperar("texto", TOPE, leer).unwrap_or_default()
    }

    fn tocar(&mut self, que: &Mano) -> Result<(), Tropiezo> {
        match esperar("tocar", TOPE, self.hacer(que, "Press"))? {
            true => Ok(()),
            false => Err(Tropiezo::Tardo("tocar: no se deja".into())),
        }
    }

    fn elegir(&mut self, que: &Mano) -> Result<bool, Tropiezo> {
        esperar("elegir", TOPE, async {
            let cosa: AccessibleProxy = self.ver(que).await?;
            // Una pestaña se toca, y la de enfrente es la que tiene el foco: los Qt viejos no la dan por elegida. Un renglón se marca.
            let (accion, elegida) = match cosa.get_role().await? {
                Role::PageTab => ("Press", State::Focused),
                _ => ("Toggle", State::Selected),
            };
            // Marcar el que ya lo está lo desmarcaría.
            if !cosa.get_state().await?.contains(elegida) {
                self.hacer(que, accion).await?;
            }
            Ok(cosa.get_state().await?.contains(elegida))
        })
    }

    fn poner(&mut self, donde: &Mano, numero: u32) -> Result<bool, Tropiezo> {
        let numero = f64::from(numero);
        esperar("poner", TOPE, async {
            let caja: ValueProxy = self.ver(donde).await?;
            if caja.current_value().await? != numero {
                caja.set_current_value(numero).await?;
            }
            Ok(caja.current_value().await? == numero)
        })
    }

    fn escucha(&mut self, puerto: u16) -> bool {
        let todos = self.puertos.leer().unwrap_or_default();
        let mut ahi = todos.iter().filter(|e| e.udp && e.puerto == puerto);
        ahi.any(|e| es_suyo(e.programa.pid, self.proceso))
    }
}

impl DeLinux {
    /// Una cosa suya, por una de las caras que le pone AT-SPI.
    async fn ver<'a, Cara>(&self, que: &'a Mano) -> zbus::Result<Cara>
    where
        Cara: Defaults + From<Proxy<'a>>,
    {
        let quien = que.name().ok_or(zbus::Error::InvalidField)?;
        Builder::new(&self.canal)
            .destination(quien.clone())?
            .path(que.path())?
            .cache_properties(CacheProperties::No)
            .build()
            .await
    }

    /// Lo que hay directamente dentro.
    async fn dentro(&self, de: &Mano, ocultas: bool) -> zbus::Result<Vec<Cosa<Mano>>> {
        let todo: AccessibleProxy = self.ver(de).await?;
        let mut cosas = Vec::new();
        for mano in todo.get_children().await? {
            // Un programa puede llevar dentro algo de otro: eso no es suyo.
            if mano.name() != de.name() {
                continue;
            }
            let cosa: AccessibleProxy = self.ver(&mano).await?;
            let (rol, estado) = (cosa.get_role().await?, cosa.get_state().await?);
            let papel = papel(rol);
            // Con el menú global de KDE la barra no se ve en la ventana, pero ahí está y sirve igual.
            let de_menu = matches!(papel, Papel::Barra | Papel::Menu);
            let a_la_vista = ocultas || de_menu || estado.contains(State::Visible);
            if rol == Role::ToolTip || !a_la_vista {
                continue;
            }
            cosas.push(Cosa {
                papel,
                nombre: cosa.name().await?,
                activa: estado.contains(State::Enabled),
                mano,
            });
        }
        Ok(cosas)
    }

    /// Falso si no se deja: un botón apagado no ofrece que lo toquen.
    async fn hacer(&self, que: &Mano, accion: &str) -> zbus::Result<bool> {
        let cosa: ActionProxy = self.ver(que).await?;
        let ofrece = cosa.get_actions().await?;
        match (0..).zip(ofrece).find(|(_, a)| a.name == accion) {
            Some((cual, _)) => cosa.do_action(cual).await,
            None => Ok(false),
        }
    }

    /// El programa, si ya se asomó al canal.
    async fn buscar(&self) -> zbus::Result<Option<Programa>> {
        let canal = DBusProxy::new(&self.canal).await?;
        for nombre in canal.list_names().await? {
            let BusName::Unique(nombre) = nombre.into_inner() else {
                continue;
            };
            let numero = canal.get_connection_unix_process_id(nombre.clone().into());
            let Ok(numero) = numero.await else {
                continue;
            };
            if !es_suyo(numero, self.proceso) {
                continue;
            }
            let raiz = ObjectPath::from_static_str("/org/a11y/atspi/accessible/root")?;
            let raiz = ObjectRef::new_owned(nombre, raiz);
            // Un programa de Qt puede asomarse dos veces: una como Qt, y otra por lo que use de GTK.
            let cual: ApplicationProxy = self.ver(&raiz).await?;
            if !cual.toolkit_name().await.is_ok_and(|t| t == "Qt") {
                continue;
            }
            let ventanas: AccessibleProxy = self.ver(&raiz).await?;
            let ruta = PathBuf::from(ventanas.description().await?);
            let suyos = procesos().filter(|n| es_suyo(*n, self.proceso));
            let es = |n: &u32| fs::read_link(format!("/proc/{n}/exe")).is_ok_and(|r| r == ruta);
            let numero = iter::once(numero).chain(suyos).find(es).unwrap_or(numero);
            return Ok(Some(Programa { raiz, ruta, numero }));
        }
        Ok(None)
    }
}

/// Los lectores de pantalla tienen su propio canal, y el de la sesión dice dónde.
async fn abrir_canal() -> zbus::Result<Connection> {
    let sesion = Connection::session().await?;
    let canal = BusProxy::new(&sesion).await?.get_address().await?;
    connection::Builder::address(canal.as_str())?.build().await
}

/// Espera la respuesta, pero no para siempre. Que no llegue, o que la cosa ya no esté, se puede volver a intentar.
fn esperar<T>(
    que: &str,
    tope: Duration,
    respuesta: impl Future<Output = zbus::Result<T>>,
) -> Result<T, Tropiezo> {
    let cansarse = async {
        Timer::after(tope).await;
        Err(io::Error::from(io::ErrorKind::TimedOut).into())
    };
    block_on(or(respuesta, cansarse)).map_err(|error| {
        // Sin el detalle, que puede llevar rutas.
        let codigo = match error {
            zbus::Error::MethodError(nombre, ..) => nombre.to_string(),
            zbus::Error::FDO(e) => e.name().to_string(),
            zbus::Error::InputOutput(e) => e.kind().to_string(),
            _ => "no se entendió".into(),
        };
        Tropiezo::Tardo(format!("{que}: {codigo}"))
    })
}

fn papel(rol: Role) -> Papel {
    match rol {
        Role::Alert => Papel::Aviso,
        Role::MenuBar => Papel::Barra,
        Role::MenuItem | Role::CheckMenuItem | Role::RadioMenuItem => Papel::Menu,
        Role::Button => Papel::Boton,
        Role::PageTabList => Papel::Pestanas,
        Role::PageTab => Papel::Pestana,
        Role::List => Papel::Lista,
        Role::ListItem => Papel::Renglon,
        Role::Table => Papel::Tabla,
        Role::Label => Papel::Letrero,
        Role::SpinButton => Papel::Numero,
        Role::ProgressBar => Papel::Avance,
        _ => Papel::Otro,
    }
}

/// Lo que dice `/proc/N/stat` de un proceso.
#[derive(Debug, PartialEq)]
struct Proceso {
    padre: u32,
    grupo: u32,
    /// En qué momento desde que arrancó la PC. Los números se vuelven a usar, y esto distingue a dos con el mismo.
    nacio: u64,
}

impl Proceso {
    /// `None` si ya no está, o si terminó y nadie lo ha recogido.
    fn leer(numero: u32) -> Option<Self> {
        let stat = fs::read(format!("/proc/{numero}/stat")).ok()?;
        Self::de(&String::from_utf8_lossy(&stat))
    }

    /// El nombre va entre paréntesis y puede llevar cualquier cosa, también paréntesis y espacios.
    fn de(stat: &str) -> Option<Self> {
        let mut campos = stat.rsplit_once(')')?.1.split_ascii_whitespace();
        let estado = campos.next()?;
        let proceso = Proceso {
            padre: campos.next()?.parse().ok()?,
            grupo: campos.next()?.parse().ok()?,
            nacio: campos.nth(16)?.parse().ok()?,
        };
        (!matches!(estado, "Z" | "X")).then_some(proceso)
    }
}

/// Si ese proceso es el que se abrió, o lo abrió él. O si es de su grupo: Burbuja abre cada programa en uno propio, y es lo único que
/// todavía une a un Flatpak con el ayudante que habla por él en el canal.
fn es_suyo(mut numero: u32, proceso: u32) -> bool {
    while numero > 1 {
        let Some(p) = Proceso::leer(numero) else {
            return false;
        };
        if numero == proceso || p.grupo == proceso {
            return true;
        }
        numero = p.padre;
    }
    false
}

fn procesos() -> impl Iterator<Item = u32> {
    let todos = fs::read_dir("/proc").into_iter().flatten().flatten();
    todos.filter_map(|p| p.file_name().to_str()?.parse().ok())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{
        future::pending,
        io::{BufRead, BufReader},
        os::unix::process::CommandExt,
        process::{Command, Stdio},
        thread::sleep,
    };

    #[test]
    fn lee_lo_que_dice_el_sistema_de_un_proceso() {
        let resto = "S 7 42 3 0 -1 4194560 5 6 7 8 9 10 11 12 20 0 1 0 987654 1000 200";
        for nombre in ["dolphin-emu", "raro) S 1 (x", ""] {
            assert_eq!(
                Proceso::de(&format!("42 ({nombre}) {resto}\n")),
                Some(Proceso {
                    padre: 7,
                    grupo: 42,
                    nacio: 987654
                })
            );
        }
        let terminado = format!("42 (x) {}", resto.replace("S 7", "Z 7"));
        for malo in ["", "42 (bash", "42 (bash) S 1 2", "42 (x) ", &terminado] {
            assert_eq!(Proceso::de(malo), None, "{malo}");
        }
    }

    #[test]
    fn el_que_termino_ya_no_cuenta() {
        let mut hijo = Command::new("true").spawn().unwrap();
        let limite = Instant::now() + Duration::from_secs(10);
        while Proceso::leer(hijo.id()).is_some() {
            assert!(Instant::now() < limite);
            sleep(Duration::from_millis(10));
        }
        hijo.wait().unwrap();
    }

    /// Como los abre Burbuja: en un grupo propio. Uno de sus ayudantes se queda sin nadie que diga que es su hijo, que es lo que hace
    /// Flatpak con el que habla por él.
    #[test]
    fn reconoce_a_los_suyos() {
        let guion = "sleep 60 & echo $!; (sleep 60 & echo $!); wait";
        let mut suyo = Command::new("sh")
            .args(["-c", guion])
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut ajeno = Command::new("sleep").arg("60").spawn().unwrap();
        let dice = BufReader::new(suyo.stdout.take().unwrap()).lines().take(2);
        let ayudantes: Vec<u32> = dice.map(|l| l.unwrap().parse().unwrap()).collect();
        for numero in [suyo.id(), ayudantes[0], ayudantes[1]] {
            assert!(es_suyo(numero, suyo.id()), "{numero}");
        }
        for numero in [ajeno.id(), std::process::id(), 1, 0, u32::MAX] {
            assert!(!es_suyo(numero, suyo.id()), "{numero}");
        }
        assert!(!es_suyo(suyo.id(), ajeno.id()));
        let grupo = format!("-{}", suyo.id());
        let kill = Command::new("kill").args(["-9", "--", &grupo]).status();
        assert!(kill.unwrap().success());
        suyo.wait().unwrap();
        ajeno.kill().unwrap();
        ajeno.wait().unwrap();
    }

    #[test]
    fn no_espera_para_siempre() {
        let nunca = pending::<zbus::Result<()>>();
        let empezo = Instant::now();
        let tropiezo = esperar("nada", Duration::from_millis(50), nunca).unwrap_err();
        assert!(matches!(tropiezo, Tropiezo::Tardo(t) if t.starts_with("nada: ")));
        assert!(empezo.elapsed() < Duration::from_secs(2));
    }
}
