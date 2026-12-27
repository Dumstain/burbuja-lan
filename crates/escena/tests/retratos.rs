//! La foto dentro del vidrio: se ve como es, y la de quien duerme se apaga sin perder su color.
use escena::{Escena, Poner, YO, Zona};
use glow::HasContext as _;
use lienzo::Lienzo;

const LADO: u32 = 240;

/// Una burbuja con una foto de un solo color. Contesta el color medio alrededor de (x, y), que van de -1 a 1 dentro de ella.
fn retrato(noche: f32, brillo: f32, rgb: [u8; 3]) -> impl Fn(f32, f32) -> [f32; 3] {
    let l = Lienzo::nuevo(LADO, LADO).unwrap();
    let mut e = Escena::nueva(l.gl(), l.cabecera()).unwrap();
    e.ventana(LADO as f32, LADO as f32);
    e.quieta(true);
    e.noche(noche);
    let yo = Poner {
        lugar: Some((0., 0.1)),
        radio: Some(0.12),
        prof: Some(8.),
        brillo: Some(brillo),
        ..Default::default()
    };
    e.poner(YO, yo);
    let [r, g, b] = rgb;
    let pixeles = [r, g, b, 255].repeat(64 * 64);
    e.foto(l.gl(), YO, Some((&pixeles, 64)));
    e.paso(0.1);
    l.enlazar();
    let toda = Zona {
        x: 0,
        y: 0,
        ancho: LADO as i32,
        alto: LADO as i32,
    };
    e.pintar(l.gl(), toda);
    assert_eq!(unsafe { l.gl().get_error() }, glow::NO_ERROR);
    let i = l.leer();
    let d = e.lugar(YO).unwrap();
    move |x, y| {
        let (x, y) = ((d.x + x * d.r) as u32, (d.y + y * d.r) as u32);
        let mut suma = [0.; 3];
        for (a, b) in (0..49).map(|n| (n % 7, n / 7)) {
            let p = i.get_pixel(x + a - 3, y + b - 3);
            for (s, v) in suma.iter_mut().zip(p.0) {
                *s += v as f32 / 49.;
            }
        }
        suma
    }
}

/// Cuánto se distinguen una foto roja y una verde igual de claras: lo que queda de color, sin contar el del fondo.
fn viveza(noche: f32, brillo: f32) -> f32 {
    let roja = retrato(noche, brillo, [200, 50, 50])(0., 0.1);
    let verde = retrato(noche, brillo, [50, 132, 50])(0., 0.1);
    (roja[0] - verde[0]).abs() + (roja[1] - verde[1]).abs()
}

#[test]
fn quien_duerme_se_apaga_sin_perder_su_color() {
    if lienzo::se_salta() {
        return;
    }
    for noche in [0., 1.] {
        let queda = viveza(noche, 0.) / viveza(noche, 1.);
        assert!((0.12..0.5).contains(&queda), "noche {noche}: {queda}");
    }
}

/// Una foto negra deja ver lo que haya detrás en la medida en que sea transparente.
#[test]
fn la_foto_de_quien_duerme_no_se_transparenta() {
    if lienzo::se_salta() {
        return;
    }
    let negra = retrato(0., 0., [0, 0, 0])(0., 0.1);
    let luz = negra.iter().sum::<f32>() / 3.;
    assert!(
        luz < 0.25 * 200.,
        "de día se ve el cielo a través: {negra:?}"
    );
}

#[test]
fn el_reflejo_no_tapa_la_cara() {
    if lienzo::se_salta() {
        return;
    }
    for noche in [0., 1.] {
        let color = retrato(noche, 1., [10, 10, 10]);
        let arriba = (0..49).map(|n| ((n % 7) as f32 * 0.07 - 0.6, (n / 7) as f32 * 0.07 - 0.6));
        let mas = arriba.map(|(x, y)| color(x, y)[0]).fold(0., f32::max);
        assert!(mas < 85., "noche {noche}: {mas}");
    }
}
