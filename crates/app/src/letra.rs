//! Commissioner, la letra de Burbuja, y las medidas para centrarla a ojo.
use eframe::egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Theme,
    epaint::{
        FontColorTransferFunction,
        text::{
            HintingTarget, LayoutJob, SmoothHinting, TextFormat, TextWrapping, VariationCoords,
        },
    },
};
use std::sync::Arc;

const COMMISSIONER: &[u8] = include_bytes!("../recursos/letra/Commissioner.ttf");
/// Medidas del archivo, en partes del tamaño: hasta dónde llegan las mayúsculas, y lo que sube y baja la caja.
const MAYUSCULAS: f32 = 1426. / 2000.;
const SUBE: f32 = 2034. / 2000.;
const BAJA: f32 = 412. / 2000.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Peso {
    /// Las cifras del número, a 40.
    Fina,
    Normal,
    Media,
    Fuerte,
}
impl Peso {
    const TODOS: [(Peso, &str, f32); 4] = [
        (Peso::Fina, "fina", 300.),
        (Peso::Normal, "normal", 400.),
        (Peso::Media, "media", 560.),
        (Peso::Fuerte, "fuerte", 680.),
    ];

    pub fn id(self, talla: f32) -> FontId {
        let (_, nombre, _) = Self::TODOS[self as usize];
        match self {
            Peso::Normal => FontId::proportional(talla),
            _ => FontId::new(talla, FontFamily::Name(nombre.into())),
        }
    }
}

pub fn instalar(ctx: &Context) {
    let mut f = FontDefinitions::empty();
    for (peso, nombre, valor) in Peso::TODOS {
        let ajuste = FontTweak {
            coords: VariationCoords::new([(b"wght", valor), (b"FLAR", 100.), (b"VOLM", 0.)]),
            // El archivo no trae instrucciones: el ajuste automático solo a lo alto endereza la línea base y la altura de
            // las minúsculas sin deformar el ancho de las letras. Se comparó con fotos a densidad 1 contra sin ajuste (la
            // base sale borrosa), ajuste completo (igual, trazos más duros) y sin posición fina (letras mal espaciadas).
            hinting: Some(true),
            hinting_target: HintingTarget::Smooth(SmoothHinting {
                light: true,
                symmetric_rendering: true,
                preserve_linear_metrics: true,
            }),
            ..Default::default()
        };
        f.font_data.insert(
            nombre.into(),
            Arc::new(FontData::from_static(COMMISSIONER).tweak(ajuste)),
        );
        let familia = if peso == Peso::Normal {
            FontFamily::Proportional
        } else {
            FontFamily::Name(nombre.into())
        };
        f.families.insert(familia, vec![nombre.into()]);
    }
    f.families
        .insert(FontFamily::Monospace, vec!["normal".into()]);
    ctx.set_fonts(f);
    crate::letras_del_sistema::instalar(ctx);
    for (tema, curva) in [
        (Theme::Light, FontColorTransferFunction::LIGHT_MODE_DEFAULT),
        (Theme::Dark, FontColorTransferFunction::DARK_MODE_DEFAULT),
    ] {
        ctx.style_mut_of(tema, |s| {
            s.visuals.text_options.font_hinting = true;
            s.visuals.text_options.subpixel_binning = true;
            s.visuals.text_options.color_transfer_function = curva;
            for id in s.text_styles.values_mut() {
                *id = Peso::Normal.id(17.);
            }
        });
    }
}

/// Cuánto hay que bajar un renglón centrado por su caja para que queden centradas las mayúsculas, que es lo que el ojo mide.
pub fn ajuste_optico(talla: f32) -> f32 {
    let centro_caja = (SUBE + BAJA) / 2.;
    let centro_letra = SUBE - MAYUSCULAS / 2.;
    (centro_caja - centro_letra) * talla
}

/// Un texto de un solo estilo. `renglones` limita cuántos se ven; lo que sobra acaba en «…».
pub fn trabajo(
    texto: impl Into<String>,
    id: FontId,
    color: Color32,
    ancho: f32,
    renglones: usize,
) -> LayoutJob {
    let formato = TextFormat {
        line_height: Some((id.size * 1.35).round()),
        font_id: id,
        color,
        ..Default::default()
    };
    let mut t = LayoutJob::single_section(texto.into(), formato);
    t.wrap = TextWrapping {
        max_width: ancho,
        max_rows: renglones,
        break_anywhere: renglones == 1,
        overflow_character: Some('…'),
    };
    t.break_on_newline = renglones > 1;
    t
}
