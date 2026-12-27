//! La app sobre la ventana: enciende el motor sin hacer esperar, prepara el estilo de cada cuadro, pone la pantalla y
//! decide a qué ritmo se dibuja.
use crate::{
    arranque::Etapas,
    asomo::{self, Asomo, Calor},
    bocina::{self, Bocina},
    encender::{Encender, Encendido, Encendiendo},
    fondo::Fondo,
    gasto::{self, Medidor, Ventana},
    interfaz::{Interfaz, caras::Caras, servicios::Servicios},
    letra,
    piezas::{Techo, techo},
    resorte::fundido,
    sistema,
    tema::{Colores, Estilo},
    unica::{Primera, Recado},
    ventana::{self, Accion, Hueco, Sitio},
    vidrio::Vidriera,
};
use comun::api::{Ajustes, Luz};
use eframe::{
    CreationContext, Frame,
    egui::{
        self, Context, Id, LayerId, Order, PaintCallback, Theme, Ui, UserAttentionType,
        ViewportCommand, Visuals,
    },
    egui_glow::CallbackFn,
    glow,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Cada cuánto se mira la hora y los ajustes del sistema.
const REPASO: f64 = 20.;
/// Sin ratón ni teclado por este rato, la escena va a 60 aunque la pantalla dé más.
const CALMA: f64 = 2.;
/// Con cuántos cuadros dibujados contesta ya la ventana: los primeros tardan.
const ESTRENO: u32 = 10;

/// Arma los servicios de la PC cuando ya hay ventana.
pub type ArmarServicios = Box<dyn FnOnce(&CreationContext) -> Box<dyn Servicios>>;

pub struct Inicio {
    pub datos: PathBuf,
    pub primera: Primera,
    pub enlace: Option<String>,
    /// Abrir con la pregunta para quitar Burbuja.
    pub quitar: bool,
    pub etapas: Etapas,
    pub servicios: ArmarServicios,
}

/// Por qué no se pudo.
pub enum Falla {
    /// La ventana o la gráfica.
    Ventana(String),
    Motor(anyhow::Error),
}

type Averia = Arc<Mutex<Option<anyhow::Error>>>;

struct Aplicacion {
    datos: PathBuf,
    sitio: Sitio,
    primera: Primera,
    encendiendo: Option<Encendiendo>,
    averia: Averia,
    servicios: Option<Box<dyn Servicios>>,
    interfaz: Option<Interfaz>,
    motor: Option<Encendido>,
    enlace: Option<String>,
    /// Pidieron la pregunta para quitar Burbuja antes de que hubiera motor.
    quitar: bool,
    /// Una copia más nueva llegó antes que el motor.
    mas_nueva: bool,
    fondo: Fondo,
    vidriera: Arc<Vidriera>,
    bocina: Bocina,
    medidor: Medidor,
    calidad: Option<escena::Calidad>,
    quieto: bool,
    noche: bool,
    repaso: f64,
    /// Cuándo llegó lo último del ratón o el teclado.
    toque: f64,
    /// La última señal de que hay alguien frente a la ventana.
    vida: f64,
    vuelta: Instant,
    dibujo: Instant,
    /// La hora de egui en el último cuadro, y cuándo fue. Con la ventana guardada egui no la mueve.
    hora: (f64, Instant),
    parpadea: bool,
    etapas: Etapas,
    asomo: Option<Asomo>,
    cuadros: u32,
    /// Si ya está su botón en la barra de tareas.
    en_la_barra: bool,
}

/// Abre la ventana y no vuelve hasta que se cierra.
pub fn correr(encender: Encender, mut inicio: Inicio) -> Result<(), Falla> {
    // Encender puede tardar (leer, abrir la red), y abrir la ventana también: van a la vez.
    let encendiendo = Encendiendo::nuevo(encender).map_err(|e| Falla::Motor(e.into()))?;
    let calor = asomo::calentar();
    let sitio = Sitio::leer(&inicio.datos);
    let hueco = ventana::colocar(&sitio, &sistema::pantallas());
    inicio.etapas.lista("antes de la ventana");
    let averia = Averia::default();
    let suya = averia.clone();
    eframe::run_native(
        comun::NOMBRE,
        ventana::opciones(&sitio, hueco.as_ref()),
        Box::new(move |cc| {
            Ok(Box::new(Aplicacion::nueva(
                cc,
                inicio,
                (encendiendo, calor),
                (sitio, hueco),
                suya,
            )?))
        }),
    )
    .map_err(|e| Falla::Ventana(e.to_string()))?;
    let e = averia.lock().unwrap_or_else(PoisonError::into_inner).take();
    e.map_or(Ok(()), |e| Err(Falla::Motor(e)))
}

impl Aplicacion {
    fn nueva(
        cc: &CreationContext,
        inicio: Inicio,
        (encendiendo, calor): (Encendiendo, Calor),
        (sitio, hueco): (Sitio, Option<Hueco>),
        averia: Averia,
    ) -> Result<Self, String> {
        let mut etapas = inicio.etapas;
        etapas.lista("ventana y OpenGL");
        ventana::preparar(cc, &sitio, hueco);
        let gl = cc.gl.as_ref().ok_or("sin OpenGL")?;
        let noche = sistema::es_de_noche(sistema::hora());
        let asomo = Asomo::nuevo(cc, calor);
        if let (Some(a), Some(w)) = (&asomo, cc.winit_window()) {
            a.cielo(gl, w, noche);
            etapas.lista("ventana a la vista");
        }
        letra::instalar(&cc.egui_ctx);
        let ctx = cc.egui_ctx.clone();
        inicio.primera.al_llegar(move || ctx.request_repaint());
        let servicios = (inicio.servicios)(cc);
        etapas.lista("letra y servicios");
        let fondo = Fondo::nuevo(gl);
        let vidriera = Arc::new(Vidriera::nueva(gl));
        etapas.lista("sombreadores");
        Ok(Aplicacion {
            datos: inicio.datos,
            sitio,
            primera: inicio.primera,
            encendiendo: Some(encendiendo),
            averia,
            servicios: Some(servicios),
            interfaz: None,
            motor: None,
            enlace: inicio.enlace,
            quitar: inicio.quitar,
            mas_nueva: false,
            fondo,
            vidriera,
            bocina: Bocina::nueva(),
            medidor: Medidor::default(),
            calidad: None,
            quieto: sistema::menos_movimiento(),
            noche,
            repaso: 0.,
            toque: 0.,
            vida: 0.,
            vuelta: Instant::now(),
            dibujo: Instant::now(),
            hora: (0., Instant::now()),
            parpadea: false,
            etapas,
            asomo,
            cuadros: 0,
            en_la_barra: false,
        })
    }

    /// Recibe el motor en cuanto está listo.
    fn recibir(&mut self, ctx: &Context) {
        let Some(encendiendo) = &self.encendiendo else {
            return;
        };
        let Some(llego) = encendiendo.listo() else {
            ctx.request_repaint_after(Duration::from_millis(15));
            return;
        };
        self.encendiendo = None;
        let encendido = match llego {
            Ok(m) => m,
            Err(e) => {
                *self.averia.lock().unwrap_or_else(PoisonError::into_inner) = Some(e);
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
        };
        let despierta = ctx.clone();
        encendido
            .motor
            .al_cambiar(Arc::new(move || despierta.request_repaint()));
        if let Some(servicios) = self.servicios.take() {
            let mut i = Interfaz::nueva(encendido.motor.clone(), servicios, Caras::nuevas(ctx));
            if let Some(enlace) = self.enlace.take() {
                i.enlace_de_fuera(enlace);
            }
            if std::mem::take(&mut self.quitar) {
                i.preguntar_si_se_quita();
            }
            if self.primera.relevo {
                i.actualizar_copia(ctx);
            }
            if std::mem::take(&mut self.mas_nueva) {
                i.llego_version_nueva();
            }
            self.interfaz = Some(i);
        }
        self.motor = Some(encendido);
        self.etapas.lista("motor");
    }

    fn ajustes(&self) -> Ajustes {
        let i = self.interfaz.as_ref();
        i.map(|i| i.ajustes().clone()).unwrap_or_default()
    }

    /// La hora de egui, puesta al día aunque no se dibuje.
    fn ahora(&self) -> f64 {
        self.hora.0 + self.hora.1.elapsed().as_secs_f64()
    }

    fn ventana(&self, ctx: &Context) -> Ventana {
        let (al_frente, guardada) = ctx.input(|i| {
            let v = i.viewport();
            (v.focused.unwrap_or(true), v.minimized.unwrap_or(false))
        });
        Ventana {
            guardada,
            al_frente,
            jugando: self.interfaz.as_ref().is_some_and(Interfaz::jugando),
            en_calma: self.ahora() - self.toque > CALMA,
            en_reposo: self.ahora() - self.vida > gasto::REPOSO,
        }
    }

    /// Que se note en la barra de tareas si alguien me busca y no estoy mirando.
    fn llamar(&mut self, ctx: &Context, al_frente: bool) {
        let busca = self.interfaz.as_mut().is_some_and(Interfaz::atencion);
        let quiere = (busca || self.parpadea) && !al_frente;
        if quiere != self.parpadea {
            self.parpadea = quiere;
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(if quiere {
                UserAttentionType::Informational
            } else {
                UserAttentionType::Reset
            }));
        }
    }

    fn de_noche(&self) -> bool {
        match self.ajustes().luz {
            Luz::Auto => self.noche,
            Luz::Dia => false,
            Luz::Noche => true,
        }
    }

    fn sonar(&mut self, ctx: &Context) {
        let (como, noche) = (self.ventana(ctx), self.de_noche());
        let Some(i) = &mut self.interfaz else { return };
        self.bocina.poner(bocina::oye(como, i.ajustes(), noche));
        self.bocina.tocar(i.sonidos());
    }

    /// Encima de todo lo demás del primer cuadro, para enseñarlo en cuanto esté.
    fn asomar(&self, ctx: &Context, asomo: Asomo) {
        let capa = LayerId::new(Order::Debug, Id::unique("asomo"));
        let inicio = self.etapas.inicio();
        let f = CallbackFn::new(move |info, p| {
            asomo.cuadro(p.gl(), info.screen_size_px);
            tracing::info!("primer cuadro a los {} ms", inicio.elapsed().as_millis());
        });
        ctx.layer_painter(capa).add(PaintCallback {
            rect: ctx.viewport_rect(),
            callback: Arc::new(f),
        });
    }

    /// Salir de la sala y quitar la tarjeta puede tardar un poco: la ventana ya no estorba, y quien llegue espera.
    fn dejar_el_lugar(&self, ctx: &Context) {
        self.primera.cerrar();
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn mirar_calidad(&mut self, v: Ventana) {
        // Al fondo la gráfica baja su velocidad y las medidas engañan.
        if let (true, Some(ms)) = (v.al_frente, self.fondo.tardanza()) {
            self.medidor.anotar(ms);
        }
        let toca = self.medidor.calidad(self.ajustes().calidad, v);
        if self.calidad != Some(toca) {
            self.calidad = Some(toca);
            self.fondo.con(|e| e.calidad(toca));
        }
    }
}

impl eframe::App for Aplicacion {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.024, 0.094, 0.165, 1.]
    }

    /// Corre también con la ventana guardada: los avisos y los sonidos no esperan a que la miren.
    fn logic(&mut self, ctx: &Context, frame: &mut Frame) {
        self.recibir(ctx);
        // Guardada no dibuja, y sin botón no habría cómo volver a ella.
        if !self.en_la_barra
            && (self.cuadros >= ESTRENO || self.ventana(ctx).guardada)
            && let Some(w) = frame.winit_window()
        {
            ventana::en_la_barra(w, true);
            self.en_la_barra = true;
        }
        while let Some(recado) = self.primera.recado() {
            match (recado, &mut self.interfaz) {
                (Recado::Enlace(enlace), Some(i)) => i.enlace_de_fuera(enlace),
                (Recado::Enlace(enlace), None) => self.enlace = Some(enlace),
                (Recado::Quitar, Some(i)) => i.preguntar_si_se_quita(),
                (Recado::Quitar, None) => self.quitar = true,
                (Recado::MasNueva, Some(i)) => i.llego_version_nueva(),
                (Recado::MasNueva, None) => self.mas_nueva = true,
                (Recado::Asomate, _) => {}
            }
            ventana::asomar(ctx);
        }
        let paso = self.vuelta.elapsed();
        self.vuelta = Instant::now();
        if let Some(reloj) = self.motor.as_ref().and_then(|m| m.reloj.as_ref()) {
            reloj(paso.min(Duration::from_secs(1)));
        }
        let ahora = self.ahora();
        if let Some(i) = &mut self.interfaz {
            i.logica(ctx, ahora);
            match i.contesto_version() {
                Some(true) => {
                    self.dejar_el_lugar(ctx);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Some(false) => self.primera.quedarse(),
                None => {}
            }
        }
        let al_frente = self.ventana(ctx).al_frente;
        self.llamar(ctx, al_frente);
        self.sonar(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        // Cada cuadro empieza cuando el anterior ya está en la pantalla.
        self.cuadros = self.cuadros.saturating_add(1);
        if let Some(parte) =
            ["llegar al cuadro 1", "cuadro 1", "cuadro 2"].get(self.cuadros as usize - 1)
        {
            self.etapas.lista(parte);
        }
        let ahora = ctx.time();
        self.hora = (ahora, Instant::now());
        if ahora - self.repaso > REPASO {
            self.repaso = ahora;
            self.noche = sistema::es_de_noche(sistema::hora());
            #[cfg(windows)] // en Linux cuesta lanzar un programa: ahí se mira solo al abrir
            {
                self.quieto = sistema::menos_movimiento();
            }
        }
        if ctx.input(|i| !i.events.is_empty()) {
            self.toque = ahora;
        }
        if ctx.input(|i| i.events.iter().any(gasto::hay_alguien)) {
            self.vida = ahora;
        }
        let como = self.ventana(&ctx);
        let pausa = gasto::pausa(como);
        let dt = self.dibujo.elapsed().as_secs_f32().min(0.1);
        self.dibujo = Instant::now();
        let ajustes = self.ajustes();
        let noche = self.de_noche();
        // El fundido usa el paso del cuadro anterior: el estilo de este todavía no está puesto.
        let c = Colores::entre(fundido(&ctx, Id::unique("noche"), noche, 1.2));
        vestir(&ctx, &c);
        Estilo {
            quieto: self.quieto,
            dt,
            pausa: pausa.unwrap_or_default(),
            ..Estilo::nuevo(c, self.vidriera.clone())
        }
        .poner(&ctx);
        self.mirar_calidad(como);

        let frases = textos::para(ajustes.idioma);
        let frase = match &mut self.interfaz {
            Some(i) => {
                let sueltos = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
                let rutas = sueltos.iter().map(|f| f.path().to_path_buf());
                i.soltar_todo(&ctx, rutas);
                i.cuadro(ui, &self.fondo);
                i.frase()
            }
            None => {
                self.fondo.pintar(ui, &c, self.quieto, dt);
                frases.conectando.to_owned()
            }
        };
        let palabras = Techo {
            frase: &frase,
            minimizar: frases.minimizar,
            agrandar: if self.sitio.agrandada {
                frases.restaurar
            } else {
                frases.agrandar
            },
            cerrar: frases.cerrar,
            agrandada: self.sitio.agrandada,
        };
        if let Some(a) = techo(ui, palabras) {
            if a == Accion::Cerrar {
                self.dejar_el_lugar(&ctx);
            }
            ventana::cumplir(&ctx, a);
        }
        ventana::bordes(&ctx);
        if let Some(asomo) = self.asomo.take() {
            self.asomar(&ctx, asomo);
        }

        let lugar = frame.winit_window().and_then(|w| w.outer_position().ok());
        self.sitio
            .mirar(&ctx, lugar.map(|p| (p.x, p.y)), sistema::pantallas);
        // Guardada no se dibuja: la despierta el motor cuando algo cambia. El reloj de mentira no sabe despertar.
        if let Some(p) = pausa {
            ctx.request_repaint_after(p);
        }
    }

    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        self.bocina.callar();
        self.primera.cerrar();
        self.sitio.guardar(&self.datos);
        self.interfaz = None;
        self.encendiendo = None;
        if let Some(m) = self.motor.take() {
            m.motor.apagar();
        }
        if let Some(gl) = gl {
            self.fondo.destruir(gl);
            self.vidriera.destruir(gl);
        }
    }
}

/// Pasa los colores a lo poco que dibuja egui por su cuenta: el cursor y la selección del texto, los menús y la barra de
/// desplazamiento.
pub fn vestir(ctx: &Context, c: &Colores) {
    let tema = if c.noche > 0.5 {
        Theme::Dark
    } else {
        Theme::Light
    };
    ctx.set_theme(tema);
    let ya = Id::unique("vestido");
    if ctx.data(|d| d.get_temp::<Colores>(ya)) == Some(*c) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(ya, *c));
    let c = *c;
    ctx.style_mut_of(tema, |s| {
        let v = &mut s.visuals;
        v.override_text_color = Some(c.tinta);
        v.panel_fill = egui::Color32::TRANSPARENT;
        v.window_fill = c.porcelana;
        v.window_stroke = egui::Stroke::new(1., c.linea);
        v.menu_corner_radius = egui::CornerRadius::same(16);
        v.window_corner_radius = egui::CornerRadius::same(16);
        v.popup_shadow = egui::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: c.sombra,
        };
        v.selection.bg_fill = c.agua.gamma_multiply(0.32);
        v.selection.stroke = egui::Stroke::new(1., c.tinta);
        v.text_cursor.stroke = egui::Stroke::new(2., c.agua);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
            &mut v.widgets.noninteractive,
        ] {
            w.corner_radius = egui::CornerRadius::same(10);
            w.bg_stroke = egui::Stroke::NONE;
            w.fg_stroke = egui::Stroke::new(1., c.tinta);
            w.expansion = 0.;
        }
        // La barra de desplazamiento: una raya fina de agua que engorda al acercarse.
        v.widgets.inactive.bg_fill = c.linea;
        v.widgets.hovered.bg_fill = c.agua;
        v.widgets.active.bg_fill = c.honda;
        v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        v.widgets.hovered.weak_bg_fill = c.clara;
        v.widgets.active.weak_bg_fill = c.clara;
        v.extreme_bg_color = c.bruma;
        s.interaction.selectable_labels = false;
        s.spacing.button_padding = egui::vec2(14., 8.);
        s.spacing.menu_margin = egui::Margin::same(8);
    });
}
