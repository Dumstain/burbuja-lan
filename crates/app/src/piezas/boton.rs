//! Botones de texto: el gel (la acción principal), el blanco (las secundarias) y el suelto (lo que casi nunca hace falta).
use super::{
    Toque, poner, renglon_de,
    respiro::{recien_cambio, sin_contestar},
};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::Peso,
    resorte::fundido,
    tema::{Colores, Estilo, con, letra, mezclar, otro_cuadro},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, Galley, Id, Rect, Response, Role, Sense, Ui, Widget, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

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
    pub(super) texto: &'a str,
    corto: Option<&'a str>,
    chico: bool,
    activo: bool,
    late: bool,
    alto: f32,
    ancho: (f32, f32),
    relleno: f32,
    icono: Option<Icono>,
    id: Option<Id>,
    lugar: Option<Id>,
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
            lugar: None,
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
    /// Cambia de oficio sin moverse de ese `lugar`: al cambiar de texto no contesta por un respiro, porque quien ya iba a tocarlo
    /// quería lo de antes.
    pub fn cambiante(self, lugar: Id) -> Self {
        Gel {
            lugar: Some(lugar),
            ..self
        }
    }

    fn tallas(&self) -> &'static [f32] {
        if self.chico {
            &[letra::NOMBRE]
        } else {
            &[letra::TITULO, letra::NOMBRE]
        }
    }
    fn extra(&self) -> f32 {
        self.icono.map_or(0., |_| ICONO_GEL)
    }

    /// El texto entero, en la letra más grande con que cabe en ese ancho. Nada si no cabe en ninguna.
    pub(super) fn entero(&self, ui: &Ui, ancho: f32) -> Option<(Arc<Galley>, f32)> {
        let sitio = ancho - 2. * self.relleno - self.extra();
        let mut armados = (self.tallas().iter()).map(|&n| (renglon(ui, self.texto, n, sitio), n));
        armados.find(|(g, _)| !g.elided)
    }
}

fn renglon(ui: &Ui, texto: &str, talla: f32, ancho: f32) -> Arc<Galley> {
    let tinta = Color32::PLACEHOLDER;
    renglon_de(ui.painter(), texto, Peso::Normal, talla, tinta, ancho)
}

impl Widget for Gel<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (relleno, extra) = (self.relleno, self.extra());
        let tope = self.ancho.1.min(ui.available_width()).max(self.alto);
        let (g, talla) = self.entero(ui, tope).unwrap_or_else(|| {
            let (texto, talla) = (self.corto.unwrap_or(self.texto), self.tallas()[0]);
            (
                renglon(ui, texto, talla, tope - 2. * relleno - extra),
                talla,
            )
        });
        let ancho = (g.size().x + 2. * relleno + extra).max(self.ancho.0.min(tope));
        let (caja, base) = ui.allocate_exact_size(vec2(ancho.round(), self.alto), Sense::hover());
        let id = self.id.unwrap_or(base.id.with("gel"));
        let cambio = (self.lugar).is_some_and(|l| recien_cambio(ui.ctx(), l, self.texto));
        let t = sin_contestar(ui.ctx(), cambio, || {
            Toque::nuevo(ui, caja, id, self.activo, self.texto, Role::Button)
        });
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

/// Un botón en su caja. `zona`: cuánto se pasa de ella lo que se toca, por arriba y por abajo, si tiene otro pegado.
fn toque(ui: &Ui, caja: Rect, zona: Option<(f32, f32)>, id: Id, activo: bool, dice: &str) -> Toque {
    let Some((arriba, abajo)) = zona else {
        return Toque::nuevo(ui, caja, id, activo, dice, Role::Button);
    };
    let zona = Rect::from_min_max(caja.min - vec2(0., arriba), caja.max + vec2(0., abajo));
    Toque::en_zona(ui, zona, id, activo, Sense::click(), || {
        WidgetInfo::labeled(Role::Button, activo && ui.is_enabled(), dice)
    })
}

/// El botón secundario: bruma, 48 de alto.
pub struct Blanco<'a> {
    texto: &'a str,
    dice: &'a str,
    chico: bool,
    activo: bool,
    peligro: bool,
    flota: bool,
    icono: Option<Icono>,
    id: Option<Id>,
    zona: Option<(f32, f32)>,
}

impl<'a> Blanco<'a> {
    pub fn nuevo(texto: &'a str) -> Self {
        Blanco {
            texto,
            dice: texto,
            chico: false,
            activo: true,
            peligro: false,
            flota: false,
            icono: None,
            id: None,
            zona: None,
        }
    }
    /// El de 28 de alto, para ir en el mismo renglón que una nota.
    pub fn chico(texto: &'a str) -> Self {
        Blanco {
            chico: true,
            ..Self::nuevo(texto)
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
    /// Va encima de lo que se desplaza: lleva sombra.
    pub(super) fn flota(self) -> Self {
        Blanco {
            flota: true,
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
    /// Su nombre completo, para quien no ve lo que tiene alrededor: «Instalar una cápsula» donde se lee «Instalar».
    pub fn dice(self, dice: &'a str) -> Self {
        Blanco { dice, ..self }
    }
    /// Cuánto se pasa de su caja lo que se toca, por arriba y por abajo. Con otro botón pegado, va hasta la mitad del hueco que los
    /// separa, y lo que pierde de ese lado lo toma del otro para seguir midiendo 44.
    pub fn zona(self, arriba: f32, abajo: f32) -> Self {
        Blanco {
            zona: Some((arriba, abajo)),
            ..self
        }
    }

    pub(super) fn alto(&self) -> f32 {
        if self.chico { 28. } else { 48. }
    }
    fn talla(&self) -> f32 {
        if self.chico {
            letra::DETALLE
        } else {
            letra::TEXTO
        }
    }
    /// El aire de cada lado, y lo que mide el icono.
    fn aire(&self) -> f32 {
        if self.chico { 14. } else { 22. }
    }
    fn lado(&self) -> f32 {
        if self.chico { 18. } else { 22. }
    }
    fn extra(&self) -> f32 {
        self.icono.map_or(0., |_| self.lado() + 8.)
    }
    /// Lo que va a medir a lo ancho si cabe entero.
    pub fn ancho(&self, ui: &Ui) -> f32 {
        let fuente = Peso::Media.id(self.talla());
        let g = ui
            .painter()
            .layout_no_wrap(self.texto.into(), fuente, Color32::PLACEHOLDER);
        (g.size().x + 2. * self.aire() + self.extra()).round()
    }
}

/// Bruma con su línea; con el ratón encima, agua clara. Se usa en blancos, campos y opciones.
pub(crate) fn bruma(c: &Colores, radio: f32, encima: f32) -> Vidrio {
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
        let (alto, talla, aire, extra) = (self.alto(), self.talla(), self.aire(), self.extra());
        let tope = ui.available_width().max(alto);
        let g = renglon_de(
            ui.painter(),
            self.texto,
            Peso::Media,
            talla,
            Color32::PLACEHOLDER,
            tope - 2. * aire - extra,
        );
        let (caja, base) = ui.allocate_exact_size(
            vec2((g.size().x + 2. * aire + extra).round(), alto),
            Sense::hover(),
        );
        let id = self.id.unwrap_or(base.id.with("blanco"));
        let t = toque(ui, caja, self.zona, id, self.activo, self.dice);
        let e = Estilo::de(ui.ctx());
        let radio = alto / 2.;
        let mut v = if t.activo {
            bruma(&e.c, radio, t.encima)
        } else {
            Vidrio {
                filo: (1., con(e.c.linea, 0.7)),
                ..Vidrio::liso(radio, Color32::TRANSPARENT)
            }
        };
        if self.flota {
            v.sombras[0] = Sombra::nueva(e.c.sombra.gamma_multiply(0.5), 3., 10.);
        }
        let color = match (t.activo, self.peligro) {
            (false, _) => e.c.suave,
            (_, true) => e.c.mal,
            _ => e.c.honda,
        };
        let p = ui.painter();
        v.pintar(p, &e.vidriera, t.encogida(caja, 0.97));
        let mut x = caja.left() + aire;
        if let Some(i) = self.icono {
            // El icono tiene aire propio en su cuadro: se corre un poco para que el borde se vea parejo.
            let centro = pos2(x - 2. + self.lado() / 2., caja.center().y);
            iconos::pintar(p, i, centro, self.lado(), TRAZO, color);
            x += extra - 2.;
        }
        let sitio = pos2(x, caja.center().y);
        poner(p, sitio, Align2::LEFT_CENTER, g, talla, color);
        t.anillo(ui.painter(), &e, caja, radio);
        t.r
    }
}

/// Un botón sin fondo, de 28 de alto: para lo que casi nunca hace falta y no tiene por qué llamar.
pub struct Suelto<'a> {
    texto: &'a str,
    icono: Icono,
    id: Option<Id>,
    zona: Option<(f32, f32)>,
}

impl<'a> Suelto<'a> {
    pub fn nuevo(texto: &'a str, icono: Icono) -> Self {
        Suelto {
            texto,
            icono,
            id: None,
            zona: None,
        }
    }
    pub fn id(self, id: Id) -> Self {
        Suelto {
            id: Some(id),
            ..self
        }
    }
    /// Como la de [`Blanco::zona`].
    pub fn zona(self, arriba: f32, abajo: f32) -> Self {
        Suelto {
            zona: Some((arriba, abajo)),
            ..self
        }
    }
}

impl Widget for Suelto<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const ALTO: f32 = 28.;
        const AIRE: f32 = 10.;
        const LADO: f32 = 17.;
        let antes = AIRE + LADO + 6.;
        let g = renglon_de(
            ui.painter(),
            self.texto,
            Peso::Normal,
            letra::DETALLE,
            Color32::PLACEHOLDER,
            ui.available_width() - antes - AIRE,
        );
        let medida = vec2((antes + g.size().x + AIRE).round(), ALTO);
        let (caja, base) = ui.allocate_exact_size(medida, Sense::hover());
        let id = self.id.unwrap_or(base.id.with("suelto"));
        let t = toque(ui, caja, self.zona, id, true, self.texto);
        let e = Estilo::de(ui.ctx());
        let p = ui.painter();
        Vidrio::liso(ALTO / 2., e.c.bruma.gamma_multiply(t.encima)).pintar(
            p,
            &e.vidriera,
            t.encogida(caja, 0.97),
        );
        let color = mezclar(e.c.suave, e.c.tinta, t.encima);
        let y = caja.center().y;
        let icono = pos2(caja.left() + AIRE + LADO / 2., y);
        iconos::pintar(p, self.icono, icono, LADO, TRAZO, color);
        let sitio = pos2(caja.left() + antes, y);
        poner(p, sitio, Align2::LEFT_CENTER, g, letra::DETALLE, color);
        t.anillo(p, &e, caja, ALTO / 2.);
        t.r
    }
}
