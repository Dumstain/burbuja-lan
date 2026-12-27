//! La escena viva: acomoda las burbujas, las mueve y las pinta. No sabe nada de redes, textos ni ventanas.
//!
//! Medidas «de pantalla» en tangentes: (0, 0) es el centro, `y` crece hacia arriba y ±[`TAN`] son los bordes de arriba
//! y abajo. Las funciones que hablan de la ventana usan puntos lógicos, con el origen arriba a la izquierda.
use std::collections::BTreeMap;

mod burbuja;
mod camara;
mod gotas;
mod movimiento;
mod numeros;
mod pintor;
mod pintura;
mod ruido;
mod tuberia;

pub use burbuja::MEMBRANA_CHICA;

use burbuja::{Burbuja, Golpe, VIDRIO};
use gotas::{Gotas, Rotura};
use numeros::{Dado, mezcla, sano};
use pintor::Pintor;
use ruido::Ruido;

/// Tangente de medio campo de visión vertical (40 grados).
pub const TAN: f32 = 0.364;

/// Quién es cada burbuja para la escena.
pub type Clave = u64;
/// La burbuja del centro: yo.
pub const YO: Clave = 0;

/// El color de lo que está bien conectado: hilo directo y aro de quien llama.
pub const AGUA: [f32; 3] = [0.35, 0.88, 1.];
/// Hilo de quien va por puente (`#ffce7a`).
pub const AMBAR: [f32; 3] = [1., 0.808, 0.478];

/// Cambios a una burbuja. Lo que va en `None` se queda como estaba.
#[derive(Clone, Copy, Debug, Default)]
pub struct Poner {
    /// Dónde aparece si es nueva. Sin esto, aparece en su destino.
    pub desde: Option<(f32, f32)>,
    pub lugar: Option<(f32, f32)>,
    pub radio: Option<f32>,
    pub prof: Option<f32>,
    /// 1 despierta, 0 dormida. Una dormida que toca el agua flota como boya.
    pub brillo: Option<f32>,
    pub alfa: Option<f32>,
    pub aro: Option<([f32; 3], f32)>,
    /// Membrana chica alrededor: su burbuja está abierta.
    pub membrana: Option<bool>,
    /// No flota (casi).
    pub fija: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
pub struct Hilo {
    pub fuerza: f32,
    /// De 0 a 1.
    pub trafico: f32,
    pub color: [f32; 3],
}

/// Dónde quedó una burbuja en la ventana, en puntos.
#[derive(Clone, Copy, Debug)]
pub struct Lugar {
    pub x: f32,
    pub y: f32,
    /// Radio del cristal, sin la membrana chica.
    pub r: f32,
    pub alfa: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Calidad {
    Alta,
    Media,
    Baja,
}

impl Calidad {
    /// A qué fracción de la resolución se pinta el mundo.
    fn fondo(self) -> f32 {
        match self {
            Calidad::Alta => 0.75,
            Calidad::Media => 0.5,
            Calidad::Baja => 0.34,
        }
    }
}

/// Rectángulo del framebuffer donde se pinta, en píxeles, con el origen abajo a la izquierda como en OpenGL.
#[derive(Clone, Copy, Debug)]
pub struct Zona {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

/// La caja de algo que se lee sobre la escena, en puntos de la ventana: por ahí los hilos pasan tenues.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letrero {
    pub centro: (f32, f32),
    pub medida: (f32, f32),
}
/// Los que caben en el sombreador: mi sala llena, y aire.
const TOPE_LETREROS: usize = 24;

struct HiloVivo {
    desde: Clave,
    hasta: Clave,
    color: [f32; 3],
    fuerza: f32,
    trafico: f32,
    meta_fuerza: f32,
    meta_trafico: f32,
}

/// Un valor que persigue a su meta.
#[derive(Clone, Copy, Default)]
struct Perilla {
    v: f32,
    meta: f32,
}

pub struct Escena {
    pintor: Pintor,
    ruido: Ruido,
    dado: Dado,
    calidad: Calidad,
    quieta: bool,
    ventana: (f32, f32),
    /// Segundos desde que nació. En `f64` para que horas después el agua siga moviéndose parejo.
    t: f64,
    noche: Perilla,
    anillo: Perilla,
    velo: Perilla,
    /// Mi burbuja grande: cuánto está abierta, con resorte.
    abierta: Perilla,
    vel_abierta: f32,
    aviso: Perilla,
    aviso_color: [f32; 3],
    golpes: Vec<Golpe>,
    /// Ola que sale de debajo de mi burbuja: fuerza y edad.
    salpica: (f32, f32),
    raton: (f32, f32),
    mirada: (f32, f32),
    burbujas: BTreeMap<Clave, Burbuja>,
    hilos: BTreeMap<u64, HiloVivo>,
    letreros: Vec<Letrero>,
    rotura: Option<Rotura>,
    gotas: Gotas,
    queja: Option<String>,
}

const TOPE_GOLPES: usize = 4;
/// Distancia a la que está mi burbuja grande.
const PROF_MEMBRANA: f32 = 8.2;

impl Escena {
    /// `cabecera` es la línea `#version …` que pide el contexto (`egui_glow::ShaderVersion::version_declaration`).
    pub fn nueva(gl: &glow::Context, cabecera: &str) -> anyhow::Result<Self> {
        let ruido = Ruido::nuevo();
        Ok(Escena {
            pintor: Pintor::nuevo(gl, cabecera, &ruido)?,
            ruido,
            dado: Dado::nuevo(90210),
            calidad: Calidad::Media,
            quieta: false,
            ventana: (1180., 760.),
            t: 0.,
            noche: Perilla::default(),
            anillo: Perilla::default(),
            velo: Perilla::default(),
            abierta: Perilla::default(),
            vel_abierta: 0.,
            aviso: Perilla::default(),
            aviso_color: AGUA,
            golpes: Vec::new(),
            salpica: (0., 9.),
            raton: (0., 0.),
            mirada: (0., 0.),
            burbujas: BTreeMap::new(),
            hilos: BTreeMap::new(),
            letreros: Vec::new(),
            rotura: None,
            gotas: Gotas::default(),
            queja: None,
        })
    }

    pub fn calidad(&mut self, c: Calidad) {
        self.calidad = c;
    }

    /// Sin flotación ni paralaje; los cambios llegan a su sitio de inmediato.
    pub fn quieta(&mut self, si: bool) {
        self.quieta = si;
        self.asentar_si_quieta();
    }

    /// Tamaño de la ventana en puntos lógicos.
    pub fn ventana(&mut self, ancho: f32, alto: f32) {
        self.ventana = (sano(ancho, 1.).max(1.), sano(alto, 1.).max(1.));
    }

    // --- Burbujas ---
    pub fn poner(&mut self, c: Clave, p: Poner) {
        self.burbujas
            .entry(c)
            .or_insert_with(|| Burbuja::nueva(c, &p))
            .poner(&p);
        self.asentar_si_quieta();
    }

    /// Se encoge, se apaga y se borra sola. Volver a ponerla antes de que acabe la recupera con su foto.
    pub fn quitar(&mut self, c: Clave) {
        if let Some(b) = self.burbujas.get_mut(&c) {
            b.sale = true;
            b.mano = None;
        }
        self.asentar_si_quieta();
    }

    /// Imagen cuadrada RGBA de `lado`×`lado`. `None` la deja de vidrio, sin foto. La burbuja tiene que existir; una imagen
    /// que no mide lo que dice se ignora y queda de vidrio.
    pub fn foto(&mut self, gl: &glow::Context, c: Clave, rgba: Option<(&[u8], u32)>) {
        let Some(b) = self.burbujas.get_mut(&c) else {
            return;
        };
        let vieja = b.foto.take();
        b.tinte = VIDRIO;
        if let Some((textura, tinte)) =
            rgba.and_then(|(datos, lado)| self.pintor.subir_foto(gl, datos, lado))
        {
            b.foto = Some(textura);
            b.tinte = tinte;
        }
        self.pintor.tirar(vieja);
        self.pintor.vaciar_basura(gl);
    }

    pub fn resaltar(&mut self, c: Option<Clave>) {
        for (clave, b) in &mut self.burbujas {
            b.resaltada = Some(*clave) == c;
        }
        self.asentar_si_quieta();
    }

    /// Pone una burbuja bajo el puntero mientras se arrastra.
    pub fn tomar(&mut self, c: Clave, x: f32, y: f32) {
        let p = self.a_escena(x, y);
        if let Some(b) = self.burbujas.get_mut(&c) {
            b.mano = Some((sano(p.0, 0.), sano(p.1, 0.)));
        }
        self.asentar_si_quieta();
    }

    pub fn soltar(&mut self, c: Clave) {
        if let Some(b) = self.burbujas.get_mut(&c) {
            b.mano = None;
        }
        self.asentar_si_quieta();
    }

    pub fn lugar(&self, c: Clave) -> Option<Lugar> {
        let b = self.burbujas.get(&c)?;
        let (x, y) = self.a_ventana(b.px, b.py);
        Some(Lugar {
            x,
            y,
            r: self.a_puntos(b.r),
            alfa: b.alfa,
        })
    }

    /// Qué burbuja hay bajo ese punto de la ventana.
    pub fn tocada(&self, x: f32, y: f32) -> Option<Clave> {
        let p = self.a_escena(x, y);
        let lejos = |b: &Burbuja| (p.0 - b.px).hypot(p.1 - b.py) / b.radio_total().max(0.026);
        self.burbujas
            .iter()
            .filter(|(_, b)| b.se_toca())
            .map(|(c, b)| (*c, lejos(b)))
            .filter(|(_, d)| *d < 1.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c)
    }

    // --- Mi burbuja grande ---
    pub fn abrir(&mut self) {
        self.abierta.meta = 1.;
        self.salpica = (1., 0.);
        self.rotura = None;
        self.asentar_si_quieta();
    }

    pub fn cerrar(&mut self) {
        self.abierta.meta = 0.;
        self.asentar_si_quieta();
    }

    /// Se rompe en gotas que caen al mar.
    pub fn reventar(&mut self) {
        self.abierta.meta = 0.;
        if !self.quieta && self.abierta.v > 0.05 {
            self.romper();
        }
        self.asentar_si_quieta();
    }

    /// Cuánto está abierta, de 0 a 1 (el resorte puede pasarse un poco).
    pub fn abierta(&self) -> f32 {
        let rota = self.rotura.map_or(0., |r| {
            r.abierta * (1. - r.edad / gotas::ROTURA).clamp(0., 1.)
        });
        self.abierta.v.max(rota)
    }

    /// Si ese punto de la ventana cae dentro (o donde estaría, si aún no se abre).
    pub fn dentro(&self, x: f32, y: f32) -> bool {
        let p = self.a_escena(x, y);
        p.0.hypot(p.1 - self.centro_y()) < self.radio_abierta() * self.abierta.v.max(0.42)
    }

    /// Dónde está la membrana grande en la ventana, ahora mismo.
    pub fn membrana(&self) -> Lugar {
        let (x, y) = self.a_ventana(0., self.centro_y());
        let abierta = self.abierta();
        Lugar {
            x,
            y,
            r: self.a_puntos(self.radio_abierta() * abierta),
            alfa: numeros::suave(abierta * 3.),
        }
    }

    /// Onda en la membrana desde la dirección (x, y).
    pub fn golpear(&mut self, x: f32, y: f32) {
        self.golpes
            .insert(0, Golpe::desde(sano(x, 0.), sano(y, 1.)));
        self.golpes.truncate(TOPE_GOLPES);
    }

    pub fn aviso_membrana(&mut self, color: [f32; 3], fuerza: f32) {
        self.aviso_color = color.map(|c| sano(c, 1.));
        self.aviso.meta = sano(fuerza, 0.);
        self.asentar_si_quieta();
    }

    // --- Mundo ---
    /// El anillo del horizonte, de 0 a 1.
    pub fn anillo(&mut self, v: f32) {
        self.anillo.meta = sano(v, 0.).clamp(0., 1.);
        self.asentar_si_quieta();
    }

    pub fn noche(&mut self, v: f32) {
        self.noche.meta = sano(v, 0.).clamp(0., 1.);
        // Si abre de noche, es de noche desde el primer cuadro.
        if self.t == 0. {
            self.noche.v = self.noche.meta;
        }
        self.asentar_si_quieta();
    }

    pub fn velar(&mut self, v: f32) {
        self.velo.meta = sano(v, 0.).clamp(0., 1.);
        self.asentar_si_quieta();
    }

    /// Hilo de luz entre dos burbujas. Mientras falte alguna de las dos, no se ve.
    pub fn hilo(&mut self, id: u64, desde: Clave, hasta: Clave, h: Hilo) {
        let vivo = self.hilos.entry(id).or_insert(HiloVivo {
            desde,
            hasta,
            color: h.color,
            fuerza: 0.,
            trafico: 0.,
            meta_fuerza: 0.,
            meta_trafico: 0.,
        });
        (vivo.desde, vivo.hasta) = (desde, hasta);
        vivo.color = h.color.map(|c| sano(c, 1.));
        vivo.meta_fuerza = sano(h.fuerza, 0.).clamp(0., 4.);
        vivo.meta_trafico = sano(h.trafico, 0.).clamp(0., 1.);
        self.asentar_si_quieta();
    }

    pub fn soltar_hilo(&mut self, id: u64) {
        if let Some(h) = self.hilos.get_mut(&id) {
            h.meta_fuerza = 0.;
        }
        self.asentar_si_quieta();
    }

    /// Lo que se va a leer encima en este cuadro. Se quedan hasta que se digan otros.
    pub fn letreros(&mut self, l: impl IntoIterator<Item = Letrero>) {
        self.letreros = l.into_iter().take(TOPE_LETREROS).collect();
    }

    pub fn raton(&mut self, x: f32, y: f32) {
        let p = self.a_escena(x, y);
        self.raton = (
            sano(p.0 / TAN, 0.).clamp(-4., 4.),
            sano(p.1 / TAN, 0.).clamp(-1., 1.),
        );
    }

    pub fn a_escena(&self, x: f32, y: f32) -> (f32, f32) {
        let (w, h) = self.ventana;
        ((x * 2. - w) / h * TAN, (h - y * 2.) / h * TAN)
    }

    pub fn a_ventana(&self, x: f32, y: f32) -> (f32, f32) {
        let (w, h) = self.ventana;
        ((x / TAN * h + w) / 2., (h - y / TAN * h) / 2.)
    }

    /// Avanza la simulación. Con los mismos cambios y los mismos `dt`, siempre queda igual.
    pub fn paso(&mut self, dt: f32) {
        self.avanzar(dt);
    }

    /// Pinta en el framebuffer que esté enlazado y lo deja enlazado, con el resto del estado de GL como lo encontró.
    pub fn pintar(&mut self, gl: &glow::Context, zona: Zona) {
        if !self.hilos.is_empty() || self.gotas.hay() {
            self.completar(gl);
        }
        pintura::pintar(self, gl, zona);
    }

    /// Los sombreadores de los hilos y las gotas no se compilan al nacer, para que la primera imagen salga antes. Quien
    /// pinta puede llamar a esto después del primer cuadro; si no, se compilan cuando hagan falta.
    pub fn completar(&mut self, gl: &glow::Context) {
        if let Err(e) = self.pintor.completar(gl) {
            self.queja = Some(format!("{e:#}"));
        }
    }

    /// Lo que no se va a dibujar porque la gráfica no lo aceptó. Se dice una vez.
    pub fn queja(&mut self) -> Option<String> {
        self.queja.take()
    }

    pub fn destruir(&mut self, gl: &glow::Context) {
        for b in self.burbujas.values_mut() {
            self.pintor.tirar(b.foto.take());
        }
        self.pintor.destruir(gl);
    }

    fn a_puntos(&self, r: f32) -> f32 {
        r / TAN * self.ventana.1 / 2.
    }

    /// Radio de mi burbuja abierta del todo. En ventanas angostas se encoge para caber.
    fn radio_abierta(&self) -> f32 {
        0.292 * (self.ventana.0 / self.ventana.1 / 1.25).min(1.)
    }

    fn centro_y(&self) -> f32 {
        match self.rotura {
            Some(r) => r.centro_y,
            None => mezcla(0.030, 0.020, self.abierta.v),
        }
    }
}
