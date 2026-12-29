//! Lo que se lee al lado de un dibujo grande. Primero se acomoda y después se pinta: el dibujo va debajo, y necesita saber cuánto ocupa todo y
//! a qué altura quedó cada cosa.
use crate::{
    iconos::{self, Icono, TRAZO},
    tema::Estilo,
    vidrio::Vidrio,
};
use eframe::egui::{
    Color32, Galley, Painter, Pos2, Rect, Role, Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

type Pinta = Box<dyn FnOnce(&Painter, Rect)>;

/// Algo que se lee: lo que mide, lo que dice un lector de pantalla y cómo se pinta en su caja.
pub struct Pieza {
    mide: Vec2,
    dice: String,
    pinta: Pinta,
}
impl Pieza {
    pub fn nueva(
        mide: Vec2,
        dice: impl Into<String>,
        pinta: impl FnOnce(&Painter, Rect) + 'static,
    ) -> Pieza {
        Pieza {
            mide,
            dice: dice.into(),
            pinta: Box::new(pinta),
        }
    }

    pub fn parrafo(g: Arc<Galley>) -> Pieza {
        Pieza::nueva(g.size(), leido(&g), |p, caja| letras(p, caja.min, g))
    }

    /// Un párrafo con su icono a la izquierda, a la altura del primer renglón. `lado` mide el icono, y a `aire` de él va el párrafo.
    pub fn con_icono(
        icono: Icono,
        [lado, aire]: [f32; 2],
        color: Color32,
        g: Arc<Galley>,
    ) -> Pieza {
        let renglon = g.rows.first().map_or(0., |r| r.size.y);
        let mide = vec2(lado + aire + g.size().x, g.size().y.max(lado));
        Pieza::nueva(mide, leido(&g), move |p, caja| {
            let centro = caja.min + vec2(lado, renglon) / 2.;
            iconos::pintar(p, icono, centro, lado, TRAZO, color);
            letras(p, caja.min + vec2(lado + aire, 0.), g);
        })
    }

    /// Lo que hay que leer letra por letra, en un recuadro de ese ancho. `aire`: a los lados, arriba y abajo.
    pub fn recuadro(ancho: f32, [x, arriba, abajo]: [f32; 3], g: Arc<Galley>) -> Pieza {
        let mide = vec2(ancho, arriba + g.size().y + abajo);
        Pieza::nueva(mide, leido(&g), move |p, caja| {
            let e = Estilo::de(p.ctx());
            Vidrio {
                filo: (1., e.c.linea),
                ..Vidrio::liso(18., e.c.bruma)
            }
            .pintar(p, &e.vidriera, caja);
            letras(p, caja.min + vec2(x, arriba), g);
        })
    }

    /// Lo mismo a la vista, con otras palabras para un lector de pantalla.
    pub fn que_dice(self, dice: impl Into<String>) -> Pieza {
        let dice = dice.into();
        Pieza { dice, ..self }
    }
}

/// Lo que dice un párrafo. Los espacios que no dejan partir un renglón son cosa del acomodo.
pub fn leido(g: &Galley) -> String {
    g.text().replace('\u{a0}', " ")
}
/// Un párrafo ya acomodado, con sus colores.
pub fn letras(p: &Painter, en: Pos2, g: Arc<Galley>) {
    super::tinta(p, en, g, Estilo::de(p.ctx()).c.tinta);
}

/// Varias, una debajo de otra, contadas desde la esquina de arriba.
pub struct Columna {
    pub ancho: f32,
    alto: f32,
    piezas: Vec<(Rect, Pieza)>,
}
impl Columna {
    pub fn nueva(ancho: f32) -> Columna {
        Columna {
            ancho,
            alto: 0.,
            piezas: vec![],
        }
    }
    pub fn alto(&self) -> f32 {
        self.alto
    }

    /// La pone a `aire` de lo último, y dice dónde quedó.
    pub fn pon(&mut self, aire: f32, pieza: Pieza) -> Rect {
        self.en(pos2(0., self.alto + aire), pieza)
    }

    /// Una tras otra en el mismo renglón mientras quepan, a `junto` una de otra y centradas a lo alto. La que no cabe empieza otro.
    pub fn en_fila(&mut self, aire: f32, junto: f32, piezas: Vec<Pieza>) {
        let mut arriba = self.alto + aire;
        let mut faltan = piezas.into_iter().peekable();
        while faltan.peek().is_some() {
            let (mut fila, mut x) = (vec![], 0.);
            while let Some(p) = faltan.next_if(|p| x == 0. || x + p.mide.x <= self.ancho) {
                let lugar = x;
                x += p.mide.x + junto;
                fila.push((lugar, p));
            }
            let alto = fila.iter().map(|(_, p)| p.mide.y).fold(0., f32::max);
            for (x, p) in fila {
                self.en(pos2(x, arriba + ((alto - p.mide.y) / 2.).floor()), p);
            }
            arriba += alto + 6.;
        }
    }

    fn en(&mut self, esquina: Pos2, pieza: Pieza) -> Rect {
        let caja = Rect::from_min_size(esquina, pieza.mide);
        self.alto = self.alto.max(caja.bottom());
        self.piezas.push((caja, pieza));
        caja
    }

    /// No aparta su lugar: eso le toca a quien la pinta, que ya sabe cuánto mide.
    pub fn pintar(self, ui: &mut Ui, en: Pos2) {
        let mut ui = ui.new_child(UiBuilder::new());
        for (caja, Pieza { dice, pinta, .. }) in self.piezas {
            let caja = caja.translate(en.to_vec2());
            let r = ui.allocate_rect(caja, Sense::hover());
            r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &dice));
            pinta(ui.painter(), caja);
        }
    }
}
