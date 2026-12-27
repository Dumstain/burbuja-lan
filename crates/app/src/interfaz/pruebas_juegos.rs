//! La repisa de juegos: de qué color sale la portada que no trae imagen.
use super::*;
use eframe::egui::Color32;
use std::collections::BTreeMap;

const JUEGOS: [&str; 12] = [
    "Ajedrez de Hielo",
    "Batalla de Globos",
    "Canicas",
    "Circuito del Sol",
    "Dragones y Drones",
    "El Último Tren",
    "Estrellas",
    "Fábrica de Nubes",
    "Fuego Lento",
    "Globos",
    "Guerra de Almohadas",
    "Hangar 9",
];

/// Mis juegos, ninguno con imagen; `usados`: los que ya jugué, del más viejo al más nuevo.
fn con_juegos(usados: &[&str]) -> Mesa {
    let mut m = Mesa::nueva("casa");
    let mut e = (*m.motor.estado()).clone();
    let muestra = e.juegos[0].clone();
    let suyo = |nombre: &&str| comun::api::Juego {
        id: nombre.to_lowercase(),
        nombre: (*nombre).into(),
        imagen: None,
        capsula: None,
        usado: (usados.iter().position(|u| u == nombre)).map(|n| 1_700_000_000 + n as u64),
        ..muestra.clone()
    };
    e.juegos = JUEGOS.iter().map(suyo).collect();
    m.con_estado(e);
    m
}

impl Mesa {
    /// El color de fondo de una portada que empieza en ese punto.
    fn tono_en(&self, esquina: Pos2) -> Color32 {
        let suya = self.formas.iter().find_map(|s| match s {
            Shape::Rect(r) if r.blur_width == 0. && r.rect.min.distance(esquina) < 0.5 => {
                Some(r.fill)
            }
            _ => None,
        });
        suya.expect("no hay portada ahí")
    }

    /// El de cada juego a la vista en la repisa.
    fn tonos(&self) -> BTreeMap<String, Color32> {
        let fichas = self.leido.iter().filter(|n| JUEGOS.contains(&&*n.1));
        fichas
            .map(|n| (n.1.clone(), self.tono_en(n.2.min)))
            .collect()
    }
}

#[test]
fn ni_buscar_ni_jugar_cambia_el_tono_de_una_portada() {
    let repisa = |m: &mut Mesa, busca: &str| {
        m.i.abrir(&m.ctx.clone(), Hoja::Juegos);
        m.i.memoria.juegos.buscar = busca.into();
        m.pasar(1.);
        m.tonos()
    };
    let mut m = con_juegos(&[]);
    let todos = repisa(&mut m, "");
    assert_eq!(todos.len(), JUEGOS.len());
    let distintos: std::collections::BTreeSet<_> = todos.values().map(|c| c.to_array()).collect();
    assert_eq!(distintos.len(), 4, "de día hay cuatro tonos");
    for (busca, cuantos) in [("glob", 2), ("a", 8), ("hangar", 1), ("estrellas", 1)] {
        let hallados = repisa(&mut m, busca);
        assert_eq!(hallados.len(), cuantos, "«{busca}»");
        for (nombre, tono) in hallados {
            assert_eq!(tono, todos[&nombre], "«{nombre}» al buscar «{busca}»");
        }
    }
    // Lo último que se jugó va primero, con el color de siempre.
    let mut m = con_juegos(&["Hangar 9", "Canicas", "Globos"]);
    assert_eq!(repisa(&mut m, ""), todos);
    // Y en su propia hoja.
    for nombre in JUEGOS {
        m.i.memoria.juegos.elegido = Some(nombre.to_lowercase());
        m.i.abrir(&m.ctx.clone(), Hoja::UnJuego);
        m.pasar(1.);
        let portada = m.formas.iter().find_map(|s| match s {
            Shape::Rect(r) if r.rect.size() == vec2(132., 176.) && r.blur_width == 0. => {
                Some(r.fill)
            }
            _ => None,
        });
        assert_eq!(portada, Some(todos[nombre]), "{nombre}");
    }
}
