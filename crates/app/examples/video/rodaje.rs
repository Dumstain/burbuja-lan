//! Graba una obra cuadro por cuadro. El tiempo lo lleva el cuadro: el mismo guion da siempre el mismo video.
use crate::{
    camara::Camara,
    compositor::{Compositor, Plano},
    cursor::Cursor,
    curva::{suave, tramo},
    director::{Director, JUEGOS},
    portadas,
    rotulista::{Estampa, Rotulista, Titulo},
    secuencias::Secuencias,
};
use anyhow::Context as _;
use app::{
    estudio::Video,
    interfaz::servicios::Ninguno,
    toma::{Plan, Toma},
};
use comun::api::Idioma;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use sonido::Sonido;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

/// La simulación va siempre a este paso, aunque el video lleve la mitad de cuadros.
pub const PASO: f64 = 1. / 60.;

/// Algo que pasa en un segundo dado.
pub type Acto = (f64, Box<dyn FnOnce(&mut Rodaje) -> anyhow::Result<()>>);

/// Lo que se ajusta antes de cada cuadro.
pub type Cada = Box<dyn Fn(&mut Rodaje, f64) -> anyhow::Result<()>>;

/// Qué queda de una obra.
pub enum Sale {
    Video,
    /// Una foto del primer cuadro.
    Foto,
    /// Cuadros sueltos: el nombre de cada secuencia, de qué segundo a cuál. Sin cursor, y con la lista de lo que se tocó.
    Secuencias(Vec<(&'static str, f64, f64)>),
}

/// El guion completo de un video.
pub struct Obra {
    /// El segundo en que empieza y en el que acaba.
    pub desde: f64,
    pub dura: f64,
    pub sale: Sale,
    pub cuadros_por_segundo: u32,
    pub salida: [u32; 2],
    /// Lo que mide la ventana en cada segundo, en puntos.
    pub ventana: fn(f64) -> Vec2,
    pub densidad: f32,
    /// Una de `mentira::ESCENAS`: de ahí salen la gente y los juegos.
    pub escena: &'static str,
    pub camara: Camara,
    pub titulos: Vec<Titulo>,
    pub mano: Cursor,
    pub carga: Option<Carga>,
    pub actos: Vec<Acto>,
    /// Lo que cambia poco a poco: la luz, la orilla, el tráfico.
    pub cada: Cada,
    pub velo: fn(f64) -> ([f32; 3], f32),
    /// Segundos del final que se funden con lo que hubo antes de `desde`, para que el bucle no brinque.
    pub bucle: f64,
}

/// El archivo de una cápsula: la mano lo trae desde que entra y lo suelta en ese segundo.
pub struct Carga {
    pub suelta: f64,
    /// Cuántas veces más grande que como cuelga de un cursor.
    pub talla: f32,
}

/// Lo que las manos y los actos pueden tocar.
pub struct Rodaje {
    pub toma: Toma,
    pub director: Arc<Director>,
    pub idioma: Idioma,
    /// La portada de cada juego, por su identificador, y la de un lugar vacío.
    pub portadas: Vec<(&'static str, PathBuf)>,
    pub hueco: PathBuf,
}

/// Los segundos sueltos que se guardan como imagen en vez de grabar: desde, hasta y cada cuánto.
pub type Muestra = (f64, f64, f64);

pub fn grabar(
    obra: Obra,
    idioma: Idioma,
    nombre: &str,
    carpeta: &Path,
    muestra: Option<Muestra>,
) -> anyhow::Result<()> {
    std::fs::create_dir_all(carpeta)?;
    let empezo = Instant::now();
    let Obra {
        mut mano,
        camara,
        cada,
        velo,
        desde,
        dura,
        sale,
        bucle,
        ..
    } = obra;
    let mut actos = VecDeque::from(obra.actos);
    actos.make_contiguous().sort_by(|a, b| a.0.total_cmp(&b.0));
    let salida = vec2(obra.salida[0] as f32, obra.salida[1] as f32);
    let total = (dura / PASO).round() as i64;
    let tope = recorrer(&camara, obra.ventana, dura, obra.densidad, salida)?;
    let aparte = std::env::temp_dir().join("burbuja-portadas");
    let imagenes = portadas::preparar(&JUEGOS.map(|j| j.0), &aparte)?;
    let mut director = None;
    let toma = Toma::con_motor(
        Plan {
            escena: obra.escena,
            medida: tope,
            densidad: obra.densidad,
            idioma,
            retoque: |_| (),
            servicios: Box::new(Ninguno::default()),
        },
        |mentira| {
            let d = Arc::new(Director::nuevo(&*mentira, &imagenes));
            director = Some(d.clone());
            d
        },
    )?;
    let director = director.context("la toma no pidió motor")?;
    let mut r = Rodaje {
        toma,
        director,
        idioma,
        portadas: imagenes,
        hueco: portadas::hueco(&aparte)?,
    };
    println!("{nombre}: {}", r.toma.estudio.lienzo().grafica());
    let mut compositor = Compositor::nuevo(&r.toma.estudio, obra.salida)?;
    let mut rotulista = Rotulista::nuevo(&r.toma.estudio)?;
    let titulos = obra
        .titulos
        .iter()
        .map(|t| rotulista.escribir(&r.toma.estudio, t, salida));
    let titulos: Vec<Estampa> = titulos.collect::<Result<_, _>>()?;
    let sin_mano = !matches!(sale, Sale::Video);
    let carga = obra.carga.as_ref();
    // Sin cursor del que colgarse, el archivo va centrado donde iría la punta.
    let cuelga = if sin_mano { Vec2::ZERO } else { vec2(34., 46.) };
    let archivo = carga
        .map(|c| rotulista.archivo(&r.toma.estudio, c.talla, cuelga))
        .transpose()?;

    let muestra = match sale {
        Sale::Foto => Some((desde, desde, 1.)),
        _ => muestra,
    };
    let fotos = |una| {
        let (carpeta, nombre) = (carpeta.to_owned(), nombre.to_owned());
        Destino::Fotos(carpeta, nombre, VecDeque::new(), obra.salida, una)
    };
    let mut destino = match (muestra, sale) {
        (_, Sale::Foto) => fotos(true),
        (Some(_), _) => fotos(false),
        (None, Sale::Secuencias(tramos)) => {
            Destino::Secuencias(Secuencias::nuevas(carpeta, idioma, tramos, obra.salida)?)
        }
        (None, Sale::Video) => {
            let [ancho, alto] = obra.salida;
            let ruta = carpeta.join(format!("{nombre}.mp4"));
            Destino::Video(Video::con_calidad(
                &ruta,
                ancho,
                alto,
                obra.cuadros_por_segundo,
                10,
            )?)
        }
    };
    let mut sonidos: Vec<(f64, Sonido)> = vec![];
    // Lo que hay antes del primer cuadro: la escena se calma, y si hay bucle se guarda lo que irá al final. Un bucle que se junta
    // a media vuelta corre también lo que no se graba de ella.
    let primero = (desde / PASO).round() as i64;
    let previo = (2.5 / PASO) as i64;
    let cada_cuanto = (60 / obra.cuadros_por_segundo).max(1) as i64;
    let del_bucle = (bucle / PASO).round() as i64;
    let cero = if del_bucle > 0 { 0 } else { primero };
    let mut antes: VecDeque<Vec<u8>> = VecDeque::new();
    let mut salen = 0;
    for n in cero - previo..total {
        let t = n as f64 * PASO;
        while actos.front().is_some_and(|a| a.0 <= t + 1e-9)
            && let Some((cuando, acto)) = actos.pop_front()
        {
            acto(&mut r).with_context(|| format!("lo del segundo {cuando}"))?;
        }
        r.toma.estudio.medir((obra.ventana)(t))?;
        cada(&mut r, t)?;
        mano.mover(&mut r, t)?;
        r.toma.cuadro(PASO as f32);
        mano.comprobar(&r, t)?;
        r.director.revisar()?;
        sonidos.extend(r.toma.interfaz.sonidos().iter().map(|s| (t, s.0)));

        let del_previo = n < primero && n >= primero - del_bucle && muestra.is_none();
        let toca =
            n.rem_euclid(cada_cuanto) == 0 && (del_previo || n >= primero && se_quiere(muestra, n));
        if !toca {
            continue;
        }
        let e = &r.toma.estudio;
        let recorte = camara.en(t, e.medida(), obra.densidad, salida)?;
        let ve = |p: Pos2| ((p - recorte.min) * (salida.x / recorte.width())).to_pos2();
        let mut estampas: Vec<_> = titulos.iter().filter_map(|x| x.en(t)).collect();
        if let (Some(a), Some(c), Some(p)) = (&archivo, carga, mano.punta()) {
            // Se encoge y se va antes de que la hoja que abre se alcance a leer.
            let cae = tramo(t, c.suelta, c.suelta + 0.1) as f32;
            let caja = a.caja.translate(ve(p).to_vec2());
            let caja = Rect::from_center_size(caja.center(), caja.size() * (1. - 0.4 * cae));
            estampas.push((&a.marco, caja, 1. - cae));
        }
        let plano = Plano {
            recorte,
            estampas,
            cursor: mano.visto(t, ve).filter(|_| !sin_mano),
            velo: velo(t),
        };
        match &mut destino {
            Destino::Fotos(_, _, cola, ..) => cola.push_back(t),
            Destino::Secuencias(s) => s.viene(n),
            Destino::Video(_) => {}
        }
        let mut guarda = |datos: Vec<u8>| -> anyhow::Result<()> {
            // Los cuadros salen en orden: primero los del previo, que se apartan.
            let en = salen - del_bucle / cada_cuanto;
            salen += 1;
            if muestra.is_none() && en < 0 {
                antes.push_back(datos);
                return Ok(());
            }
            let falta = (total - primero) / cada_cuanto - en;
            let datos = match antes.len() as i64 >= falta {
                true => fundir(datos, antes.pop_front(), falta, del_bucle / cada_cuanto),
                false => datos,
            };
            destino.poner(&datos)
        };
        if let Some(datos) = compositor.componer(e, &plano)? {
            guarda(datos)?;
        }
        if n + cada_cuanto >= total || muestra.is_some() {
            while let Some(datos) = compositor.recoger() {
                guarda(datos)?;
            }
        }
        if n % 600 == 0 {
            println!("{nombre}: segundo {t:.0} de {dura:.0}");
        }
    }
    rotulista.terminar();
    mano.termino()?;
    if let Destino::Secuencias(s) = destino {
        let k = salida.x / tope.x;
        let toques = mano.toques.iter().map(|(t, p)| (*t, *p * k));
        s.terminar(&toques.collect::<Vec<_>>())?;
    } else if let Destino::Video(v) = destino {
        v.terminar()?;
        let lista: Vec<_> = sonidos
            .iter()
            .map(|(t, s)| (t - desde, s))
            .filter(|(t, _)| *t >= 0.)
            .map(|(t, s)| {
                serde_json::json!({ "segundo": (t * 1000.).round() / 1000., "sonido": s.nombre() })
            })
            .collect();
        let ruta = carpeta.join(format!("{nombre}.sonidos.json"));
        std::fs::write(&ruta, serde_json::to_string_pretty(&lista)? + "\n")?;
    }
    println!("{nombre}: listo en {:.0} s", empezo.elapsed().as_secs_f32());
    Ok(())
}

/// Revisa el camino entero de la cámara y dice cuánto mide la ventana más grande.
pub fn recorrer(
    camara: &Camara,
    ventana: fn(f64) -> Vec2,
    dura: f64,
    densidad: f32,
    salida: Vec2,
) -> anyhow::Result<Vec2> {
    let mut tope = Vec2::ZERO;
    for n in 0..(dura / PASO).round() as i64 {
        let t = n as f64 * PASO;
        camara.en(t, ventana(t), densidad, salida)?;
        tope = tope.max(ventana(t));
    }
    Ok(tope)
}

fn se_quiere(muestra: Option<Muestra>, n: i64) -> bool {
    let Some((desde, hasta, cada)) = muestra else {
        return true;
    };
    let (a, b) = ((desde / PASO).round() as i64, (hasta / PASO).round() as i64);
    let c = ((cada / PASO).round() as i64).max(1);
    n >= a && n <= b && (n - a) % c == 0
}

/// Mezcla un cuadro del final con uno de antes del principio. `falta`: cuántos quedan contando este, de `total`.
fn fundir(mut datos: Vec<u8>, antes: Option<Vec<u8>>, falta: i64, total: i64) -> Vec<u8> {
    let Some(antes) = antes else { return datos };
    let k = suave(1. - (falta as f64 - 0.5) / total as f64) as f32;
    for (a, b) in datos.iter_mut().zip(antes) {
        *a = (*a as f32 + (b as f32 - *a as f32) * k).round() as u8;
    }
    datos
}

enum Destino {
    Video(Video),
    /// Carpeta, nombre, los segundos de los cuadros que vienen en camino, su medida, y si es una sola.
    Fotos(PathBuf, String, VecDeque<f64>, [u32; 2], bool),
    Secuencias(Secuencias),
}

impl Destino {
    fn poner(&mut self, datos: &[u8]) -> anyhow::Result<()> {
        match self {
            Destino::Video(v) => v.crudo(datos),
            Destino::Secuencias(s) => s.poner(datos),
            Destino::Fotos(carpeta, nombre, cola, [ancho, alto], una) => {
                let t = cola.pop_front().context("llegó un cuadro de más")?;
                let segundo = if *una {
                    String::new()
                } else {
                    format!("-{t:06.3}")
                };
                let ruta = carpeta.join(format!("{nombre}{segundo}.png"));
                let tipo = image::ExtendedColorType::Rgba8;
                Ok(image::save_buffer(ruta, datos, *ancho, *alto, tipo)?)
            }
        }
    }
}

/// Todo el cuadro, para las obras que enseñan la ventana entera.
pub fn entera(ventana: Vec2) -> Camara {
    let r = Rect::from_min_size(pos2(0., 0.), ventana);
    Camara::nueva(&[(0., 0., r.center().y as f64, r.width() as f64)])
}
