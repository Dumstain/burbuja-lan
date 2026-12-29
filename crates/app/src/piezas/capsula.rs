//! La cápsula de un juego: vidrio en dos piezas, un dedo de agua y el juego adentro. Y lo que la acompaña: la tabla donde se apoya,
//! los hilos que salen de ella, sus chapas y su archivo.
//!
//! El vidrio son imágenes ya hechas, en capas. Atrás, el vaso y la tapa; en medio, lo de adentro; y al final, recortado a la forma
//! de lo de adentro, el vidrio y el agua que le quedan delante. Sin esa última capa la portada parece una estampa pegada.
//!
//! Todo se mide por `d`, el ancho del cuerpo, y se coloca por su centro: el de la cápsula cerrada, aunque tenga la tapa levantada.
mod afuera;
mod dibujos;
mod imagenes;
#[cfg(test)]
mod pruebas;
#[cfg(all(test, feature = "estudio"))]
pub(crate) mod pruebas_gasto;
mod repisa;

pub use crate::interfaz::horizonte::{Tono, tonos};
pub use afuera::{Chapa, Objeto, archivo, candado, chapa, hilo, objeto, puerto, ventana};
pub use dibujos::{abierta, alto_por_soltar, cerrada, con_pasos, encerrado, por_soltar, suelto};
pub use imagenes::{Lamina, preparar};
pub(crate) use imagenes::{armar, llego, por_traer};
pub use repisa::tabla;

use crate::{
    interfaz::portada,
    piezas::{Imagen, Pincel, Postura},
    tema::{Estilo, con, hex, mezclar},
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2, pos2, vec2};
use imagenes::Vidrios;
use std::f32::consts::FRAC_1_SQRT_2;

/// Lo que una cápsula lleva adentro.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Adentro {
    #[default]
    Nada,
    /// La portada del juego. Sin imagen, un pedazo del mundo de Burbuja con su inicial, del color de `tono`. La imagen se le pide a
    /// `Caras` en cada cuadro: las que nadie pide, las suelta.
    Juego {
        nombre: String,
        imagen: Option<Imagen>,
        tono: Tono,
    },
    /// Una hoja de pasos: esa cápsula no corre nada.
    Instrucciones,
    /// Un servidor encerrado.
    Servidor,
}

/// Cómo está una cápsula en este cuadro. [`Pose::default`] es cerrada y quieta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Qué tanto se levantó la tapa: 0 puesta, 1 levantada. Un resorte se puede pasar.
    pub tapa: f32,
    /// Con la tapa levantada: cuánto sube, en unidades (ver [`unidad`]), y cuántos grados se ladea.
    pub separa: f32,
    pub gira: f32,
    /// Qué tanto se enciende por dentro, de 0 a 1.
    pub luz: f32,
    /// Qué tan empañada está, de 0 a 1: le falta su juego.
    pub vaho: f32,
    /// Qué tanto está en uso, de 0 a 1: sin tapa y dentro de su burbuja.
    pub burbuja: f32,
    /// La sombra donde se apoya, de 0 a 1.
    pub sombra: f32,
    /// Cuántos puntos sube toda.
    pub alza: f32,
    /// Cuántos grados se acostó toda, en el sentido del reloj.
    pub acostada: f32,
    pub alfa: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Pose {
            tapa: 0.,
            separa: 0.50,
            gira: 0.,
            luz: 0.,
            vaho: 0.,
            burbuja: 0.,
            sombra: 1.,
            alza: 0.,
            acostada: 0.,
            alfa: 1.,
        }
    }
}
impl Pose {
    /// Se asoma, se entreabre y se enciende: con el ratón encima o con el foco del teclado. `cuanto`, de 0 a 1.
    pub fn asomada(cuanto: f32) -> Pose {
        Pose {
            tapa: cuanto,
            separa: 0.09,
            luz: cuanto,
            sombra: 1. - 0.3 * cuanto,
            alza: 4. * cuanto,
            ..Pose::default()
        }
    }
    /// Abierta, para cuando no lleva nada adentro.
    pub fn abierta() -> Pose {
        Pose {
            tapa: 1.,
            gira: 14.,
            luz: 0.9,
            ..Pose::default()
        }
    }
    /// Dentro de su burbuja: es la que está puesta en la sala.
    pub fn en_uso() -> Pose {
        Pose {
            burbuja: 1.,
            ..Pose::default()
        }
    }

    /// Lo que subió la tapa, en puntos.
    fn sube_tapa(&self, d: f32) -> f32 {
        self.separa * self.tapa * unidad(d)
    }
}

/// Las medidas del diseño van en estas unidades: el cuerpo mide 1.12 de ancho.
pub fn unidad(d: f32) -> f32 {
    d / 1.12
}
/// Lo que mide cerrada, de arriba abajo.
pub fn alto(d: f32) -> f32 {
    2. * MEDIO * unidad(d)
}
/// Lo que mide de ancho con el aro de la boca, que sobresale.
pub fn ancho(d: f32) -> f32 {
    1.152 * unidad(d)
}
/// Lo que mide la burbuja de la que está en uso.
pub fn ancho_burbuja(d: f32) -> f32 {
    2.04 * POMPA * unidad(d)
}
/// Dónde queda el centro de una que se apoya en `piso`.
pub fn de_pie(piso: Pos2, d: f32, pose: &Pose) -> Pos2 {
    let flota = (POMPA + BAJA_POMPA - MEDIO) * pose.burbuja;
    piso - vec2(0., (MEDIO + flota) * unidad(d))
}
/// La caja de su vidrio, con la tapa levantada o con su burbuja: lo que rodea el anillo del foco, de radio la mitad de su ancho.
pub fn caja(centro: Pos2, d: f32, pose: &Pose) -> Rect {
    let centro = centro - vec2(0., pose.alza);
    let mut vidrio = Rect::from_center_size(centro, vec2(ancho(d), alto(d)));
    vidrio.min.y -= pose.sube_tapa(d).max(0.);
    let abajo = centro + vec2(0., BAJA_POMPA * unidad(d));
    let pompa = Rect::from_center_size(abajo, Vec2::splat(ancho_burbuja(d)));
    vidrio.lerp_towards(&pompa, pose.burbuja)
}
/// La esquina de arriba a la izquierda, en la orilla redonda de su vidrio o de su burbuja: donde va su botón.
pub fn esquina(centro: Pos2, d: f32, pose: &Pose) -> Pos2 {
    let caja = caja(centro, d, pose);
    caja.left_top() + Vec2::splat(caja.width() * (1. - FRAC_1_SQRT_2) / 2.)
}

/// Del centro a la base.
const MEDIO: f32 = 0.9264;
/// El cuadro de las imágenes de la cápsula, todas centradas en ella.
const CUADRO: Vec2 = vec2(1.36, 1.36 * 680. / 440.);
const PORTADA: Vec2 = vec2(0.88, 0.88 * 4. / 3.);
/// El radio de la burbuja de la que está en uso, y cuánto baja su centro del de la cápsula.
const POMPA: f32 = 0.985;
const BAJA_POMPA: f32 = 0.125;

/// Un color de día y otro de noche, con su transparencia, y el que toca ahora.
#[derive(Clone, Copy)]
struct Luz(f32);
impl Luz {
    fn color(self, (dia, a): (u32, f32), (noche, b): (u32, f32)) -> Color32 {
        mezclar(con(hex(dia), a), con(hex(noche), b), self.0)
    }
}

/// Dibuja una cápsula. Mientras se abren las imágenes del vidrio, todo menos el vidrio.
pub fn pintar(p: &Painter, centro: Pos2, d: f32, adentro: &Adentro, pose: &Pose) {
    let u = unidad(d);
    let ocupa = Rect::from_center_size(centro, Vec2::splat(4. * u + 2. * pose.alza));
    if pose.alfa <= 0. || !p.clip_rect().intersects(ocupa) {
        return;
    }
    let noche = Estilo::de(p.ctx()).c.noche;
    let luz = Luz(noche);
    let vidrios = Vidrios::de(p.ctx());
    let t = Pincel::nuevo(p)
        .tenue(pose.alfa)
        .en(Postura::nueva(centro, pose.acostada, Vec2::ZERO));
    let centro = centro - vec2(0., pose.alza);
    let en = |x: f32, y: f32| centro + vec2(x, y) * u;
    let en_uso = pose.burbuja.clamp(0., 1.);
    let marco = Rect::from_center_size(centro, CUADRO * u);
    let lamina = |t: &Pincel, cual: Lamina, donde: Rect, alfa: f32| match &vidrios {
        Some(v) if alfa > 0. => t.imagen(v.imagen(cual), donde, alfa * v.alfa),
        _ => {}
    };

    if pose.sombra > 0. {
        apoyo(&t, en(0., MEDIO), d, pose.sombra * (1. - en_uso), luz);
    }
    if en_uso > 0. {
        apoyo_de_burbuja(&t, en(0., POMPA + BAJA_POMPA), d, pose.sombra * en_uso, luz);
        let aire = |dia, noche| luz.color(dia, noche).gamma_multiply(en_uso);
        let medio = aire((0xcef0fc, 0.40), (0x78d6f7, 0.14));
        let orilla = aire((0xcef0fc, 0.18), (0x78d6f7, 0.05));
        t.circulo(
            en(0., BAJA_POMPA),
            &[
                (0., aire((0xbeecfc, 0.42), (0x78d6f7, 0.10))),
                (0.82 * POMPA * u, medio),
                (0.985 * POMPA * u, mezclar(medio, orilla, 0.92)),
            ],
        );
    }

    if pose.luz > 0. {
        let brillo = luz.color((0x60d0f6, 0.40 * pose.luz), (0x78defc, 0.46 * pose.luz));
        t.mancha(en(0., -0.10), vec2(1.00, 1.05) * u, brillo);
    }
    lamina(&t, Lamina::Vaso, marco, 1.);
    if pose.luz > 0. {
        let agua = con(hex(0xcefaff), 0.60 * pose.luz);
        t.mancha(en(0., 0.30), vec2(0.50, 0.40) * u, agua);
    }
    // La tapa de la que está en uso no se ve: al salir de su burbuja baja de arriba.
    let sube = pose.sube_tapa(d) + 0.50 * u * pose.burbuja;
    let tapa = Postura::nueva(en(0., -0.46), -pose.gira * pose.tapa, vec2(0., -sube));
    lamina(&t.en(tapa), Lamina::Tapa, marco, 1. - en_uso);

    let delante = |caja: Rect, radio: f32, con_tapa: bool| {
        let Some(v) = &vidrios else { return };
        let en_marco = |q: Pos2| (q - marco.min) / marco.size();
        let (textura, vaso) = v.imagen(Lamina::VasoFrente);
        t.recortada(textura, caja, radio, v.alfa, |q| {
            vaso.lerp_inside(en_marco(q))
        });
        if con_tapa && en_uso < 1. {
            let (textura, frente) = v.imagen(Lamina::TapaFrente);
            t.recortada(textura, caja, radio, v.alfa * (1. - en_uso), |q| {
                frente.lerp_inside(en_marco(tapa.trae(q)))
            });
        }
    };
    match adentro {
        Adentro::Nada => {}
        Adentro::Servidor => {
            let mide = Lamina::Servidor.mide();
            let donde = Rect::from_center_size(en(0., -0.20), mide * (0.74 * u / mide.x));
            lamina(&t, Lamina::Servidor, donde, 1.);
            delante(Rect::from_min_max(en(-0.6, 0.40), en(0.6, 1.)), 0., false);
        }
        Adentro::Juego { .. } | Adentro::Instrucciones => {
            // Con el pie en el agua; la de la burbuja, un poco afuera.
            let donde = en(0., -0.004 - 0.055 * pose.burbuja);
            let (caja, radio) = (Rect::from_center_size(donde, PORTADA * u), 0.062 * u);
            carta(&t, caja, radio, adentro, pose, luz);
            delante(caja.expand(0.5), radio, true);
        }
    }
    lamina(&t, Lamina::Vaho, marco, pose.vaho);

    if en_uso > 0. {
        let sombra = luz.color((0x0c486c, 0.16 * en_uso), (0x000610, 0.16 * en_uso));
        t.mancha(en(0., MEDIO + 0.03), vec2(0.40, 0.05) * u, sombra);
        let lado = Vec2::splat(ancho_burbuja(d));
        let toda = Rect::from_center_size(en(0., BAJA_POMPA), lado);
        lamina(&t, Lamina::Pompa, toda, en_uso);
    }
}

/// Una sola de las imágenes del vidrio, en su lugar de la cápsula. Para cuando se abre en dos y cada mitad se va por su lado.
pub fn lamina(p: &Painter, cual: Lamina, centro: Pos2, d: f32, acostada: f32, alfa: f32) {
    if let Some(v) = Vidrios::de(p.ctx()) {
        let marco = Rect::from_center_size(centro, CUADRO * unidad(d));
        Pincel::nuevo(p)
            .en(Postura::nueva(centro, acostada, Vec2::ZERO))
            .imagen(v.imagen(cual), marco, alfa * v.alfa);
    }
}

/// La sombra del vidrio y, adentro de ella, la luz que junta el agua.
fn apoyo(t: &Pincel, piso: Pos2, d: f32, fuerza: f32, luz: Luz) {
    let sombra = luz.color((0x0c486c, 0.30 * fuerza), (0x000610, 0.70 * fuerza));
    t.mancha(piso, vec2(0.56, 0.085) * d, sombra);
    let agua = luz.color((0x60d6fa, 0.85 * fuerza), (0x54d0f7, 0.60 * fuerza));
    t.mancha(piso + vec2(0., 0.01 * d), vec2(0.36, 0.055) * d, agua);
}
fn apoyo_de_burbuja(t: &Pincel, piso: Pos2, d: f32, fuerza: f32, luz: Luz) {
    let r = POMPA * unidad(d);
    let sombra = luz.color((0x0c486c, 0.20 * fuerza), (0x000610, 0.60 * fuerza));
    t.mancha(piso, vec2(0.62 * r, 0.075 * d), sombra);
    let agua = luz.color((0x96e2fa, 0.75 * fuerza), (0x78d6f7, 0.50 * fuerza));
    let ancho = 0.42 - 0.02 * luz.0;
    t.mancha(piso, vec2(ancho * r, 0.05 * d), agua);
}

/// Lo que va adentro, en su caja: la portada del juego o la hoja de pasos.
fn carta(t: &Pincel, caja: Rect, radio: f32, que: &Adentro, pose: &Pose, luz: Luz) {
    let w = caja.width();
    let sombra = luz.color((0x0a4064, 0.34), (0x000a1a, 0.55));
    t.sombra(caja, radio, 0.035 * w, 0.13 * w, sombra);
    let linea = match que {
        Adentro::Juego {
            nombre,
            imagen,
            tono,
        } => {
            // Le da cuerpo a su orilla. Al desvanecerse se va antes que la portada: si no, se vería a través.
            t.lisa(caja, radio, con(hex(0x0b3a58), pose.alfa.powi(3)));
            let color = (tono.color(0.), luz.0);
            portada::en_vidrio(t, caja, radio, nombre, *imagen, color);
            velar(t, caja, radio, pose.vaho, luz);
            t.canto(caja, radio, luz.color((0x04223e, 1.), (0x000818, 1.)));
            con(Color32::WHITE, 0.55)
        }
        _ => {
            pasos(t, caja, radio, luz);
            con(hex(0x1478aa), 0.30)
        }
    };
    t.linea(caja.shrink(0.5), radio, 1., linea);
}

/// Lo que el vaho le quita de color a la portada.
fn velar(t: &Pincel, caja: Rect, radio: f32, vaho: f32, luz: Luz) {
    if vaho > 0. {
        let velo = 0.30 * vaho;
        t.lisa(caja, radio, luz.color((0xd6e8f0, velo), (0x1c4258, velo)));
    }
}

/// Lo mismo para una portada sin vidrio: el vaho de la cápsula a la que le falta su juego.
pub fn empanar(p: &Painter, caja: Rect, radio: f32, vaho: f32) {
    // El pedazo de la lámina que cae dentro del vidrio y arriba del agua, de 3 × 4.
    const DENTRO: Rect = Rect::from_min_max(pos2(0.19, 0.215), pos2(0.81, 0.748));
    if vaho <= 0. {
        return;
    }
    let t = Pincel::nuevo(p);
    velar(&t, caja, radio, vaho, Luz(Estilo::de(p.ctx()).c.noche));
    if let Some(v) = Vidrios::de(p.ctx()) {
        let (textura, parte) = v.imagen(Lamina::Vaho);
        t.recortada(textura, caja, radio, vaho * v.alfa, |q| {
            let q = (q - caja.min) / caja.size();
            parte.lerp_inside(DENTRO.lerp_inside(q).to_vec2())
        });
    }
}

/// Los pasos, como los enseña «Cómo jugar»: tres gotas con sus renglones.
fn pasos(t: &Pincel, caja: Rect, radio: f32, luz: Luz) {
    let (w, h) = (caja.width(), caja.height());
    let arriba = luz.color((0xffffff, 1.), (0xeaf7fd, 1.));
    let abajo = luz.color((0xdff3fb, 1.), (0xc3e3f0, 1.));
    t.caja(caja, radio, &[(0., arriba), (1., abajo)]);
    for (i, largo) in [0.40, 0.32, 0.37].into_iter().enumerate() {
        let y = caja.top() + h * (0.20 + 0.25 * i as f32);
        let centro = pos2(caja.left() + w * 0.24, y);
        let gota = Rect::from_center_size(centro, Vec2::splat(w * 0.25));
        let paradas = [
            (0., hex(0xeafaff)),
            (0.5, hex(0xa9e6fb)),
            (1., hex(0x6fcdf2)),
        ];
        t.caja(gota, w * 0.125, &paradas);
        let linea = con(hex(0x1478aa), 0.55);
        t.linea(gota, w * 0.125, (w * 0.012).max(0.8), linea);
        let desde = pos2(caja.left() + w * 0.45, y - w * 0.036);
        let renglon = Rect::from_min_size(desde, vec2(largo, 0.072) * w);
        t.lisa(renglon, w * 0.036, hex(0x8bb7cb));
    }
}
