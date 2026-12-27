use escena::{Escena, Zona};
use lienzo::Lienzo;

const LADO: u32 = 64;

/// La luz media de lo que se ve, de 0 a 255.
fn luz(e: &mut Escena, l: &Lienzo) -> f32 {
    l.enlazar();
    let zona = Zona {
        x: 0,
        y: 0,
        ancho: LADO as i32,
        alto: LADO as i32,
    };
    e.pintar(l.gl(), zona);
    let foto = l.leer();
    let suma: u32 = foto
        .pixels()
        .flat_map(|p| &p.0[..3])
        .map(|c| u32::from(*c))
        .sum();
    suma as f32 / (LADO * LADO * 3) as f32
}

#[test]
fn si_abre_de_noche_nunca_es_de_dia() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(LADO, LADO).unwrap();
    let mut e = Escena::nueva(l.gl(), l.cabecera()).unwrap();
    e.ventana(LADO as f32, LADO as f32);
    e.noche(0.);
    let dia = luz(&mut e, &l);
    e.noche(1.);
    let al_abrir = luz(&mut e, &l);
    for _ in 0..600 {
        e.paso(1. / 60.);
    }
    let noche = luz(&mut e, &l);
    assert!(dia - noche > 40., "{dia} {noche}");
    assert!((al_abrir - noche).abs() < 6., "{al_abrir} {noche}");
    // Ya abierta, el cambio es suave.
    e.noche(0.);
    e.paso(1. / 60.);
    let cambia = luz(&mut e, &l);
    assert!(cambia - noche < (dia - noche) / 4., "{cambia}");
    e.destruir(l.gl());
}
