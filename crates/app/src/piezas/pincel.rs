//! Dibujo con mallas, para lo que se acuesta o se desvanece entero, como una cápsula que vuela a mi burbuja: el vidrio de
//! `crate::vidrio` no gira. No lleva sombreador propio, y lo seguido que comparte textura va en una sola malla.
mod tinta;

pub(super) use tinta::{TINTA, cambiar_tinta, dibujar_tinta};

use super::{Imagen, estampa::recorte};
use crate::{
    iconos::{self, Icono},
    letra::ajuste_optico,
    tema::{con, mezclar},
};
use eframe::egui::{
    Color32, Galley, Mesh, Painter, Pos2, Rect, Shape, TextureId, Vec2,
    emath::Rot2,
    epaint::{TextShape, Vertex},
    lerp, pos2, vec2,
};
use std::{
    cell::{RefCell, RefMut},
    f32::consts::PI,
    rc::Rc,
    sync::Arc,
};
use tinta::{AIRE, LADO, LISO, tinta};

/// Girar alrededor de un punto y luego correr.
#[derive(Clone, Copy, Debug)]
pub struct Postura {
    giro: Rot2,
    corre: Vec2,
}
impl Postura {
    const QUIETA: Postura = Postura {
        giro: Rot2::IDENTITY,
        corre: Vec2::ZERO,
    };
    /// `grados`, en el sentido del reloj.
    pub fn nueva(eje: Pos2, grados: f32, corre: Vec2) -> Postura {
        let (giro, eje) = (Rot2::from_angle(grados.to_radians()), eje.to_vec2());
        Postura {
            giro,
            corre: eje + corre - giro * eje,
        }
    }
    pub fn lleva(&self, q: Pos2) -> Pos2 {
        (self.giro * q.to_vec2() + self.corre).to_pos2()
    }
    /// De dónde salió lo que quedó en `q`.
    pub fn trae(&self, q: Pos2) -> Pos2 {
        (self.giro.inverse() * (q.to_vec2() - self.corre)).to_pos2()
    }
    fn despues_de(&self, antes: &Postura) -> Postura {
        Postura {
            giro: self.giro * antes.giro,
            corre: self.giro * antes.corre + self.corre,
        }
    }
}

/// Un punto de la orilla de una figura y hacia dónde le queda afuera.
type Borde = (Pos2, Vec2);

/// Cómo es una franja: si se cierra sobre sí misma, y si va llena por dentro.
#[derive(Clone, Copy, PartialEq)]
enum Forma {
    Abierta,
    Cerrada,
    Llena,
}

/// Lo que lleva pintado un pincel y todavía no manda.
struct Junta {
    p: Painter,
    malla: RefCell<Mesh>,
}
impl Junta {
    fn mandar(&self) {
        let malla = self.malla.take();
        if !malla.is_empty() {
            self.p.add(Shape::mesh(malla));
        }
    }
}
impl Drop for Junta {
    fn drop(&mut self) {
        self.mandar();
    }
}

/// Lo que pinta sale al soltarlo, junto: entre tanto, lo que no se haga con él va con su [`Pincel::pintor`].
#[derive(Clone)]
pub struct Pincel {
    junta: Rc<Junta>,
    p: Painter,
    postura: Postura,
    /// Las luces no pintan fuera de aquí.
    limite: Rect,
    /// Su textura y qué parte de ella es.
    tinta: (TextureId, Rect),
    /// Medio píxel, en puntos: lo que se difumina cada orilla.
    medio: f32,
}

impl Pincel {
    pub fn nuevo(p: &Painter) -> Pincel {
        // El alfa se pone punto por punto: no todos los de una malla llevan el mismo.
        let mut lleno = p.clone();
        lleno.set_opacity(1.);
        Pincel {
            junta: Rc::new(Junta {
                p: lleno,
                malla: RefCell::default(),
            }),
            postura: Postura::QUIETA,
            limite: Rect::EVERYTHING,
            tinta: tinta(p.ctx()),
            medio: 0.5 / p.pixels_per_point(),
            p: p.clone(),
        }
    }
    pub fn tenue(mut self, alfa: f32) -> Pincel {
        self.p.multiply_opacity(alfa);
        self
    }
    /// Todo lo que pinte después va en esa postura.
    pub fn en(&self, postura: Postura) -> Pincel {
        Pincel {
            postura: self.postura.despues_de(&postura),
            ..self.clone()
        }
    }
    pub fn dentro(&self, limite: Rect) -> Pincel {
        Pincel {
            limite,
            ..self.clone()
        }
    }
    /// Para pintar otra cosa encima de lo que ya va.
    pub fn pintor(&self) -> &Painter {
        self.junta.mandar();
        &self.p
    }

    // --- Luces ---

    /// Una luz o una sombra difusa, redonda u ovalada.
    pub fn mancha(&self, centro: Pos2, radios: Vec2, color: Color32) {
        self.difusa(0., centro, radios, color);
    }
    /// Como [`Pincel::mancha`], con el centro más encendido: el sol en el agua.
    pub fn destello(&self, centro: Pos2, radios: Vec2, color: Color32) {
        self.difusa(1., centro, radios, color);
    }
    fn difusa(&self, cual: f32, centro: Pos2, radios: Vec2, color: Color32) {
        let toda = Rect::from_center_size(centro, radios * 2.);
        let caja = toda.intersect(self.limite);
        if !caja.is_positive() {
            return;
        }
        let uv = |q: Pos2| {
            let q = (q - toda.min) / toda.size();
            self.en_tinta((cual + q.x) / 2., q.y * LADO as f32 / TINTA[1] as f32)
        };
        let parte = Rect::from_min_max(uv(caja.min), uv(caja.max));
        self.malla(self.tinta.0).caja(caja, parte, color);
    }

    // --- Imágenes ---

    /// Esa parte de la textura, estirada a la caja.
    pub fn imagen(&self, (textura, parte): (TextureId, Rect), caja: Rect, alfa: f32) {
        let blanco = con(Color32::WHITE, alfa);
        self.malla(textura).caja(caja, parte, blanco);
    }
    /// Llena la caja redondeada sin deformarse: lo que sobra se recorta parejo.
    pub fn estampa(&self, caja: Rect, radio: f32, (textura, mide): Imagen) {
        let parte = recorte(mide, caja.size());
        let uv = |q: Pos2| parte.min + (q - caja.min) / caja.size() * parte.size();
        self.recortada(textura, caja, radio, 1., uv);
    }
    /// Lo que cae dentro de la caja redondeada. `uv` dice qué punto de la imagen va en cada lugar.
    pub fn recortada(
        &self,
        textura: TextureId,
        caja: Rect,
        radio: f32,
        alfa: f32,
        uv: impl Fn(Pos2) -> Pos2,
    ) {
        let blanco = con(Color32::WHITE, alfa);
        let lado = self.lado(caja, radio, &[]);
        self.pareja(textura, &lado, caja.center().x, |_| blanco, uv);
    }

    // --- Figuras ---

    /// Una caja redondeada con un degradado de arriba (0) hacia abajo (1).
    pub fn caja(&self, caja: Rect, radio: f32, paradas: &[(f32, Color32)]) {
        let lado = self.lado(caja, radio, paradas);
        let color = |q: Pos2| parada(paradas, (q.y - caja.top()) / caja.height());
        self.tenida(&lado, caja.center().x, color);
    }
    pub fn lisa(&self, caja: Rect, radio: f32, color: Color32) {
        self.caja(caja, radio, &[(0., color)]);
    }
    /// Las orillas de los lados, más oscuras: así se ve lo que está detrás de una pared curva.
    pub fn canto(&self, caja: Rect, radio: f32, color: Color32) {
        let uv = |q: Pos2| {
            let x = ((q.x - caja.left()) / caja.width()).clamp(0., 1.);
            let x = AIRE as f32 + 0.5 + x * (LADO - 1) as f32;
            self.en_tinta(x / TINTA[0] as f32, LISO.y)
        };
        let lado = self.lado(caja, radio, &[]);
        self.pareja(self.tinta.0, &lado, caja.center().x, |_| color, uv);
    }
    /// Una línea sobre la orilla de la caja, mitad por dentro y mitad por fuera.
    pub fn linea(&self, caja: Rect, radio: f32, ancho: f32, color: Color32) {
        let vuelta = vuelta(&self.lado(caja, radio, &[]), caja.center().x);
        self.franja(&vuelta, Forma::Cerrada, &self.raya(ancho, color));
    }
    /// La sombra de una caja, como en CSS.
    pub fn sombra(&self, caja: Rect, radio: f32, cae: f32, desenfoque: f32, color: Color32) {
        let caja = caja.translate(vec2(0., cae));
        let radio = radio_de_sombra(radio, desenfoque);
        // Tan difusa, le bastan pocos puntos.
        let vago = Pincel {
            medio: desenfoque / 6.,
            ..self.clone()
        };
        let vuelta = vuelta(&vago.lado(caja, radio, &[]), caja.center().x);
        self.difuminar(&vuelta, desenfoque.min(radio), desenfoque, color);
    }
    /// La de una figura sin entrantes, dada por sus esquinas en el sentido del reloj. Ella misma tapa lo que cae debajo.
    pub fn sombra_de(&self, puntos: &[Pos2], cae: f32, desenfoque: f32, color: Color32) {
        let bajan: Vec<Pos2> = puntos.iter().map(|q| *q + vec2(0., cae)).collect();
        self.difuminar(&borde_de(&bajan), cae, desenfoque, color);
    }
    /// Se desvanece hacia afuera de una orilla. `dentro`, desde qué tan adentro ya va pareja.
    fn difuminar(&self, orilla: &[Borde], dentro: f32, desenfoque: f32, color: Color32) {
        let sigma = desenfoque / 2.;
        let mut aros: Vec<(f32, Color32)> = [-dentro, -dentro / 2.]
            .into_iter()
            .chain([0., 0.5, 1., 1.5, 2.1].map(|k| k * sigma))
            .map(|d| (d, color.gamma_multiply(cubre(d, sigma))))
            .collect();
        aros.push((3. * sigma, NADA));
        self.franja(orilla, Forma::Llena, &aros);
    }
    /// Un círculo hecho de aros: a qué distancia del centro va cada color. El último es la orilla.
    pub fn circulo(&self, centro: Pos2, aros: &[(f32, Color32)]) {
        let Some((&(radio, color), dentro)) = aros.split_last() else {
            return;
        };
        let n = 4 * self.partes(radio);
        let vuelta: Vec<Borde> = (0..n)
            .map(|i| (centro, Vec2::angled(2. * PI * i as f32 / n as f32)))
            .collect();
        let mut aros = dentro.to_vec();
        aros.extend([(radio - self.medio, color), (radio + self.medio, NADA)]);
        self.franja(&vuelta, Forma::Cerrada, &aros);
    }
    /// Un círculo liso con su línea, mitad por dentro y mitad por fuera.
    pub fn disco(&self, centro: Pos2, radio: f32, color: Color32, (ancho, linea): (f32, Color32)) {
        let borde = radio - ancho / 2.;
        let aros = [
            (0., color),
            ((borde - self.medio).max(0.), color),
            ((borde + self.medio).max(0.), linea),
            (radio + ancho / 2., linea),
        ];
        self.circulo(centro, &aros);
    }
    /// Una figura igual a los dos lados de `x`, dada por su orilla derecha de arriba hacia abajo.
    pub fn silueta(&self, derecha: &[Borde], x: f32, color: impl Fn(Pos2) -> Color32) {
        self.tenida(derecha, x, color);
    }
    /// Una figura sin entrantes, dada por sus esquinas en el sentido del reloj, con un color por punto.
    pub fn figura(&self, puntos: &[Pos2], color: impl Fn(Pos2) -> Color32) {
        let (orilla, d, liso) = (borde_de(puntos), self.medio, self.liso());
        let mut m = self.malla(self.tinta.0);
        for &(q, n) in &orilla {
            for (sale, c) in [(-d, color(q)), (d, NADA)] {
                m.punto(q + n * sale, liso, c);
            }
        }
        let n = orilla.len() as u32;
        for i in 0..n {
            let sigue = (i + 1) % n;
            m.cuadro([2 * i, 2 * i + 1, 2 * sigue, 2 * sigue + 1]);
        }
        m.abanico(n, 2);
    }
    pub fn linea_de(&self, puntos: &[Pos2], ancho: f32, color: Color32) {
        self.franja(&borde_de(puntos), Forma::Cerrada, &self.raya(ancho, color));
    }
    /// Un trazo con las puntas redondas, hecho de aros: a qué distancia de su centro va cada color.
    pub fn trazo(&self, puntos: &[Pos2], aros: &[(f32, Color32)]) {
        let n = puntos.len();
        if n < 2 {
            return;
        }
        let normal = |i: usize| {
            let (a, b) = (puntos[i.saturating_sub(1)], puntos[(i + 1).min(n - 1)]);
            (b - a).normalized().rot90()
        };
        let punta = |q: Pos2, desde: Vec2| {
            let k = 2 * self.partes(aros.last().map_or(0., |a| a.0));
            (0..=k).map(move |i| (q, Rot2::from_angle(PI * i as f32 / k as f32) * desde))
        };
        let ida = (1..n - 1).map(|i| (puntos[i], normal(i)));
        let regreso = (1..n - 1).rev().map(|i| (puntos[i], -normal(i)));
        let orilla: Vec<Borde> = ida
            .chain(punta(puntos[n - 1], normal(n - 1)))
            .chain(regreso)
            .chain(punta(puntos[0], -normal(0)))
            .collect();
        self.franja(&orilla, Forma::Cerrada, aros);
    }
    /// Un pedazo de circunferencia, de un ángulo a otro en grados.
    pub fn arco(&self, centro: Pos2, radio: f32, [a, b]: [f32; 2], ancho: f32, color: Color32) {
        const PARTES: u32 = 8;
        let orilla: Vec<Borde> = (0..=PARTES)
            .map(|i| {
                let v = Vec2::angled(lerp(a..=b, i as f32 / PARTES as f32).to_radians());
                (centro + v * radio, v)
            })
            .collect();
        self.franja(&orilla, Forma::Abierta, &self.raya(ancho, color));
    }
    /// Un texto con sus mayúsculas centradas en `centro`.
    pub fn letra(&self, centro: Pos2, g: &Arc<Galley>, talla: f32, color: Color32) {
        let esquina = centro - g.size() / 2. + vec2(0., ajuste_optico(talla));
        let texto = TextShape::new(self.postura.lleva(esquina), g.clone(), color);
        let texto = texto.with_override_text_color(color);
        self.pintor()
            .add(texto.with_angle(self.postura.giro.angle()));
    }
    /// Se arma de ocho en ocho píxeles: mientras crece no hace falta uno nuevo en cada cuadro.
    pub fn icono(&self, icono: Icono, centro: Pos2, lado: f32, grosor: f32, color: Color32) {
        let px = (lado / (2. * self.medio) / 8.).ceil().clamp(1., 64.) as usize * 8;
        let textura = iconos::textura(self.p.ctx(), icono, px, grosor);
        let caja = Rect::from_center_size(centro, Vec2::splat(lado));
        self.malla(textura).caja(caja, ENTERA, color);
    }

    // --- Mallas ---

    /// De la tinta, medida de 0 a 1, a su textura.
    fn en_tinta(&self, x: f32, y: f32) -> Pos2 {
        self.tinta.1.lerp_inside(vec2(x, y))
    }
    fn liso(&self) -> Pos2 {
        self.en_tinta(LISO.x, LISO.y)
    }

    /// Donde se pinta lo que sigue: en la misma malla, si es de la misma textura.
    fn malla(&self, textura: TextureId) -> Trozo<'_> {
        if self.junta.malla.borrow().texture_id != textura {
            self.junta.mandar();
            self.junta.malla.borrow_mut().texture_id = textura;
        }
        let malla = self.junta.malla.borrow_mut();
        Trozo {
            primero: malla.vertices.len() as u32,
            malla,
            postura: self.postura,
            alfa: self.p.opacity(),
        }
    }

    /// En cuántos tramos se parte un cuarto de círculo para que no se le vean las esquinas.
    fn partes(&self, radio: f32) -> u32 {
        let pixeles = (radio / (2. * self.medio)).max(0.3);
        (PI / 4. / (1. - 0.12 / pixeles).acos()).ceil().max(2.) as u32
    }

    /// El lado derecho de una caja redondeada, de arriba hacia abajo, con un punto a la altura de cada parada.
    fn lado(&self, caja: Rect, radio: f32, paradas: &[(f32, Color32)]) -> Vec<Borde> {
        // Con menos de medio píxel, la orilla suave se cruzaría consigo misma en cada esquina.
        let radio = radio.min(caja.size().min_elem() / 2.).max(self.medio);
        let dentro = caja.shrink(radio);
        let alturas = paradas.iter().map(|(k, _)| caja.top() + caja.height() * k);
        let n = self.partes(radio);
        let esquina = |centro: Pos2, desde: f32| {
            let hasta = desde + PI / 2.;
            let suyas = (alturas.clone().map(|y| (y - centro.y) / radio))
                .filter(|s| s.abs() < 1.)
                .map(f32::asin)
                .filter(|a| *a > desde && *a < hasta);
            let mut angulos: Vec<f32> = (0..=n)
                .map(|i| lerp(desde..=hasta, i as f32 / n as f32))
                .chain(suyas)
                .collect();
            angulos.sort_by(f32::total_cmp);
            angulos.into_iter().map(move |a| {
                let v = Vec2::angled(a);
                (centro + v * radio, v)
            })
        };
        let rectas = (alturas.clone())
            .filter(|y| *y > dentro.top() && *y < dentro.bottom())
            .map(|y| (pos2(caja.right(), y), Vec2::RIGHT));
        esquina(dentro.right_top(), -PI / 2.)
            .chain(rectas)
            .chain(esquina(dentro.right_bottom(), 0.))
            .collect()
    }

    fn tenida(&self, derecha: &[Borde], x: f32, color: impl Fn(Pos2) -> Color32) {
        let liso = self.liso();
        self.pareja(self.tinta.0, derecha, x, color, |_| liso);
    }
    /// Llena una figura igual a los dos lados de `x`, dada por su orilla derecha de arriba hacia abajo.
    fn pareja(
        &self,
        textura: TextureId,
        derecha: &[Borde],
        x: f32,
        color: impl Fn(Pos2) -> Color32,
        uv: impl Fn(Pos2) -> Pos2,
    ) {
        let d = self.medio;
        let mut m = self.malla(textura);
        for &(q, n) in derecha {
            for (lado, sale) in [(-1., d), (-1., -d), (1., -d), (1., d)] {
                let a = q + n * sale;
                let a = pos2(x + (a.x - x) * lado, a.y);
                let c = if sale < 0. { color(a) } else { NADA };
                m.punto(a, uv(a), c);
            }
        }
        // La orilla de arriba; entre una fila y otra, lo de en medio y sus dos orillas; y la orilla de abajo.
        let u = 4 * (derecha.len() as u32 - 1);
        m.cuadro([0, 3, 1, 2]);
        for a in (0..u).step_by(4) {
            for k in a..a + 3 {
                m.cuadro([k, k + 1, k + 4, k + 5]);
            }
        }
        m.cuadro([u, u + 3, u + 1, u + 2]);
    }

    /// Una franja que sigue una orilla. Cada aro: a qué distancia va, negativa por dentro, y su color.
    fn franja(&self, orilla: &[Borde], forma: Forma, aros: &[(f32, Color32)]) {
        let (mut m, liso) = (self.malla(self.tinta.0), self.liso());
        for &(q, n) in orilla {
            for &(lejos, c) in aros {
                m.punto(q + n * lejos, liso, c);
            }
        }
        let (filas, k) = (orilla.len() as u32, aros.len() as u32);
        for i in 0..filas - (forma == Forma::Abierta) as u32 {
            let (a, b) = (i * k, (i + 1) % filas * k);
            for j in 0..k - 1 {
                m.cuadro([a + j, a + j + 1, b + j, b + j + 1]);
            }
        }
        if forma == Forma::Llena {
            m.abanico(filas, k);
        }
    }

    /// Los aros de una línea con orillas suaves. Una más delgada que un píxel se pinta más tenue.
    fn raya(&self, ancho: f32, color: Color32) -> [(f32, Color32); 4] {
        let (d, a) = (self.medio, ancho / 2.);
        let lleno = (a - d).max(0.);
        let color = color.gamma_multiply((ancho / (a + d + lleno)).min(1.));
        [
            (-a - d, NADA),
            (-lleno, color),
            (lleno, color),
            (a + d, NADA),
        ]
    }
}

const NADA: Color32 = Color32::TRANSPARENT;
/// Una textura entera.
pub const ENTERA: Rect = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));

/// Una figura que se está armando dentro de una malla. Sus puntos se cuentan desde el primero que puso.
struct Trozo<'a> {
    malla: RefMut<'a, Mesh>,
    primero: u32,
    postura: Postura,
    alfa: f32,
}
impl Trozo<'_> {
    fn punto(&mut self, pos: Pos2, uv: Pos2, color: Color32) {
        let (pos, color) = (self.postura.lleva(pos), color.gamma_multiply(self.alfa));
        self.malla.vertices.push(Vertex { pos, uv, color });
    }
    fn triangulo(&mut self, a: u32, b: u32, c: u32) {
        let i = self.primero;
        self.malla.add_triangle(i + a, i + b, i + c);
    }
    fn cuadro(&mut self, [a, b, c, d]: [u32; 4]) {
        self.triangulo(a, b, c);
        self.triangulo(c, b, d);
    }
    /// Lo de adentro de una vuelta sin entrantes: `n` puntos, uno cada `paso`.
    fn abanico(&mut self, n: u32, paso: u32) {
        for i in 1..n - 1 {
            self.triangulo(0, i * paso, (i + 1) * paso);
        }
    }
    fn caja(mut self, caja: Rect, uv: Rect, color: Color32) {
        self.punto(caja.left_top(), uv.left_top(), color);
        self.punto(caja.right_top(), uv.right_top(), color);
        self.punto(caja.left_bottom(), uv.left_bottom(), color);
        self.punto(caja.right_bottom(), uv.right_bottom(), color);
        self.cuadro([0, 1, 2, 3]);
    }
}

/// La vuelta completa a una figura pareja, a partir de su lado derecho.
fn vuelta(derecha: &[Borde], x: f32) -> Vec<Borde> {
    let espejo = |(q, n): &Borde| (pos2(2. * x - q.x, q.y), vec2(-n.x, n.y));
    (derecha.iter().copied())
        .chain(derecha.iter().rev().map(espejo))
        .collect()
}

/// Una figura sin entrantes dada por sus esquinas en el sentido del reloj, cada una con su radio.
pub fn redondeada(esquinas: &[(Pos2, f32)]) -> Vec<Pos2> {
    let n = esquinas.len();
    let una = |i: usize| {
        let (a, (b, radio), c) = (
            esquinas[(i + n - 1) % n].0,
            esquinas[i],
            esquinas[(i + 1) % n].0,
        );
        let (u, v) = (afuera(a, b), afuera(b, c));
        let centro = b - (u + v) * radio / (1. + u.dot(v));
        let partes = if radio > 0. { 5 } else { 0 };
        (0..=partes).map(move |k| {
            let k = k as f32 / partes.max(1) as f32;
            centro + (u * (1. - k) + v * k).normalized() * radio
        })
    };
    (0..n).flat_map(una).collect()
}

/// Hacia dónde queda afuera al ir de un punto al que sigue.
fn afuera(a: Pos2, b: Pos2) -> Vec2 {
    (b - a).normalized().rot90()
}

fn borde_de(puntos: &[Pos2]) -> Vec<Borde> {
    let n = puntos.len();
    (0..n)
        .map(|i| {
            let (a, b, c) = (puntos[(i + n - 1) % n], puntos[i], puntos[(i + 1) % n]);
            let v = afuera(a, b) + afuera(b, c);
            // Para que los dos lados de la esquina queden a la misma distancia.
            (b, v * 2. / v.length_sq().max(0.5))
        })
        .collect()
}

/// Difusa, una esquina pierde más que un lado: se ve más redonda.
pub fn radio_de_sombra(radio: f32, desenfoque: f32) -> f32 {
    radio.hypot(0.8 * desenfoque)
}

/// Cuánto cubre una sombra a `d` puntos de su orilla, como en `vidrio.frag`.
fn cubre(d: f32, sigma: f32) -> f32 {
    let x = d / (sigma * std::f32::consts::SQRT_2);
    let a = x.abs();
    let s = 1. + (0.278393 + (0.230389 + 0.078108 * a * a) * a) * a;
    let mitad = 0.5 / s.powi(4);
    if x > 0. { mitad } else { 1. - mitad }
}

/// El color a la altura `y` de un degradado.
pub fn parada(paradas: &[(f32, Color32)], y: f32) -> Color32 {
    let i = paradas.partition_point(|(k, _)| *k <= y);
    match (i.checked_sub(1).map(|i| paradas[i]), paradas.get(i)) {
        (Some((a, desde)), Some((b, hasta))) => mezclar(desde, *hasta, (y - a) / (b - a)),
        (Some((_, c)), None) | (None, Some(&(_, c))) => c,
        (None, None) => NADA,
    }
}
