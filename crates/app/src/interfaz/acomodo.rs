//! Dónde caben las palabras y las tarjetas sobre la escena sin tapar lo que importa.
use crate::piezas::PICO;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

#[derive(Clone, Copy, Debug)]
pub enum Forma {
    Circulo(Pos2, f32),
    Caja(Rect),
}

impl Forma {
    /// Lo que ocupa a lo ancho entre dos alturas.
    fn franja(&self, y0: f32, y1: f32) -> Option<(f32, f32)> {
        match *self {
            Forma::Circulo(c, r) => {
                let dy = (y0 - c.y).max(c.y - y1).max(0.);
                let medio = (r * r - dy * dy).max(0.).sqrt();
                (dy < r).then_some((c.x - medio, c.x + medio))
            }
            Forma::Caja(b) => (y1 > b.top() && y0 < b.bottom()).then_some((b.left(), b.right())),
        }
    }

    fn contiene(&self, p: Pos2) -> bool {
        match *self {
            Forma::Circulo(c, r) => c.distance_sq(p) < r * r,
            Forma::Caja(b) => b.contains(p),
        }
    }

    fn toca(&self, caja: Rect) -> bool {
        match *self {
            // La orilla del cristal es casi pura luz: rozarla no es taparlo.
            Forma::Circulo(c, r) => caja.distance_to_pos(c) < r * 0.95,
            Forma::Caja(b) => b.intersects(caja),
        }
    }

    /// Qué parte suya tapa `caja`, de 0 a 1.
    fn parte(&self, caja: Rect) -> f32 {
        const N: usize = 9;
        let entera = match *self {
            Forma::Circulo(c, r) => Rect::from_center_size(c, Vec2::splat(2. * r)),
            Forma::Caja(b) => b,
        };
        let t = |k: usize| (k as f32 + 0.5) / N as f32;
        let puntos = (0..N * N).map(|k| entera.min + entera.size() * vec2(t(k % N), t(k / N)));
        let (mut suyos, mut tapados) = (0, 0);
        for p in puntos.filter(|p| self.contiene(*p)) {
            suyos += 1;
            tapados += caja.contains(p) as u32;
        }
        tapados as f32 / suyos.max(1) as f32
    }
}

/// Algo que una tarjeta no debería tapar.
#[derive(Clone, Copy, Debug)]
pub struct Estorbo {
    forma: Forma,
    /// Lo que cuesta tocarlo apenas.
    roce: f32,
    /// Lo que cuesta, además, taparlo entero.
    peso: f32,
}

impl Estorbo {
    pub fn nuevo(forma: Forma, roce: f32, peso: f32) -> Self {
        Estorbo { forma, roce, peso }
    }

    fn cuesta(&self, caja: Rect) -> f32 {
        if !self.forma.toca(caja) {
            return 0.;
        }
        self.roce + self.peso * self.forma.parte(caja)
    }
}

/// El hueco alrededor de `x` entre las alturas `y0` y `y1`.
pub fn hueco(formas: &[Forma], ventana: Rect, x: f32, y0: f32, y1: f32) -> (f32, f32) {
    const AIRE: f32 = 6.;
    let (mut izq, mut der) = (ventana.left() + 10., ventana.right() - 10.);
    for (a, b) in formas.iter().filter_map(|f| f.franja(y0, y1)) {
        if (a + b) / 2. <= x {
            izq = izq.max(b + AIRE);
        } else {
            der = der.min(a - AIRE);
        }
    }
    (izq, der)
}

/// Una tarjeta acomodada.
#[derive(Clone, Copy, Debug)]
pub struct Puesta {
    pub caja: Rect,
    /// A dónde apunta su pico.
    pub punta: Pos2,
    /// Cuánto estorba: menos es mejor.
    pub malo: f32,
}

/// Los lugares para una tarjeta de `medida` junto a la burbuja en `centro`.
pub fn lugares(
    medida: Vec2,
    centro: Pos2,
    radio: f32,
    ventana: Rect,
    estorba: &[Estorbo],
) -> Vec<Puesta> {
    let lejos = radio + PICO + 6.;
    let medio = medida / 2.;
    let mut todos = vec![];
    let mut probar = |lugar: Pos2, punta: Pos2, castigo: f32| {
        let max = (ventana.max - medio).max(ventana.min + medio);
        let c = lugar.clamp(ventana.min + medio, max);
        let caja = Rect::from_center_size(c, medida);
        let malo = castigo + (c - lugar).length() * 0.004 + tapado(caja, estorba);
        todos.push(Puesta { caja, punta, malo });
    };
    // Debajo es lo natural; de lado o arriba, solo si debajo estorba. Corrida hacia afuera sin que el pico se despegue: en los
    // tres últimos ya no sale justo de donde está su cara, y solo valen si en los demás tapa algo.
    let vuelo = (medio.x - 40.).max(0.);
    for i in -11i32..=11 {
        let dx = vuelo * i as f32 / 8.;
        let chueca = if i.abs() > 8 { 0.05 } else { 0. };
        let pena = 0.002 * dx.abs() / vuelo.max(1.) + chueca;
        let abajo = pos2(centro.x, centro.y + radio + 4.);
        probar(centro + vec2(dx, lejos + medio.y), abajo, pena);
        let arriba = pos2(centro.x, centro.y - radio - 4.);
        probar(centro + vec2(dx, -lejos - medio.y), arriba, pena + 0.12);
    }
    let vuelo = (medio.y - 40.).max(0.);
    for signo in [-1f32, 1.] {
        for i in -2..=2 {
            let dy = vuelo * i as f32 / 2.;
            let punta = pos2(centro.x + signo * (radio + 4.), centro.y);
            let lugar = centro + vec2(signo * (lejos + medio.x), dy);
            probar(lugar, punta, 0.06 + 0.002 * (i as f32).abs());
        }
    }
    todos
}

/// Elige un lugar para cada tarjeta, viéndolas juntas: la primera cede el suyo si así la segunda no tapa a nadie.
fn elegir(mut listas: Vec<Vec<Puesta>>) -> Vec<Puesta> {
    /// Con más, las que siguen se conforman con lo que quede: probar todo crece demasiado rápido.
    const JUNTAS: usize = 3;
    const OPCIONES: usize = 18;
    for l in &mut listas {
        l.sort_by(|a, b| a.malo.total_cmp(&b.malo));
    }
    let choca = |puestas: &[Puesta], p: &Puesta| -> f32 {
        let juntas = |o: &&Puesta| o.caja.expand(8.).intersects(p.caja);
        let parte = |o: &Puesta| 20. + 30. * Forma::Caja(o.caja).parte(p.caja);
        puestas.iter().filter(juntas).map(parte).sum()
    };
    let n = listas.len().min(JUNTAS);
    let mut mejor = (f32::INFINITY, vec![]);
    let mut pila = vec![(0f32, Vec::<Puesta>::new())];
    while let Some((suma, puestas)) = pila.pop() {
        if suma >= mejor.0 {
            continue;
        }
        if puestas.len() == n {
            mejor = (suma, puestas);
            continue;
        }
        // Al revés: la pila saca primero la última, y conviene empezar por la mejor.
        for p in listas[puestas.len()].iter().take(OPCIONES).rev() {
            let total = suma + p.malo + choca(&puestas, p);
            let mut con_ella = puestas.clone();
            con_ella.push(*p);
            pila.push((total, con_ella));
        }
    }
    let mut puestas = mejor.1;
    for l in listas.iter().skip(n) {
        let costo = |p: &Puesta| p.malo + choca(&puestas, p);
        let suya = l.iter().min_by(|a, b| costo(a).total_cmp(&costo(b)));
        puestas.extend(suya.copied());
    }
    puestas
}

/// Lo más que una tarjeta puede estorbar si hay otra que contestar antes: tapar a quien duerme.
const TOPE: f32 = 2.6;
/// Lo que cuesta tocar algo que ninguna tarjeta debe tocar mientras pueda esperar.
pub const PROHIBIDO: f32 = TOPE + 0.1;

/// Elige un lugar para cada tarjeta y deja sin él a las que taparían a alguien, mientras quede otra que contestar.
pub fn las_que_caben(listas: Vec<Vec<Puesta>>) -> Vec<Option<Puesta>> {
    let mut quedan: Vec<usize> = (0..listas.len()).collect();
    loop {
        let puestas = elegir(quedan.iter().map(|i| listas[*i].clone()).collect());
        let malo = |k: &usize| puestas[*k].malo;
        let peor = (0..puestas.len()).max_by(|a, b| malo(a).total_cmp(&malo(b)));
        match peor {
            Some(k) if puestas.len() > 1 && malo(&k) > TOPE => {
                quedan.remove(k);
            }
            _ => {
                let suya = |i| puestas.get(quedan.iter().position(|q| *q == i)?).copied();
                return (0..listas.len()).map(suya).collect();
            }
        }
    }
}

fn tapado(caja: Rect, estorba: &[Estorbo]) -> f32 {
    estorba.iter().map(|e| e.cuesta(caja)).sum()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const VENTANA: Rect = Rect {
        min: pos2(0., 0.),
        max: pos2(1180., 760.),
    };

    #[test]
    fn el_hueco_llega_hasta_los_vecinos() {
        let formas = [
            Forma::Circulo(pos2(100., 100.), 50.),
            Forma::Caja(Rect::from_min_max(pos2(300., 90.), pos2(400., 130.))),
            Forma::Circulo(pos2(200., 400.), 50.),
        ];
        // A la altura del centro del círculo estorba entero; cerca de su orilla, casi nada.
        assert_eq!(hueco(&formas, VENTANA, 200., 95., 105.), (156., 294.));
        let (izq, _) = hueco(&formas, VENTANA, 200., 145., 160.);
        assert!((100. ..130.).contains(&izq), "{izq}");
        assert_eq!(hueco(&formas, VENTANA, 200., 200., 220.), (10., 1170.));
    }

    #[test]
    fn la_tarjeta_no_tapa_mi_burbuja_y_cuelga_junto_a_la_suya() {
        let yo = Estorbo::nuevo(Forma::Circulo(pos2(590., 340.), 125.), 0.2, 6.);
        for (x, y) in [(345., 291.), (840., 322.), (434., 145.), (762., 155.)] {
            let c = pos2(x, y);
            let l = lugares(vec2(300., 126.), c, 81., VENTANA, &[yo]);
            let Puesta { caja, punta, .. } = elegir(vec![l])[0];
            assert!(VENTANA.contains_rect(caja));
            assert_eq!(yo.cuesta(caja), 0., "{caja:?} toca mi burbuja");
            assert!(caja.distance_to_pos(c) < 81. + PICO + 30., "{caja:?}");
            assert!((punta.distance(c) - 85.).abs() < 0.1);
        }
    }

    #[test]
    fn en_una_esquina_se_queda_dentro() {
        let l = lugares(vec2(300., 126.), pos2(1175., 755.), 50., VENTANA, &[]);
        assert!(l.iter().all(|p| VENTANA.contains_rect(p.caja)));
    }

    #[test]
    fn si_no_caben_todas_unas_esperan_pero_siempre_queda_una() {
        let puesta = |x: f32, malo| Puesta {
            caja: Rect::from_min_size(pos2(x, 100.), vec2(200., 100.)),
            punta: Pos2::ZERO,
            malo,
        };
        let cuales = |l: Vec<Vec<Puesta>>| -> Vec<bool> {
            las_que_caben(l).iter().map(Option::is_some).collect()
        };
        let (bien, mal, peor) = (puesta(0., 0.1), puesta(300., 3.), puesta(600., 5.));
        assert_eq!(
            cuales(vec![vec![mal], vec![bien], vec![peor]]),
            [false, true, false]
        );
        assert_eq!(cuales(vec![vec![mal], vec![peor]]), [true, false]);
        assert_eq!(cuales(vec![vec![peor]]), [true]);
        assert!(cuales(vec![]).is_empty());
    }

    #[test]
    fn la_que_solo_cabe_tocando_a_alguien_espera_su_turno() {
        // Tres que llaman junto a una burbuja grande que no llama: quien esté rodeado no cuelga la suya.
        let vecina = Estorbo::nuevo(Forma::Circulo(pos2(345., 292.), 115.), PROHIBIDO, 7.);
        let yo = Estorbo::nuevo(Forma::Circulo(pos2(595., 340.), 125.), PROHIBIDO, 14.);
        let otra = Estorbo::nuevo(Forma::Circulo(pos2(760., 158.), 55.), PROHIBIDO, 7.);
        let zona = Rect::from_min_max(pos2(14., 68.), pos2(1166., 640.));
        let rodeada = lugares(
            vec2(300., 180.),
            pos2(437., 147.),
            65.,
            zona,
            &[vecina, yo, otra],
        );
        let libre = lugares(vec2(206., 236.), pos2(840., 326.), 83., zona, &[yo, otra]);
        let puestas = las_que_caben(vec![rodeada.clone(), libre]);
        assert!(puestas[0].is_none());
        let caja = puestas[1].expect("la otra cabe").caja;
        assert_eq!(yo.cuesta(caja) + otra.cuesta(caja), 0.);
        assert!(
            las_que_caben(vec![rodeada])[0].is_some(),
            "sola, cuelga donde menos estorbe"
        );
    }

    #[test]
    fn muchas_tarjetas_no_se_enciman() {
        let centros = [
            (345., 291.),
            (434., 145.),
            (840., 322.),
            (190., 480.),
            (1000., 500.),
        ];
        let listas = centros.map(|(x, y)| lugares(vec2(206., 150.), pos2(x, y), 50., VENTANA, &[]));
        let puestas = elegir(listas.to_vec());
        assert_eq!(puestas.len(), 5);
        for (i, a) in puestas.iter().enumerate() {
            for b in &puestas[i + 1..] {
                assert!(!a.caja.intersects(b.caja), "{a:?} {b:?}");
            }
        }
        assert!(elegir(vec![]).is_empty());
    }
}
