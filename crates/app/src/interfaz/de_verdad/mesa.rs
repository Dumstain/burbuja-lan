//! Una persona con su ventana: la interfaz real, sin gráfica a la vista, unida al motor real.
use super::{pc::Pc, *};
use crate::{
    fondo::Fondo,
    letra,
    tema::{Colores, Estilo},
};
use eframe::egui::{
    Event, Id, Key, Modifiers, OutputCommand, PointerButton, RawInput, accesskit, pos2, vec2,
};
use std::time::Instant;

pub struct Carpeta(PathBuf);
impl Carpeta {
    pub fn nueva(nombre: &str) -> Carpeta {
        let ruta =
            std::env::temp_dir().join(format!("burbuja-verdad-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ruta);
        std::fs::create_dir_all(&ruta).unwrap();
        Carpeta(ruta)
    }
    pub fn ruta(&self) -> &std::path::Path {
        &self.0
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lo que un lector de pantalla puede leer o tocar.
struct Nodo {
    papel: accesskit::Role,
    nombre: String,
    caja: Rect,
    activo: bool,
}

pub struct Mesa {
    pub quien: &'static str,
    ctx: Context,
    fondo: Fondo,
    desde: Instant,
    antes: Instant,
    pub motor: Arc<dyn Motor>,
    pub i: Interfaz,
    pub sonidos: Vec<Sonido>,
    pub copiado: String,
    leido: Vec<Nodo>,
}

impl Mesa {
    pub fn sentar(
        quien: &'static str,
        datos: &Carpeta,
        pc: &Pc,
        puentes: &red::Puentes,
        gl: &eframe::glow::Context,
    ) -> Mesa {
        let ms = Duration::from_millis;
        let mut o = motor::Opciones::nuevas(&datos.0);
        o.puentes = Some(puentes.clone());
        (o.equipo, o.ludoteca) = (Arc::new(pc.clone()), Arc::new(pc.clone()));
        o.tiempos = motor::Tiempos {
            reintentos_amigo: vec![ms(300), ms(600), ms(1000)],
            reintentos_numero: vec![ms(500), ms(1000)],
            reintentos_enlace: vec![ms(200), ms(400), ms(800)],
            parpadeo: ms(1000),
            sin_anfitrion: ms(4000),
            vigia: ms(200),
            ..Default::default()
        };
        let motor = motor::encender(o).unwrap();
        let ctx = Context::default();
        letra::instalar(&ctx);
        ctx.enable_accesskit();
        let caras = Caras::inmediatas(&ctx);
        let ahora = Instant::now();
        let mut m = Mesa {
            quien,
            i: Interfaz::nueva(
                motor.clone(),
                Box::new(servicios::Ninguno::default()),
                caras,
            ),
            ctx,
            fondo: Fondo::nuevo(gl),
            desde: ahora,
            antes: ahora,
            motor,
            sonidos: vec![],
            copiado: String::new(),
            leido: vec![],
        };
        assert!(
            m.fondo.con(|_| ()).is_some(),
            "sin la escena no hay burbujas que tocar"
        );
        m.cuadro(vec![]);
        m
    }

    pub fn cuadro(&mut self, eventos: Vec<Event>) {
        let ahora = Instant::now();
        let dt = (ahora - self.antes).as_secs_f32().min(0.1);
        self.antes = ahora;
        Estilo {
            dt,
            quieto: true,
            ..Estilo::nuevo(Colores::dia(), Arc::default())
        }
        .poner(&self.ctx);
        let reloj = (ahora - self.desde).as_secs_f64();
        self.i.logica(&self.ctx, reloj);
        let entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1180., 760.))),
            time: Some(reloj),
            events: eventos,
            focused: true,
            ..Default::default()
        };
        let (i, fondo) = (&mut self.i, &self.fondo);
        let mut sale = self.ctx.run_ui(entrada, |ui| i.cuadro(ui, fondo));
        sale.textures_delta.clear();
        self.sonidos.extend(self.i.sonidos().iter().map(|s| s.0));
        for c in &sale.platform_output.commands {
            if let OutputCommand::CopyText(t) = c {
                self.copiado.clone_from(t);
            }
        }
        let Some(arbol) = &sale.platform_output.accesskit_update else {
            return;
        };
        let nodo = |n: &accesskit::Node| {
            let b = n.bounds().unwrap_or_default();
            Nodo {
                papel: n.role(),
                nombre: n.label().or(n.value()).unwrap_or_default().to_owned(),
                caja: Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                ),
                activo: !n.is_disabled(),
            }
        };
        self.leido = arbol.nodes.iter().map(|(_, n)| nodo(n)).collect();
        let mudo = |n: &&Nodo| n.papel == accesskit::Role::Button && n.nombre.trim().is_empty();
        if let Some(n) = self.leido.iter().find(mudo) {
            panic!("{}: un botón sin nombre en {:?}", self.quien, n.caja);
        }
        // Así se ve una frase a la que le falta el nombre de alguien.
        let coja = |n: &&Nodo| {
            use accesskit::Role::{Button, Heading, Label};
            matches!(n.papel, Button | Heading | Label) && n.nombre.starts_with(' ')
        };
        if let Some(n) = self.leido.iter().find(coja) {
            panic!("{}: a «{}» le falta algo", self.quien, n.nombre);
        }
    }

    pub fn estado(&self) -> Arc<Estado> {
        self.motor.estado()
    }
    pub fn yo(&self) -> Persona {
        self.estado().yo.id
    }
    pub fn t(&self) -> &'static Frases {
        self.i.frases()
    }
    pub fn hoja(&self) -> Option<Hoja> {
        self.i.hojas.cual().copied()
    }
    /// En la ventana o en la frase de arriba, que la dibuja la aplicación.
    pub fn dice(&self, texto: &str) -> bool {
        self.i.frase() == texto || self.leido.iter().any(|n| n.nombre.contains(texto))
    }
    pub fn nombres(&self) -> Vec<&str> {
        self.leido.iter().map(|n| n.nombre.as_str()).collect()
    }
    /// Dónde tocar lo que se llama así. Una burbuja puede llevar algo más después de su nombre.
    pub fn donde(&self, nombre: &str) -> Option<eframe::egui::Pos2> {
        use accesskit::Role;
        let orilla = if self.hoja().is_some() { 610. } else { 760. };
        let suyo = |n: &&Nodo| {
            let resto = n.nombre.strip_prefix(nombre);
            n.activo
                && !matches!(n.papel, Role::Label | Role::Heading)
                && resto.is_some_and(|r| r.is_empty() || r.starts_with(", "))
                && n.caja.center().y < orilla
        };
        let hay = self.leido.iter().filter(suyo);
        let cual = hay.max_by(|a, b| a.caja.top().total_cmp(&b.caja.top()));
        cual.map(|n| n.caja.center())
    }
    /// El botón `nombre` del renglón de una lista que dice `de`.
    pub fn donde_junto(&self, de: &str, nombre: &str) -> Option<eframe::egui::Pos2> {
        use accesskit::Role;
        let renglones = self.leido.iter().filter(|n| n.papel != Role::Button);
        let suyos =
            renglones.filter(|n| n.nombre == de || n.nombre.starts_with(&format!("{de}, ")));
        let alturas: Vec<f32> = suyos.map(|n| n.caja.center().y).collect();
        let botones = self.leido.iter().filter(|n| n.papel == Role::Button);
        let mut lugares = botones
            .filter(|n| n.activo && n.nombre == nombre)
            .map(|n| n.caja.center());
        lugares.find(|p| alturas.iter().any(|y| (y - p.y).abs() < 20.))
    }
    /// Falso si en el cuadro del clic nada contestó y eso ya no se podía tocar.
    pub fn apretar(&mut self, p: eframe::egui::Pos2, se_puede: impl Fn(&Mesa) -> bool) -> bool {
        let aprieta = |pressed| Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![Event::PointerMoved(p)]);
        let van = self.sonidos.len();
        // En el mismo cuadro: con la PC ocupada, dos cuadros pueden tardar tanto que ya no cuenta como un toque.
        self.cuadro(vec![aprieta(true), aprieta(false)]);
        // Todo lo que contesta a un toque suena en ese mismo cuadro.
        let suena = |s: &Sonido| matches!(s, Sonido::Gota | Sonido::Hoja | Sonido::Cambio(_));
        let conto = self.sonidos[van..].iter().any(suena) || se_puede(self);
        self.cuadro(vec![]);
        conto
    }
    pub fn tecla(&mut self, key: Key) {
        for pressed in [true, false] {
            self.cuadro(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
    /// Pega algo en un campo y aprieta `Enter`.
    pub fn llenar(&mut self, campo: &str, texto: &str) {
        self.ctx
            .memory_mut(|x| x.request_focus(Id::unique(campo.to_owned())));
        self.cuadro(vec![]);
        self.cuadro(vec![Event::Paste(texto.into())]);
        self.tecla(Key::Enter);
    }
    /// Suelta esos archivos de una vez en la ventana.
    pub fn soltar(&mut self, rutas: &[PathBuf]) {
        let ctx = self.ctx.clone();
        self.i.soltar_todo(&ctx, rutas.iter().cloned());
    }
    pub fn escribir(&mut self, texto: &str) {
        self.cuadro(vec![Event::Text(texto.into())]);
    }
    pub fn dijeron(&self, texto: &str) -> bool {
        self.i.mundo.dichos.iter().any(|d| d.texto == texto)
    }
}
