//! El vidrio con que se hacen todas las piezas: un solo sombreador que dibuja una caja redondeada por distancia.
//!
//! Va como `PaintCallback`, así que respeta el orden, los recortes y las transformaciones de capa de egui. Si la
//! computadora no tiene OpenGL 3, las piezas se dibujan con figuras simples de egui: menos bonitas, igual de usables.
use crate::tema::{con, mezclar};
use eframe::{
    egui::{
        Color32, CornerRadius, PaintCallback, Painter, Rect, Shape, Stroke, StrokeKind,
        epaint::RectShape, mutex::Mutex, vec2,
    },
    egui_glow::{CallbackFn, ShaderVersion},
    glow::{self, HasContext as _},
};
use std::sync::Arc;

const NADA: Color32 = Color32::TRANSPARENT;

/// Una sombra de caja, como en CSS: cuánto cae y cuánto se desenfoca.
#[derive(Clone, Copy, Debug)]
pub struct Sombra {
    pub color: Color32,
    pub cae: f32,
    pub desenfoque: f32,
}
impl Sombra {
    pub const NO: Sombra = Sombra {
        color: NADA,
        cae: 0.,
        desenfoque: 0.,
    };
    pub fn nueva(color: Color32, cae: f32, desenfoque: f32) -> Self {
        Sombra {
            color,
            cae,
            desenfoque,
        }
    }
}

/// La receta de una pieza. Todo en puntos.
#[derive(Clone, Copy, Debug)]
pub struct Vidrio {
    pub radio: f32,
    /// Cuatro colores de arriba (0) hacia abajo (1).
    pub paradas: [(f32, Color32); 4],
    /// Ancho y color de la línea pegada al borde por dentro.
    pub filo: (f32, Color32),
    /// Cuánto sube, desenfoque y color de la luz que entra por el borde de abajo.
    pub brillo: (f32, f32, Color32),
    /// Separación del borde, ancho y color de la línea de fuera.
    pub linea: (f32, f32, Color32),
    pub sombras: [Sombra; 3],
    /// Resplandor redondo que sube desde abajo (gemas).
    pub luz: Color32,
    /// Óvalo de luz de arriba, de 0 a 1 (gemas).
    pub reflejo: f32,
    /// Multiplica la luz del cuerpo.
    pub claridad: f32,
    /// La sombra también se ve por debajo del cuerpo.
    pub niebla: bool,
}

impl Vidrio {
    /// Un solo color, sin adornos.
    pub fn liso(radio: f32, color: Color32) -> Self {
        Vidrio {
            radio,
            paradas: [(0., color), (0.33, color), (0.66, color), (1., color)],
            filo: (0., NADA),
            brillo: (0., 0., NADA),
            linea: (0., 0., NADA),
            sombras: [Sombra::NO; 3],
            luz: NADA,
            reflejo: 0.,
            claridad: 1.,
            niebla: false,
        }
    }

    /// Solo un anillo alrededor: el foco del teclado.
    pub fn anillo(radio: f32, separacion: f32, ancho: f32, color: Color32) -> Self {
        Vidrio {
            linea: (separacion, ancho, color),
            ..Self::liso(radio, NADA)
        }
    }

    /// Una mancha suave sin borde, para que un texto se lea sobre cualquier fondo.
    pub fn bruma(radio: f32, desenfoque: f32, color: Color32) -> Self {
        Vidrio {
            sombras: [Sombra::nueva(color, 0., desenfoque), Sombra::NO, Sombra::NO],
            niebla: true,
            ..Self::liso(radio, NADA)
        }
    }

    /// Hacia `otro`, para fundir dos estados. `t` de 0 a 1.
    pub fn hacia(&self, otro: &Vidrio, t: f32) -> Vidrio {
        if t <= 0. {
            return *self;
        }
        let n = |a: f32, b: f32| a + (b - a) * t;
        let c = |a, b| mezclar(a, b, t);
        Vidrio {
            radio: n(self.radio, otro.radio),
            paradas: std::array::from_fn(|i| {
                (
                    n(self.paradas[i].0, otro.paradas[i].0),
                    c(self.paradas[i].1, otro.paradas[i].1),
                )
            }),
            filo: (n(self.filo.0, otro.filo.0), c(self.filo.1, otro.filo.1)),
            brillo: (
                n(self.brillo.0, otro.brillo.0),
                n(self.brillo.1, otro.brillo.1),
                c(self.brillo.2, otro.brillo.2),
            ),
            linea: (
                n(self.linea.0, otro.linea.0),
                n(self.linea.1, otro.linea.1),
                c(self.linea.2, otro.linea.2),
            ),
            sombras: std::array::from_fn(|i| {
                let (a, b) = (self.sombras[i], otro.sombras[i]);
                Sombra::nueva(
                    c(a.color, b.color),
                    n(a.cae, b.cae),
                    n(a.desenfoque, b.desenfoque),
                )
            }),
            luz: c(self.luz, otro.luz),
            reflejo: n(self.reflejo, otro.reflejo),
            claridad: n(self.claridad, otro.claridad),
            niebla: self.niebla,
        }
    }

    /// Cuánto se sale de la caja lo que se dibuja alrededor.
    fn alcance(&self) -> f32 {
        let sombra = self
            .sombras
            .iter()
            .filter(|s| s.color != NADA)
            .map(|s| s.cae.abs() + s.desenfoque * 1.5);
        sombra.fold(self.linea.0 + self.linea.1, f32::max) + 2.
    }

    /// Lo pinta en `caja`, con la opacidad del pintor.
    pub fn pintar(&self, pintor: &Painter, vidriera: &Arc<Vidriera>, caja: Rect) {
        if caja.width() <= 0. || caja.height() <= 0. || pintor.opacity() <= 0. {
            return;
        }
        if !vidriera.sirve() {
            self.sencillo(pintor, caja);
            return;
        }
        let (receta, vidriera, opacidad) = (*self, vidriera.clone(), pintor.opacity());
        let margen = self.alcance();
        let rect = caja.expand(margen);
        let ancho = rect.width();
        let f = CallbackFn::new(move |info, p| {
            // La capa puede venir transformada (una hoja que crece): la escala se deduce del rectángulo que llega.
            let escala = info.viewport.width() / ancho;
            let caja = info.viewport.shrink(margen * escala);
            vidriera.dibujar(
                p.gl(),
                &receta,
                [caja, info.viewport],
                escala * info.pixels_per_point,
                info.pixels_per_point,
                info.screen_size_px,
                opacidad,
            );
        });
        pintor.add(PaintCallback {
            rect,
            callback: Arc::new(f),
        });
    }

    /// La versión sin sombreador.
    fn sencillo(&self, pintor: &Painter, caja: Rect) {
        let r = |x: f32| {
            CornerRadius::same(
                x.min(caja.height() / 2. + self.linea.0 + self.linea.1)
                    .clamp(0., 255.) as u8,
            )
        };
        for s in self.sombras.iter().filter(|s| s.color != NADA) {
            let mut f = RectShape::filled(caja.translate(vec2(0., s.cae)), r(self.radio), s.color);
            f.blur_width = s.desenfoque;
            pintor.add(Shape::Rect(f));
        }
        let medio = mezclar(self.paradas[1].1, self.paradas[2].1, 0.5);
        pintor.rect(
            caja,
            r(self.radio),
            medio,
            Stroke::new(self.filo.0, self.filo.1),
            StrokeKind::Inside,
        );
        let fuera = self.linea.0 + self.linea.1 / 2.;
        pintor.rect_stroke(
            caja.expand(fuera),
            r(self.radio + fuera),
            Stroke::new(self.linea.1, self.linea.2),
            StrokeKind::Middle,
        );
    }
}

const VERTICE: &str = "
uniform vec4 u_marco;
void main() {
    vec2 q = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1));
    gl_Position = vec4(mix(u_marco.xy, u_marco.zw, q), 0.0, 1.0);
}";

const UNIFORMES: [&str; 14] = [
    "u_marco",
    "u_caja",
    "u_escala",
    "u_radio",
    "u_paradas",
    "u_color",
    "u_filo",
    "u_brillo",
    "u_linea",
    "u_luz",
    "u_sombra",
    "u_medidas",
    "u_efectos",
    "u_caida",
];

struct Programa {
    programa: glow::Program,
    vao: glow::VertexArray,
    lugares: [Option<glow::UniformLocation>; UNIFORMES.len()],
}

/// El sombreador ya compilado. El de `Default` no dibuja vidrio: las piezas usan figuras simples.
#[derive(Default)]
pub struct Vidriera(Mutex<Option<Programa>>);

impl Vidriera {
    /// Nunca falla: si el sombreador no se puede usar, lo registra y devuelve la vidriera sencilla.
    pub fn nueva(gl: &glow::Context) -> Self {
        if !ShaderVersion::get(gl).is_new_shader_interface() {
            tracing::warn!("OpenGL viejo: las piezas van sin vidrio");
            return Self::default();
        }
        match Programa::nuevo(gl) {
            Ok(p) => Vidriera(Mutex::new(Some(p))),
            Err(e) => {
                tracing::error!("el vidrio no compiló: {e}");
                Self::default()
            }
        }
    }

    pub fn sirve(&self) -> bool {
        self.0.lock().is_some()
    }

    pub fn destruir(&self, gl: &glow::Context) {
        if let Some(p) = self.0.lock().take() {
            // SAFETY: los objetos son de este contexto y nadie más los guarda.
            unsafe {
                gl.delete_program(p.programa);
                gl.delete_vertex_array(p.vao);
            }
        }
    }

    /// `cajas`: la pieza y todo lo que ocupa con su sombra, en puntos de la ventana. `e`: píxeles por punto de la pieza;
    /// `ppp`: los de la ventana.
    #[allow(clippy::too_many_arguments)]
    fn dibujar(
        &self,
        gl: &glow::Context,
        v: &Vidrio,
        cajas: [Rect; 2],
        e: f32,
        ppp: f32,
        ventana: [u32; 2],
        opacidad: f32,
    ) {
        let guarda = self.0.lock();
        let Some(p) = guarda.as_ref() else { return };
        let (an, al) = (ventana[0] as f32, ventana[1] as f32);
        let [caja, marco] = cajas;
        let marco = [
            marco.left() * ppp / an * 2. - 1.,
            1. - marco.top() * ppp / al * 2.,
            marco.right() * ppp / an * 2. - 1.,
            1. - marco.bottom() * ppp / al * 2.,
        ];
        let color = |c: Color32| c.to_normalized_gamma_f32();
        let colores: [[f32; 4]; 4] = std::array::from_fn(|i| color(v.paradas[i].1));
        let sombras: [[f32; 4]; 3] = std::array::from_fn(|i| color(v.sombras[i].color));
        let caidas: [[f32; 2]; 3] =
            std::array::from_fn(|i| [v.sombras[i].cae, v.sombras[i].desenfoque]);
        let (centro, medio) = (caja.center(), caja.size() / 2.);
        // SAFETY: llamadas de dibujo sobre objetos propios, dentro del cuadro de egui, que después rehace su estado.
        unsafe {
            gl.viewport(0, 0, ventana[0] as i32, ventana[1] as i32);
            gl.use_program(Some(p.programa));
            gl.bind_vertex_array(Some(p.vao));
            let u4 = |n: usize, [x, y, z, w]: [f32; 4]| {
                gl.uniform_4_f32(p.lugares[n].as_ref(), x, y, z, w)
            };
            u4(0, marco);
            u4(
                1,
                [centro.x * ppp, centro.y * ppp, medio.x * ppp, medio.y * ppp],
            );
            gl.uniform_3_f32(p.lugares[2].as_ref(), e, al, opacidad);
            gl.uniform_1_f32(p.lugares[3].as_ref(), v.radio);
            u4(4, v.paradas.map(|x| x.0));
            gl.uniform_4_f32_slice(p.lugares[5].as_ref(), colores.as_flattened());
            u4(6, color(v.filo.1));
            u4(7, color(v.brillo.2));
            u4(8, color(v.linea.2));
            u4(9, color(v.luz));
            gl.uniform_4_f32_slice(p.lugares[10].as_ref(), sombras.as_flattened());
            u4(11, [v.filo.0, v.linea.0, v.linea.1, v.brillo.0]);
            u4(
                12,
                [v.brillo.1, v.reflejo, v.claridad, v.niebla as u8 as f32],
            );
            gl.uniform_2_f32_slice(p.lugares[13].as_ref(), caidas.as_flattened());
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        }
    }
}

impl Programa {
    fn nuevo(gl: &glow::Context) -> Result<Self, String> {
        let cabecera = ShaderVersion::get(gl).version_declaration();
        let fuentes = [
            (glow::VERTEX_SHADER, VERTICE),
            (glow::FRAGMENT_SHADER, include_str!("vidrio.frag")),
        ];
        // SAFETY: hay un contexto activo; todo lo creado aquí se borra si algo falla.
        unsafe {
            let programa = gl.create_program()?;
            let armado = (|| {
                for (tipo, fuente) in fuentes {
                    let s = gl.create_shader(tipo)?;
                    gl.shader_source(s, &format!("{cabecera}{fuente}"));
                    gl.compile_shader(s);
                    let bien = gl.get_shader_compile_status(s);
                    let queja = if bien {
                        String::new()
                    } else {
                        gl.get_shader_info_log(s)
                    };
                    if bien {
                        gl.attach_shader(programa, s);
                    }
                    gl.delete_shader(s);
                    if !bien {
                        return Err(queja);
                    }
                }
                gl.link_program(programa);
                if !gl.get_program_link_status(programa) {
                    return Err(gl.get_program_info_log(programa));
                }
                gl.create_vertex_array()
            })();
            match armado {
                Ok(vao) => Ok(Programa {
                    programa,
                    vao,
                    lugares: UNIFORMES.map(|n| gl.get_uniform_location(programa, n)),
                }),
                Err(e) => {
                    gl.delete_program(programa);
                    Err(e)
                }
            }
        }
    }
}

/// La sombra larga y la corta de todo lo que flota sobre la escena.
pub fn sombras_de_hoja(color: Color32) -> [Sombra; 3] {
    let corta = con(color, color.a() as f32 / 255. * 0.5);
    [
        Sombra::nueva(color, 18., 50.),
        Sombra::nueva(corta, 2., 8.),
        Sombra::NO,
    ]
}
