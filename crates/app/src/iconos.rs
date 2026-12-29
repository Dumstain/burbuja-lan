//! Iconos propios, de trazo redondo, en una cuadrícula de 24.
//!
//! Se guardan como trazos y se convierten en una textura al tamaño exacto en píxeles, midiendo la distancia al trazo:
//! las puntas y las esquinas salen redondas y nítidas en cualquier densidad.
use eframe::egui::{
    Color32, ColorImage, Context, Id, Painter, Pos2, Rect, TextureHandle, TextureId,
    TextureOptions, Vec2, pos2, vec2,
};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

/// Grosor del trazo en la cuadrícula de 24.
pub const TRAZO: f32 = 1.9;

macro_rules! iconos {
    ($($nombre:ident = $trazos:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icono { $($nombre),* }
        impl Icono {
            pub const TODOS: &[Icono] = &[$(Icono::$nombre),*];
            fn trazos(self) -> &'static str {
                match self { $(Icono::$nombre => $trazos),* }
            }
        }
    };
}

// Órdenes: M mover, L línea, H y V líneas rectas, Q y C curvas, Z cerrar; O círculo (centro y radio), A arco (centro,
// radio y dos ángulos en grados), U arco unido a lo anterior, R caja redondeada (esquina, tamaño y radio), P punto (centro y radio, relleno).
iconos! {
    Puerta = "M13.2 3.8 H7.4 Q5 3.8 5 6.2 V17.8 Q5 20.2 7.4 20.2 H13.2 M10.6 12 H20.2 M16.8 8.6 L20.2 12 L16.8 15.4",
    Escudo = "M12 3.2 C14.2 4.7 16.5 5.5 19.2 5.7 V11.2 C19.2 15.7 16.3 19 12 20.9 C7.7 19 4.8 15.7 4.8 11.2 V5.7 C7.5 5.5 9.8 4.7 12 3.2 Z",
    Mando = "M8 6.8 H16 C19 6.8 20.5 9 21.2 12.8 C21.8 16 21 18 19.3 18 C17.5 18 16.9 15 15 15 H9 C7.1 15 6.5 18 4.7 18 C3 18 2.2 16 2.8 12.8 C3.5 9 5 6.8 8 6.8 Z M8.4 9.4 V12.4 M6.9 10.9 H9.9 P14.9 9.9 1.05 P17.1 11.9 1.05",
    Capsula = "A15.6 8.4 4.7 -135 45 U8.4 15.6 4.7 45 225 Z M8.7 8.7 L15.3 15.3",
    Atencion = "O12 12 8.8 M12 7.4 V12.8 P12 16.3 1.15",
    Mas = "M12 5 V19 M5 12 H19",
    Cerrar = "M6.6 6.6 L17.4 17.4 M17.4 6.6 L6.6 17.4",
    Minimizar = "M6 12 H18",
    Agrandar = "R6.4 6.4 11.2 11.2 3.2",
    Restaurar = "R5 8.6 10.4 10.4 3 M9.2 5.2 H15.8 Q18.8 5.2 18.8 8.2 V14.8",
    Copiar = "R8.6 8.6 11.6 11.6 3.2 M5.4 15.3 Q3.8 14.7 3.8 12.8 V7 Q3.8 3.8 7 3.8 H12.8 Q14.7 3.8 15.3 5.4",
    Palomita = "M5 12.8 L9.9 17.6 L19 7.2",
    Camara = "M8.1 6.7 L9.2 5 Q9.7 4.2 10.6 4.2 H13.4 Q14.3 4.2 14.8 5 L15.9 6.7 H17.8 Q21 6.7 21 9.9 V16.4 Q21 19.6 17.8 19.6 H6.2 Q3 19.6 3 16.4 V9.9 Q3 6.7 6.2 6.7 Z O12 12.9 3.6",
    Altavoz = "M11.6 5.6 V18.4 Q11.6 19.8 10.5 18.9 L6.9 15.9 H5 Q3 15.9 3 13.9 V10.1 Q3 8.1 5 8.1 H6.9 L10.5 5.1 Q11.6 4.2 11.6 5.6 Z A12 12 3.6 -48 48 A12 12 7.6 -48 48",
    Sol = "O12 12 4.1 M12 2.8 V4.6 M12 19.4 V21.2 M2.8 12 H4.6 M19.4 12 H21.2 M5.5 5.5 L6.76 6.76 M17.24 17.24 L18.5 18.5 M18.5 5.5 L17.24 6.76 M6.76 17.24 L5.5 18.5",
    Luna = "A11.6 12.4 8.4 11.67 265.63 U16.6 8 6.9 215.18 62.12 Z",
    Rayo = "M13.4 3.2 L5.4 13.5 H11.4 L10.6 20.8 L18.6 10.5 H12.6 Z",
    Faro = "M9.2 11 L7.6 20.4 H16.4 L14.8 11 M7.2 11 H16.8 M9.2 11 V7.4 Q12 2.6 14.8 7.4 V11 M5.8 7.2 L2.8 5.8 M18.2 7.2 L21.2 5.8",
    Persona = "O12 7.9 4.1 M4.4 20.2 C4.6 16.5 7.8 14.7 12 14.7 C16.2 14.7 19.4 16.5 19.6 20.2",
    Lapiz = "M14.9 5.3 Q16.7 3.5 18.6 5.4 Q20.5 7.3 18.7 9.1 L8.7 19.1 L4.2 19.8 L4.9 15.3 Z M12.9 7.3 L16.7 11.1",
    Basura = "M4.4 6.9 H19.6 M9.2 6.9 V5.6 Q9.2 3.8 11 3.8 H13 Q14.8 3.8 14.8 5.6 V6.9 M6.2 6.9 L6.95 17.8 Q7.1 20.2 9.5 20.2 H14.5 Q16.9 20.2 17.05 17.8 L17.8 6.9 M10.2 10.9 V16.2 M13.8 10.9 V16.2",
    Enlace = "M10.2 16.2 H7.2 U7.2 12 4.2 90 270 H10.2 M13.8 7.8 H16.8 U16.8 12 4.2 -90 90 H13.8 M8.6 12 H15.4",
    Jugar = "M7.8 6 Q7.8 3.6 9.9 4.8 L18.9 10.2 Q21 11.9 18.9 13.6 L9.9 19.2 Q7.8 20.4 7.8 18 Z",
    Dicho = "M12 4 C17 4 20.8 7.1 20.8 11.2 C20.8 15.3 17 18.4 12 18.4 C10.9 18.4 9.8 18.2 8.8 17.9 L4.6 20 L5.5 16.1 C4 14.8 3.2 13.1 3.2 11.2 C3.2 7.1 7 4 12 4 Z",
    Radar = "P12 12 1.7 A12 12 5.2 -46 46 A12 12 5.2 134 226 A12 12 9 -46 46 A12 12 9 134 226",
    Buscar = "O10.6 10.6 6.4 M15.4 15.4 L20.2 20.2",
    Ventana = "R3.4 4.6 17.2 14.8 3.4 M3.4 9.6 H20.6",
    Candado = "R4.8 10.6 14.4 9.8 3.2 M8 10.6 V7.6 U12 7.6 4 180 360 V10.6 P12 15.5 1.35",
    Girar = "A12 12 7.6 20 320 M18.2 3.3 V7.6 H13.9",
    Flecha = "M4.8 12 H19.2 M13.4 6.2 L19.2 12 L13.4 17.8",
    Aro = "O12 12 7.4",
    Casa = "M3.9 12 L12 4.6 L20.1 12 M6.4 10.2 V17.2 Q6.4 19.6 8.8 19.6 H15.2 Q17.6 19.6 17.6 17.2 V10.2",
    Volver = "M19.2 12 H4.8 M10.6 6.2 L4.8 12 L10.6 17.8",
    Abajo = "M12 4.8 V19.2 M6.2 13.4 L12 19.2 L17.8 13.4",
    Puntos = "P6 12 1.6 P12 12 1.6 P18 12 1.6",
    Bajar = "M12 3.8 V14.6 M7.4 10 L12 14.6 L16.6 10 M4.4 15.6 V16.6 Q4.4 19.8 7.6 19.8 H16.4 Q19.6 19.8 19.6 16.6 V15.6",
}

/// Tramos rectos y puntos rellenos que salen de los trazos.
#[derive(Default)]
struct Figura {
    tramos: Vec<[Vec2; 2]>,
    puntos: Vec<(Vec2, f32)>,
    inicio: Vec2,
    aqui: Vec2,
}

impl Figura {
    /// Los trazos son constantes de este archivo; una prueba comprueba que todos estén bien escritos.
    fn leer(trazos: &str) -> Figura {
        let mut ordenes: Vec<(char, Vec<f32>)> = vec![];
        for s in trazos.split_whitespace() {
            let numero = s.trim_start_matches(|c: char| c.is_ascii_uppercase());
            if let Some(l) = s.chars().next().filter(char::is_ascii_uppercase) {
                ordenes.push((l, vec![]));
            }
            if let (Some((_, n)), Ok(x)) = (ordenes.last_mut(), numero.parse()) {
                n.push(x);
            }
        }
        let mut f = Figura::default();
        for (letra, n) in ordenes {
            f.orden(letra, &n);
        }
        f
    }

    fn orden(&mut self, letra: char, n: &[f32]) {
        let p = |i: usize| vec2(n[i], n[i + 1]);
        let arco = |c: Vec2, r: f32, a: f32, b: f32| {
            move |t: f32| c + Vec2::angled((a + (b - a) * t).to_radians()) * r
        };
        match (letra, n.len()) {
            ('M', 2) => (self.inicio, self.aqui) = (p(0), p(0)),
            ('L', 2) => self.linea(p(0)),
            ('H', 1) => self.linea(vec2(n[0], self.aqui.y)),
            ('V', 1) => self.linea(vec2(self.aqui.x, n[0])),
            ('Q', 4) => {
                let (a, b, c) = (self.aqui, p(0), p(2));
                self.curva(|t| a * (1. - t) * (1. - t) + b * 2. * t * (1. - t) + c * t * t);
            }
            ('C', 6) => {
                let (a, b, c, d) = (self.aqui, p(0), p(2), p(4));
                self.curva(|t| {
                    let u = 1. - t;
                    a * u * u * u + b * 3. * u * u * t + c * 3. * u * t * t + d * t * t * t
                });
            }
            ('Z', 0) => self.linea(self.inicio),
            ('O', 3) => {
                self.aqui = p(0) + vec2(n[2], 0.);
                self.curva(arco(p(0), n[2], 0., 360.));
            }
            ('A', 5) => {
                let f = arco(p(0), n[2], n[3], n[4]);
                (self.inicio, self.aqui) = (f(0.), f(0.));
                self.curva(f);
            }
            ('U', 5) => {
                let f = arco(p(0), n[2], n[3], n[4]);
                self.linea(f(0.));
                self.curva(f);
            }
            ('R', 5) => {
                let (a, b, r) = (p(0), p(0) + p(2), n[4]);
                self.aqui = vec2(a.x + r, a.y);
                for (c, g) in [
                    (vec2(b.x - r, a.y + r), -90.),
                    (b - Vec2::splat(r), 0.),
                    (vec2(a.x + r, b.y - r), 90.),
                    (a + Vec2::splat(r), 180.),
                ] {
                    let f = arco(c, r, g, g + 90.);
                    self.linea(f(0.));
                    self.curva(f);
                }
            }
            ('P', 3) => self.puntos.push((p(0), n[2])),
            _ => debug_assert!(false, "orden de icono mal escrita: {letra} {n:?}"),
        }
    }

    fn linea(&mut self, hasta: Vec2) {
        self.tramos.push([self.aqui, hasta]);
        self.aqui = hasta;
    }

    fn curva(&mut self, f: impl Fn(f32) -> Vec2) {
        const PARTES: u32 = 28;
        for i in 1..=PARTES {
            self.linea(f(i as f32 / PARTES as f32));
        }
    }

    /// Distancia de un punto de la cuadrícula al borde del trazo; negativa por dentro.
    fn distancia(&self, p: Vec2, grosor: f32) -> f32 {
        let tramo = |[a, b]: [Vec2; 2]| {
            let (ab, ap) = (b - a, p - a);
            let t = if ab.length_sq() > 0. {
                (ap.dot(ab) / ab.length_sq()).clamp(0., 1.)
            } else {
                0.
            };
            (ap - ab * t).length() - grosor / 2.
        };
        let t = self
            .tramos
            .iter()
            .map(|&x| tramo(x))
            .fold(f32::MAX, f32::min);
        self.puntos
            .iter()
            .map(|&(c, r)| (p - c).length() - r)
            .fold(t, f32::min)
    }
}

/// Dibuja el icono en un cuadro de `lado` píxeles, blanco y con la transparencia que toca.
fn dibujar(icono: Icono, lado: usize, grosor: f32) -> ColorImage {
    static FIGURAS: OnceLock<HashMap<Icono, Figura>> = OnceLock::new();
    let figuras = FIGURAS.get_or_init(|| {
        Icono::TODOS
            .iter()
            .map(|&i| (i, Figura::leer(i.trazos())))
            .collect()
    });
    let escala = lado as f32 / 24.;
    let pixeles = (0..lado * lado).map(|i| {
        let p = vec2((i % lado) as f32 + 0.5, (i / lado) as f32 + 0.5) / escala;
        let cubre = figuras.get(&icono).map_or(0., |f| {
            (0.5 - f.distancia(p, grosor) * escala).clamp(0., 1.)
        });
        Color32::from_white_alpha((cubre * 255.).round() as u8)
    });
    ColorImage::new([lado, lado], pixeles.collect())
}

type Guardados = HashMap<(Icono, usize, u32), TextureHandle>;

/// Un icono en blanco, para teñirlo, en un cuadro de `px` píxeles.
pub fn textura(ctx: &Context, icono: Icono, px: usize, grosor: f32) -> TextureId {
    let clave = (icono, px, (grosor * 100.) as u32);
    let id = Id::unique("burbuja-iconos");
    let guardada = ctx.data(|d| {
        d.get_temp::<Arc<Guardados>>(id)
            .and_then(|m| m.get(&clave).map(TextureHandle::id))
    });
    guardada.unwrap_or_else(|| {
        let t = ctx.load_texture(
            format!("icono-{icono:?}-{px}"),
            dibujar(icono, px, grosor),
            TextureOptions::LINEAR,
        );
        let suya = t.id();
        ctx.data_mut(|d| {
            Arc::make_mut(d.get_temp_mut_or_default::<Arc<Guardados>>(id)).insert(clave, t)
        });
        suya
    })
}

/// Pinta el icono centrado en `centro`, en un cuadro de `lado` puntos. `grosor`, en la cuadrícula de 24: lo normal es [`TRAZO`].
pub fn pintar(
    pintor: &Painter,
    icono: Icono,
    centro: Pos2,
    lado: f32,
    grosor: f32,
    color: Color32,
) {
    let ppp = pintor.pixels_per_point();
    let px = ((lado * ppp).round() as usize).clamp(4, 512);
    // En la cuadrícula de píxeles, para que cada punto de la textura caiga en uno de la pantalla.
    let lado = px as f32 / ppp;
    let esquina = centro - Vec2::splat(lado / 2.);
    let esquina = pos2(
        (esquina.x * ppp).round() / ppp,
        (esquina.y * ppp).round() / ppp,
    );
    let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
    pintor.image(
        textura(pintor.ctx(), icono, px, grosor),
        Rect::from_min_size(esquina, Vec2::splat(lado)),
        uv,
        color,
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_bien_escritos_y_dentro_de_la_cuadricula() {
        for &i in Icono::TODOS {
            let f = Figura::leer(i.trazos());
            assert!(!f.tramos.is_empty() || !f.puntos.is_empty(), "{i:?} vacío");
            let puntos = f
                .tramos
                .iter()
                .flatten()
                .copied()
                .chain(f.puntos.iter().map(|p| p.0));
            for p in puntos {
                let m = TRAZO / 2.;
                assert!(
                    p.x >= 1. + m && p.x <= 23. - m && p.y >= 1. + m && p.y <= 23. - m,
                    "{i:?} se sale en {p:?}"
                );
            }
        }
    }

    #[test]
    fn el_trazo_tiene_el_grosor_pedido() {
        // El menos es una raya horizontal: su columna central suma, en píxeles, el grosor del trazo.
        for lado in [24usize, 29, 36, 58] {
            let img = dibujar(Icono::Minimizar, lado, TRAZO);
            let suma: f32 = (0..lado)
                .map(|y| img[(lado / 2, y)].a() as f32 / 255.)
                .sum();
            let espera = TRAZO * lado as f32 / 24.;
            assert!(
                (suma - espera).abs() < 0.05,
                "{lado}: {suma} en vez de {espera}"
            );
        }
    }

    #[test]
    fn la_orilla_del_cuadro_queda_limpia() {
        for &i in Icono::TODOS {
            let img = dibujar(i, 24, TRAZO);
            for k in 0..24 {
                for p in [(k, 0), (0, k), (k, 23), (23, k)] {
                    assert_eq!(img[p].a(), 0, "{i:?} toca la orilla en {p:?}");
                }
            }
        }
    }
}
