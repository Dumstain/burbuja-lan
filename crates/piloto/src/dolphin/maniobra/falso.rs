//! Un Dolphin de mentira: las mismas ventanas y las mismas mañas que el de verdad, y un reloj que solo corre cuando le preguntan algo.
use super::*;
use crate::apoyo::{Carpeta, ahora, mo};
use std::{cell::RefCell, path::PathBuf};

pub const JUEGO: &str = "PRUEBA DE RED (DBUEBL)";
const CON_JUEGO: &str = "Dolphin 2612 | JIT64 SC | OpenGL | HLE | DBUEBL";
pub const PERDIDA_ES: &str = "Se perdió la conexión con el servidor...";
const ES: [(&str, &str); 15] = [
    ("&File", "&Archivo"),
    ("&Emulation", "&Emulación"),
    ("&Options", "&Opciones"),
    ("&Tools", "&Herramientas"),
    ("&View", "&Vista"),
    ("&Help", "A&yuda"),
    ("Start &NetPlay...", "Comenzar &juego en red..."),
    ("NetPlay Setup", "Configuración del juego en red"),
    ("NetPlay", "Juego en red"),
    ("Connect", "Conectar"),
    ("Host", "Alojar partida"),
    ("Start", "Empezar"),
    ("OK", "Bien"),
    ("Not found", "No encontrado"),
    (PERDIDA, PERDIDA_ES),
];

type Suceso = Box<dyn FnOnce(&mut Falso)>;

pub struct Falso {
    pub en_espanol: bool,
    /// Como un Qt viejo en Linux: sin la clase de cada ventana.
    pub sin_clase: bool,
    pub abierta: bool,
    pub cerrado: bool,
    pub preparar: bool,
    pub sala: bool,
    /// Los títulos se borran.
    pub minimizado: bool,
    /// El juego se dibuja en su ventana principal, y le cambia el título.
    pub adentro: bool,
    /// Otras ventanas: su clase y lo que dicen.
    pub otras: Vec<(&'static str, &'static str)>,
    /// Una de esas no deja tocar las suyas, y el sistema lo dice.
    pub tapada: bool,
    /// Qué tiene en la barra, si no es lo de siempre.
    pub menus_raros: bool,
    /// Cómo se llama la opción del menú, y cuántas veces se ha desplegado un menú.
    pub opcion: &'static str,
    pub desplegados: u32,
    pub pestanas: [&'static str; 2],
    pub elegida: usize,
    /// Los que ya leyó, y los que están en la lista de la ventana.
    pub leidos: Vec<&'static str>,
    pub lista: Vec<&'static str>,
    pub marcado: Option<usize>,
    pub aloja: bool,
    pub jugando: bool,
    pub termino: Option<Duration>,
    pub personas: Vec<[&'static str; 2]>,
    pub chat: Vec<&'static str>,
    /// Lo que dice el botón del juego. A quien entró le sale apagado.
    pub boton_del_juego: &'static str,
    pub escucha: Option<u16>,
    /// El retraso de la sala.
    pub bufer: u32,
    /// Hasta cuándo no contesta nada.
    pub trabado: Duration,
    /// Cuántas de cada cien veces contesta con un error, y el azar para eso.
    pub fallas: u64,
    pub azar: u64,
    /// Lo que tarda en abrir la sala después del toque. Mientras, no contesta.
    pub tarda: Duration,
    /// Lo que dice en vez de abrirla.
    pub en_vez: Option<&'static str>,
    pub toques: Vec<(Duration, &'static str)>,
    /// A quién se le dejó el frente, en orden: su partida o Burbuja.
    pub al_frente: Vec<&'static str>,
    /// La persona está en otro programa.
    pub en_otro: bool,
    pub pendientes: Vec<(Duration, Suceso)>,
}

thread_local!(static FALSO: RefCell<Falso> = RefCell::new(Falso::nuevo()));

pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// Lo arregla para una prueba.
pub fn falso<T>(que: impl FnOnce(&mut Falso) -> T) -> T {
    FALSO.with_borrow_mut(que)
}

/// Los botones que se tocaron, en orden.
pub fn toques() -> Vec<&'static str> {
    falso(|f| f.toques.iter().map(|t| t.1).collect())
}

impl Falso {
    /// Recién abierto: su ventana sale al segundo, y los juegos ya están leídos.
    pub fn nuevo() -> Self {
        let mut f = Falso {
            en_espanol: false,
            sin_clase: false,
            abierta: false,
            cerrado: false,
            preparar: false,
            sala: false,
            minimizado: false,
            adentro: false,
            otras: Vec::new(),
            tapada: false,
            menus_raros: false,
            opcion: "Start &NetPlay...",
            desplegados: 0,
            pestanas: ["Connect", "Host"],
            elegida: 0,
            leidos: vec!["Otro (GALE01)", JUEGO],
            lista: Vec::new(),
            marcado: None,
            aloja: false,
            jugando: false,
            termino: None,
            personas: Vec::new(),
            chat: Vec::new(),
            boton_del_juego: JUEGO,
            escucha: None,
            bufer: 5,
            trabado: Duration::ZERO,
            fallas: 0,
            azar: 1,
            tarda: ms(400),
            en_vez: None,
            toques: Vec::new(),
            al_frente: Vec::new(),
            en_otro: false,
            pendientes: Vec::new(),
        };
        f.despues(ms(1000), |f| f.abierta = true);
        f
    }

    /// Con la sala ya abierta y dos personas listas.
    pub fn en_sala() -> Self {
        Falso {
            abierta: true,
            sala: true,
            aloja: true,
            personas: vec![["Ana", "OK"], ["Beto", "OK"]],
            ..Falso::nuevo()
        }
    }

    pub fn despues(&mut self, cuanto: Duration, que: impl FnOnce(&mut Falso) + 'static) {
        self.pendientes.push((ahora() + cuanto, Box::new(que)));
    }

    fn al_dia(&mut self) {
        while let Some(i) = self.pendientes.iter().position(|p| p.0 <= ahora()) {
            let (_, suceso) = self.pendientes.remove(i);
            suceso(self);
        }
    }

    fn azar(&mut self) -> u64 {
        self.azar ^= self.azar << 13;
        self.azar ^= self.azar >> 7;
        self.azar ^= self.azar << 17;
        self.azar
    }

    fn dice(&self, original: &str) -> String {
        let es = ES.iter().find(|(o, _)| self.en_espanol && *o == original);
        es.map_or(original, |(_, es)| es).replace('&', "")
    }

    fn pregunta(&mut self, dice: &'static str) {
        self.otras.push(("QMessageBox", dice));
    }

    fn abrir_sala(&mut self, aloja: bool) {
        self.trabado = ahora() + self.tarda;
        self.despues(self.tarda, move |f| {
            if let Some(dice) = f.en_vez {
                return f.pregunta(dice);
            }
            f.aloja = aloja;
            f.escucha = aloja.then_some(2626);
            f.chat.clear();
            f.personas = vec![[if aloja { "Ana" } else { "Beto" }, "OK"]];
            if !aloja {
                // Los que ya estaban le salen un instante después.
                f.despues(ms(50), |f| f.personas.insert(0, ["Ana", "OK"]));
            }
            (f.preparar, f.sala) = (false, true);
        });
    }

    fn cosas(&self, de: &str) -> Vec<Cosa<&'static str>> {
        let cosa = |papel, nombre: String, mano| Cosa {
            papel,
            nombre,
            activa: true,
            mano,
        };
        let con = |papel, original: &str, mano| cosa(papel, self.dice(original), mano);
        match de {
            "principal" => vec![
                con(Papel::Otro, "", "titulo"),
                con(Papel::Barra, "", "barra"),
                con(Papel::Otro, "", "centro"),
            ],
            "barra" if self.menus_raros => vec![con(Papel::Menu, "Cosas", "cosas")],
            "barra" => [
                "&File",
                "&Emulation",
                "&Options",
                "&Tools",
                "&View",
                "&Help",
            ]
            .map(|m| con(Papel::Menu, m, m))
            .into(),
            "&Tools" => vec![
                con(Papel::Menu, "Browse &NetPlay Sessions...", "ver salas"),
                con(Papel::Menu, self.opcion, "comenzar"),
            ],
            "preparar" => vec![
                con(Papel::Letrero, "Nickname:", "letrero"),
                con(Papel::Pestanas, "", "pestanas"),
            ],
            "pestanas" => vec![
                con(Papel::Pestana, self.pestanas[0], "pestaña 0"),
                con(Papel::Pestana, self.pestanas[1], "pestaña 1"),
                con(Papel::Otro, "", "hoja"),
            ],
            "hoja" if self.elegida == 0 => vec![con(Papel::Boton, "Connect", "conectar")],
            "hoja" => vec![
                con(Papel::Lista, "", "lista"),
                con(Papel::Boton, "Host", "alojar"),
            ],
            "lista" => {
                let manos = ["renglón 0", "renglón 1", "renglón 2"];
                let juegos = self.lista.iter().zip(manos);
                juegos.map(|(j, m)| con(Papel::Renglon, j, m)).collect()
            }
            "sala" => {
                let juego = con(Papel::Boton, self.boton_del_juego, "juego");
                let activa = self.aloja && !self.jugando;
                let mut hay = vec![con(Papel::Otro, "", "partes"), Cosa { activa, ..juego }];
                let empezar = con(Papel::Boton, "Start", "empezar");
                hay.extend(self.aloja.then_some(Cosa { activa, ..empezar }));
                hay
            }
            "partes" => vec![
                con(Papel::Tabla, "", "tabla"),
                con(Papel::Letrero, "Chat", "chat"),
                con(Papel::Numero, "", "búfer"),
            ],
            "avance" => vec![
                con(Papel::Letrero, "Sending…", "letrero"),
                con(Papel::Avance, "", "barra de avance"),
            ],
            // Los avisos: su mano es lo que dicen.
            "letrero" | "centro" | "titulo" | "juego" | "chat" | "búfer" => Vec::new(),
            dice => {
                let suyo = self.otras.iter().find(|o| o.1 == dice);
                let letrero = suyo.map(|o| cosa(Papel::Letrero, o.1.into(), "letrero"));
                letrero.into_iter().collect()
            }
        }
    }

    fn toque(&mut self, que: &'static str) {
        self.toques.push((ahora(), que));
        match que {
            "comenzar" => {
                if !self.preparar {
                    self.despues(ms(60), |f| f.preparar = true);
                }
                self.lista = self.leidos.clone();
                self.marcado = None;
            }
            "alojar" | "conectar" => self.despues(ms(100), move |f| {
                if f.sala || f.preparar && f.trabado > ahora() {
                    f.pregunta("A NetPlay Session is already in progress!");
                } else if que == "alojar" && f.marcado != Some(1) {
                    f.pregunta("You must select a game to host!");
                } else {
                    f.abrir_sala(que == "alojar");
                }
            }),
            "empezar" => self.despues(ms(100), |f| {
                if f.personas.iter().any(|p| p[1] != "OK") {
                    f.pregunta("Not all players have the game. Do you really want to start?");
                } else if f.termino.is_some_and(|t| ahora() - t < ms(1000)) {
                    f.pregunta("An error occurred.");
                } else {
                    f.jugando = true;
                }
            }),
            _ => panic!("nadie debía tocar «{que}»"),
        }
    }
}

/// Le pregunta algo: pasa un milisegundo, y con él lo que ya tocaba.
fn pedir<T>(que: impl FnOnce(&mut Falso) -> Result<T, Tropiezo>) -> Result<T, Tropiezo> {
    sleep(ms(1));
    falso(|f| {
        f.al_dia();
        if f.trabado > ahora() {
            sleep((f.trabado - ahora()).min(ms(5000)));
            f.al_dia();
            if f.trabado > ahora() {
                return Err(tardo("trabado"));
            }
        }
        let falla = f.azar() % 100 < f.fallas;
        // La mitad de los errores llegan cuando ya hizo lo que se le pidió.
        if falla && f.azar().is_multiple_of(2) {
            return Err(tardo("antes"));
        }
        let salio = que(f)?;
        if falla {
            Err(tardo("después"))
        } else {
            Ok(salio)
        }
    })
}

pub struct Manitas {
    idiomas: Option<Carpeta>,
}

impl Manos for Manitas {
    type Mano = &'static str;

    fn tomar(_: u32) -> Result<Self, Tropiezo> {
        let idiomas = falso(|f| f.en_espanol).then(|| {
            let carpeta = Carpeta::nueva("falso");
            carpeta.escribir("es/dolphin-emu.mo", &mo(&ES));
            carpeta
        });
        Ok(Manitas { idiomas })
    }
    fn vive(&mut self) -> bool {
        !falso(|f| f.cerrado)
    }
    fn textos(&self) -> Vec<PathBuf> {
        self.idiomas.iter().map(|c| c.ruta.clone()).collect()
    }
    fn ventanas(&mut self) -> Result<Vec<Ventana<&'static str>>, Tropiezo> {
        pedir(|f| {
            let principal = if f.adentro { CON_JUEGO } else { "Dolphin 2612" };
            let suyas = [
                (f.abierta, "MainWindow", principal, "principal"),
                (
                    f.preparar,
                    "NetPlaySetupDialog",
                    "NetPlay Setup",
                    "preparar",
                ),
                (f.sala, "NetPlayDialog", "NetPlay", "sala"),
            ];
            let suyas = suyas.iter().filter(|s| s.0 && !f.cerrado);
            let suyas = suyas.map(|(_, clase, titulo, mano)| (*clase, f.dice(titulo), *mano));
            let otras = f.otras.iter().map(|(clase, dice)| {
                let titulo = match *clase {
                    "RenderWidget" => CON_JUEGO,
                    _ => "Título",
                };
                (*clase, titulo.to_string(), *dice)
            });
            let ventana = |(clase, titulo, mano): (&str, String, &'static str)| Ventana {
                numero: mano.bytes().map(u64::from).sum(),
                clase: if f.sin_clase { "" } else { clase }.into(),
                cosa: Cosa {
                    papel: match f.sin_clase && clase == "QMessageBox" {
                        true => Papel::Aviso,
                        false => Papel::Ventana,
                    },
                    nombre: if f.minimizado { String::new() } else { titulo },
                    activa: !f.tapada || !["principal", "preparar", "sala"].contains(&mano),
                    mano,
                },
            };
            Ok(suyas.chain(otras).map(ventana).collect())
        })
    }
    fn hijos(&mut self, de: &&'static str) -> Result<Vec<Cosa<&'static str>>, Tropiezo> {
        pedir(|f| Ok(f.cosas(de)))
    }
    fn opciones(&mut self, menu: &&'static str) -> Result<Vec<Cosa<&'static str>>, Tropiezo> {
        // Abrirlo y cerrarlo en Windows, lo más rápido que puede ser.
        sleep(ms(15));
        pedir(|f| {
            f.desplegados += 1;
            Ok(f.cosas(menu))
        })
    }
    fn texto(&mut self, de: &&'static str) -> String {
        let chat = pedir(|f| Ok(f.chat.join("\n")));
        match *de {
            "chat" => chat.unwrap_or_default(),
            _ => String::new(),
        }
    }
    fn celdas(&mut self, tabla: &&'static str) -> Result<Vec<[String; 2]>, Tropiezo> {
        assert_eq!(*tabla, "tabla");
        pedir(|f| {
            let personas = f.personas.iter();
            Ok(personas.map(|[n, e]| [n.to_string(), f.dice(e)]).collect())
        })
    }
    fn tocar(&mut self, que: &&'static str) -> Result<(), Tropiezo> {
        pedir(|f| {
            f.toque(que);
            Ok(())
        })
    }
    fn elegir(&mut self, que: &&'static str) -> Result<bool, Tropiezo> {
        pedir(|f| {
            match *que {
                "pestaña 0" => f.elegida = 0,
                "pestaña 1" => f.elegida = 1,
                "renglón 1" => f.marcado = Some(1),
                _ => panic!("nadie debía elegir «{que}»"),
            }
            Ok(true)
        })
    }
    fn poner(&mut self, donde: &&'static str, numero: u32) -> Result<bool, Tropiezo> {
        assert_eq!(*donde, "búfer");
        pedir(|f| {
            f.bufer = numero;
            Ok(true)
        })
    }
    fn escucha(&mut self, puerto: u16) -> bool {
        falso(|f| f.escucha) == Some(puerto)
    }
    fn al_frente(&mut self, ventana: u64) -> bool {
        let partida = self.ventanas().unwrap().into_iter();
        let mut partida = partida.filter(|v| v.cosa.nombre == CON_JUEGO);
        assert!(partida.any(|v| v.numero == ventana));
        dejar_el_frente("la partida")
    }
    fn de_regreso(&mut self) -> bool {
        dejar_el_frente("Burbuja")
    }
}

fn dejar_el_frente(a: &'static str) -> bool {
    falso(|f| {
        f.al_frente.extend((!f.en_otro).then_some(a));
        !f.en_otro
    })
}
