//! Los hilos de luz: que se lean de día y de noche, y que dejen leer los nombres por los que pasan.
use super::*;
use escena::Letrero;

/// Lo más que el hilo aclara y lo más que oscurece la imagen, en luz de 0 a 255.
fn lo_que_cambia_un_hilo(noche: f32, color: [f32; 3], trafico: f32) -> (f32, f32) {
    let (mut e, l) = nueva();
    e.quieta(true);
    e.noche(noche);
    e.poner(YO, en(0., -0.1, 0.06, 7.6));
    e.poner(1, en(-0.4, 0.05, 0.05, 8.));
    e.paso(0.1);
    let sin = foto(&mut e, &l);
    let hilo = Hilo {
        fuerza: 1.,
        trafico,
        color,
    };
    e.hilo(9, YO, 1, hilo);
    e.paso(0.1);
    let con = foto(&mut e, &l);
    let luz =
        |p: &image::Rgba<u8>| 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
    let cambios = sin.pixels().zip(con.pixels()).map(|(a, b)| luz(b) - luz(a));
    cambios.fold((0., 0.), |(mas, menos): (f32, f32), c| {
        (mas.max(c), menos.min(c))
    })
}

#[test]
fn el_hilo_directo_se_lee_de_dia_y_de_noche() {
    if lienzo::se_salta() {
        return;
    }
    let (_, oscurece) = lo_que_cambia_un_hilo(0., AGUA, 0.);
    assert!(
        oscurece < -70.,
        "de día va más hondo que el cielo: {oscurece}"
    );
    let (aclara, _) = lo_que_cambia_un_hilo(1., AGUA, 0.);
    assert!(aclara > 80., "de noche es luz: {aclara}");
}

#[test]
fn el_hilo_pasa_tenue_por_un_letrero() {
    if lienzo::se_salta() {
        return;
    }
    let caja = |x: u32, y: u32, aire: f32| {
        (x as f32 + 0.5 - 110.).abs() < 20. + aire && (y as f32 + 0.5 - 110.).abs() < 34. + aire
    };
    for noche in [0., 1.] {
        let (mut e, l) = nueva();
        e.quieta(true);
        e.noche(noche);
        e.poner(YO, en(0.4, -0.02, 0.05, 7.6));
        e.poner(1, en(-0.5, -0.02, 0.05, 8.));
        e.paso(0.1);
        let sin = foto(&mut e, &l);
        let hilo = Hilo {
            fuerza: 1.,
            trafico: 0.5,
            color: AGUA,
        };
        e.hilo(9, YO, 1, hilo);
        e.paso(0.);
        // Lo más que cambian dos fotos en un lugar.
        type Donde<'a> = &'a dyn Fn(u32, u32) -> bool;
        let cambia = |a: &image::RgbaImage, b: &image::RgbaImage, donde: Donde| {
            let pares = a.enumerate_pixels().zip(b.pixels());
            let ahi = pares.filter(|((x, y, _), _)| donde(*x, *y));
            let mas = ahi.flat_map(|((_, _, a), b)| a.0.into_iter().zip(b.0));
            mas.map(|(a, b)| a.abs_diff(b)).max().unwrap() as f32
        };
        let suelto = foto(&mut e, &l);
        let entero = cambia(&sin, &suelto, &|x, y| caja(x, y, 0.));
        assert!(entero > 60., "el hilo cruza por ahí");
        e.letreros([Letrero {
            centro: (110., 110.),
            medida: (40., 68.),
        }]);
        let con = foto(&mut e, &l);
        // Queda al 22 %: ni estorba ni desaparece. A 4 puntos ya es el de siempre.
        let queda = cambia(&sin, &con, &|x, y| caja(x, y, 0.)) / entero;
        assert!((0.15..0.3).contains(&queda), "noche {noche}: {queda}");
        let lejos = cambia(&suelto, &con, &|x, y| !caja(x, y, 4.5));
        assert!(lejos <= 1., "noche {noche}: {lejos}");
    }
}
