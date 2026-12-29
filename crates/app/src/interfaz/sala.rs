//! Lo que lleva la burbuja abierta además de la gente: la pastilla del juego y el campo para decir algo.
use super::{
    hojas::{luz_del_servidor, tono_de_capsula},
    portada::sello,
    vista::Vista,
};
use crate::{
    letra::Peso,
    piezas::{Adorno, Campo, Gema, Toque, poner, renglon_de},
    resorte::{Resorte, fundido, resorte},
    tema::{Estilo, con, letra, medida, mezclar},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, Context, Id, Key, Modifiers, Pos2, Rect, Response, Role, Sense, Ui, pos2, vec2,
};
use escena::TAN;

/// Centro de la pastilla, en unidades de la escena, y medio ancho de la burbuja a esa altura.
const PASTILLA: (f32, f32) = (-0.172, 0.205);

/// Lo que encoge la burbuja en una ventana angosta, y el tamaño de la escena.
fn escala(ventana: Rect) -> (f32, f32) {
    let angosta = (ventana.aspect_ratio() / 1.25).min(1.);
    (angosta, ventana.height() / 2. / TAN)
}

/// El centro de la pastilla y su alto, haya juego o no.
pub fn centro_pastilla(ventana: Rect) -> (Pos2, f32) {
    let (angosta, k) = escala(ventana);
    let baja = (0.02 + (PASTILLA.0 - 0.02) * angosta) * k;
    let alto = 56f32.min(ventana.height() * 0.0737).round();
    (ventana.center() - vec2(0., baja), alto)
}

/// Dónde va la pastilla del juego, si hay uno. Se calcula antes de poner los nombres para que la esquiven.
pub fn sitio_pastilla(ui: &Ui, v: &Vista) -> Option<(Rect, String)> {
    let s = v.e.sala.as_ref()?;
    let nombre = match (&s.juego, &s.capsula) {
        (Some(j), _) => j.nombre.clone(),
        (None, Some(c)) => c.nombre.clone(),
        _ => return None,
    };
    let ventana = ui.ctx().viewport_rect();
    let (angosta, k) = escala(ventana);
    let (centro, alto) = centro_pastilla(ventana);
    let tope = 2. * PASTILLA.1 * k * angosta;
    let color = Color32::PLACEHOLDER;
    let luz = if con_servidor(v) { 30. } else { 0. };
    let g = renglon_de(
        ui.painter(),
        &nombre,
        Peso::Normal,
        letra::NOMBRE,
        color,
        tope - alto - 34. - luz,
    );
    let ancho = (alto + 8. + g.size().x + 24. + luz).round();
    Some((Rect::from_center_size(centro, vec2(ancho, alto)), nombre))
}

/// Lo más que la pastilla sube para dejarle lugar a un aviso: más arriba está mi nombre.
const SUBE: f32 = 14.;

/// Dónde queda la pastilla con un aviso puesto, y cuánto se ve. Nada mientras no quepan los dos, o la tape la tarjeta de alguien.
pub fn hacer_lugar(
    ctx: &Context,
    caja: Rect,
    aviso: Option<Rect>,
    tapada: bool,
) -> Option<(Rect, f32)> {
    let falta = aviso.map_or(0., |a| (caja.bottom() + 8. - a.top()).max(0.));
    let cabe = falta <= SUBE && !tapada;
    let alfa = fundido(ctx, Id::unique("pastilla-cabe"), cabe, 0.18);
    let sube = resorte(
        ctx,
        Id::unique("pastilla-sube"),
        falta.min(SUBE),
        Resorte::AVISO,
    );
    (alfa > 0.02).then(|| (caja.translate(vec2(0., -sube)), alfa))
}

fn con_servidor(v: &Vista) -> bool {
    let c = v.e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    c.is_some_and(|c| c.servidor.is_some())
}

/// Lo que le presta a la pastilla una cápsula que se está abriendo en dos: el nombre ya va en su lugar, y lo demás crece hasta él.
pub struct Abre {
    pub ancho: f32,
    /// El centro del disco del juego, y su lado. Venía en el vidrio: se ve desde el principio.
    pub disco: (Pos2, f32),
    /// Cuánto se ven lo blanco y el nombre.
    pub cuerpo: f32,
    pub nombre: f32,
}

/// Con `alfa` 0, porque su cápsula viene en camino, no se ve ni contesta, pero conserva el foco del teclado.
pub fn pastilla(
    ui: &mut Ui,
    v: &mut Vista,
    caja: Rect,
    nombre: &str,
    alfa: f32,
    abre: Option<Abre>,
) -> Response {
    let e = Estilo::de(ui.ctx());
    let id = Id::unique("pastilla-juego");
    if alfa <= 0. {
        return ui.interact(caja, id, Sense::focusable_noninteractive());
    }
    let sala = v.e.sala.as_ref();
    let capsula = sala.and_then(|s| s.capsula.as_ref());
    let tono = tono_de_capsula(v.e, capsula.map_or("", |c| &c.id), nombre);
    let mio = sala.and_then(|s| s.juego.as_ref()?.mio.clone());
    let imagen =
        v.e.juegos
            .iter()
            .find(|j| Some(&j.id) == mio.as_ref())
            .and_then(|j| j.imagen.as_deref())
            .and_then(|r| v.caras.portada(r));
    let servidor = capsula.and_then(|c| c.servidor);
    let (radio, entera) = (caja.height() / 2., caja);
    let abre = abre.unwrap_or(Abre {
        ancho: caja.width(),
        disco: (caja.left_center() + vec2(radio, 0.), caja.height() - 14.),
        cuerpo: 1.,
        nombre: 1.,
    });
    let caja = Rect::from_center_size(caja.center(), vec2(abre.ancho, caja.height()));
    ui.scope(|ui| {
        ui.multiply_opacity(alfa);
        let t = Toque::nuevo(ui, caja, id, true, nombre, Role::Button);
        let color = mezclar(
            Color32::WHITE,
            Color32::from_rgb(0x14, 0x3c, 0x57),
            e.c.noche,
        );
        let cuerpo = |a: f32| con(color, a);
        let mut p = ui.painter().clone();
        p.multiply_opacity(abre.cuerpo);
        Vidrio {
            paradas: [
                (0., cuerpo(0.94)),
                (0.47, cuerpo(0.86)),
                (0.53, cuerpo(0.78)),
                (1., cuerpo(0.90)),
            ],
            filo: (1.5, con(Color32::WHITE, 0.95 - 0.65 * e.c.noche)),
            linea: (0., 1., con(Color32::from_rgb(0x14, 0x78, 0xaa), 0.30)),
            sombras: [
                Sombra::nueva(con(Color32::from_rgb(8, 70, 110), 0.28), 4., 14.),
                Sombra::nueva(
                    con(Color32::from_rgb(0x46, 0xc8, 0xfa), 0.7 * t.encima),
                    0.,
                    22.,
                ),
                Sombra::NO,
            ],
            ..Vidrio::liso(radio, Color32::WHITE)
        }
        .pintar(&p, &e.vidriera, t.encogida(caja, 0.975));
        ui.scope(|ui| {
            ui.multiply_opacity(abre.nombre);
            ui.shrink_clip_rect(caja);
            let mut fin = entera.right() - 24.;
            if let Some(s) = servidor {
                fin -= 30.;
                luz_del_servidor(ui, pos2(entera.right() - 28., entera.center().y), s);
            }
            let x = entera.left() + entera.height() + 8.;
            let g = renglon_de(
                ui.painter(),
                nombre,
                Peso::Normal,
                letra::NOMBRE,
                e.c.tinta,
                fin - x + 1.,
            );
            poner(
                ui.painter(),
                pos2(x, entera.center().y),
                Align2::LEFT_CENTER,
                g,
                letra::NOMBRE,
                e.c.tinta,
            );
        });
        let (centro, lado) = abre.disco;
        sello(ui.painter(), centro, lado, nombre, imagen, tono);
        t.anillo(ui.painter(), &e, caja, radio);
        t.r
    })
    .inner
}

/// Lo que sale del campo para hablar.
pub enum Hablar {
    Digo(String),
    /// Tocó su cara: quiere ver «Tú».
    Tu(Rect),
}

/// El campo para decir algo a la sala, con mi cara al lado: en la sala, por ahí se llega a «Tú».
#[derive(Default)]
pub struct Decir {
    texto: String,
    abierto: bool,
    recien: bool,
}

impl Decir {
    pub const LARGO: usize = 200;

    pub fn abrir(&mut self) {
        self.recien = !self.abierto;
        self.abierto = true;
    }
    pub fn abierto(&self) -> bool {
        self.abierto
    }
    pub fn cerrar(&mut self) {
        self.abierto = false;
    }

    /// No se pudo decir: vuelve al campo, salvo que ya haya otra cosa escrita.
    pub fn devolver(&mut self, texto: String) {
        if self.texto.is_empty() {
            self.texto = texto;
            self.abrir();
        }
    }

    pub fn sitio(ui: &Ui) -> Rect {
        let v = ui.ctx().viewport_rect();
        let ancho = 532f32.min(v.width() - 80.);
        let centro = pos2(v.center().x, v.bottom() - medida::ORILLA - 34.);
        Rect::from_center_size(centro, vec2(ancho, 60.))
    }

    pub fn mostrar(&mut self, ui: &mut Ui, v: &mut Vista) -> Option<Hablar> {
        if !self.abierto {
            return None;
        }
        let id = Id::unique("decir");
        let campo = Campo::nuevo(&mut self.texto, v.t.di_algo, v.t.di_algo)
            .flota()
            .talla(letra::NOMBRE)
            .tope(Self::LARGO)
            .id(id);
        // `Esc` lo guarda sin mandar nada; lo escrito se queda para después.
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.abierto = false;
            return None;
        }
        let sitio = Self::sitio(ui);
        let (yo, hueco) = sitio.split_left_right_at_x(sitio.left() + sitio.height());
        let r = ui.place(hueco.with_min_x(hueco.left() + 12.), campo);
        let cara = Adorno::Cara(v.cara(&v.e.yo.foto));
        let tu = Gema::nueva(v.t.casa_tu, cara).id(Id::unique("decir-tu"));
        let tu = ui.place(yo.shrink(2.), tu);
        if tu.clicked() {
            self.abierto = false;
            return Some(Hablar::Tu(tu.rect));
        }
        if self.recien {
            self.recien = false;
            r.request_focus();
            return None;
        }
        if r.has_focus() || tu.has_focus() || tu.is_pointer_button_down_on() {
            return None;
        }
        self.abierto = false;
        let entro = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let texto = self.texto.trim().to_owned();
        if !entro || texto.is_empty() {
            return None;
        }
        self.texto.clear();
        Some(Hablar::Digo(texto))
    }
}
