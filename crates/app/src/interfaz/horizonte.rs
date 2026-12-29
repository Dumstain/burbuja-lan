//! La portada de un juego que no trae imagen: un pedazo del mundo de Burbuja, visto por dentro de la burbuja grande.
use crate::{
    piezas::{Pincel, parada},
    tema::{Estilo, con, mezclar},
    vidrio::Vidrio,
};
use eframe::egui::{Color32, Painter, Pos2, Rect, Vec2, pos2, vec2};

/// Los colores del mundo que puede llevar un juego: azul cielo, turquesa, agua honda, verde hoja y, solo de noche, violeta de
/// aurora. Oscuros, para llevar letra blanca.
const TONOS: [Color32; 5] = [
    Color32::from_rgb(0x1a, 0x76, 0xb4),
    Color32::from_rgb(0x0b, 0x7d, 0x86),
    Color32::from_rgb(0x12, 0x55, 0x8a),
    Color32::from_rgb(0x3a, 0x7d, 0x2c),
    Color32::from_rgb(0x6a, 0x57, 0xbd),
];
const AURORA: usize = 4;

/// El color de un juego, de día y de noche. Sale de su nombre: siempre es el mismo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tono {
    dia: usize,
    noche: usize,
}
impl Tono {
    pub fn de(nombre: &str) -> Tono {
        Self::lejos_de(nombre, &[])
    }

    /// El suyo o, si ya lo lleva alguno de `vecinos`, el que sigue.
    fn lejos_de(nombre: &str, vecinos: &[Tono]) -> Tono {
        let h = revuelto(nombre);
        let sigue = |desde: usize, cuantos: usize, suyo: fn(&Tono) -> usize| {
            (0..cuantos)
                .map(|i| (desde + i) % cuantos)
                .find(|n| vecinos.iter().all(|v| suyo(v) != *n))
                .unwrap_or(desde)
        };
        let dia = sigue(h % AURORA, AURORA, |t| t.dia);
        let de_noche = if h / AURORA % 3 == 0 { AURORA } else { dia };
        Tono {
            dia,
            noche: sigue(de_noche, TONOS.len(), |t| t.noche),
        }
    }

    /// `noche`: de 0 a 1.
    pub fn color(self, noche: f32) -> Color32 {
        let en = |i: usize| TONOS.get(i).copied().unwrap_or(TONOS[0]);
        mezclar(en(self.dia), en(self.noche), noche)
    }
}

/// Los tonos de unos juegos puestos en fila: entre tres seguidos no se repite ninguno.
pub fn tonos<'a>(nombres: impl Iterator<Item = &'a str>) -> Vec<Tono> {
    let mut v: Vec<Tono> = vec![];
    for n in nombres {
        let cerca: Vec<Tono> = v.iter().rev().take(2).copied().collect();
        v.push(Tono::lejos_de(n, &cerca));
    }
    v
}

fn revuelto(nombre: &str) -> usize {
    let h = nombre.bytes().fold(0x811c_9dc5_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    });
    (h >> 8) as usize
}

/// A qué altura está el agua, de 0 arriba a 1 abajo.
const AGUA: f32 = 0.66;
/// Dónde flotan las burbujas y su radio, en anchos de la portada. Ninguna pasa por el centro: ahí va la letra o el icono.
const BURBUJAS: [[(f32, f32, f32); 3]; 3] = [
    [(0.80, 0.27, 0.095), (0.17, 0.74, 0.06), (0.88, 0.70, 0.035)],
    [(0.18, 0.30, 0.08), (0.83, 0.76, 0.075), (0.70, 0.17, 0.035)],
    [(0.84, 0.46, 0.06), (0.15, 0.22, 0.05), (0.24, 0.80, 0.09)],
];

/// Los destellos del sol en el agua: cuánto se corren de él y qué tan largos son, en anchos. Cada uno, más abajo.
const DESTELLOS: [(f32, f32); 4] = [(0., 0.34), (0.05, 0.16), (-0.06, 0.20), (0.02, 0.08)];
fn altura_destello(i: usize) -> f32 {
    let i = i as f32;
    AGUA + 0.025 + 0.028 * i + 0.012 * i * i
}
/// A qué altura está el centro de la burbuja grande, y su radio en anchos.
const GRANDE: (f32, f32) = (0.56, 0.81);
const LUNA: Color32 = Color32::from_rgb(0xa8, 0xec, 0xff);

/// Los colores de un pedazo de mundo, de arriba hacia abajo.
struct Luces {
    cielo: [Color32; 3],
    agua: [Color32; 2],
    /// El sol, o la luna, y su camino en el agua.
    luz: Color32,
}
impl Luces {
    fn de(color: Color32, noche: f32) -> Luces {
        let segun = |dia: Color32, de_noche: Color32| mezclar(dia, de_noche, noche);
        let (blanco, abismo) = (Color32::WHITE, Color32::from_rgb(0x05, 0x14, 0x2a));
        let bruma = Color32::from_rgb(0xdd, 0xf5, 0xfc);
        Luces {
            cielo: [
                segun(color, mezclar(abismo, color, 0.22)),
                segun(mezclar(color, blanco, 0.08), mezclar(abismo, color, 0.62)),
                segun(mezclar(color, bruma, 0.72), mezclar(color, LUNA, 0.22)),
            ],
            agua: [
                segun(mezclar(color, bruma, 0.38), mezclar(abismo, color, 0.62)),
                segun(mezclar(color, abismo, 0.22), mezclar(abismo, color, 0.14)),
            ],
            luz: segun(blanco, LUNA),
        }
    }
}
/// De qué lado sale el sol.
fn sol(h: usize) -> f32 {
    if h % 2 == 0 { 0.30 } else { 0.70 }
}

/// El mismo pedazo de mundo adentro de una cápsula: con mallas, para que gire con ella, y con el sol más grande, porque se ve
/// chico y detrás de un vidrio.
pub fn en_vidrio(t: &Pincel, caja: Rect, radio: f32, nombre: &str, color: Color32, noche: f32) {
    let h = revuelto(nombre);
    let blanco = |a| con(Color32::WHITE, a);
    let t = t.dentro(caja);
    let (ancho, alto) = (caja.width(), caja.height());
    let en = |x: f32, y: f32| caja.min + caja.size() * vec2(x, y);
    let Luces {
        cielo: [arriba, medio, abajo],
        agua: [orilla, fondo],
        luz,
    } = Luces::de(color, noche);
    let paradas = [
        (0., arriba),
        (0.44, medio),
        (AGUA, abajo),
        (AGUA + 0.001, orilla),
        (0.84, mezclar(orilla, fondo, 0.7)),
        (1., fondo),
    ];
    t.caja(caja, radio, &paradas);
    if noche > 0. {
        for (x, y, largo) in [(0.36, 0.20, 0.70), (0.72, 0.36, 0.55)] {
            let radios = vec2(ancho * largo * 0.8, alto * 0.13);
            t.destello(en(x, y), radios, con(luz, 0.30 * noche));
        }
    }
    let x = sol(h);
    let radios = vec2(0.46, 0.30) * ancho;
    t.destello(en(x, AGUA), radios, con(luz, 0.9 - 0.45 * noche));
    let filo = Rect::from_center_size(en(0.5, AGUA), vec2(ancho, 1.));
    t.lisa(filo, 0., con(luz, 0.55));
    for (i, (corre, largo)) in DESTELLOS.into_iter().enumerate() {
        let fuerza = con(luz, 0.8 - 0.14 * i as f32);
        let radios = vec2(ancho * largo * 0.7, 2.6);
        t.destello(en(x + corre, altura_destello(i)), radios, fuerza);
    }
    for (bx, by, r) in BURBUJAS[h / 2 % BURBUJAS.len()] {
        let (centro, r) = (en(bx, by), r * ancho);
        let toda = Rect::from_center_size(centro, Vec2::splat(2. * r));
        let paradas = [(0., blanco(0.42)), (0.4, blanco(0.12)), (1., blanco(0.34))];
        t.caja(toda, r, &paradas);
        t.linea(toda, r, (ancho * 0.010).max(0.7), blanco(0.8));
        let chispa = centro + vec2(-0.34, -0.40) * r;
        let lado = Rect::from_center_size(chispa, Vec2::splat(2. * (r * 0.15).max(0.6)));
        t.lisa(lado, lado.width() / 2., blanco(0.95));
    }
    // La burbuja grande, solo en lo que cabe: su luz de arriba y su canto en las dos esquinas.
    let (centro, r) = (en(0.5, GRANDE.0), GRANDE.1 * ancho);
    let luces = [(0., blanco(0.42)), (0.20, blanco(0.12)), (0.40, blanco(0.))];
    let alto_de = |k: f32| centro.y - r + 2. * r * k;
    let toca = (centro.y - caja.top()).min(r) / r;
    let sale = (0.5 / GRANDE.1).acos();
    let mut derecha: Vec<_> = (0..=6)
        .map(|i| {
            let a = toca.asin() + (sale - toca.asin()) * i as f32 / 6.;
            (centro + vec2(a.cos(), -a.sin()) * r, Vec2::RIGHT)
        })
        .collect();
    derecha.extend([0.20, 0.40].map(|k| (pos2(caja.right(), alto_de(k)), Vec2::RIGHT)));
    t.silueta(&derecha, centro.x, |q| {
        parada(&luces, (q.y - centro.y + r) / (2. * r))
    });
    let grados = |a: f32| a.to_degrees();
    let (a, b) = (grados(toca.asin()) - 1., grados(sale) + 1.);
    for tramo in [[-b, -a], [a - 180., b - 180.]] {
        t.arco(centro, r, tramo, 1.2, blanco(0.42));
    }
}

/// Pinta el horizonte en `caja`: cielo, agua, la luz sobre ella, dos o tres burbujas y el canto de la burbuja grande.
pub fn pintar(p: &Painter, e: &Estilo, caja: Rect, radio: f32, nombre: &str, tono: Tono) {
    let (h, noche) = (revuelto(nombre), e.c.noche);
    let color = tono.color(noche);
    let blanco = Color32::WHITE;
    let Luces {
        cielo: [alto, medio, bajo],
        agua: [orilla, fondo],
        luz,
    } = Luces::de(color, noche);
    let mut p = p.with_clip_rect(p.clip_rect().intersect(caja));
    let en = |x: f32, y: f32| caja.min + caja.size() * vec2(x, y);
    let v = &e.vidriera;

    Vidrio {
        paradas: [
            (0., orilla),
            (AGUA, orilla),
            (0.84, mezclar(orilla, fondo, 0.7)),
            (1., fondo),
        ],
        ..Vidrio::liso(radio, orilla)
    }
    .pintar(&p, v, caja);

    let todo = p.clip_rect();
    p.set_clip_rect(todo.intersect(Rect::from_min_max(caja.min, en(1., AGUA))));
    Vidrio {
        paradas: [(0., alto), (0.44, medio), (AGUA, bajo), (1., bajo)],
        ..Vidrio::liso(radio, alto)
    }
    .pintar(&p, v, caja);
    if noche > 0. {
        cielo_de_noche(&p, e, caja, mezclar(color, LUNA, 0.35), h);
    }
    p.set_clip_rect(todo);

    // El sol, o la luna, asomado en el horizonte, y su camino en el agua.
    let x = sol(h);
    let ancho = caja.width();
    let brilla = |x: f32, y: f32, mide: Vec2, vago: f32, fuerza: f32| {
        let nucleo = Rect::from_center_size(en(x, y), mide);
        Vidrio::bruma(mide.y / 2., vago, con(luz, fuerza)).pintar(&p, v, nucleo);
    };
    brilla(
        x,
        AGUA,
        vec2(ancho * 0.34, 3.),
        ancho * 0.30,
        0.75 - 0.35 * noche,
    );
    let filo = Rect::from_center_size(en(0.5, AGUA), vec2(ancho, 1.));
    p.rect_filled(filo, 0., con(luz, 0.55));
    // Destellos sueltos, cada vez más cortos y tenues: parejos parecerían renglones.
    for (i, (corre, largo)) in DESTELLOS.into_iter().enumerate() {
        let fuerza = 0.7 - 0.14 * i as f32;
        let mide = vec2(ancho * largo, 1.);
        brilla(x + corre, altura_destello(i), mide, 4., fuerza);
    }

    for (bx, by, r) in BURBUJAS[h / 2 % BURBUJAS.len()] {
        burbuja(&p, e, en(bx, by), r * ancho, color);
    }

    // Todo se ve desde adentro de la burbuja grande: su canto cruza las esquinas y la luz le entra por arriba.
    let grande = Rect::from_center_size(en(0.5, GRANDE.0), Vec2::splat(ancho * 2. * GRANDE.1));
    Vidrio {
        paradas: [
            (0., con(blanco, 0.42)),
            (0.20, con(blanco, 0.12)),
            (0.40, con(blanco, 0.)),
            (1., con(blanco, 0.)),
        ],
        filo: (1.5, con(blanco, 0.42)),
        ..Vidrio::liso(grande.width() / 2., Color32::TRANSPARENT)
    }
    .pintar(&p, v, grande);
}

/// Dos cintas de aurora y unas cuantas estrellas.
fn cielo_de_noche(p: &Painter, e: &Estilo, caja: Rect, color: Color32, h: usize) {
    let noche = e.c.noche;
    let (ancho, alto) = (caja.width(), caja.height());
    for (x, y, largo) in [(0.36, 0.20, 0.70), (0.72, 0.36, 0.55)] {
        let centro = caja.min + caja.size() * vec2(x, y);
        let nucleo = Rect::from_center_size(centro, vec2(ancho * largo, alto * 0.02));
        Vidrio::bruma(alto * 0.01, alto * 0.13, con(color, 0.55 * noche)).pintar(
            p,
            &e.vidriera,
            nucleo,
        );
    }
    for i in 0..7usize {
        let suelto = |k: usize| ((h + i * 37) * k % 101) as f32 / 101.;
        let donde = caja.min + caja.size() * vec2(suelto(17), suelto(29) * 0.5);
        let r = 0.6 + 0.5 * suelto(41);
        p.circle_filled(donde, r, con(Color32::WHITE, 0.75 * noche));
    }
}

fn burbuja(p: &Painter, e: &Estilo, centro: Pos2, r: f32, color: Color32) {
    let blanco = |a| con(Color32::WHITE, a);
    Vidrio {
        paradas: [
            (0., blanco(0.40)),
            (0.35, blanco(0.12)),
            (0.70, blanco(0.06)),
            (1., blanco(0.34)),
        ],
        filo: (1.2, blanco(0.8)),
        luz: con(mezclar(color, Color32::WHITE, 0.6), 0.6),
        reflejo: 0.9,
        ..Vidrio::liso(r, Color32::TRANSPARENT)
    }
    .pintar(
        p,
        &e.vidriera,
        Rect::from_center_size(centro, Vec2::splat(2. * r)),
    );
    let chispa = centro + vec2(-0.34, -0.40) * r;
    p.circle_filled(pos2(chispa.x, chispa.y), (r * 0.13).max(0.8), blanco(0.95));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tres_seguidos_nunca_llevan_el_mismo_tono_y_el_violeta_es_de_noche() {
        let nombres: Vec<String> = (0..300).map(|n| format!("Juego {}", n * 7 % 90)).collect();
        let v = tonos(nombres.iter().map(String::as_str));
        for t in v.windows(3) {
            let [a, b, c] = [t[0], t[1], t[2]];
            assert!(a.dia != b.dia && b.dia != c.dia && a.dia != c.dia, "{t:?}");
            assert!(
                a.noche != b.noche && b.noche != c.noche && a.noche != c.noche,
                "{t:?}"
            );
        }
        assert!(v.iter().all(|t| t.dia < AURORA));
        assert!(v.iter().any(|t| t.noche == AURORA));
        // Solo, siempre es el mismo.
        assert_eq!(Tono::de("Cometa"), Tono::de("Cometa"));
        assert!((0..AURORA).all(|i| v.iter().any(|t| t.dia == i)));
    }

    #[test]
    fn todos_los_tonos_llevan_letra_blanca() {
        for c in TONOS {
            let luz = |v: u8| ((v as f32 / 255. + 0.055) / 1.055).powf(2.4);
            let luz = 0.2126 * luz(c.r()) + 0.7152 * luz(c.g()) + 0.0722 * luz(c.b());
            let contraste = 1.05 / (luz + 0.05);
            assert!(contraste >= 4.5, "{c:?}: {contraste}");
        }
    }
}
