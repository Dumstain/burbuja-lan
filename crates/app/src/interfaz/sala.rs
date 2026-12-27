//! Lo que lleva la burbuja abierta además de la gente: la pastilla del juego y el campo para decir algo.
use super::{hojas::luz_del_servidor, portada::sello, vista::Vista};
use crate::{
    letra::Peso,
    piezas::{Adorno, Campo, Gema, Toque, poner, renglon_de},
    resorte::{Resorte, fundido, resorte},
    tema::{Estilo, con, letra, medida, mezclar},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, Context, Id, Key, Modifiers, Rect, Response, Role, Ui, pos2, vec2,
};
use escena::TAN;

/// Centro de la pastilla, en unidades de la escena, y medio ancho de la burbuja a esa altura.
const PASTILLA: (f32, f32) = (-0.172, 0.205);

/// Dónde va la pastilla del juego, si hay uno. Se calcula antes de poner los nombres para que la esquiven.
pub fn sitio_pastilla(ui: &Ui, v: &Vista) -> Option<(Rect, String)> {
    let s = v.e.sala.as_ref()?;
    let nombre = match (&s.juego, &s.capsula) {
        (Some(j), _) => j.nombre.clone(),
        (None, Some(c)) => c.nombre.clone(),
        _ => return None,
    };
    let ventana = ui.ctx().viewport_rect();
    let k = ventana.height() / 2. / TAN;
    let angosta = (ventana.aspect_ratio() / 1.25).min(1.);
    let alto = 56f32.min(ventana.height() * 0.0737).round();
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
    let centro = pos2(
        ventana.center().x,
        ventana.center().y - (0.02 + (PASTILLA.0 - 0.02) * angosta) * k,
    );
    Some((Rect::from_center_size(centro, vec2(ancho, alto)), nombre))
}

/// Lo más que la pastilla sube para dejarle lugar a un aviso: más arriba está mi nombre.
const SUBE: f32 = 14.;

/// Dónde queda la pastilla con un aviso puesto, y cuánto se ve. Nada mientras no quepan los dos.
pub fn hacer_lugar(ctx: &Context, caja: Rect, aviso: Option<Rect>) -> Option<(Rect, f32)> {
    let falta = aviso.map_or(0., |a| (caja.bottom() + 8. - a.top()).max(0.));
    let cabe = falta <= SUBE;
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

pub fn pastilla(ui: &mut Ui, v: &mut Vista, caja: Rect, nombre: &str, alfa: f32) -> Response {
    let e = Estilo::de(ui.ctx());
    let id = Id::unique("pastilla-juego");
    let mio =
        v.e.sala
            .as_ref()
            .and_then(|s| s.juego.as_ref()?.mio.clone());
    let imagen =
        v.e.juegos
            .iter()
            .find(|j| Some(&j.id) == mio.as_ref())
            .and_then(|j| j.imagen.as_deref())
            .and_then(|r| v.caras.portada(r));
    let servidor = v.e.sala.as_ref().and_then(|s| s.capsula.as_ref()?.servidor);
    ui.scope(|ui| {
        ui.multiply_opacity(alfa);
        let t = Toque::nuevo(ui, caja, id, true, nombre, Role::Button);
        let color = mezclar(
            Color32::WHITE,
            Color32::from_rgb(0x14, 0x3c, 0x57),
            e.c.noche,
        );
        let cuerpo = |a: f32| con(color, a);
        let radio = caja.height() / 2.;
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
        .pintar(ui.painter(), &e.vidriera, t.encogida(caja, 0.975));
        let lado = caja.height() - 14.;
        let centro = pos2(caja.left() + radio, caja.center().y);
        sello(ui.painter(), centro, lado, nombre, imagen);
        let mut fin = caja.right() - 24.;
        if let Some(s) = servidor {
            fin -= 30.;
            luz_del_servidor(ui, pos2(caja.right() - 28., caja.center().y), s);
        }
        let x = caja.left() + caja.height() + 8.;
        let g = renglon_de(
            ui.painter(),
            nombre,
            Peso::Normal,
            letra::NOMBRE,
            e.c.tinta,
            fin - x + 1.,
        );
        let donde = pos2(x, caja.center().y);
        poner(
            ui.painter(),
            donde,
            Align2::LEFT_CENTER,
            g,
            letra::NOMBRE,
            e.c.tinta,
        );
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
