//! Colores, medidas y lo que todas las piezas necesitan tener a la mano.
use crate::vidrio::Vidriera;
use eframe::egui::{Color32, Context, Id};
use std::{sync::Arc, time::Duration};

/// Tamaños de letra. No hay más.
pub mod letra {
    pub const DETALLE: f32 = 15.;
    pub const TEXTO: f32 = 17.;
    pub const NOMBRE: f32 = 20.;
    pub const TITULO: f32 = 26.;
    pub const CIFRAS: f32 = 40.;
}

/// Medidas en puntos.
pub mod medida {
    pub const TECHO: f32 = 64.;
    pub const ORILLA: f32 = 128.;
    /// Distancia de la hoja al borde de abajo de la ventana.
    pub const HOJA_ABAJO: f32 = 146.;
    pub const HOJA_ANCHO: f32 = 620.;
    pub const HOJA_MARGEN: f32 = 34.;
    pub const HOJA_RADIO: f32 = 34.;
    pub const GEMA: f32 = 56.;
    pub const FOCO: f32 = 3.;
}

pub const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Un color con transparencia de 0 a 1.
pub fn con(c: Color32, alfa: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (alfa.clamp(0., 1.) * 255.).round() as u8)
}

/// Mezcla en sRGB y con el alfa premultiplicado, como lo hace un navegador.
pub fn mezclar(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colores {
    pub tinta: Color32,
    pub suave: Color32,
    pub porcelana: Color32,
    pub bruma: Color32,
    pub linea: Color32,
    pub agua: Color32,
    pub honda: Color32,
    pub clara: Color32,
    pub bien: Color32,
    pub ojo: Color32,
    /// El ámbar de los dibujos: lo que sale del vidrio de una cápsula. Para letra es muy claro; ahí va `ojo`.
    pub miel: Color32,
    pub mal: Color32,
    pub rotulo: Color32,
    /// Lo que va detrás de un rótulo para que se lea sobre cualquier fondo.
    pub niebla: Color32,
    pub orilla: Color32,
    pub filo: Color32,
    pub luz_filo: Color32,
    /// Sombra larga de lo que flota: hojas, tarjetas, avisos.
    pub sombra: Color32,
    /// Línea interior de las superficies de porcelana.
    pub canto: Color32,
    /// Círculos del techo: fondo, línea y fondo con el ratón encima.
    pub techo: [Color32; 3],
    /// 0 de día, 1 de noche.
    pub noche: f32,
}

impl Colores {
    pub fn dia() -> Self {
        let blanco = Color32::WHITE;
        Colores {
            tinta: hex(0x12384f),
            suave: hex(0x3f6277),
            porcelana: hex(0xfbfeff),
            bruma: hex(0xedf7fb),
            linea: hex(0xcbe0ea),
            agua: hex(0x1784b4),
            honda: hex(0x0c5f86),
            clara: hex(0xd5f1fc),
            bien: hex(0x3a7d22),
            ojo: hex(0x8a5a05),
            miel: hex(0xd2930f),
            mal: hex(0xad3a24),
            rotulo: hex(0x12384f),
            niebla: con(blanco, 0.55),
            orilla: con(hex(0xf8fdff), 0.95),
            filo: con(blanco, 0.98),
            luz_filo: con(hex(0x4ac4f2), 0.55),
            sombra: con(hex(0x0c486c), 0.24),
            canto: con(blanco, 0.9),
            techo: [con(blanco, 0.42), con(blanco, 0.7), con(blanco, 0.9)],
            noche: 0.,
        }
    }

    pub fn noche() -> Self {
        let luz = hex(0x8cd7f5);
        Colores {
            tinta: hex(0xeaf7fd),
            suave: hex(0xa9cbdb),
            porcelana: hex(0x0d2a3e),
            bruma: hex(0x133850),
            linea: hex(0x285069),
            agua: hex(0x67d3f7),
            honda: hex(0xa7e7fd),
            clara: hex(0x174a66),
            bien: hex(0x9be07c),
            ojo: hex(0xffd27a),
            miel: hex(0xffcf70),
            mal: hex(0xffa793),
            rotulo: hex(0xf2fbff),
            niebla: con(hex(0x041424), 0.5),
            orilla: con(hex(0x071a2a), 0.94),
            filo: con(hex(0x96e6ff), 0.85),
            luz_filo: con(hex(0x50dcff), 0.45),
            sombra: con(hex(0x000814), 0.55),
            canto: con(hex(0x8cdcfa), 0.22),
            techo: [con(luz, 0.12), con(hex(0x96e1fa), 0.28), con(luz, 0.3)],
            noche: 1.,
        }
    }

    /// Entre el día (0) y la noche (1), para el paso de una luz a la otra.
    pub fn entre(noche: f32) -> Self {
        let t = noche.clamp(0., 1.);
        let (d, n) = (Self::dia(), Self::noche());
        if t == 0. {
            return d;
        }
        if t == 1. {
            return n;
        }
        let m = |a, b| mezclar(a, b, t);
        Colores {
            tinta: m(d.tinta, n.tinta),
            suave: m(d.suave, n.suave),
            porcelana: m(d.porcelana, n.porcelana),
            bruma: m(d.bruma, n.bruma),
            linea: m(d.linea, n.linea),
            agua: m(d.agua, n.agua),
            honda: m(d.honda, n.honda),
            clara: m(d.clara, n.clara),
            bien: m(d.bien, n.bien),
            ojo: m(d.ojo, n.ojo),
            miel: m(d.miel, n.miel),
            mal: m(d.mal, n.mal),
            rotulo: m(d.rotulo, n.rotulo),
            niebla: m(d.niebla, n.niebla),
            orilla: m(d.orilla, n.orilla),
            filo: m(d.filo, n.filo),
            luz_filo: m(d.luz_filo, n.luz_filo),
            sombra: m(d.sombra, n.sombra),
            canto: m(d.canto, n.canto),
            techo: std::array::from_fn(|i| m(d.techo[i], n.techo[i])),
            noche: t,
        }
    }
}

/// Lo que cada pieza consulta para dibujarse. Vive en el contexto de egui.
#[derive(Clone)]
pub struct Estilo {
    pub c: Colores,
    pub vidriera: Arc<Vidriera>,
    /// Sin animaciones de movimiento: el sistema lo pidió.
    pub quieto: bool,
    /// Segundos que pasaron desde el cuadro anterior.
    pub dt: f32,
    /// Lo menos que debe pasar entre dos cuadros: con la ventana al fondo nadie los ve pasar.
    pub pausa: Duration,
}

/// Pide otro cuadro porque algo se está moviendo, sin pasar del ritmo que toca ahora.
pub fn otro_cuadro(ctx: &Context) {
    ctx.request_repaint_after(Estilo::de(ctx).pausa);
}

impl Estilo {
    /// A 60 cuadros por segundo y con movimiento.
    pub fn nuevo(c: Colores, vidriera: Arc<Vidriera>) -> Self {
        Estilo {
            c,
            vidriera,
            quieto: false,
            dt: 1. / 60.,
            pausa: Duration::ZERO,
        }
    }

    fn id() -> Id {
        Id::unique("burbuja-estilo")
    }

    pub fn poner(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Self::id(), Arc::new(self)));
    }

    /// El estilo de este cuadro. Sin [`Estilo::poner`] devuelve uno de día y sin vidrio, para no romper una prueba suelta.
    pub fn de(ctx: &Context) -> Arc<Estilo> {
        ctx.data(|d| d.get_temp::<Arc<Estilo>>(Self::id()))
            .unwrap_or_else(|| {
                Arc::new(Estilo {
                    quieto: true,
                    ..Estilo::nuevo(Colores::dia(), Arc::default())
                })
            })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn luz(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contraste(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luz(a), luz(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn todo_texto_se_lee() {
        for c in [Colores::dia(), Colores::noche()] {
            for (que, letra) in [
                ("tinta", c.tinta),
                ("suave", c.suave),
                ("honda", c.honda),
                ("bien", c.bien),
                ("ojo", c.ojo),
                ("mal", c.mal),
            ] {
                for (donde, fondo) in [("porcelana", c.porcelana), ("bruma", c.bruma)] {
                    let v = contraste(letra, fondo);
                    assert!(v >= 4.5, "{que} sobre {donde}, noche {}: {v:.2}", c.noche);
                }
            }
            assert!(
                contraste(c.honda, c.clara) >= 4.5,
                "honda sobre clara, noche {}",
                c.noche
            );
        }
    }

    #[test]
    fn los_extremos_de_la_mezcla_son_exactos() {
        assert_eq!(Colores::entre(-1.), Colores::dia());
        assert_eq!(Colores::entre(2.), Colores::noche());
        let mitad = Colores::entre(0.5);
        assert_ne!(mitad.porcelana, Colores::dia().porcelana);
        assert_ne!(mitad.porcelana, Colores::noche().porcelana);
    }
}
