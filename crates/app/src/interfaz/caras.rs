//! Fotos de personas y portadas de juegos como texturas. Se leen en otro hilo, con límites, y las que llevan más tiempo sin
//! verse se sueltan al pasar del tope de memoria. En ese hilo también se abre el vidrio de las cápsulas, que ese sí se queda.
use crate::{
    piezas::{Cara, capsula},
    tema::otro_cuadro,
};
use comun::api::{Figura, Foto, Motor};
use eframe::egui::{
    ColorImage, Context, TextureFilter, TextureHandle, TextureId, TextureOptions, Vec2, vec2,
};
use image::{ImageReader, Limits, RgbaImage, imageops::FilterType};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

/// Tope de todo lo guardado aquí. Aparte, cada burbuja de la escena tiene su foto en la gráfica: 1.3 MB, y son 17 cuando más.
const TOPE: usize = 16 << 20;
/// Cuántas que no se pudieron leer se recuerdan, para no volver a leerlas en cada cuadro.
const MALAS: usize = 200;
/// Lo más que se lee de un archivo de imagen.
const TOPE_ARCHIVO: u64 = 16 << 20;
/// La foto de una burbuja de la escena, y la de un renglón o el elector.
const LADO_GRANDE: u32 = 512;
const LADO_CHICA: u32 = 128;
const LADO_PORTADA: u32 = 384;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Que {
    Figura(Figura, Talla),
    Persona([u8; 32], Talla),
    Juego(PathBuf),
    /// El de las cápsulas.
    Vidrio,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Talla {
    /// Para un renglón: una textura de egui.
    Chica,
    /// Para la escena, que sube su propia copia: solo los píxeles.
    Grande,
}
impl Que {
    fn de(foto: &Foto, talla: Talla) -> Que {
        match foto {
            Foto::Figura(f) => Que::Figura(*f, talla),
            Foto::Imagen(h) => Que::Persona(*h, talla),
        }
    }
    fn lado(&self) -> u32 {
        match self {
            Que::Figura(_, Talla::Grande) | Que::Persona(_, Talla::Grande) => LADO_GRANDE,
            Que::Figura(_, Talla::Chica) | Que::Persona(_, Talla::Chica) => LADO_CHICA,
            Que::Juego(_) => LADO_PORTADA,
            // Viene a su medida.
            Que::Vidrio => u32::MAX,
        }
    }
}

enum Imagen {
    Textura(TextureHandle, Vec2),
    Pixeles(Arc<RgbaImage>),
}
struct Lista {
    imagen: Imagen,
    bytes: usize,
    usada: u64,
}
enum Ficha {
    Pedida,
    Lista(Lista),
    Mala,
}

type Pedido = (Que, PathBuf);
type Llegada = (Que, Option<RgbaImage>);

pub struct Caras {
    ctx: Context,
    /// Sin hilo, se lee en el momento: así dos fotos del estudio salen iguales.
    pide: Option<mpsc::Sender<Pedido>>,
    llega: mpsc::Receiver<Llegada>,
    fichas: HashMap<Que, Ficha>,
    cuadro: u64,
}

impl Caras {
    pub fn nuevas(ctx: &Context) -> Caras {
        let (pide, pedidos) = mpsc::channel::<Pedido>();
        let (manda, llega) = mpsc::channel::<Llegada>();
        let despierta = ctx.clone();
        let hilo = std::thread::Builder::new()
            .name("imagenes".into())
            .spawn(move || {
                while let Ok((que, ruta)) = pedidos.recv() {
                    let imagen = leer(&que, &ruta);
                    if manda.send((que, imagen)).is_err() {
                        return;
                    }
                    otro_cuadro(&despierta);
                }
            });
        if let Err(e) = &hilo {
            tracing::warn!("las imágenes se leerán en el hilo de dibujo: {e}");
        }
        Caras {
            ctx: ctx.clone(),
            pide: hilo.is_ok().then_some(pide),
            llega,
            fichas: HashMap::new(),
            cuadro: 0,
        }
    }

    pub fn inmediatas(ctx: &Context) -> Caras {
        Caras {
            ctx: ctx.clone(),
            pide: None,
            llega: mpsc::channel().1,
            fichas: HashMap::new(),
            cuadro: 0,
        }
    }

    #[cfg(test)]
    pub fn cuantas(&self) -> usize {
        self.fichas.len()
    }

    /// Al empezar cada cuadro: recibe lo que se terminó de leer y suelta lo que sobra.
    pub fn recibir(&mut self) {
        self.cuadro += 1;
        while let Ok((que, imagen)) = self.llega.try_recv() {
            self.guardar(que, imagen);
        }
        if capsula::por_traer(&self.ctx) {
            self.pedir(Que::Vidrio, || Some(PathBuf::new()));
        }
        let mut total: usize = self.fichas.values().map(Ficha::bytes).sum();
        while total > TOPE {
            let vieja = self
                .fichas
                .iter()
                .filter_map(|(q, f)| match f {
                    Ficha::Lista(l) if l.usada + 1 < self.cuadro => Some((l.usada, q)),
                    _ => None,
                })
                .min_by_key(|(usada, _)| *usada)
                .map(|(_, q)| q.clone());
            let Some(q) = vieja else { return };
            total -= self.fichas.remove(&q).map_or(0, |f| f.bytes());
        }
    }

    fn guardar(&mut self, que: Que, imagen: Option<RgbaImage>) {
        let Some(imagen) = imagen else {
            // Las que no se pudieron leer no pesan, pero tampoco se quedan para siempre: se vuelven a probar.
            let mala = |f: &Ficha| matches!(f, Ficha::Mala);
            if self.fichas.values().filter(|f| mala(f)).count() >= MALAS {
                self.fichas.retain(|_, f| !mala(f));
            }
            self.fichas.insert(que, Ficha::Mala);
            return;
        };
        let bytes = imagen.as_raw().len();
        let lista = if que.lado() == LADO_GRANDE {
            Lista {
                imagen: Imagen::Pixeles(Arc::new(imagen)),
                bytes,
                usada: self.cuadro,
            }
        } else {
            let (ancho, alto) = imagen.dimensions();
            let medida = [ancho as usize, alto as usize];
            let color = match que {
                Que::Vidrio => ColorImage::from_rgba_premultiplied(medida, imagen.as_raw()),
                _ => ColorImage::from_rgba_unmultiplied(medida, imagen.as_raw()),
            };
            // Se ven más chicas que la imagen: sin niveles intermedios salen granuladas.
            let suave = TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear));
            let textura = self.ctx.load_texture(format!("{que:?}"), color, suave);
            if que == Que::Vidrio {
                self.fichas.remove(&que);
                return capsula::llego(&self.ctx, textura);
            }
            Lista {
                imagen: Imagen::Textura(textura, vec2(ancho as f32, alto as f32)),
                // Con sus niveles.
                bytes: bytes * 4 / 3,
                usada: self.cuadro,
            }
        };
        self.fichas.insert(que, Ficha::Lista(lista));
    }

    fn pedir(&mut self, que: Que, ruta: impl FnOnce() -> Option<PathBuf>) -> Option<&Imagen> {
        if !self.fichas.contains_key(&que) {
            let ruta = ruta()?;
            match &self.pide {
                Some(hilo) if hilo.send((que.clone(), ruta.clone())).is_ok() => {
                    self.fichas.insert(que.clone(), Ficha::Pedida);
                }
                _ => {
                    let imagen = leer(&que, &ruta);
                    self.guardar(que.clone(), imagen);
                }
            }
        }
        match self.fichas.get_mut(&que) {
            Some(Ficha::Lista(l)) => {
                l.usada = self.cuadro;
                Some(&l.imagen)
            }
            _ => None,
        }
    }

    fn persona(&mut self, foto: &Foto, talla: Talla, motor: &dyn Motor) -> Option<&Imagen> {
        self.pedir(Que::de(foto, talla), || match foto {
            Foto::Figura(_) => Some(PathBuf::new()),
            Foto::Imagen(_) => motor.imagen(foto),
        })
    }

    pub fn cara(&mut self, foto: &Foto, motor: &dyn Motor) -> Cara {
        match self.persona(foto, Talla::Chica, motor) {
            Some(Imagen::Textura(t, _)) => Cara::nueva(t.id()),
            _ => Cara::default(),
        }
    }

    /// Los píxeles, para ponerle la foto a una burbuja de la escena.
    pub fn pixeles(&mut self, foto: &Foto, motor: &dyn Motor) -> Option<Arc<RgbaImage>> {
        match self.persona(foto, Talla::Grande, motor)? {
            Imagen::Pixeles(p) => Some(p.clone()),
            Imagen::Textura(..) => None,
        }
    }

    /// La portada o el icono de un juego y lo que mide: puede ser vertical, un encabezado ancho o un icono chico.
    pub fn portada(&mut self, ruta: &Path) -> Option<(TextureId, Vec2)> {
        match self.pedir(Que::Juego(ruta.into()), || Some(ruta.into()))? {
            Imagen::Textura(t, medida) => Some((t.id(), *medida)),
            Imagen::Pixeles(_) => None,
        }
    }
}

impl Ficha {
    fn bytes(&self) -> usize {
        match self {
            Ficha::Lista(l) => l.bytes,
            _ => 0,
        }
    }
}

fn leer(que: &Que, ruta: &Path) -> Option<RgbaImage> {
    let datos = match que {
        Que::Figura(f, _) => figura(*f).to_vec(),
        Que::Persona(..) | Que::Juego(_) => archivo(ruta)?,
        Que::Vidrio => return capsula::armar(),
    };
    let lado = que.lado();
    let mut lector = ImageReader::new(Cursor::new(datos))
        .with_guessed_format()
        .ok()?;
    let mut limites = Limits::default();
    limites.max_image_width = Some(8192);
    limites.max_image_height = Some(8192);
    limites.max_alloc = Some(96 << 20);
    lector.limits(limites);
    let imagen = match lector.decode() {
        Ok(i) => i,
        Err(e) => {
            tracing::debug!("una imagen no se pudo leer: {e}");
            return None;
        }
    };
    let grande = imagen.width().max(imagen.height()) > lado;
    Some(if grande {
        imagen
            .resize(lado, lado, FilterType::CatmullRom)
            .into_rgba8()
    } else {
        imagen.into_rgba8()
    })
}

fn archivo(ruta: &Path) -> Option<Vec<u8>> {
    let mut v = vec![];
    let f = std::fs::File::open(ruta).ok()?;
    f.take(TOPE_ARCHIVO + 1).read_to_end(&mut v).ok()?;
    (v.len() as u64 <= TOPE_ARCHIVO).then_some(v)
}

fn figura(f: Figura) -> &'static [u8] {
    macro_rules! figura {
        ($n:literal) => {
            include_bytes!(concat!("../../recursos/figuras/", $n, ".jpg"))
        };
    }
    match f {
        Figura::Gota => figura!("gota"),
        Figura::Margarita => figura!("margarita"),
        Figura::Pez => figura!("pez"),
        Figura::Mariposa => figura!("mariposa"),
        Figura::Hoja => figura!("hoja"),
        Figura::Globo => figura!("globo"),
        Figura::Planeta => figura!("planeta"),
        Figura::Catarina => figura!("catarina"),
        Figura::Tortuga => figura!("tortuga"),
        Figura::Medusa => figura!("medusa"),
        Figura::Nube => figura!("nube"),
        Figura::Rana => figura!("rana"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sistema::carpeta_de_prueba;

    #[test]
    fn todas_las_figuras_se_leen() {
        for f in Figura::TODAS {
            for (talla, lado) in [(Talla::Grande, 512), (Talla::Chica, 128)] {
                let i = leer(&Que::Figura(f, talla), Path::new("")).unwrap();
                assert_eq!(i.dimensions(), (lado, lado), "{f:?}");
            }
        }
    }

    #[test]
    fn las_que_no_se_pueden_leer_no_se_juntan() {
        let mut caras = Caras::inmediatas(&Context::default());
        for n in 0..1_000 {
            let ruta = PathBuf::from(format!("no-hay-{n}.png"));
            assert!(caras.portada(&ruta).is_none());
            assert!(caras.portada(&ruta).is_none());
            caras.recibir();
        }
        assert!(caras.cuantas() <= MALAS, "{}", caras.cuantas());
    }

    /// Dieciséis personas, cada una con su propia foto, y el elector abierto: ni pasa de 40 MB con lo que guarda la gráfica, ni
    /// suelta nada que tenga que volver a pedir en el cuadro siguiente.
    #[test]
    fn una_sala_llena_con_el_elector_abierto_cabe_en_40_mb() {
        let carpeta = carpeta_de_prueba("caras-llena");
        let gente: Vec<Foto> = (0..16).map(|n| Foto::Imagen([n; 32])).collect();
        struct Album(PathBuf);
        impl Motor for Album {
            fn imagen(&self, foto: &Foto) -> Option<PathBuf> {
                let Foto::Imagen([n, ..]) = foto else {
                    return None;
                };
                Some(self.0.join(format!("{n}.jpg")))
            }
            fn estado(&self) -> Arc<comun::api::Estado> {
                Arc::default()
            }
            fn mandar(&self, _: comun::api::Orden) -> mpsc::Receiver<comun::api::Resultado> {
                mpsc::channel().1
            }
            fn sucesos(&self) -> Vec<comun::api::Suceso> {
                vec![]
            }
            fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
            fn apagar(&self) {}
        }
        for n in 0..16 {
            let foto = image::RgbImage::from_pixel(512, 512, image::Rgb([n * 15, 90, 160]));
            foto.save(carpeta.join(format!("{n}.jpg"))).unwrap();
        }
        let motor = Album(carpeta.clone());
        let mut c = Caras::inmediatas(&Context::default());
        let mut en_la_escena = 0;
        let mut antes = vec![];
        for cuadro in 0..120 {
            c.recibir();
            if cuadro == 0 {
                // La escena pide cada foto una vez y se queda con su copia.
                for f in &gente {
                    en_la_escena += c.pixeles(f, &motor).unwrap().as_raw().len() * 4 / 3;
                }
            }
            let elector = Figura::TODAS.map(Foto::Figura);
            let caras: Vec<_> = gente
                .iter()
                .chain(&elector)
                .map(|f| c.cara(f, &motor).textura.unwrap())
                .collect();
            if cuadro > 0 {
                assert_eq!(caras, antes, "se volvió a leer algo");
            }
            antes = caras;
        }
        let guardado: usize = c.fichas.values().map(Ficha::bytes).sum();
        let total = guardado + en_la_escena;
        println!("Caras: {guardado} bytes; escena: {en_la_escena}; total: {total}");
        assert!(guardado <= TOPE && total <= 40 << 20, "{guardado} {total}");
        std::fs::remove_dir_all(carpeta).unwrap();
    }

    #[test]
    fn una_imagen_rota_no_se_vuelve_a_pedir_y_una_ancha_se_achica_sin_deformarse() {
        let carpeta = carpeta_de_prueba("caras");
        let (rota, ancha) = (carpeta.join("rota.png"), carpeta.join("ancha.png"));
        std::fs::write(&rota, b"\x89PNG\r\n\x1a\nbasura").unwrap();
        RgbaImage::new(920, 430).save(&ancha).unwrap();
        let mut c = Caras::inmediatas(&Context::default());
        assert!(c.portada(&rota).is_none());
        // Aunque el archivo se arregle, no se lee en cada cuadro.
        std::fs::copy(&ancha, &rota).unwrap();
        assert!(c.portada(&rota).is_none());
        assert!(c.portada(Path::new("no/existe.png")).is_none());
        let (_, medida) = c.portada(&ancha).unwrap();
        assert_eq!(medida.x, 384.);
        assert!((medida.x / medida.y - 920. / 430.).abs() < 0.02);
        std::fs::remove_dir_all(carpeta).unwrap();
    }

    #[test]
    fn al_pasar_del_tope_se_van_las_que_nadie_mira() {
        let mut c = Caras::inmediatas(&Context::default());
        let que = |n: u8| Que::Juego(format!("{n}").into());
        for n in 0..70 {
            c.guardar(que(n), Some(RgbaImage::new(384, 384)));
        }
        for _ in 0..3 {
            c.recibir();
            c.pedir(que(0), || None)
                .expect("se soltó una que se está viendo");
        }
        let total: usize = c.fichas.values().map(Ficha::bytes).sum();
        assert!(total <= TOPE, "{total}");
        assert!(total > TOPE / 2, "se soltaron de más: {total}");
    }

    #[test]
    fn el_hilo_avisa_cuando_termina() {
        let mut c = Caras::nuevas(&Context::default());
        let motor = mentira::Mentira::nueva();
        let foto = Foto::Figura(Figura::Pez);
        assert!(c.pixeles(&foto, &motor).is_none(), "no debía esperar");
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            c.recibir();
            if c.pixeles(&foto, &motor).is_some() {
                return;
            }
        }
        panic!("la imagen nunca llegó");
    }
}
