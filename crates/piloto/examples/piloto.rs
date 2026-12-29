//! El piloto desde la terminal, para probarlo con un Dolphin de verdad ya abierto: lo usa pruebas/piloto.
//!
//!     piloto alojar  --pid N --juego "(DBUEBL" --puerto 2626
//!     piloto entrar  --pid N
//!     piloto empezar --pid N --cuantos 2
//!     piloto sala    --pid N
//!     piloto retraso --pid N --bufer 22
//!
//! Contesta un renglón JSON y sigue con las órdenes que le lleguen, una por renglón. Con «detener» deja lo que esté haciendo.
//!
//!     piloto mirar   --pid N                                     todo lo que lee en sus ventanas
//!     piloto apretar --pid N --boton Yes                         lo que haría la persona, en inglés
//!     piloto apretar --pid N --menu Data --opcion "No Save Data"
//!
//! Con qué abrir Dolphin, y cómo se llama el juego en su lista (sin `--anfitrion`, para alojar):
//!
//!     piloto argumentos --juego archivo.iso --carpeta C:\Burbuja --yo Ana --puerto 2626 --anfitrion 10.77.0.1
use piloto::{
    Parar, Sala, Tropiezo,
    dolphin::{AMBIENTE, Dolphin, apuntar, bufer, para_alojar, para_entrar},
};
use serde_json::{Map, Value, json};
use std::{
    env,
    error::Error,
    fmt::{self, Write},
    io::stdin,
    net::Ipv4Addr,
    path::Path,
    sync::{LazyLock, Mutex, mpsc},
    thread::spawn,
    time::Instant,
};
use tracing::{
    Event, Level, Metadata, Subscriber,
    field::{Field, Visit},
    span,
};

/// «Detener» para lo que se esté haciendo, y cuándo se tocó.
static BOTON: LazyLock<Mutex<(Parar, Option<Instant>)>> = LazyLock::new(Mutex::default);
/// Lo que el piloto va diciendo que hace.
static NOTAS: Mutex<Vec<(Level, Instant, String)>> = Mutex::new(Vec::new());

fn main() -> Result<(), Box<dyn Error>> {
    tracing::subscriber::set_global_default(Oido)?;
    let pedido = Pedido(env::args().skip(1).collect());
    if pedido.orden() == "argumentos" {
        println!("{}", argumentos(&pedido)?);
        return Ok(());
    }
    let proceso = pedido.dato("pid")?.parse()?;
    if pedido.orden() == "mirar" {
        let ve = piloto::mirar(proceso).unwrap_or_else(|t| format!("{t:?}"));
        println!("{}", tapar(&ve));
        return Ok(());
    }
    if pedido.orden() == "apretar" {
        let camino = match pedido.dato("boton") {
            Ok(boton) => vec![boton],
            Err(_) => vec![pedido.dato("menu")?, pedido.dato("opcion")?],
        };
        println!("{:?}", piloto::apretar(proceso, &camino));
        return Ok(());
    }
    let (manda, ordenes) = mpsc::channel();
    manda.send(pedido)?;
    spawn(move || {
        for renglon in stdin().lines().map_while(Result::ok) {
            if renglon.trim() == "detener" {
                let mut boton = BOTON.lock().unwrap();
                boton.1 = Some(Instant::now());
                boton.0.ya();
            } else {
                let partes = renglon.split_whitespace().map(String::from);
                manda.send(Pedido(partes.collect())).unwrap();
            }
        }
    });
    let mut dolphin = None;
    for pedido in ordenes {
        println!("{}", atender(&pedido, proceso, &mut dolphin)?);
    }
    Ok(())
}

struct Pedido(Vec<String>);

impl Pedido {
    fn orden(&self) -> &str {
        self.0.first().map_or("", String::as_str)
    }
    fn dato(&self, nombre: &str) -> Result<&str, String> {
        let mut pares = self.0.windows(2);
        let par = pares.find(|p| p[0].strip_prefix("--") == Some(nombre));
        par.map(|p| p[1].as_str())
            .ok_or_else(|| format!("falta --{nombre}"))
    }
}

fn argumentos(pedido: &Pedido) -> Result<Value, Box<dyn Error>> {
    let juego = Path::new(pedido.dato("juego")?);
    let juegos = apuntar(juego, Path::new(pedido.dato("carpeta")?))?;
    let (yo, puerto) = (pedido.dato("yo")?, pedido.dato("puerto")?.parse()?);
    let suyos = match pedido.dato("anfitrion") {
        Ok(ip) => para_entrar(yo, ip.parse()?, puerto, Some(&juegos)),
        Err(_) => para_alojar(yo, puerto, bufer(&[pedido.dato("ms")?.parse()?]), &juegos),
    };
    let (variable, valor) = AMBIENTE;
    Ok(json!({"argumentos": suyos, "ambiente": {variable: valor}, "nombre": juegos.nombre}))
}

/// Hace lo que se pide, y lo cuenta.
fn atender(
    pedido: &Pedido,
    proceso: u32,
    dolphin: &mut Option<Dolphin>,
) -> Result<Value, Box<dyn Error>> {
    let parar = Parar::default();
    *BOTON.lock().unwrap() = (parar.clone(), None);
    NOTAS.lock().unwrap().clear();
    let desde = Instant::now();
    let salio = hacer(pedido, proceso, dolphin, &parar)?;

    let ms = desde.elapsed().as_millis() as u64;
    let notas = NOTAS.lock().unwrap();
    let de = |nivel| notas.iter().filter(move |n| n.0 == nivel);
    let paso = |(i, (_, cuando, que)): (u32, &(_, Instant, String))| {
        let ms = cuando.duration_since(desde).as_millis() as u64;
        (format!("{i} {que}"), json!(ms))
    };
    let pasos: Map<String, Value> = (1..).zip(de(Level::INFO)).map(paso).collect();
    let errores: Vec<&str> = de(Level::DEBUG).map(|n| n.2.as_str()).collect();
    let mut dicho = json!({
        "orden": pedido.orden(),
        "bien": salio.is_ok(),
        "ms": ms,
        "pasos": pasos,
        "errores": errores,
    });
    if let Some(toque) = BOTON.lock().unwrap().1 {
        dicho["detenido_en"] = json!(toque.elapsed().as_millis() as u64);
    }
    match salio {
        Ok(None) => (),
        Ok(Some(sala)) => {
            let persona = |p: &piloto::Persona| json!({"nombre": p.nombre, "juego": format!("{:?}", p.juego)});
            dicho["personas"] = sala.personas.iter().map(persona).collect();
            dicho["jugando"] = json!(sala.jugando);
        }
        Err(t) => {
            dicho["tropiezo"] = json!(format!("{t:?}").split('(').next());
            dicho["dice"] = match t {
                Tropiezo::Pregunta(d) | Tropiezo::NoSeParece(d) | Tropiezo::Tardo(d) => json!(d),
                _ => json!(""),
            };
        }
    }
    Ok(dicho)
}

fn hacer(
    pedido: &Pedido,
    proceso: u32,
    dolphin: &mut Option<Dolphin>,
    parar: &Parar,
) -> Result<Result<Option<Sala>, Tropiezo>, Box<dyn Error>> {
    let dolphin = match dolphin {
        Some(d) => d,
        None => match Dolphin::tomar(proceso, parar) {
            Ok(d) => dolphin.insert(d),
            Err(t) => return Ok(Err(t)),
        },
    };
    let salio = match pedido.orden() {
        "alojar" => {
            let (juego, puerto) = (pedido.dato("juego")?, pedido.dato("puerto")?.parse()?);
            dolphin.alojar(juego, puerto, parar)
        }
        "entrar" => dolphin.entrar(parar),
        "empezar" => dolphin.empezar(pedido.dato("cuantos")?.parse()?, parar),
        "retraso" => dolphin.retraso(pedido.dato("bufer")?.parse()?, parar),
        "sala" => return Ok(dolphin.sala(parar)),
        otra => return Err(format!("no conozco la orden «{otra}»").into()),
    };
    Ok(salio.map(|()| None))
}

/// La sala de quien aloja enseña su dirección de internet.
fn tapar(texto: &str) -> String {
    let de_ip = |c: char| c.is_ascii_digit() || c == '.';
    let mut tapado = String::new();
    let mut resto = texto;
    while let Some(primera) = resto.chars().next() {
        let fin = resto.find(|c| de_ip(c) != de_ip(primera));
        let (trozo, sigue) = resto.split_at(fin.unwrap_or(resto.len()));
        tapado += match trozo.parse::<Ipv4Addr>() {
            Ok(_) => "(una dirección)",
            Err(_) => trozo,
        };
        resto = sigue;
    }
    tapado
}

struct Oido;

impl Subscriber for Oido {
    fn enabled(&self, m: &Metadata<'_>) -> bool {
        m.is_event() && m.target().starts_with("piloto")
    }
    fn event(&self, e: &Event<'_>) {
        let mut dice = Dice(String::new());
        e.record(&mut dice);
        let nota = (*e.metadata().level(), Instant::now(), dice.0);
        NOTAS.lock().unwrap().push(nota);
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

struct Dice(String);

impl Visit for Dice {
    fn record_debug(&mut self, _: &Field, v: &dyn fmt::Debug) {
        let _ = write!(self.0, "{v:?}");
    }
}
