//! Palabras sobre la escena: rótulos bajo las burbujas, lo que alguien dice y la frase de estado.
use super::{alrededor, poner, renglon_de, tinta};
use crate::{
    letra::{self as tipo, Peso},
    resorte::entra,
    tema::{Estilo, letra, medida, otro_cuadro},
    vidrio::{Vidrio, sombras_de_hoja},
};
use eframe::egui::{
    Align, Align2, Color32, Galley, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use std::sync::Arc;

struct Linea<'a> {
    texto: &'a str,
    peso: Peso,
    talla: f32,
    ancho: f32,
    centro: Pos2,
}

/// Pinta renglones sobre una niebla suave que los hace legibles en cualquier fondo. Primero toda la niebla: la de un
/// renglón no debe aclarar las letras del de arriba.
fn con_niebla(p: &Painter, lineas: &[Linea]) -> Rect {
    let e = Estilo::de(p.ctx());
    let armadas: Vec<_> = lineas
        .iter()
        .map(|l| renglon_de(p, l.texto, l.peso, l.talla, e.c.rotulo, l.ancho))
        .collect();
    let niebla = e.c.niebla.gamma_multiply(0.62);
    for (l, g) in lineas.iter().zip(&armadas) {
        // Dos capas: una ancha y vaga, y otra pegada a las letras, que es la que da el contraste.
        let caja = Rect::from_center_size(l.centro, vec2(g.size().x, l.talla * 0.8));
        Vidrio::bruma(l.talla * 0.9, l.talla * 2.8, niebla).pintar(
            p,
            &e.vidriera,
            caja.expand2(vec2(8., 3.)),
        );
        Vidrio::bruma(l.talla * 0.5, l.talla * 1.3, niebla).pintar(
            p,
            &e.vidriera,
            caja.expand2(vec2(3., 1.)),
        );
    }
    let puestas = lineas
        .iter()
        .zip(armadas)
        .map(|(l, g)| poner(p, l.centro, Align2::CENTER_CENTER, g, l.talla, e.c.rotulo));
    puestas.fold(Rect::NOTHING, Rect::union)
}

/// El nombre bajo una burbuja y, si toca, un detalle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotulo {
    Yo,
    Amigo,
    Dormido,
}
/// Lo que hay alrededor de un rótulo.
pub struct Junto<'a> {
    /// El de su burbuja.
    pub radio: f32,
    /// Entre qué y qué se puede escribir en una franja (de arriba abajo) sin tocar otra cosa.
    pub libre: &'a dyn Fn(f32, f32) -> (f32, f32),
    /// El detalle dice algo que hay que hacer: si debajo no cabe, antes de soltarlo se busca a los lados.
    pub importa: bool,
}

impl Rotulo {
    const ANCHO: f32 = 180.;
    /// Lo más que un rótulo se corre de debajo de su burbuja para no tocar otra: más allá parecería de la vecina.
    const CORRE: f32 = 30.;

    /// `punto`: el borde de abajo de la burbuja. Devuelve lo que ocupó.
    pub fn pintar(self, p: &Painter, punto: Pos2, nombre: &str, detalle: Option<&str>) -> Rect {
        let junto = Junto {
            radio: 0.,
            libre: &|_, _| (f32::NEG_INFINITY, f32::INFINITY),
            importa: false,
        };
        self.pintar_en(p, punto, nombre, detalle, false, &junto)
    }

    /// Como [`Rotulo::pintar`], sin salirse de lo libre: se corre un poco, y si aun así no cabe suelta el detalle, encoge
    /// el nombre, lo parte en dos renglones, se pasa a un lado de su burbuja y, al último, lo corta. Un detalle `firme`
    /// nunca se suelta: se parte.
    pub fn pintar_en(
        self,
        p: &Painter,
        punto: Pos2,
        nombre: &str,
        detalle: Option<&str>,
        firme: bool,
        junto: &Junto,
    ) -> Rect {
        let (peso, talla) = match self {
            Rotulo::Yo => (Peso::Normal, letra::TITULO),
            Rotulo::Amigo => (Peso::Media, letra::TEXTO),
            Rotulo::Dormido => (Peso::Normal, letra::DETALLE),
        };
        let chica = letra::DETALLE;
        let entero = vec![(nombre, peso, talla)];
        let chico = vec![(nombre, peso, chica)];
        let partido = mitades(nombre).map(|m| m.map(|t| (t, peso, chica)).to_vec());
        let suyo = detalle.map(|d| vec![(d, Peso::Normal, chica)]);
        let suyo_partido = detalle
            .filter(|_| firme)
            .and_then(mitades)
            .map(|m| m.map(|t| (t, Peso::Normal, chica)).to_vec());
        // De lo mejor a lo que quede. Los chicos van sin guardar tanto aire con lo de junto.
        let mut formas = vec![(con(&entero, &suyo), 0.), (con(&entero, &suyo_partido), 0.)];
        if firme {
            formas.push((con(&chico, &suyo_partido), 7.));
            formas.push((partido.and_then(|p| con(&p, &suyo_partido)), 7.));
        } else {
            formas.push((Some(entero.clone()), 0.));
            formas.push((Some(chico.clone()), 7.));
            formas.push((partido, 7.));
        }
        let formas: Vec<_> = formas
            .into_iter()
            .filter_map(|(f, aire)| Some((f?, aire)))
            .collect();
        let con_detalle = junto.importa.then(|| con(&entero, &suyo)).flatten();
        let debajo = con_detalle.and_then(|f| {
            Self::debajo(p, punto, &f, 0., junto).or_else(|| Self::al_lado(p, punto, &f, junto))
        });
        let debajo = debajo.or_else(|| {
            formas
                .iter()
                .find_map(|(f, aire)| Self::debajo(p, punto, f, *aire, junto))
        });
        if let Some(lineas) = debajo.or_else(|| {
            formas
                .iter()
                .find_map(|(f, _)| Self::al_lado(p, punto, f, junto))
        }) {
            return con_niebla(p, &lineas);
        }
        let y = punto.y + 8. + chica * 0.55;
        let (izq, der) = (junto.libre)(y - chica * 0.5, y + chica * 0.5);
        let (izq, der) = (izq.max(punto.x - 90.), der.min(punto.x + 90.));
        // El de quien duerme es el que menos falta hace: sin lugar no se encima en lo demás.
        if self == Rotulo::Dormido && !firme && der - izq < 44. {
            return Rect::NOTHING;
        }
        let corto = Linea {
            texto: nombre,
            peso,
            talla: chica,
            ancho: (der - izq).max(44.),
            centro: pos2((der + izq) / 2., y),
        };
        let mut lineas = vec![corto];
        for (texto, peso, talla) in suyo_partido.into_iter().flatten() {
            let y = y + chica * 1.17 * lineas.len() as f32 + 2.;
            lineas.push(Linea {
                texto,
                peso,
                talla,
                ancho: Self::ANCHO,
                centro: pos2(punto.x, y),
            });
        }
        con_niebla(p, &lineas)
    }

    /// Los renglones uno bajo otro, si caben todos sin alejarse de su burbuja.
    fn debajo<'a>(
        p: &Painter,
        punto: Pos2,
        textos: &[Texto<'a>],
        aire: f32,
        junto: &Junto,
    ) -> Option<Vec<Linea<'a>>> {
        let (mut a, mut b) = (punto.x - Self::CORRE, punto.x + Self::CORRE);
        let mut y = punto.y + 8.;
        let mut lineas = vec![];
        for (texto, peso, talla) in textos.iter().copied() {
            y += talla * if lineas.is_empty() { 0.55 } else { 0.62 };
            let g = renglon_de(p, texto, peso, talla, Color32::PLACEHOLDER, Self::ANCHO);
            if g.elided {
                return None;
            }
            let (izq, der) = (junto.libre)(y - talla * 0.5, y + talla * 0.5);
            let medio = g.size().x / 2. - aire;
            (a, b) = (a.max(izq + medio), b.min(der - medio));
            lineas.push(Linea {
                texto,
                peso,
                talla,
                ancho: Self::ANCHO,
                centro: pos2(0., y),
            });
            y += talla * 0.55 + 2.;
        }
        let x = (a <= b).then(|| punto.x.clamp(a, b))?;
        lineas.iter_mut().for_each(|l| l.centro.x = x);
        Some(lineas)
    }

    /// Los renglones a la derecha de su burbuja, o a la izquierda, a la altura de su centro.
    fn al_lado<'a>(
        p: &Painter,
        punto: Pos2,
        textos: &[Texto<'a>],
        junto: &Junto,
    ) -> Option<Vec<Linea<'a>>> {
        const AIRE: f32 = 6.;
        let centro = punto - vec2(0., junto.radio);
        let alto: f32 = textos.iter().map(|t| t.2 * 1.17).sum();
        let en = |signo: f32| {
            let mut y = centro.y - alto / 2.;
            let mut lineas = vec![];
            for (texto, peso, talla) in textos.iter().copied() {
                y += talla * 1.17 / 2.;
                let g = renglon_de(p, texto, peso, talla, Color32::PLACEHOLDER, Self::ANCHO);
                let (izq, der) = (junto.libre)(y - talla * 0.5, y + talla * 0.5);
                let cerca = centro.x + signo * (junto.radio + AIRE);
                let lejos = cerca + signo * g.size().x;
                if g.elided || lejos.min(cerca) < izq || lejos.max(cerca) > der {
                    return None;
                }
                lineas.push(Linea {
                    texto,
                    peso,
                    talla,
                    ancho: Self::ANCHO,
                    centro: pos2((cerca + lejos) / 2., y),
                });
                y += talla * 1.17 / 2.;
            }
            Some(lineas)
        };
        // Lo que importa va del lado con más lugar, para no quitárselo al rótulo de junto.
        let (izq, der) = (junto.libre)(centro.y - alto / 2., centro.y + alto / 2.);
        let primero = if junto.importa && centro.x - izq > der - centro.x {
            -1.
        } else {
            1.
        };
        en(primero).or_else(|| en(-primero))
    }
}

/// Un renglón de un rótulo: qué dice, con qué peso y de qué tamaño.
type Texto<'a> = (&'a str, Peso, f32);

fn con<'a>(a: &[Texto<'a>], b: &Option<Vec<Texto<'a>>>) -> Option<Vec<Texto<'a>>> {
    b.as_ref().map(|b| [a, b.as_slice()].concat())
}

/// Parte un texto en dos por el espacio que lo deja más parejo.
fn mitades(texto: &str) -> Option<[&str; 2]> {
    let largo = |t: &str| t.chars().count();
    let cortes = texto.match_indices(' ').map(|(i, _)| texto.split_at(i));
    let (a, b) = cortes.min_by_key(|(a, b)| largo(a).max(largo(b)))?;
    Some([a.trim(), b.trim()])
}

/// La frase de estado del techo. Su niebla es un óvalo muy ancho y tenue: en lo alto del cielo cualquier borde se nota.
pub fn frase(p: &Painter, centro: Pos2, texto: &str, ancho: f32) -> Rect {
    let e = Estilo::de(p.ctx());
    let armar = |ancho, renglones| {
        let id = Peso::Normal.id(letra::TEXTO);
        let mut t = tipo::trabajo(texto, id, e.c.rotulo, ancho, renglones);
        t.halign = Align::Center;
        p.layout_job(t)
    };
    let mut g = armar(ancho, 1);
    if g.elided {
        // En dos renglones casi iguales, no uno lleno y una palabra suelta.
        let entera = armar(f32::INFINITY, 1).size().x;
        g = armar(ancho.min(entera * 0.6), 2);
    }
    let caja = Rect::from_center_size(centro, g.size());
    let nucleo = Rect::from_center_size(centro, vec2(caja.width() * 0.72, caja.height() - 21.));
    Vidrio::bruma(1., 62., e.c.niebla.gamma_multiply(0.8)).pintar(p, &e.vidriera, nucleo);
    let caja = caja.translate(vec2(0., tipo::ajuste_optico(letra::TEXTO)));
    tinta(p, caja.center_top(), g, e.c.rotulo);
    caja
}

/// Lo que dura un dicho antes de reventar: seis segundos y, si es largo, lo que haga falta para leerlo.
pub fn dura_dicho(texto: &str) -> f32 {
    6. + texto.chars().count().saturating_sub(60) as f32 / 25.
}
/// Los renglones que ocupa a lo más.
const RENGLONES_DICHO: usize = 7;
/// El tamaño de su letra y lo que mide de ancho a lo más. Lo que no cabe de la primera forma pasa a la que sigue: con la
/// última caben 200 letras de las más anchas, que es todo lo que se puede decir.
const FORMAS_DICHO: [(f32, f32); 4] = [
    (letra::TEXTO, 320.),
    (letra::DETALLE, 320.),
    (13., 320.),
    (13., 440.),
];
const REVIENTA: f32 = 0.24;

/// Lo dicho, con la letra más grande con la que cabe entero.
fn renglones_del_dicho(p: &Painter, texto: &str, color: Color32, aire: f32) -> (Arc<Galley>, f32) {
    let armar = |(talla, ancho): (f32, f32), donde_sea: bool| {
        let id = Peso::Normal.id(talla);
        let mut t = tipo::trabajo(texto, id, color, ancho - aire, RENGLONES_DICHO);
        t.wrap.break_anywhere = donde_sea;
        (p.layout_job(t), talla)
    };
    let mut formas = FORMAS_DICHO.iter().map(|f| armar(*f, false));
    let cabe = formas.find(|(g, _)| !g.elided);
    // Palabras larguísimas dejan renglones a medias: al último se parten.
    cabe.unwrap_or_else(|| armar(FORMAS_DICHO[FORMAS_DICHO.len() - 1], true))
}

/// Un globo con lo que alguien dijo, apoyado sobre su burbuja, o colgando de ella si hay `piso`. `punta`: el borde de la
/// burbuja de ese lado; `edad`: segundos desde que lo dijo; `piso`: lo que el globo no pasa hacia abajo, aunque para eso se
/// meta en la burbuja. Devuelve falso cuando ya reventó.
pub fn dicho(ui: &mut Ui, punta: Pos2, texto: &str, edad: f32, piso: Option<f32>) -> bool {
    let e = Estilo::de(ui.ctx());
    let fin = if e.quieto { 0. } else { REVIENTA };
    let dura = dura_dicho(texto);
    if edad >= dura + fin {
        return false;
    }
    if edad < 0.4 || edad > dura {
        otro_cuadro(ui.ctx());
    } else {
        ui.ctx().request_repaint_after_secs(dura - edad);
    }
    const AIRE: Vec2 = vec2(36., 20.);
    let ventana = ui.ctx().viewport_rect();
    let (g, talla) = renglones_del_dicho(ui.painter(), texto, e.c.tinta, AIRE.x);
    let cuerpo = (g.size() + AIRE).max(vec2(52., 44.));
    let signo = if piso.is_some() { 1. } else { -1. };
    let mut punta = punta + vec2(0., 6. * signo);
    // Ni sobre lo que hay abajo ni sobre el techo: antes se mete en su burbuja.
    punta.y = match piso {
        Some(piso) => punta.y.min(piso - cuerpo.y - 11.),
        None => (punta.y).max(ventana.top() + medida::TECHO + cuerpo.y + 11.),
    };
    let x = punta.x.clamp(
        ventana.left() + 12. + cuerpo.x / 2.,
        (ventana.right() - 12. - cuerpo.x / 2.).max(ventana.left() + 12. + cuerpo.x / 2.),
    );
    let caja = Rect::from_center_size(pos2(x, punta.y + signo * (11. + cuerpo.y / 2.)), cuerpo);

    let sale = ((edad - dura) / REVIENTA).max(0.);
    let nace = if e.quieto { 1. } else { entra(edad / 0.34) };
    let s = (0.7 + 0.3 * nace) * (1. + 0.12 * entra(sale));
    let opacidad = (edad / 0.1).clamp(0., 1.) * (1. - sale * 1.8).clamp(0., 1.);
    if sale > 0. {
        gotas(ui.painter(), caja, sale, e.c.porcelana);
    }
    ui.with_visual_transform(alrededor(punta, s), |ui| {
        let mut p = ui.painter().clone();
        p.multiply_opacity(opacidad);
        let radio = (cuerpo.y / 2.).min(24.);
        Vidrio {
            filo: (1.5, e.c.canto),
            sombras: sombras_de_hoja(e.c.sombra),
            ..Vidrio::liso(radio, e.c.porcelana)
        }
        .pintar(&p, &e.vidriera, caja);
        cola(
            &p,
            pos2(
                punta.x.clamp(caja.left() + radio, caja.right() - radio),
                if piso.is_some() {
                    caja.top()
                } else {
                    caja.bottom()
                },
            ),
            vec2(0., -11. * signo),
            e.c.porcelana,
        );
        let sitio = Align2::CENTER_CENTER
            .anchor_size(caja.center(), g.size())
            .translate(vec2(0., tipo::ajuste_optico(talla)));
        p.galley(sitio.min, g, e.c.tinta);
    });
    true
}

/// El pico de un globo o una tarjeta. `base`: el punto del borde de donde sale; `hacia`: a dónde apunta y cuánto mide.
pub(super) fn cola(p: &Painter, base: Pos2, hacia: Vec2, color: Color32) {
    let largo = hacia.length();
    if largo <= 0. {
        return;
    }
    let (dir, lado) = (hacia / largo, (hacia / largo).rot90());
    // Dos curvas que se juntan en una punta redonda; empieza 2 puntos adentro para tapar el filo del cuerpo.
    let en = |t: f32, signo: f32| {
        let ancho = (1. - t).powf(1.5) * largo * 0.95 + 1.6 * (1. - t.powi(6));
        base + lado * (signo * ancho) + dir * (t * largo - 2.)
    };
    const N: usize = 12;
    let t = |i: usize| i as f32 / N as f32;
    // No es convexo (los lados se curvan hacia adentro): se pinta en franjas.
    let mut m = Mesh::default();
    for i in 0..=N {
        m.colored_vertex(en(t(i), -1.), color);
        m.colored_vertex(en(t(i), 1.), color);
        if i > 0 {
            let k = 2 * i as u32;
            m.add_triangle(k - 2, k - 1, k);
            m.add_triangle(k - 1, k, k + 1);
        }
    }
    p.add(Shape::mesh(m));
    // El borde suave que la malla no tiene.
    let ida = (0..=N).map(|i| en(t(i), -1.));
    let borde = ida.chain((0..N).rev().map(|i| en(t(i), 1.))).collect();
    p.add(Shape::line(borde, Stroke::new(1., color)));
}

/// Las gotas de un globo que revienta.
fn gotas(p: &Painter, caja: Rect, t: f32, color: Color32) {
    for i in 0..10 {
        let g = i as f32 * std::f32::consts::TAU / 10. + 0.3;
        let borde = caja.center() + Vec2::angled(g) * caja.size() * 0.5;
        let vuela = Vec2::angled(g) * 22. * entra(t) + vec2(0., 16. * t * t);
        let r = [3.2, 2.2, 2.8][i % 3] * (1. - t);
        p.circle_filled(borde + vuela, r, color);
    }
}

#[cfg(test)]
mod pruebas {
    use super::mitades;

    #[test]
    fn se_parte_por_donde_queda_mas_parejo() {
        assert_eq!(
            mitades("Maximiliano Alejandro R."),
            Some(["Maximiliano", "Alejandro R."])
        );
        assert_eq!(
            mitades("4539 1488 0343 6467"),
            Some(["4539 1488", "0343 6467"])
        );
        assert_eq!(mitades("Valentina"), None);
        assert_eq!(mitades(""), None);
    }
}
