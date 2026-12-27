//! El estudio: la misma interfaz sin ventana, con un reloj que avanza lo que se le diga. Para fotos y para videos cuadro
//! por cuadro, a cualquier tamaño y densidad.
use crate::{
    aplicacion::vestir,
    fondo::Fondo,
    letra,
    tema::{Colores, Estilo},
    vidrio::Vidriera,
};
use anyhow::{Context as _, anyhow, ensure};
use eframe::{
    egui::{
        Context, Event, HoveredFile, Modifiers, PointerButton, Pos2, RawInput, Rect, Ui, Vec2,
        ViewportId, ViewportInfo, accesskit, pos2,
    },
    egui_glow::Painter,
    glow::{self, HasContext as _},
};
use image::RgbaImage;
use lienzo::Lienzo;
use std::{
    collections::{HashMap, HashSet},
    io::Write,
    path::Path,
    process::{Child, Command, Stdio},
    sync::Arc,
};

/// Algo que un lector de pantalla puede leer o tocar en el último cuadro. Sirve para encontrar una pieza por su nombre.
#[derive(Clone, Debug)]
pub struct Pieza {
    pub papel: accesskit::Role,
    pub nombre: String,
    /// En puntos.
    pub caja: Rect,
    pub activa: bool,
    /// Está dentro de una hoja abierta.
    pub de_hoja: bool,
}

pub struct Estudio {
    // El pintor y la vidriera se destruyen a mano en `drop`, con el contexto todavía vivo.
    pintor: Painter,
    vidriera: Arc<Vidriera>,
    pub fondo: Fondo,
    lienzo: Lienzo,
    ctx: Context,
    medida: Vec2,
    densidad: f32,
    reloj: f64,
    eventos: Vec<Event>,
    piezas: Vec<Pieza>,
    /// Los archivos que alguien trae arrastrando sobre la ventana.
    pub en_el_aire: Vec<HoveredFile>,
    pub noche: f32,
    pub quieto: bool,
}

impl Estudio {
    /// `medida` en puntos; la foto sale de `medida × densidad` píxeles.
    pub fn nuevo(medida: Vec2, densidad: f32) -> anyhow::Result<Self> {
        ensure!(
            medida.min_elem() >= 1. && (0.25..=8.).contains(&densidad),
            "medidas imposibles: {medida:?} a {densidad}"
        );
        let px = medida * densidad;
        let lienzo = Lienzo::nuevo(px.x.round() as u32, px.y.round() as u32)?;
        let gl = lienzo.gl();
        let pintor = Painter::new(gl.clone(), "", None, true).map_err(|e| anyhow!("{e}"))?;
        let vidriera = Arc::new(Vidriera::nueva(gl));
        ensure!(vidriera.sirve(), "el sombreador de vidrio no compiló");
        let fondo = Fondo::nuevo(gl);
        let ctx = Context::default();
        letra::instalar(&ctx);
        ctx.enable_accesskit();
        Ok(Estudio {
            pintor,
            vidriera,
            fondo,
            lienzo,
            ctx,
            medida,
            densidad,
            reloj: 0.,
            eventos: vec![],
            piezas: vec![],
            en_el_aire: vec![],
            noche: 0.,
            quieto: false,
        })
    }

    pub fn ctx(&self) -> &Context {
        &self.ctx
    }
    /// Segundos desde que empezó.
    pub fn reloj(&self) -> f64 {
        self.reloj
    }

    pub fn medida(&self) -> Vec2 {
        self.medida
    }
    /// Cambia el tamaño de la ventana entre un cuadro y otro, sin pasar del que tuvo al nacer. El dibujo queda en la
    /// esquina de abajo a la izquierda del lienzo.
    pub fn medir(&mut self, medida: Vec2) -> anyhow::Result<()> {
        let tope = Vec2::new(self.lienzo.ancho() as f32, self.lienzo.alto() as f32);
        let px = (medida * self.densidad).round();
        let cabe = medida.min_elem() >= 1. && px.x <= tope.x && px.y <= tope.y;
        ensure!(cabe, "{medida:?} no cabe en el lienzo");
        self.medida = medida;
        Ok(())
    }
    pub fn densidad(&self) -> f32 {
        self.densidad
    }
    pub fn lienzo(&self) -> &Lienzo {
        &self.lienzo
    }
    pub fn vidriera(&self) -> &Arc<Vidriera> {
        &self.vidriera
    }
    pub fn piezas(&self) -> &[Pieza] {
        &self.piezas
    }

    /// Le pone imagen a una burbuja de la escena.
    pub fn retrato(&self, quien: escena::Clave, foto: &RgbaImage) {
        let gl = self.lienzo.gl();
        self.lienzo.enlazar();
        self.fondo
            .con(|e| e.foto(gl, quien, Some((foto.as_raw(), foto.width()))));
    }

    // --- Manos ---

    pub fn evento(&mut self, e: Event) {
        self.eventos.push(e);
    }
    pub fn raton(&mut self, x: f32, y: f32) {
        self.evento(Event::PointerMoved(pos2(x, y)));
    }
    pub fn boton(&mut self, x: f32, y: f32, apretado: bool) {
        self.evento(Event::PointerButton {
            pos: pos2(x, y),
            button: PointerButton::Primary,
            pressed: apretado,
            modifiers: Modifiers::NONE,
        });
    }
    pub fn tecla(&mut self, t: eframe::egui::Key) {
        for pressed in [true, false] {
            self.evento(Event::Key {
                key: t,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
    }
    pub fn escribir(&mut self, texto: &str) {
        self.evento(Event::Text(texto.into()));
    }

    /// Avanza `dt` segundos y dibuja un cuadro.
    pub fn cuadro(&mut self, dt: f32, mut pinta: impl FnMut(&mut Ui, &Fondo)) {
        self.reloj += dt as f64;
        let mut entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.medida)),
            time: Some(self.reloj),
            predicted_dt: dt,
            max_texture_side: Some(self.pintor.max_texture_side()),
            events: std::mem::take(&mut self.eventos),
            hovered_files: self.en_el_aire.clone(),
            focused: true,
            ..Default::default()
        };
        entrada.viewports.insert(
            ViewportId::ROOT,
            ViewportInfo {
                native_pixels_per_point: Some(self.densidad),
                focused: Some(true),
                minimized: Some(false),
                maximized: Some(false),
                ..Default::default()
            },
        );
        let c = Colores::entre(self.noche);
        let estilo = Estilo {
            quieto: self.quieto,
            dt,
            ..Estilo::nuevo(c, self.vidriera.clone())
        };
        let fondo = self.fondo.clone();
        let mut sale = self.ctx.run_ui(entrada, |ui| {
            vestir(ui.ctx(), &c);
            estilo.clone().poner(ui.ctx());
            pinta(ui, &fondo);
        });
        if let Some(arbol) = &sale.platform_output.accesskit_update {
            self.piezas = piezas(arbol);
        }
        let figuras = self.ctx.tessellate(sale.shapes, sale.pixels_per_point);
        self.lienzo.enlazar();
        let gl = self.lienzo.gl();
        // SAFETY: el contexto es de este hilo y el lienzo acaba de quedar enlazado.
        unsafe {
            gl.clear_color(0., 0., 0., 0.);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        let px = self.medida * self.densidad;
        let px = [px.x.round() as u32, px.y.round() as u32];
        self.pintor.paint_and_update_textures(
            px,
            sale.pixels_per_point,
            &figuras,
            &mut sale.textures_delta,
        );
    }

    /// Varios cuadros seguidos a 60 por segundo, para que todo llegue a su sitio.
    pub fn asentar(&mut self, segundos: f32, mut pinta: impl FnMut(&mut Ui, &Fondo)) {
        for _ in 0..(segundos * 60.).ceil() as u32 {
            self.cuadro(1. / 60., &mut pinta);
        }
    }

    /// El último cuadro, opaco.
    pub fn foto(&self) -> RgbaImage {
        let mut f = self.lienzo.leer();
        f.pixels_mut().for_each(|p| p.0[3] = 255);
        f
    }
}

fn piezas(arbol: &accesskit::TreeUpdate) -> Vec<Pieza> {
    let nodos: HashMap<_, _> = arbol.nodes.iter().map(|(id, n)| (*id, n)).collect();
    let dialogos = nodos
        .values()
        .filter(|n| n.role() == accesskit::Role::Dialog);
    let mut faltan: Vec<_> = dialogos.flat_map(|n| n.children()).copied().collect();
    let mut de_hoja = HashSet::new();
    while let Some(id) = faltan.pop() {
        if de_hoja.insert(id)
            && let Some(n) = nodos.get(&id)
        {
            faltan.extend(n.children());
        }
    }
    let todas = arbol.nodes.iter().map(|(id, n)| {
        let b = n.bounds().unwrap_or_default();
        Pieza {
            papel: n.role(),
            nombre: n.label().or(n.value()).unwrap_or_default().to_owned(),
            caja: Rect::from_min_max(
                pos2(b.x0 as f32, b.y0 as f32),
                pos2(b.x1 as f32, b.y1 as f32),
            ),
            activa: !n.is_disabled(),
            de_hoja: de_hoja.contains(id),
        }
    });
    todas.collect()
}

impl Drop for Estudio {
    fn drop(&mut self) {
        self.lienzo.enlazar();
        let gl = self.lienzo.gl();
        self.fondo.destruir(gl);
        self.vidriera.destruir(gl);
        self.pintor.destroy();
    }
}

/// Un video que se va llenando cuadro por cuadro. Necesita `ffmpeg` en el camino del sistema.
pub struct Video {
    ffmpeg: Child,
    medida: (u32, u32),
}

impl Video {
    /// `cuadros` por segundo. El ancho y el alto deben ser pares.
    pub fn nuevo(ruta: &Path, ancho: u32, alto: u32, cuadros: u32) -> anyhow::Result<Self> {
        Self::con_calidad(ruta, ancho, alto, cuadros, 16)
    }

    /// `crf`: lo que se pierde al comprimir, de 0 (nada) a 51. Con 10 ya no se distingue del original.
    pub fn con_calidad(
        ruta: &Path,
        ancho: u32,
        alto: u32,
        cuadros: u32,
        crf: u8,
    ) -> anyhow::Result<Self> {
        ensure!(
            ancho.is_multiple_of(2) && alto.is_multiple_of(2),
            "un video necesita medidas pares, no {ancho}×{alto}"
        );
        let ffmpeg = Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &format!("{ancho}x{alto}"),
                "-r",
                &cuadros.to_string(),
                "-i",
                "-",
            ])
            // Sin decirlo, ffmpeg convierte con la matriz vieja y los navegadores enseñan los azules corridos.
            // La marca va como filtro: las opciones de salida no alcanzan a poner las primarias ni la curva.
            .args([
                "-vf",
                "scale=out_color_matrix=bt709:out_range=tv:flags=lanczos+accurate_rnd+full_chroma_int,format=yuv420p,\
                 setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv",
            ])
            .args([
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                &crf.to_string(),
                "-movflags",
                "+faststart",
            ])
            .arg(ruta)
            .stdin(Stdio::piped())
            .spawn()
            .context("no se pudo abrir ffmpeg")?;
        Ok(Video {
            ffmpeg,
            medida: (ancho, alto),
        })
    }

    pub fn cuadro(&mut self, foto: &RgbaImage) -> anyhow::Result<()> {
        ensure!(
            foto.dimensions() == self.medida,
            "el cuadro mide {:?} y el video {:?}",
            foto.dimensions(),
            self.medida
        );
        self.crudo(foto.as_raw())
    }

    /// Un cuadro en RGBA, renglón por renglón desde arriba.
    pub fn crudo(&mut self, rgba: &[u8]) -> anyhow::Result<()> {
        let (ancho, alto) = self.medida;
        let toca = ancho as usize * alto as usize * 4;
        ensure!(rgba.len() == toca, "el cuadro trae {} bytes", rgba.len());
        self.ffmpeg
            .stdin
            .as_mut()
            .context("el video ya terminó")?
            .write_all(rgba)
            .context("ffmpeg dejó de leer")
    }

    pub fn terminar(mut self) -> anyhow::Result<()> {
        drop(self.ffmpeg.stdin.take());
        let r = self.ffmpeg.wait()?;
        ensure!(r.success(), "ffmpeg terminó mal: {r}");
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::piezas::Gel;
    use eframe::egui::{Color32, vec2};

    /// Una pieza de vidrio de verdad, dibujada por la tarjeta gráfica, tiene los colores de la especificación.
    #[test]
    fn la_foto_trae_el_gel_con_sus_colores() {
        if lienzo::se_salta() {
            return;
        }
        for densidad in [1., 2.] {
            let mut e = Estudio::nuevo(vec2(400., 120.), densidad).unwrap();
            e.asentar(0.3, |ui, _| {
                ui.painter()
                    .rect_filled(Rect::EVERYTHING, 0., Color32::WHITE);
                ui.place(
                    Rect::from_min_size(pos2(40., 27.), vec2(320., 66.)),
                    Gel::nuevo("").ancho(320., 320.),
                );
            });
            let f = e.foto();
            assert_eq!(
                f.dimensions(),
                ((400. * densidad) as u32, (120. * densidad) as u32)
            );
            let en = |x: f32, y: f32| f.get_pixel((x * densidad) as u32, (y * densidad) as u32).0;
            let parecido = |a: [u8; 4], b: [u8; 3], tol: i32| {
                a.iter()
                    .zip(b)
                    .all(|(x, y)| (*x as i32 - y as i32).abs() <= tol)
            };
            // Justo encima y justo debajo del corte del medio, donde el brillo de abajo casi no llega.
            assert!(
                parecido(en(200., 27. + 0.44 * 66.), [0xc0, 0xed, 0xfd], 10),
                "{:?}",
                en(200., 56.)
            );
            assert!(
                parecido(en(200., 27. + 0.53 * 66.), [0x7e, 0xd4, 0xf6], 14),
                "{:?}",
                en(200., 62.)
            );
            // Filo blanco por dentro, fondo blanco lejos, y sombra debajo.
            assert!(
                parecido(en(200., 27.6), [0xfe, 0xff, 0xff], 6),
                "{:?}",
                en(200., 27.6)
            );
            assert!(parecido(en(5., 5.), [255; 3], 2));
            let sombra = en(200., 99.);
            assert!(sombra[0] < 240 && sombra[2] > sombra[0], "{sombra:?}");
        }
    }

    #[test]
    fn el_mismo_reloj_da_la_misma_foto() {
        if lienzo::se_salta() {
            return;
        }
        let sacar = || {
            let mut e = Estudio::nuevo(vec2(360., 90.), 1.).unwrap();
            e.raton(180., 45.);
            e.asentar(0.1, |ui, _| {
                ui.place(
                    Rect::from_min_size(pos2(20., 12.), vec2(320., 66.)),
                    Gel::nuevo("Empezar"),
                );
            });
            e.foto()
        };
        assert!(sacar() == sacar());
    }

    #[test]
    fn medidas_imposibles_no_pasan() {
        assert!(Estudio::nuevo(vec2(0., 10.), 1.).is_err());
        assert!(Estudio::nuevo(vec2(10., 10.), 90.).is_err());
        assert!(Video::nuevo(Path::new("x.mp4"), 101, 100, 60).is_err());
    }

    /// El video conserva el color y la cantidad de cuadros. Sin ffmpeg no hay nada que probar.
    #[test]
    fn un_video_corto_sale_entero_y_con_su_color() {
        if lienzo::se_salta() {
            return;
        }
        if Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err()
        {
            return;
        }
        let ruta = crate::sistema::carpeta_de_prueba("video").join("v.mp4");
        let mut v = Video::nuevo(&ruta, 64, 48, 60).unwrap();
        for _ in 0..30 {
            v.cuadro(&RgbaImage::from_pixel(
                64,
                48,
                image::Rgba([0x7e, 0xd4, 0xf6, 255]),
            ))
            .unwrap();
        }
        assert!(v.cuadro(&RgbaImage::new(10, 10)).is_err());
        v.terminar().unwrap();
        let sale = Command::new("ffmpeg")
            .args(["-loglevel", "error", "-i"])
            .arg(&ruta)
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(sale.len(), 64 * 48 * 4 * 30);
        let p = &sale[sale.len() / 2..][..3];
        assert!(
            p.iter()
                .zip([0x7e, 0xd4, 0xf6])
                .all(|(a, b): (_, i32)| (*a as i32 - b).abs() <= 4),
            "{p:?}"
        );
    }
}
