//! Elegir con cuál me ven: las figuras de Burbuja, en uno o dos renglones, y la foto propia.
use super::vista::{ParaQue, Pedido, Vista};
use crate::{
    iconos::Icono,
    letra::Peso,
    piezas::{Adorno, Blanco, Gema, Toque, cara, con_flechas, poner, renglon_de},
    resorte::{Resorte, fundido, resorte},
    tema::{Estilo, letra, medida},
    vidrio::Vidrio,
};
use comun::api::{Figura, Foto, Orden};
use eframe::egui::{Align2, Id, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, vec2};
use textos::Lengua;

/// El nombre de cada figura, para quien no la ve. No se leen en la pantalla.
fn nombre(f: Figura, lengua: Lengua) -> &'static str {
    match lengua {
        Lengua::Es => f.nombre(),
        Lengua::En => match f {
            Figura::Gota => "drop",
            Figura::Margarita => "daisy",
            Figura::Pez => "fish",
            Figura::Mariposa => "butterfly",
            Figura::Hoja => "leaf",
            Figura::Globo => "balloon",
            Figura::Planeta => "planet",
            Figura::Catarina => "ladybug",
            Figura::Tortuga => "turtle",
            Figura::Medusa => "jellyfish",
            Figura::Nube => "cloud",
            Figura::Rana => "frog",
        },
    }
}

/// Dónde va cada figura.
#[derive(Clone, Copy, Debug)]
pub struct Reja {
    /// El centro de la primera.
    pub inicio: Pos2,
    /// De un centro al siguiente.
    pub paso: Vec2,
    pub columnas: usize,
    pub lado: f32,
}
impl Reja {
    pub fn centro(&self, i: usize) -> Pos2 {
        let (x, y) = (i % self.columnas, i / self.columnas);
        self.inicio + vec2(x as f32, y as f32) * self.paso
    }
}

/// El ancho del aro de la elegida.
const ARO: f32 = 3.;

/// Las figuras; la elegida lleva un aro y crece un poco. `marcar`: si ya hay una elegida. Devuelve la que tiene el ratón encima.
pub fn elegir(ui: &mut Ui, v: &mut Vista, reja: Reja, marcar: bool) -> Option<Figura> {
    let e = Estilo::de(ui.ctx());
    let todas = Figura::TODAS;
    let ids = todas.map(|f| Id::unique(("figura", f.nombre())));
    let con_foco = ui.memory(|m| m.focused());
    let con_foco = ids.iter().position(|id| Some(*id) == con_foco);
    let mia = todas
        .iter()
        .position(|f| marcar && v.e.yo.foto == Foto::Figura(*f));
    // Un solo alto en el recorrido del tabulador; entre ellas se va con las flechas.
    let parada = con_foco.or(mia).unwrap_or(0);
    let en_un_renglon = reja.columnas >= todas.len();
    let salto = if en_un_renglon { 1 } else { reja.columnas };
    let (mut encima, mut pasa) = (None, None);
    for (i, (f, id)) in todas.into_iter().zip(ids).enumerate() {
        let (centro, lado) = (reja.centro(i), reja.lado);
        let elegida = mia == Some(i);
        // Las zonas se tocan: de una a la otra el ratón no pasa por ningún hueco.
        let zona = Rect::from_center_size(centro, vec2(reja.paso.x, lado));
        let sentido = if i == parada {
            Sense::click()
        } else {
            Sense::CLICK
        };
        let t = Toque::con_sentido(ui, zona, id, true, sentido, || {
            WidgetInfo::selected(Role::RadioButton, true, elegida, nombre(f, v.t.lengua))
        });
        if t.r.clicked() {
            v.mandar(Orden::PonerFigura(f));
        }
        if con_foco == Some(i) {
            let va = con_flechas(ui, id, i, todas.len(), salto);
            if va != i {
                v.mandar(Orden::PonerFigura(todas[va]));
                pasa = Some(ids[va]);
            }
        }
        if t.r.hovered() {
            encima = Some(f);
        }
        let crece = resorte(
            ui.ctx(),
            id.with("crece"),
            if elegida { 1. } else { 0.4 * t.encima },
            Resorte::DESLIZA,
        );
        let suyo = lado * (0.92 + 0.10 * crece - 0.05 * t.presion);
        let retrato = v.cara(&Foto::Figura(f));
        cara(ui.painter(), centro, suyo, retrato);
        if elegida {
            let aro = Rect::from_center_size(centro, Vec2::splat(suyo));
            Vidrio::anillo(suyo / 2., 0., ARO, e.c.agua).pintar(ui.painter(), &e.vidriera, aro);
        }
        // El del foco va 4 puntos por fuera del de la elegida: juntos se verían como uno solo, más gordo.
        let fuera = suyo / 2. + ARO + 4. - medida::FOCO;
        let caja = Rect::from_center_size(centro, Vec2::splat(2. * fuera));
        t.anillo(ui.painter(), &e, caja, fuera);
    }
    // Hasta aquí: a una que no es parada, egui le quita el foco al registrarla.
    if let Some(id) = pasa {
        ui.memory_mut(|m| m.request_focus(id));
    }
    encima
}

pub fn usar_foto<'a>(v: &Vista) -> Blanco<'a> {
    Blanco::nuevo(v.t.nacer_foto).icono(Icono::Camara)
}

/// «Usar una foto» como una burbuja más. Lo que dice se lee al pasar encima.
pub fn camara(ui: &mut Ui, v: &mut Vista, centro: Pos2, lado: f32) {
    let dice = v.t.nacer_foto;
    let id = Id::unique("nacer-foto");
    let gema = Gema::nueva(dice, Adorno::Icono(Icono::Camara))
        .lado(lado)
        .id(id);
    let r = ui.place(Rect::from_center_size(centro, Vec2::splat(lado)), gema);
    if r.clicked() {
        elegir_foto(v);
    }
    let se_lee = fundido(
        ui.ctx(),
        id.with("se-lee"),
        r.hovered() || r.has_focus(),
        0.16,
    );
    if se_lee > 0. {
        let e = Estilo::de(ui.ctx());
        let mut p = ui.painter().clone();
        p.multiply_opacity(se_lee);
        let g = renglon_de(&p, dice, Peso::Media, letra::DETALLE, e.c.rotulo, 200.);
        let donde = centro - vec2(0., lado / 2. + 18.);
        let nucleo = Rect::from_center_size(donde, vec2(g.size().x * 0.8, 4.));
        Vidrio::bruma(2., 26., e.c.niebla).pintar(&p, &e.vidriera, nucleo);
        let medio = Align2::CENTER_CENTER;
        poner(&p, donde, medio, g, letra::DETALLE, e.c.rotulo);
    }
}

pub fn elegir_foto(v: &mut Vista) {
    v.pedir(Pedido::Elegir(ParaQue::MiFoto));
}
