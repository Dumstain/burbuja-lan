//! Gemas: círculos de vidrio con un icono o una cara, solas o con su palabra al lado.
use super::{Cara, Toque, boton::bruma, poner, renglon_de};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::Peso,
    resorte::fundido,
    tema::{Estilo, con, letra, medida, mezclar},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, Id, Painter, Pos2, Rect, Response, Role, Sense, Ui, Vec2, Widget, pos2, vec2,
};

const AZUL_ICONO: Color32 = Color32::from_rgb(0x0f, 0x5f, 0x88);

/// Lo que lleva una gema por dentro.
#[derive(Clone, Copy)]
pub enum Adorno {
    Icono(Icono),
    Cara(Cara),
}

/// El vidrio de una gema de `lado` puntos, normal y con el ratón encima.
fn vidrios(lado: f32) -> [Vidrio; 2] {
    let (k, blanco) = (lado / medida::GEMA, Color32::WHITE);
    let linea = Color32::from_rgb(0x1e, 0x6e, 0x96);
    let normal = Vidrio {
        paradas: [
            (0., blanco),
            (0.55, Color32::from_rgb(0xd9, 0xef, 0xf8)),
            (0.8, Color32::from_rgb(0xc7, 0xe8, 0xf5)),
            (1., Color32::from_rgb(0xb9, 0xe2, 0xf2)),
        ],
        filo: (1.5, blanco),
        linea: (0., 1., con(linea, 0.28)),
        sombras: [
            Sombra::nueva(
                con(Color32::from_rgb(0x0f, 0x5a, 0x82), 0.22),
                4. * k,
                10. * k,
            ),
            Sombra::NO,
            Sombra::NO,
        ],
        luz: Color32::from_rgb(0xc9, 0xf6, 0xff),
        reflejo: 1.,
        ..Vidrio::liso(lado / 2., blanco)
    };
    let encima = Vidrio {
        linea: (0., 1., con(linea, 0.35)),
        sombras: [
            normal.sombras[0],
            Sombra::nueva(con(Color32::from_rgb(0x46, 0xc8, 0xfa), 0.8), 0., 20. * k),
            Sombra::NO,
        ],
        claridad: 1.02,
        ..normal
    };
    [normal, encima]
}

/// Solo el dibujo. `encima` de 0 a 1.
pub(super) fn pintar_gema(
    p: &Painter,
    e: &Estilo,
    centro: Pos2,
    lado: f32,
    adorno: Adorno,
    punto: bool,
    encima: f32,
) {
    let caja = Rect::from_center_size(centro, Vec2::splat(lado));
    let [normal, sobre] = vidrios(lado);
    normal.hacia(&sobre, encima).pintar(p, &e.vidriera, caja);
    match adorno {
        Adorno::Icono(i) => iconos::pintar(p, i, centro, lado * 29. / 56., TRAZO, AZUL_ICONO),
        Adorno::Cara(c) => c.imagen(p, caja.shrink(lado * 3. / 56.)),
    }
    if punto {
        let k = lado / 56.;
        let c = caja.right_top() + vec2(-10. * k, 10. * k);
        let v = Vidrio {
            linea: (0., 2., Color32::WHITE),
            ..Vidrio::liso(7. * k, Color32::from_rgb(0x17, 0x84, 0xb4))
        };
        v.pintar(
            p,
            &e.vidriera,
            Rect::from_center_size(c, Vec2::splat(14. * k)),
        );
    }
}

/// Una gema sola.
pub struct Gema<'a> {
    nombre: &'a str,
    adorno: Adorno,
    lado: f32,
    punto: bool,
    id: Option<Id>,
}
impl<'a> Gema<'a> {
    pub fn nueva(nombre: &'a str, adorno: Adorno) -> Self {
        Gema {
            nombre,
            adorno,
            lado: medida::GEMA,
            punto: false,
            id: None,
        }
    }
    pub fn lado(self, lado: f32) -> Self {
        Gema { lado, ..self }
    }
    /// El punto encendido: algo está funcionando.
    pub fn punto(self, punto: bool) -> Self {
        Gema { punto, ..self }
    }
    pub fn id(self, id: Id) -> Self {
        Gema {
            id: Some(id),
            ..self
        }
    }
}
impl Widget for Gema<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (caja, base) = ui.allocate_exact_size(Vec2::splat(self.lado), Sense::hover());
        let t = Toque::nuevo(
            ui,
            caja,
            self.id.unwrap_or(base.id.with("gema")),
            true,
            self.nombre,
            Role::Button,
        );
        let e = Estilo::de(ui.ctx());
        let lado = t.encogida(caja, 0.95).width();
        pintar_gema(
            ui.painter(),
            &e,
            caja.center(),
            lado,
            self.adorno,
            self.punto,
            t.encima,
        );
        t.anillo(ui.painter(), &e, caja, self.lado / 2.);
        t.r
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lado {
    Izquierda,
    Derecha,
}

/// Una gema con su palabra: los botones de los extremos de la orilla.
pub struct Lateral<'a> {
    texto: &'a str,
    adorno: Adorno,
    punto: bool,
    id: Option<Id>,
}
impl<'a> Lateral<'a> {
    pub const ALTO: f32 = 62.;

    pub fn nuevo(texto: &'a str, adorno: Adorno) -> Self {
        Lateral {
            texto,
            adorno,
            punto: false,
            id: None,
        }
    }
    pub fn punto(self, punto: bool) -> Self {
        Lateral { punto, ..self }
    }
    pub fn id(self, id: Id) -> Self {
        Lateral {
            id: Some(id),
            ..self
        }
    }

    /// Lo pone con la gema pegada a `extremo` (el centro del borde de la ventana que le toca) y la palabra hacia adentro.
    pub fn en(self, ui: &mut Ui, extremo: Pos2, lado: Lado, ancho_max: f32) -> Response {
        let e = Estilo::de(ui.ctx());
        let (margen, aire, cola) = (3., 12., 20.);
        let sitio_texto = ancho_max - margen - medida::GEMA - aire - cola;
        // Sin lugar para la palabra queda la gema sola; el nombre accesible no cambia.
        let g = (sitio_texto > 40.).then(|| {
            renglon_de(
                ui.painter(),
                self.texto,
                Peso::Normal,
                letra::NOMBRE,
                e.c.tinta,
                sitio_texto,
            )
        });
        let ancho = 2. * margen
            + medida::GEMA
            + g.as_ref().map_or(0., |g| aire + g.size().x + cola - margen);
        let signo = if lado == Lado::Izquierda { 1. } else { -1. };
        let caja = Rect::from_center_size(
            pos2(extremo.x + signo * ancho / 2., extremo.y),
            vec2(ancho, Self::ALTO),
        );
        let t = Toque::nuevo(
            ui,
            caja,
            self.id.unwrap_or(ui.scope_id().with(self.texto)),
            true,
            self.texto,
            Role::Button,
        );
        let centro = pos2(extremo.x + signo * (margen + medida::GEMA / 2.), extremo.y);
        let gema = Rect::from_center_size(centro, Vec2::splat(medida::GEMA));
        pintar_gema(
            ui.painter(),
            &e,
            centro,
            t.encogida(gema, 0.95).width(),
            self.adorno,
            self.punto,
            t.encima,
        );
        if let Some(g) = g {
            let punto = pos2(centro.x + signo * (medida::GEMA / 2. + aire), extremo.y);
            let ancla = if signo > 0. {
                Align2::LEFT_CENTER
            } else {
                Align2::RIGHT_CENTER
            };
            poner(ui.painter(), punto, ancla, g, letra::NOMBRE, e.c.tinta);
        }
        t.anillo(ui.painter(), &e, caja, Self::ALTO / 2.);
        t.r
    }
}

/// Un botón redondo de bruma con un icono: cerrar, copiar, quitar.
pub struct Redondo<'a> {
    nombre: &'a str,
    icono: Icono,
    lado: f32,
    peligro: bool,
    id: Option<Id>,
}
impl<'a> Redondo<'a> {
    pub fn nuevo(nombre: &'a str, icono: Icono) -> Self {
        Redondo {
            nombre,
            icono,
            lado: 44.,
            peligro: false,
            id: None,
        }
    }
    pub fn peligro(self) -> Self {
        Redondo {
            peligro: true,
            ..self
        }
    }
    pub fn id(self, id: Id) -> Self {
        Redondo {
            id: Some(id),
            ..self
        }
    }
}
impl Widget for Redondo<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (caja, base) = ui.allocate_exact_size(Vec2::splat(self.lado), Sense::hover());
        let t = Toque::nuevo(
            ui,
            caja,
            self.id.unwrap_or(base.id.with("redondo")),
            true,
            self.nombre,
            Role::Button,
        );
        let e = Estilo::de(ui.ctx());
        let vivo = if self.peligro { e.c.mal } else { e.c.tinta };
        let prende = fundido(ui.ctx(), t.r.id.with("vivo"), t.activo, 0.18);
        let color = mezclar(e.c.suave, vivo, prende);
        let vidrio = bruma(&e.c, self.lado / 2., t.encima);
        vidrio.pintar(ui.painter(), &e.vidriera, t.encogida(caja, 0.94));
        iconos::pintar(
            ui.painter(),
            self.icono,
            caja.center(),
            self.lado / 2.,
            TRAZO,
            color,
        );
        t.anillo(ui.painter(), &e, caja, self.lado / 2.);
        t.r
    }
}
