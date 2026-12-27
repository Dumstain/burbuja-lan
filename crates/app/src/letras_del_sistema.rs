//! Nombres en japonés, coreano, chino, árabe o con emoji: Commissioner no trae esas letras, así que se toma prestada una
//! del sistema, y solo cuando aparece la primera que hace falta.
//!
//! Se buscan en rutas conocidas en vez de recorrer todas las letras instaladas: es inmediato, no pide otra dependencia y
//! una letra rara que alguien instaló no puede estorbar.
use eframe::egui::{Context, FontData, epaint::text::FontInsert};
use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

type Escritura = fn(char) -> bool;

/// Los archivos pasan de 10 MB; más que esto no es una letra que valga la pena cargar.
const TOPE: u64 = 40 << 20;

fn kana(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{31f0}'..='\u{31ff}' | '\u{ff00}'..='\u{ffef}')
}
fn hangul(c: char) -> bool {
    matches!(c, '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' | '\u{a960}'..='\u{a97f}' | '\u{ac00}'..='\u{d7ff}')
}
fn han(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{2fdf}' | '\u{3000}'..='\u{303f}' | '\u{3100}'..='\u{312f}' | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{323af}')
}
fn arabe(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}
fn emoji(c: char) -> bool {
    matches!(c, '\u{2190}'..='\u{2bff}' | '\u{fe0f}' | '\u{1f000}'..='\u{1faff}' | '\u{e0020}'..='\u{e007f}')
}
fn india(c: char) -> bool {
    matches!(c, '\u{900}'..='\u{dff}')
}
fn sureste(c: char) -> bool {
    matches!(c, '\u{e00}'..='\u{eff}' | '\u{1780}'..='\u{17ff}')
}
/// Lo que quede: griego antiguo, armenio, georgiano, símbolos.
fn todo(_: char) -> bool {
    true
}

/// Qué archivo sirve para qué, en orden de preferencia. El número es cuál de las letras del archivo.
#[cfg(windows)]
const LETRAS: &[(&str, u32, Escritura)] = &[
    ("YuGothM.ttc", 0, kana),
    ("YuGothR.ttc", 0, kana),
    ("meiryo.ttc", 0, kana),
    ("msgothic.ttc", 0, kana),
    ("malgun.ttf", 0, hangul),
    ("msyh.ttc", 0, han),
    ("msjh.ttc", 0, han),
    ("YuGothR.ttc", 0, han),
    ("simsun.ttc", 0, han),
    ("seguiemj.ttf", 0, emoji),
    ("Nirmala.ttc", 0, india),
    ("Nirmala.ttf", 0, india),
    ("LeelawUI.ttf", 0, sureste),
    ("segoeui.ttf", 0, arabe),
    ("segoeui.ttf", 0, todo),
    ("seguisym.ttf", 0, todo),
];
#[cfg(not(windows))]
const LETRAS: &[(&str, u32, Escritura)] = &[
    ("opentype/noto/NotoSansCJK-Regular.ttc", 0, kana),
    ("opentype/noto/NotoSansCJK-Regular.ttc", 1, hangul),
    ("opentype/noto/NotoSansCJK-Regular.ttc", 2, han),
    ("noto-cjk/NotoSansCJK-Regular.ttc", 0, kana),
    ("noto-cjk/NotoSansCJK-Regular.ttc", 1, hangul),
    ("noto-cjk/NotoSansCJK-Regular.ttc", 2, han),
    ("google-noto-sans-cjk-vf-fonts/NotoSansCJK-VF.ttc", 0, han),
    ("truetype/noto/NotoColorEmoji.ttf", 0, emoji),
    ("noto/NotoColorEmoji.ttf", 0, emoji),
    ("truetype/noto/NotoSansArabic-Regular.ttf", 0, arabe),
    ("noto/NotoSansArabic-Regular.ttf", 0, arabe),
    ("truetype/noto/NotoSansDevanagari-Regular.ttf", 0, india),
    ("truetype/noto/NotoSansThai-Regular.ttf", 0, sureste),
    ("truetype/noto/NotoSans-Regular.ttf", 0, todo),
    ("noto/NotoSans-Regular.ttf", 0, todo),
    ("truetype/dejavu/DejaVuSans.ttf", 0, todo),
    ("TTF/DejaVuSans.ttf", 0, todo),
    ("dejavu-sans-fonts/DejaVuSans.ttf", 0, todo),
];

fn carpeta() -> PathBuf {
    #[cfg(windows)]
    return std::env::var_os("SystemRoot")
        .map_or_else(|| "C:\\Windows".into(), PathBuf::from)
        .join("Fonts");
    #[cfg(not(windows))]
    return "/usr/share/fonts".into();
}

fn leer(nombre: &str) -> Option<Vec<u8>> {
    let ruta = carpeta().join(nombre);
    let mide = std::fs::metadata(&ruta).ok()?.len();
    let datos = (mide <= TOPE).then(|| std::fs::read(&ruta).ok())??;
    tracing::debug!("se cargó la letra {nombre}, {} KB", datos.len() / 1024);
    Some(datos)
}

pub fn instalar(ctx: &Context) {
    for &(nombre, cual, sirve) in LETRAS {
        // Una sola lectura por archivo, aunque la pidan los cuatro pesos; clonarla no copia los datos.
        let cargada: OnceLock<Option<FontData>> = OnceLock::new();
        ctx.add_font_provider(Arc::new(
            move |pide: &eframe::egui::epaint::text::FallbackRequest<'_>| {
                pide.cluster.chars().next().filter(|c| sirve(*c))?;
                let datos = cargada.get_or_init(|| {
                    let mut d = FontData::from_owned(leer(nombre)?);
                    d.index = cual;
                    Some(d)
                });
                Some(FontInsert {
                    name: format!("{nombre}-{cual}"),
                    data: datos.clone()?,
                    families: vec![],
                })
            },
        ));
    }
}

#[cfg(all(test, windows))]
mod pruebas {
    use super::*;
    use crate::letra::{self, Peso, trabajo};
    use eframe::egui::{Color32, RawInput};

    /// En un Windows completo ninguno de estos nombres sale en cuadritos.
    #[test]
    fn cada_escritura_encuentra_su_letra() {
        let ctx = Context::default();
        letra::instalar(&ctx);
        let falta = |que: &str| {
            let mut sale = 0;
            let hecho = ctx.run_ui(RawInput::default(), |ui| {
                let t = trabajo(que, Peso::Media.id(17.), Color32::WHITE, 500., 1);
                let g = ui.painter().layout_job(t);
                let cuadro = ui.painter().layout_job(trabajo(
                    "\u{10ffff}",
                    Peso::Media.id(17.),
                    Color32::WHITE,
                    500.,
                    1,
                ));
                let feo = cuadro.rows[0].glyphs[0].uv_rect;
                let iguales = g.rows[0].glyphs.iter();
                sale = iguales
                    .filter(|x| x.uv_rect == feo && x.uv_rect.size.x > 0.)
                    .count();
            });
            hecho.drop_without_applying_deltas();
            sale
        };
        for nombre in ["さくら", "김민준", "小明", "محمد", "Дмитрий", "Ana 🎮"]
        {
            falta(nombre);
            assert_eq!(falta(nombre), 0, "{nombre}");
        }
    }
}
