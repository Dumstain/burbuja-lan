//! Botones de texto: el gel (la acción principal) y el blanco (las secundarias).
use super::{Toque, poner, renglon_de};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::Peso,
    resorte::fundido,
    tema::{Colores, Estilo, con, letra, mezclar, otro_cuadro},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{Align2, Color32, Id, Response, Role, Sense, Ui, Widget, pos2, vec2};

const fn azul(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
const TINTA_GEL: Color32 = azul(0x06, 0x2f, 0x45);
const TINTA_APAGADA: [Color32; 2] = [azul(0x4f, 0x6b, 0x79), azul(0x8f, 0xb4, 0xc6)];

/// Los tres vidrios del gel: normal, con el ratón encima y apagado.
fn vidrios(radio: f32, alto: f32, c: &Colores) -> [Vidrio; 3] {
    let blanco = Color32::WHITE;
    // La luz de abajo se midió para 66 de alto; en el chico se achica con él.
    let k = alto / 66.;
    let normal = Vidrio {
        paradas: [
            (0., azul(0xf0, 0xfc, 0xff)),
            (0.47, azul(0xbd, 0xec, 0xfd)),
            (0.51, azul(0x79, 0xd3, 0xf6)),
            (1., azul(0xa9, 0xeb, 0xfd)),
        ],
        filo: (1.5, con(blanco, 0.95)),
        brillo: (10. * k, 20. * k, con(blanco, 0.55)),
        linea: (0., 1., con(azul(0x14, 0x78, 0xaa), 0.32)),
        sombras: [
            Sombra::nueva(con(azul(0x0f, 0x64, 0x96), 0.30), 8. * k, 20. * k),
            Sombra::NO,
            Sombra::NO,
        ],
        ..Vidrio::liso(radio, blanco)
    };
    let encima = Vidrio {
        filo: (1.5, blanco),
        brillo: (10. * k, 22. * k, con(blanco, 0.75)),
        linea: (0., 1., con(azul(0x14, 0x78, 0xaa), 0.40)),
        sombras: [
            normal.sombras[0],
            Sombra::nueva(con(azul(0x46, 0xc8, 0xfa), 0.75), 0., 26. * k),
            Sombra::NO,
        ],
        claridad: 1.05,
        ..normal
    };
    // De noche el apagado también es oscuro: claro, llamaría más la atención que el encendido.
    let a = mezclar(azul(0xf4, 0xf9, 0xfb), azul(0x12, 0x38, 0x4f), c.noche);
    let b = mezclar(azul(0xdd, 0xe9, 0xee), azul(0x0e, 0x2c, 0x40), c.noche);
    let medio = |t| mezclar(a, b, t);
    let apagado = Vidrio {
        paradas: [(0., a), (0.47, medio(0.47)), (0.51, medio(0.51)), (1., b)],
        filo: (1.5, mezclar(blanco, azul(0x28, 0x50, 0x69), c.noche)),
        brillo: (0., 0., Color32::TRANSPARENT),
        linea: (0., 1., con(azul(0x3c, 0x64, 0x78), 0.22 * (1. - c.noche))),
        sombras: [
            Sombra::nueva(Color32::TRANSPARENT, 8. * k, 20. * k),
            Sombra::NO,
            Sombra::NO,
        ],
        ..normal
    };
    [normal, encima, apagado]
}

/// La acción principal. Una por pantalla.
pub struct Gel<'a> {
    texto: &'a str,
    corto: Option<&'a str>,
    chico: bool,
    activo: bool,
    late: bool,
    alto: f32,
    ancho: (f32, f32),
    relleno: f32,
    icono: Option<Icono>,
    id: Option<Id>,
}
/// Lo que ocupa el icono de un gel con su aire.
const ICONO_GEL: f32 = 36.;

impl<'a> Gel<'a> {
    pub fn nuevo(texto: &'a str) -> Self {
        Gel {
            texto,
            corto: None,
            chico: false,
            activo: true,
            late: false,
            alto: 66.,
            ancho: (312., 520.),
            relleno: 38.,
            icono: None,
            id: None,
        }
    }
    /// La versión de 50 de alto para tarjetas y hojas.
    pub fn chico(texto: &'a str) -> Self {
        Gel {
            chico: true,
            alto: 50.,
            ancho: (0., 400.),
            relleno: 26.,
            ..Self::nuevo(texto)
        }
    }
    /// Lo que se lee si el texto entero no cabe. El lector de pantalla siempre dice el entero.
    pub fn corto(self, corto: Option<&'a str>) -> Self {
        Gel { corto, ..self }
    }
    pub fn activo(self, activo: bool) -> Self {
        Gel { activo, ..self }
    }
    /// Respira despacio para llamar la atención sin gritar.
    pub fn late(self, late: bool) -> Self {
        Gel { late, ..self }
    }
    /// Para igualar el alto de lo que tenga al lado, como un campo.
    pub fn alto(self, alto: f32) -> Self {
        Gel { alto, ..self }
    }
    pub fn ancho(self, minimo: f32, maximo: f32) -> Self {
        Gel {
            ancho: (minimo, maximo),
            ..self
        }
    }
    pub fn icono(self, icono: Option<Icono>) -> Self {
        Gel { icono, ..self }
    }
    /// Aire a cada lado del texto.
    pub fn relleno(self, relleno: f32) -> Self {
        Gel { relleno, ..self }
    }
    pub fn id(self, id: Id) -> Self {
        Gel {
            id: Some(id),
            ..self
        }
    }

    fn talla(&self) -> f32 {
        if self.chico {
            letra::NOMBRE
        } else {
            letra::TITULO
        }
    }
}

impl Widget for Gel<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (talla, relleno) = (self.talla(), self.relleno);
        let extra = self.icono.map_or(0., |_| ICONO_GEL);
        let tope = self.ancho.1.min(ui.available_width()).max(self.alto);
        let armar = |texto| {
            let sitio = tope - 2. * relleno - extra;
            let tinta = Color32::PLACEHOLDER;
            renglon_de(ui.painter(), texto, Peso::Normal, talla, tinta, sitio)
        };
        let g = armar(self.texto);
        let g = match self.corto {
            Some(corto) if g.elided => armar(corto),
            _ => g,
        };
        let ancho = (g.size().x + 2. * relleno + extra).max(self.ancho.0.min(tope));
        let (caja, base) = ui.allocate_exact_size(vec2(ancho.round(), self.alto), Sense::hover());
        let id = self.id.unwrap_or(base.id.with("gel"));
        let t = Toque::nuevo(ui, caja, id, self.activo, self.texto, Role::Button);
        let e = Estilo::de(ui.ctx());
        let radio = self.alto / 2.;
        let [normal, encima, apagado] = vidrios(radio, self.alto, &e.c);
        let latido = if self.late && t.activo && !e.quieto {
            otro_cuadro(ui.ctx());
            0.5 - 0.5 * (ui.input(|i| i.time) * std::f64::consts::TAU / 2.6).cos() as f32
        } else {
            0.
        };
        let vivo = fundido(ui.ctx(), id.with("vivo"), t.activo, 0.18);
        let mut v = apagado.hacia(&normal.hacia(&encima, t.encima.max(latido * 0.8)), vivo);
        v.claridad *= 1. - 0.05 * t.presion;
        let tinta = mezclar(
            mezclar(TINTA_APAGADA[0], TINTA_APAGADA[1], e.c.noche),
            TINTA_GEL,
            vivo,
        );
        v.pintar(ui.painter(), &e.vidriera, t.encogida(caja, 0.975));
        let mut centro = caja.center();
        if let Some(i) = self.icono {
            let x = centro.x - (g.size().x + ICONO_GEL) / 2. + ICONO_GEL / 2. - 5.;
            iconos::pintar(ui.painter(), i, pos2(x, centro.y), 28., TRAZO, tinta);
            centro.x += ICONO_GEL / 2.;
        }
        poner(ui.painter(), centro, Align2::CENTER_CENTER, g, talla, tinta);
        t.anillo(ui.painter(), &e, caja, radio);
        t.r
    }
}

/// El botón secundario: bruma, 48 de alto.
pub struct Blanco<'a> {
    texto: &'a str,
    activo: bool,
    peligro: bool,
    icono: Option<Icono>,
    id: Option<Id>,
}

impl<'a> Blanco<'a> {
    pub fn nuevo(texto: &'a str) -> Self {
        Blanco {
            texto,
            activo: true,
            peligro: false,
            icono: None,
            id: None,
        }
    }
    pub fn activo(self, activo: bool) -> Self {
        Blanco { activo, ..self }
    }
    /// Quitar, sacar, borrar.
    pub fn peligro(self) -> Self {
        Blanco {
            peligro: true,
            ..self
        }
    }
    pub fn icono(self, icono: Icono) -> Self {
        Blanco {
            icono: Some(icono),
            ..self
        }
    }
    pub fn id(self, id: Id) -> Self {
        Blanco {
            id: Some(id),
            ..self
        }
    }

    const ICONO: f32 = 22.;
    fn extra(&self) -> f32 {
        self.icono.map_or(0., |_| Self::ICONO + 8.)
    }
    /// Lo que va a medir a lo ancho si cabe entero.
    pub fn ancho(&self, ui: &Ui) -> f32 {
        let fuente = Peso::Media.id(letra::TEXTO);
        let g = ui
            .painter()
            .layout_no_wrap(self.texto.into(), fuente, Color32::PLACEHOLDER);
        (g.size().x + 44. + self.extra()).round()
    }
}

/// Bruma con su línea; con el ratón encima, agua clara. Se usa en blancos, campos y opciones.
pub(super) fn bruma(c: &Colores, radio: f32, encima: f32) -> Vidrio {
    let normal = Vidrio {
        filo: (1., c.linea),
        ..Vidrio::liso(radio, c.bruma)
    };
    let sobre = Vidrio {
        filo: (1., mezclar(c.linea, c.agua, 0.35)),
        ..Vidrio::liso(radio, c.clara)
    };
    normal.hacia(&sobre, encima)
}

impl Widget for Blanco<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const ALTO: f32 = 48.;
        const ICONO: f32 = Blanco::ICONO;
        let extra = self.extra();
        let tope = ui.available_width().max(ALTO);
        let g = renglon_de(
            ui.painter(),
            self.texto,
            Peso::Media,
            letra::TEXTO,
            Color32::PLACEHOLDER,
            tope - 44. - extra,
        );
        let (caja, base) = ui.allocate_exact_size(
            vec2((g.size().x + 44. + extra).round(), ALTO),
            Sense::hover(),
        );
        let id = self.id.unwrap_or(base.id.with("blanco"));
        let t = Toque::nuevo(ui, caja, id, self.activo, self.texto, Role::Button);
        let e = Estilo::de(ui.ctx());
        let v = if t.activo {
            bruma(&e.c, ALTO / 2., t.encima)
        } else {
            Vidrio {
                filo: (1., con(e.c.linea, 0.7)),
                ..Vidrio::liso(ALTO / 2., Color32::TRANSPARENT)
            }
        };
        let color = match (t.activo, self.peligro) {
            (false, _) => e.c.suave,
            (_, true) => e.c.mal,
            _ => e.c.honda,
        };
        let p = ui.painter();
        v.pintar(p, &e.vidriera, t.encogida(caja, 0.97));
        let mut x = caja.left() + 22.;
        if let Some(i) = self.icono {
            // El icono tiene aire propio en su cuadro: se corre un poco para que el borde se vea parejo.
            let centro = pos2(x - 2. + ICONO / 2., caja.center().y);
            iconos::pintar(p, i, centro, ICONO, TRAZO, color);
            x += extra - 2.;
        }
        let sitio = pos2(x, caja.center().y);
        poner(p, sitio, Align2::LEFT_CENTER, g, letra::TEXTO, color);
        t.anillo(ui.painter(), &e, caja, ALTO / 2.);
        t.r
    }
}
