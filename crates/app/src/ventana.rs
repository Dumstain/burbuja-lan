//! La ventana: sin bordes del sistema, con esquinas redondas en Windows 11, y con memoria de su tamaño y su lugar.
use eframe::{
    CreationContext, NativeOptions,
    egui::{self, CursorIcon, IconData, ResizeDirection, ViewportBuilder, ViewportCommand},
};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Arc};
use winit::dpi::{LogicalSize, PhysicalPosition};

pub const ANCHO: f32 = 1180.;
pub const ALTO: f32 = 760.;
const MINIMO: [f32; 2] = [900., 600.];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Arrastrar,
    Agrandar(bool),
    Minimizar,
    Cerrar,
}

/// Dónde y de qué tamaño quedó la ventana. El lugar va en píxeles del escritorio; el tamaño, en puntos, para que se vea
/// igual si cambia la densidad de la pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sitio {
    pub lugar: Option<(i32, i32)>,
    pub ancho: f32,
    pub alto: f32,
    pub agrandada: bool,
    /// Cómo era la pantalla cuando tomó ese lugar, que al cerrar puede ser otra. `None`: no se sabe, como en Linux.
    pub pantalla: Option<Pantalla>,
    /// Con qué se anotó lo de arriba: el lugar, la medida y la escala.
    #[serde(skip)]
    tomado: Option<Tomado>,
}
type Tomado = (Option<(i32, i32)>, [f32; 2], f32);
impl Default for Sitio {
    fn default() -> Self {
        Sitio {
            lugar: None,
            ancho: ANCHO,
            alto: ALTO,
            agrandada: false,
            pantalla: None,
            tomado: None,
        }
    }
}

const ARCHIVO: &str = "ventana.json";

impl Sitio {
    /// Lo guardado la última vez. Un archivo roto o con números absurdos vale como si no existiera.
    pub fn leer(datos: &Path) -> Sitio {
        let texto = std::fs::read_to_string(datos.join(ARCHIVO)).unwrap_or_default();
        let s: Sitio = serde_json::from_str(&texto).unwrap_or_default();
        if !(s.ancho.is_finite() && s.alto.is_finite()) {
            return Sitio::default();
        }
        Sitio {
            ancho: s.ancho.clamp(MINIMO[0], 8000.),
            alto: s.alto.clamp(MINIMO[1], 5000.),
            ..s
        }
    }

    pub fn guardar(&self, datos: &Path) {
        // Primero a un archivo aparte: si se corta la luz a medias, queda el anterior.
        let nuevo = datos.join("ventana.json.nuevo");
        let texto = serde_json::to_string(self).unwrap_or_default();
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        if let Err(e) = o
            .open(&nuevo)
            .and_then(|mut f| std::io::Write::write_all(&mut f, texto.as_bytes()))
            .and_then(|()| std::fs::rename(&nuevo, datos.join(ARCHIVO)))
        {
            tracing::debug!("no se guardó el lugar de la ventana: {e}");
        }
    }

    /// Dónde está y lo que mide ahora. Agrandada o minimizada conserva lo que ya se sabía, con la pantalla de entonces: la de ahora puede
    /// ser otra. `pantallas`: las que hay; solo se pregunta cuando cambió algo.
    pub fn mirar(
        &mut self,
        ctx: &egui::Context,
        lugar: Option<(i32, i32)>,
        pantallas: impl FnOnce() -> Vec<Pantalla>,
    ) {
        let (agrandada, minimizada, caja, escala) = ctx.input(|i| {
            let v = i.viewport();
            (
                v.maximized.unwrap_or(false),
                v.minimized.unwrap_or(false),
                v.inner_rect,
                v.native_pixels_per_point.unwrap_or(1.),
            )
        });
        if minimizada {
            return;
        }
        self.agrandada = agrandada;
        if agrandada {
            return;
        }
        if let Some(c) = caja.filter(|c| c.width() >= 1. && c.height() >= 1.) {
            (self.ancho, self.alto) = (c.width(), c.height());
        }
        self.lugar = lugar;
        let tomado = Some((lugar, [self.ancho, self.alto], escala));
        if self.tomado != tomado {
            self.tomado = tomado;
            self.pantalla = self.suya(&pantallas()).copied();
        }
    }

    /// De las que la dejan a la mano, la que más ocupa.
    fn suya<'a>(&self, pantallas: &'a [Pantalla]) -> Option<&'a Pantalla> {
        let lugar = self.lugar?;
        let mide = |p: &Pantalla| (p.pixeles(self.ancho), p.pixeles(self.alto));
        pantallas
            .iter()
            .filter(|p| se_alcanza(lugar, mide(p).0, p.libre))
            .max_by_key(|p| encima(lugar, mide(p), p.libre))
    }
}

/// En píxeles del escritorio: dónde empieza y cuánto mide.
pub type Caja = (i32, i32, i32, i32);

/// Una pantalla de esta PC, sin lo que tapa la barra de tareas.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pantalla {
    pub libre: Caja,
    pub escala: f64,
}
impl Pantalla {
    fn pixeles(&self, puntos: f32) -> i32 {
        (f64::from(puntos) * self.escala).round() as i32
    }
    /// La escala pasa por un archivo de texto: no vuelve exacta.
    fn es(&self, otra: &Pantalla) -> bool {
        self.libre == otra.libre && (self.escala - otra.escala).abs() < 0.001
    }
}

/// Dónde nace la ventana. Las medidas van en puntos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hueco {
    /// En píxeles del escritorio.
    lugar: (i32, i32),
    /// El mismo lugar en puntos de la pantalla principal, que es donde el sistema crea las ventanas.
    en_puntos: [f32; 2],
    medida: [f32; 2],
    minima: [f32; 2],
}

/// Si una ventana ahí deja ver un pedazo suficiente del techo para poder arrastrarla.
fn se_alcanza(lugar: (i32, i32), ancho: i32, (px, py, pa, pl): Caja) -> bool {
    let (x, y) = lugar;
    let visible = (x + ancho).min(px + pa) - x.max(px);
    visible >= 160.min(ancho) && y >= py - 8 && y <= py + pl - 64
}

/// Lo que la ventana ocupa de esa pantalla.
fn encima(lugar: (i32, i32), medida: (i32, i32), (px, py, pa, pl): Caja) -> i64 {
    let ancho = (lugar.0 + medida.0).min(px + pa) - lugar.0.max(px);
    let alto = (lugar.1 + medida.1).min(py + pl) - lugar.1.max(py);
    i64::from(ancho.max(0)) * i64::from(alto.max(0))
}

/// Donde la dejó la persona, si su pantalla sigue igual; si cambió, al centro de ella. La primera vez, o si ya no existe, al centro de
/// la principal, que es la primera de `pantallas`. Nunca más grande que lo libre de su pantalla: la barra de tareas taparía los botones
/// de abajo. De donde hubo que recortarla se pega al borde, que si no se saldría por el otro.
pub fn colocar(sitio: &Sitio, pantallas: &[Pantalla]) -> Option<Hueco> {
    let principal = pantallas.first()?;
    let suya = sitio.suya(pantallas);
    let p = suya.unwrap_or(principal);
    let igual = suya.is_some() && sitio.pantalla.is_none_or(|antes| antes.es(p));
    let (x, y, ancho, alto) = p.libre;
    let cabe = [ancho, alto].map(|l| (f64::from(l) / p.escala) as f32);
    let medida = [sitio.ancho.min(cabe[0]), sitio.alto.min(cabe[1])];
    let lugar = match sitio.lugar.filter(|_| igual) {
        Some((suya_x, suya_y)) => (
            if p.pixeles(sitio.ancho) > ancho {
                x
            } else {
                suya_x
            },
            if p.pixeles(sitio.alto) > alto {
                y
            } else {
                suya_y
            },
        ),
        None => {
            let sobra = |libre, mia| (libre - p.pixeles(mia)) / 2;
            (x + sobra(ancho, medida[0]), y + sobra(alto, medida[1]))
        }
    };
    Some(Hueco {
        lugar,
        en_puntos: [lugar.0, lugar.1].map(|l| (f64::from(l) / principal.escala) as f32),
        medida,
        minima: [MINIMO[0].min(cabe[0]), MINIMO[1].min(cabe[1])],
    })
}

/// Sin `hueco` lo acomoda el administrador de ventanas.
pub fn opciones(sitio: &Sitio, hueco: Option<&Hueco>) -> NativeOptions {
    let icono = eframe::icon_data::from_png_bytes(include_bytes!("../recursos/icono.png"))
        .unwrap_or_else(|_| IconData::default());
    let mut viewport = ViewportBuilder::default()
        .with_title(comun::NOMBRE)
        .with_app_id(comun::nombre_de_archivo())
        .with_inner_size(hueco.map_or([sitio.ancho, sitio.alto], |h| h.medida))
        .with_min_inner_size(hueco.map_or(MINIMO, |h| h.minima))
        .with_decorations(false)
        .with_drag_and_drop(true)
        .with_taskbar(false) // se pone sola al mostrarse; antes de eso no tiene icono (`en_la_barra`)
        .with_maximized(sitio.agrandada)
        .with_icon(Arc::new(icono));
    if let Some(h) = hueco {
        viewport = viewport.with_position(h.en_puntos);
    }
    NativeOptions {
        renderer: eframe::Renderer::Glow,
        centered: hueco.is_none() && sitio.lugar.is_none(),
        viewport,
        ..Default::default()
    }
}

/// Lo que falta al nacer la ventana, que todavía no se ve: su lugar exacto y las esquinas redondas.
pub fn preparar(cc: &CreationContext, sitio: &Sitio, hueco: Option<Hueco>) {
    if let (Some(w), false) = (cc.winit_window(), sitio.agrandada) {
        let guardado = || colocar(sitio, &pantallas_de(w)).filter(|_| sitio.lugar.is_some());
        if let Some(h) = hueco.or_else(guardado) {
            w.set_outer_position(PhysicalPosition::new(h.lugar.0, h.lugar.1));
        }
        // Al pasar a una pantalla con otra densidad pudo cambiar.
        if let Some(h) = hueco {
            let _ = w.request_inner_size(LogicalSize::new(h.medida[0], h.medida[1]));
        }
    }
    #[cfg(windows)]
    {
        use winit::{platform::windows::*, window::Icon};
        // eframe lo pone cuando la ventana ya se ve, y la barra de tareas se queda con el genérico. El 1 es el de `build.rs`.
        if let (Some(w), Ok(icono)) = (cc.winit_window(), Icon::from_resource(1, None)) {
            w.set_taskbar_icon(Some(icono));
        }
        crate::sistema::redondear(cc);
    }
}

/// Pone el botón de la barra de tareas. Windows pregunta el icono una sola vez, al ponerlo, y si la ventana está cargando
/// y no contesta se queda con el genérico: por eso se quita al mostrarla y se pone cuando ya va dibujando.
pub fn en_la_barra(w: &winit::window::Window, si: bool) {
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows as _;
        w.set_skip_taskbar(true);
        if si {
            w.set_skip_taskbar(false);
        }
    }
    #[cfg(not(windows))]
    let _ = (w, si);
}

/// Las que ve la ventana, enteras y con la principal primero.
fn pantallas_de(w: &winit::window::Window) -> Vec<Pantalla> {
    let todas = w
        .primary_monitor()
        .into_iter()
        .chain(w.available_monitors());
    let una = |m: winit::monitor::MonitorHandle| Pantalla {
        libre: (
            m.position().x,
            m.position().y,
            m.size().width as i32,
            m.size().height as i32,
        ),
        escala: m.scale_factor(),
    };
    todas.map(una).collect()
}

pub fn cumplir(ctx: &egui::Context, accion: Accion) {
    ctx.send_viewport_cmd(match accion {
        Accion::Arrastrar => ViewportCommand::StartDrag,
        Accion::Agrandar(si) => ViewportCommand::Maximized(si),
        Accion::Minimizar => ViewportCommand::Minimized(true),
        Accion::Cerrar => ViewportCommand::Close,
    });
    if accion == Accion::Arrastrar {
        soltar_puntero(ctx);
    }
}

/// Traerla al frente, por ejemplo cuando la persona abre un enlace.
pub fn asomar(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    // En Wayland un programa no puede traer su propia ventana al frente: solo pedirle al escritorio que avise.
    #[cfg(target_os = "linux")]
    ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
        egui::UserAttentionType::Informational,
    ));
    ctx.request_repaint();
}

/// egui #7959: al arrastrar o estirar la ventana, el sistema se queda con el «soltar» del botón y egui lo cree apretado.
fn soltar_puntero(ctx: &egui::Context) {
    ctx.input_mut(|i| i.pointer = Default::default());
    ctx.stop_dragging();
}

/// Qué borde de la ventana hay en ese punto. Las esquinas son más generosas que los lados: cuestan más de atinar.
fn borde(r: egui::Rect, p: egui::Pos2) -> Option<ResizeDirection> {
    const LADO: f32 = 5.;
    const ESQUINA: f32 = 14.;
    if !r.contains(p) {
        return None;
    }
    let (o, e, n, s) = (
        p.x - r.left(),
        r.right() - p.x,
        p.y - r.top(),
        r.bottom() - p.y,
    );
    let toca = o.min(e).min(n).min(s) < LADO;
    let (o, e, n, s) = if toca {
        (o < ESQUINA, e < ESQUINA, n < ESQUINA, s < ESQUINA)
    } else {
        return None;
    };
    use ResizeDirection::*;
    Some(match (n, s, o, e) {
        (true, _, true, _) => NorthWest,
        (true, _, _, true) => NorthEast,
        (_, true, true, _) => SouthWest,
        (_, true, _, true) => SouthEast,
        (true, ..) => North,
        (_, true, ..) => South,
        (_, _, true, _) => West,
        _ => East,
    })
}

/// Los bordes para cambiar el tamaño, que el sistema no pone. Se llama al final del cuadro para que su cursor mande.
pub fn bordes(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.pointer.is_decidedly_dragging()) {
        return;
    }
    let Some(dir) = ctx
        .input(|i| i.pointer.hover_pos())
        .and_then(|p| borde(ctx.viewport_rect(), p))
    else {
        return;
    };
    use ResizeDirection::*;
    ctx.set_cursor_icon(match dir {
        NorthWest => CursorIcon::ResizeNorthWest,
        NorthEast => CursorIcon::ResizeNorthEast,
        SouthWest => CursorIcon::ResizeSouthWest,
        SouthEast => CursorIcon::ResizeSouthEast,
        North => CursorIcon::ResizeNorth,
        South => CursorIcon::ResizeSouth,
        West => CursorIcon::ResizeWest,
        East => CursorIcon::ResizeEast,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        soltar_puntero(ctx);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use egui::{Rect, pos2, vec2};

    #[test]
    fn bordes_y_esquinas() {
        let r = Rect::from_min_size(pos2(0., 0.), vec2(1000., 700.));
        for (p, d) in [
            ((1., 1.), Some(ResizeDirection::NorthWest)),
            ((12., 1.), Some(ResizeDirection::NorthWest)),
            ((998., 690.), Some(ResizeDirection::SouthEast)),
            ((500., 2.), Some(ResizeDirection::North)),
            ((500., 698.), Some(ResizeDirection::South)),
            ((2., 300.), Some(ResizeDirection::West)),
            ((997., 300.), Some(ResizeDirection::East)),
            ((12., 12.), None),
            ((500., 300.), None),
            ((-3., 300.), None),
        ] {
            assert_eq!(borde(r, pos2(p.0, p.1)), d, "{p:?}");
        }
    }

    fn pantalla(libre: Caja, escala: f64) -> Pantalla {
        Pantalla { libre, escala }
    }
    fn en(x: i32, y: i32, ancho: f32, alto: f32) -> Sitio {
        Sitio {
            lugar: Some((x, y)),
            ancho,
            alto,
            ..Sitio::default()
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Como {
        Normal,
        Agrandada,
        Minimizada,
    }
    /// Un cuadro de Burbuja con la ventana así, en estas pantallas.
    fn cuadro(s: &mut Sitio, como: Como, donde: Sitio, pantallas: &[Pantalla]) {
        let ctx = egui::Context::default();
        let suya = donde.suya(pantallas).map_or(1., |p| p.escala as f32);
        let v = egui::ViewportInfo {
            native_pixels_per_point: Some(suya),
            inner_rect: Some(Rect::from_min_size(
                pos2(0., 0.),
                vec2(donde.ancho, donde.alto),
            )),
            maximized: Some(matches!(como, Como::Agrandada)),
            minimized: Some(matches!(como, Como::Minimizada)),
            ..Default::default()
        };
        let entrada = egui::RawInput {
            viewports: std::iter::once((egui::ViewportId::ROOT, v)).collect(),
            ..Default::default()
        };
        let mira = |ui: &mut egui::Ui| s.mirar(ui.ctx(), donde.lugar, || pantallas.to_vec());
        ctx.run_ui(entrada, mira).textures_delta.clear();
    }

    #[test]
    fn la_primera_vez_nace_al_centro_de_lo_libre() {
        // Lo libre, la escala, y lo que se espera: el lugar en píxeles y la medida en puntos.
        for (libre, escala, lugar, medida) in [
            ((0, 0, 1366, 720), 1., (93, 0), [1180., 720.]),
            ((0, 0, 1366, 708), 1.25, (0, 0), [1092.8, 566.4]),
            ((0, 0, 1920, 1032), 1., (370, 136), [1180., 760.]),
            ((0, 0, 1920, 1020), 1.25, (222, 35), [1180., 760.]),
            ((0, 0, 1920, 1008), 1.5, (75, 0), [1180., 672.]),
            // La barra a la izquierda, y arriba.
            ((62, 0, 1304, 768), 1., (124, 4), [1180., 760.]),
            ((0, 48, 1366, 720), 1., (93, 48), [1180., 720.]),
        ] {
            let p = [pantalla(libre, escala)];
            let h = colocar(&Sitio::default(), &p).unwrap();
            assert_eq!((h.lugar, h.medida), (lugar, medida), "{libre:?} {escala}");
            let cabe = |i: usize| h.minima[i] <= h.medida[i] && h.minima[i] <= MINIMO[i];
            assert!(cabe(0) && cabe(1), "{h:?}");
            let puntos = |px: i32| (f64::from(px) / escala) as f32;
            assert_eq!(h.en_puntos, [puntos(lugar.0), puntos(lugar.1)]);
        }
        assert_eq!(colocar(&Sitio::default(), &[]), None);
    }

    #[test]
    fn la_segunda_vez_tambien_cabe() {
        let carpeta = crate::sistema::carpeta_de_prueba("ventana-chica");
        let p = [pantalla((0, 0, 1366, 708), 1.25)];
        let primera = colocar(&Sitio::default(), &p).unwrap();
        let [ancho, alto] = primera.medida;
        let mut s = Sitio::default();
        let nacio = en(primera.lugar.0, primera.lugar.1, ancho, alto);
        cuadro(&mut s, Como::Normal, nacio, &p);
        s.guardar(&carpeta);
        assert_eq!(colocar(&Sitio::leer(&carpeta), &p), Some(primera));
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn si_su_pantalla_cambio_vuelve_a_caber_entera() {
        let carpeta = crate::sistema::carpeta_de_prueba("ventana-otra-pantalla");
        // Estuvo en `antes`, se cierra después de los cuadros de `luego`, y se vuelve a abrir en `ahora`.
        let cierra = |sitio, antes: &[Pantalla], luego: &[(Como, Sitio)], ahora: &[Pantalla]| {
            let mut s = Sitio::default();
            cuadro(&mut s, Como::Normal, sitio, antes);
            for (como, donde) in luego {
                cuadro(&mut s, *como, *donde, ahora);
            }
            s.guardar(&carpeta);
            let h = colocar(&Sitio::leer(&carpeta), ahora).unwrap();
            (h.lugar, h.medida)
        };
        let vuelve =
            |sitio, antes: &[Pantalla], ahora: &[Pantalla]| cierra(sitio, antes, &[], ahora);
        let grande = pantalla((0, 0, 1920, 1032), 1.);
        let nacio = en(370, 136, 1180., 760.);
        for (libre, escala) in [
            ((0, 0, 1366, 720), 1.),
            ((0, 0, 1366, 708), 1.25),
            ((0, 0, 1600, 852), 1.),
            ((0, 0, 1920, 1020), 1.25),
            ((0, 0, 1920, 1008), 1.5),
        ] {
            let ahora = [pantalla(libre, escala)];
            // La pantalla cambia con Burbuja cerrada, o con ella abierta pero agrandada o guardada en la barra de tareas.
            let llena = en(0, 0, libre.2 as f32, libre.3 as f32);
            let guardada = en(-32000, -32000, 0., 0.);
            for luego in [
                &[][..],
                &[(Como::Agrandada, llena)],
                &[(Como::Minimizada, guardada)],
                &[(Como::Agrandada, llena), (Como::Minimizada, guardada)],
            ] {
                let ((x, y), [ancho, alto]) = cierra(nacio, &[grande], luego, &ahora);
                let [ancho, alto] = [ancho, alto].map(|m| ahora[0].pixeles(m));
                let cabe = x >= 0 && y >= 0 && x + ancho <= libre.2 && y + alto <= libre.3;
                assert!(cabe, "{libre:?} {escala} {luego:?}: {x} {y} {ancho} {alto}");
            }
        }
        // Si después la persona la acomodó en la pantalla nueva, ahí se queda.
        let chica = [pantalla((0, 0, 1366, 720), 1.)];
        let suyo = en(300, 40, 1000., 650.);
        let queda = cierra(nacio, &[grande], &[(Como::Normal, suyo)], &chica);
        assert_eq!(queda, ((300, 40), [1000., 650.]));
        // Lo mismo si solo cambió la escala: el lugar y la medida son los de antes, y aun así se vuelve a anotar.
        let densa = [pantalla(grande.libre, 1.25)];
        let suyo = en(100, 40, 1000., 650.);
        let queda = cierra(suyo, &[grande], &[(Como::Normal, suyo)], &densa);
        assert_eq!(queda, ((100, 40), [1000., 650.]));
        // En la misma se queda donde la dejó, aunque se salga un poco; también con una escala que no cabe exacta en un texto.
        for p in [grande, pantalla(grande.libre, 110. / 96.)] {
            let asoma = en(1500, 700, 1000., 650.);
            let queda = vuelve(asoma, &[p], &[p]);
            assert_eq!(queda, ((1500, 700), [1000., 650.]));
        }
        // Con dos, al centro de la suya.
        let otra = |escala| pantalla((1920, 0, 1920, 1032), escala);
        let en_la_otra = en(2300, 136, 1000., 650.);
        let queda = vuelve(en_la_otra, &[grande, otra(1.)], &[grande, otra(1.25)]);
        assert_eq!(queda, ((2255, 109), [1000., 650.]));
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn se_respeta_su_lugar_si_la_pantalla_sigue_ahi() {
        let principal = pantalla((0, 0, 1366, 720), 1.);
        let dos = [principal, pantalla((-2880, -300, 2880, 1752), 1.5)];
        for (sitio, lugar, medida) in [
            (en(10, 20, 1000., 650.), (10, 20), [1000., 650.]),
            (en(10, 20, 1300., 900.), (10, 0), [1300., 720.]),
            (en(10, 20, 1500., 650.), (0, 20), [1366., 650.]),
            (en(-2800, -280, 1180., 760.), (-2800, -280), [1180., 760.]),
            (en(-2800, -280, 2500., 1300.), (-2880, -300), [1920., 1168.]),
            // Entre las dos: es de la que más ocupa.
            (en(-300, 20, 1180., 1000.), (-300, 0), [1180., 720.]),
            (en(-1500, 20, 1180., 1000.), (-1500, 20), [1180., 1000.]),
        ] {
            let h = colocar(&sitio, &dos).unwrap();
            assert_eq!((h.lugar, h.medida), (lugar, medida), "{sitio:?}");
        }
        // Sin esa pantalla, o con el techo fuera de alcance, vuelve al centro de la principal.
        for (x, y) in [(-2800, -280), (-1100, 100), (100, 700), (100, -200)] {
            let h = colocar(&en(x, y, 1000., 650.), &[principal]).unwrap();
            assert_eq!((h.lugar, h.medida), ((183, 35), [1000., 650.]), "{x} {y}");
        }
    }

    #[test]
    fn lo_guardado_roto_no_estorba() {
        let carpeta = crate::sistema::carpeta_de_prueba("ventana");
        assert_eq!(Sitio::leer(&carpeta), Sitio::default());
        for basura in [
            "",
            "{",
            "[]",
            r#"{"lugar":null,"ancho":"x"}"#,
            r#"{"lugar":[1],"ancho":1,"alto":1,"agrandada":true}"#,
        ] {
            std::fs::write(carpeta.join(ARCHIVO), basura).unwrap();
            assert_eq!(Sitio::leer(&carpeta), Sitio::default(), "{basura}");
        }
        std::fs::write(
            carpeta.join(ARCHIVO),
            r#"{"lugar":[-5,7],"ancho":1e30,"alto":3,"agrandada":true}"#,
        )
        .unwrap();
        assert_eq!(
            Sitio::leer(&carpeta),
            Sitio {
                lugar: Some((-5, 7)),
                ancho: 8000.,
                alto: 600.,
                agrandada: true,
                ..Sitio::default()
            }
        );
        let bueno = en(10, 20, 1000., 700.);
        bueno.guardar(&carpeta);
        assert_eq!(Sitio::leer(&carpeta), bueno);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
