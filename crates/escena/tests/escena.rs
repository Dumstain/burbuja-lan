use escena::{AGUA, AMBAR, Calidad, Escena, Hilo, Poner, YO, Zona};
use glow::HasContext as _;
use lienzo::Lienzo;

#[path = "escena/hilos.rs"]
mod hilos;

const ANCHO: u32 = 320;
const ALTO: u32 = 200;
const TODA: Zona = Zona {
    x: 0,
    y: 0,
    ancho: ANCHO as i32,
    alto: ALTO as i32,
};

fn nueva() -> (Escena, Lienzo) {
    let l = Lienzo::nuevo(ANCHO, ALTO).unwrap();
    let mut e = Escena::nueva(l.gl(), l.cabecera()).unwrap();
    e.ventana(ANCHO as f32, ALTO as f32);
    (e, l)
}

fn en(x: f32, y: f32, radio: f32, prof: f32) -> Poner {
    Poner {
        lugar: Some((x, y)),
        radio: Some(radio),
        prof: Some(prof),
        ..Default::default()
    }
}

fn dormida(x: f32, y: f32, prof: f32) -> Poner {
    Poner {
        brillo: Some(0.),
        ..en(x, y, 0.033, prof)
    }
}

fn pasos(e: &mut Escena, segundos: f32, cuadro: f32) {
    for _ in 0..(segundos / cuadro).round() as u32 {
        e.paso(cuadro);
    }
}

fn foto(e: &mut Escena, l: &Lienzo) -> image::RgbaImage {
    l.enlazar();
    e.pintar(l.gl(), TODA);
    assert_eq!(unsafe { l.gl().get_error() }, glow::NO_ERROR);
    l.leer()
}

fn distintos(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    a.pixels()
        .zip(b.pixels())
        .filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 6))
        .count()
}

/// Una vida corta con de todo: abrir, hilos, arrastrar, golpear y reventar.
fn vida(cuadro: f32) -> (Escena, Lienzo) {
    let (mut e, l) = nueva();
    e.poner(YO, en(0., 0.03, 0.12, 8.));
    e.poner(
        1,
        Poner {
            membrana: Some(true),
            aro: Some((AGUA, 1.)),
            ..en(-0.235, 0.085, 0.062, 10.)
        },
    );
    e.poner(2, dormida(-0.205, -0.128, 13.));
    pasos(&mut e, 1., cuadro);
    e.abrir();
    e.anillo(1.);
    e.noche(1.);
    e.hilo(
        9,
        YO,
        1,
        Hilo {
            fuerza: 1.,
            trafico: 0.5,
            color: AMBAR,
        },
    );
    pasos(&mut e, 1.5, cuadro);
    e.golpear(-0.8, 0.5);
    e.tomar(1, 200., 60.);
    e.raton(300., 20.);
    pasos(&mut e, 0.5, cuadro);
    e.soltar(1);
    e.reventar();
    pasos(&mut e, 0.5, cuadro);
    (e, l)
}

#[test]
fn lo_mismo_da_siempre_lo_mismo() {
    if lienzo::se_salta() {
        return;
    }
    let (mut a, la) = vida(1. / 60.);
    let (mut b, lb) = vida(1. / 60.);
    assert!(
        foto(&mut a, &la) == foto(&mut b, &lb),
        "dos vidas iguales deben pintar exactamente lo mismo"
    );
}

#[test]
fn se_mueve_igual_a_cualquier_ritmo() {
    if lienzo::se_salta() {
        return;
    }
    let (a, _la) = vida(1. / 60.);
    let (b, _lb) = vida(1. / 20.);
    let (c, _lc) = vida(1. / 120.);
    for clave in [YO, 1, 2] {
        let p = a.lugar(clave).unwrap();
        for otra in [&b, &c] {
            let q = otra.lugar(clave).unwrap();
            assert!(
                (p.x - q.x).hypot(p.y - q.y) < 1.5 && (p.r - q.r).abs() < 1.,
                "{clave}: {p:?} y {q:?}"
            );
        }
    }
}

#[test]
fn pantalla_y_escena_van_y_vuelven() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, _l) = nueva();
    let (x, y) = e.a_ventana(0., 0.);
    assert_eq!((x, y), (160., 100.));
    let p = e.a_escena(37., 151.);
    let v = e.a_ventana(p.0, p.1);
    assert!((v.0 - 37.).abs() < 1e-3 && (v.1 - 151.).abs() < 1e-3);
    assert!(e.a_escena(160., 0.).1 > 0.36, "arriba es positivo");

    e.quieta(true);
    e.poner(5, en(0.2, 0.1, 0.05, 9.));
    e.poner(6, en(0.24, 0.1, 0.05, 9.));
    let l = e.lugar(5).unwrap();
    assert_eq!(e.tocada(l.x - 2., l.y), Some(5));
    assert_eq!(
        e.tocada(e.lugar(6).unwrap().x + 2., l.y),
        Some(6),
        "encimadas, gana la más centrada"
    );
    assert_eq!(e.tocada(2., 2.), None);
    assert!(e.lugar(77).is_none());

    assert!(e.dentro(160., 95.), "cerrada, cuenta donde estaría");
    assert!(!e.dentro(160., 20.));
    e.abrir();
    assert!(e.dentro(160., 20.));
    assert!((e.membrana().r - 0.292 / escena::TAN * 100.).abs() < 0.5);
}

#[test]
fn quieta_llega_de_inmediato_y_no_flota() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, _l) = nueva();
    e.quieta(true);
    e.poner(1, en(0.2, 0.1, 0.05, 9.));
    e.poner(2, dormida(-0.2, -0.128, 13.));
    e.raton(300., 10.);
    let (a, b) = (e.lugar(1).unwrap(), e.lugar(2).unwrap());
    let esperado = e.a_ventana(0.2, 0.1);
    assert_eq!((a.x, a.y, a.alfa), (esperado.0, esperado.1, 1.));
    pasos(&mut e, 2., 1. / 30.);
    assert_eq!((a.x, a.y), (e.lugar(1).unwrap().x, e.lugar(1).unwrap().y));
    assert_eq!((b.x, b.y), (e.lugar(2).unwrap().x, e.lugar(2).unwrap().y));
    e.abrir();
    assert_eq!(e.abierta(), 1.);
    e.reventar();
    assert_eq!(e.abierta(), 0.);
    e.quitar(1);
    assert!(e.lugar(1).is_none());
}

#[test]
fn quitar_borra_y_volver_a_poner_rescata() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, _l) = nueva();
    e.poner(1, en(0.2, 0.1, 0.05, 9.));
    e.poner(2, en(-0.2, 0.1, 0.05, 9.));
    pasos(&mut e, 2., 1. / 60.);
    e.quitar(1);
    e.quitar(2);
    let l = e.lugar(1).unwrap();
    assert_eq!(e.tocada(l.x, l.y), None, "la que se va ya no se toca");
    pasos(&mut e, 0.2, 1. / 60.);
    e.poner(2, Poner::default());
    pasos(&mut e, 3., 1. / 60.);
    assert!(e.lugar(1).is_none());
    let l = e.lugar(2).unwrap();
    assert!(
        l.alfa > 0.99 && (l.r - 0.05 / escena::TAN * 100.).abs() < 0.3,
        "{l:?}"
    );
}

#[test]
fn abrir_pasa_por_un_rebote_y_reventar_acaba() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, l) = nueva();
    e.abrir();
    let mut tope = 0f32;
    for _ in 0..180 {
        e.paso(1. / 60.);
        tope = tope.max(e.abierta());
    }
    assert!(tope > 1.02 && tope < 1.25, "rebota un poco: {tope}");
    assert!((e.abierta() - 1.).abs() < 0.01);

    e.reventar();
    assert!(
        e.abierta() > 0.9,
        "al reventar se apaga en un momento, no de golpe"
    );
    pasos(&mut e, 0.1, 1. / 60.);
    let rota = foto(&mut e, &l);
    pasos(&mut e, 0.3, 1. / 60.);
    assert_eq!(e.abierta(), 0.);
    let cayendo = foto(&mut e, &l);
    assert!(distintos(&rota, &cayendo) > 500, "la película ya no está");
    // Reventar lo que ya no está no hace nada.
    e.reventar();
    pasos(&mut e, 5., 1. / 60.);
    foto(&mut e, &l);
}

#[test]
fn las_dormidas_flotan_con_el_agua_y_las_perdidas_no() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, _l) = nueva();
    e.poner(1, dormida(-0.205, -0.128, 13.));
    // Quien se perdió dentro de la burbuja grande también está apagado, pero en el aire.
    e.poner(
        2,
        Poner {
            fija: Some(true),
            ..dormida(0., 0.2, 8.)
        },
    );
    pasos(&mut e, 4., 1. / 60.);
    let vaiven = |e: &mut Escena, c| {
        let (mut min, mut max) = (f32::MAX, f32::MIN);
        for _ in 0..900 {
            e.paso(1. / 30.);
            let y = e.lugar(c).unwrap().y;
            (min, max) = (min.min(y), max.max(y));
        }
        (max - min) / 100. * escena::TAN
    };
    let boya = vaiven(&mut e, 1);
    let aire = vaiven(&mut e, 2);
    assert!(boya > 0.008 && boya < 0.04, "la boya sube y baja {boya}");
    assert!(aire < 0.006, "la fija casi no se mueve: {aire}");
}

#[test]
fn deja_opengl_como_estaba_y_no_sale_de_su_zona() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, l) = nueva();
    e.poner(YO, en(0., 0.03, 0.12, 8.));
    e.abrir();
    pasos(&mut e, 1., 1. / 60.);
    e.reventar();
    pasos(&mut e, 0.1, 1. / 60.);
    let gl = l.gl();
    unsafe {
        l.enlazar();
        gl.clear_color(1., 0., 1., 1.);
        gl.clear(glow::COLOR_BUFFER_BIT);
        // Como lo tiene egui a medio pintar: recorte, mezcla propia, su textura, su VAO y su búfer.
        let (t, v, b) = (
            gl.create_texture().unwrap(),
            gl.create_vertex_array().unwrap(),
            gl.create_buffer().unwrap(),
        );
        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.active_texture(glow::TEXTURE3);
        gl.bind_vertex_array(Some(v));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(20, 10, 150, 90);
        gl.viewport(1, 2, 303, 104);
        gl.enable(glow::BLEND);
        gl.blend_equation_separate(glow::FUNC_ADD, glow::MAX);
        gl.blend_func_separate(glow::DST_COLOR, glow::ZERO, glow::ONE, glow::SRC_ALPHA);
        gl.enable(glow::CULL_FACE);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        let marco = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);

        e.pintar(
            gl,
            Zona {
                x: 40,
                y: 20,
                ancho: 200,
                alto: 125,
            },
        );
        e.foto(gl, YO, Some((&[200; 16 * 16 * 4], 16)));
        assert_eq!(gl.get_error(), glow::NO_ERROR);

        assert_eq!(
            gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING),
            marco
        );
        assert_eq!(
            gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING),
            marco
        );
        assert_eq!(
            gl.get_parameter_i32(glow::ACTIVE_TEXTURE) as u32,
            glow::TEXTURE3
        );
        gl.active_texture(glow::TEXTURE1);
        assert_eq!(gl.get_parameter_texture(glow::TEXTURE_BINDING_2D), Some(t));
        gl.active_texture(glow::TEXTURE0);
        assert_eq!(gl.get_parameter_texture(glow::TEXTURE_BINDING_2D), None);
        assert_eq!(
            gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING),
            Some(v)
        );
        assert_eq!(gl.get_parameter_buffer(glow::ARRAY_BUFFER_BINDING), Some(b));
        assert_eq!(gl.get_parameter_program(glow::CURRENT_PROGRAM), None);
        let mut vista = [0; 4];
        gl.get_parameter_i32_slice(glow::VIEWPORT, &mut vista);
        assert_eq!(vista, [1, 2, 303, 104]);
        assert!(
            gl.is_enabled(glow::SCISSOR_TEST)
                && gl.is_enabled(glow::BLEND)
                && gl.is_enabled(glow::CULL_FACE)
        );
        assert!(!gl.is_enabled(glow::DEPTH_TEST));
        assert_eq!(
            gl.get_parameter_i32(glow::BLEND_SRC_RGB) as u32,
            glow::DST_COLOR
        );
        assert_eq!(
            gl.get_parameter_i32(glow::BLEND_DST_ALPHA) as u32,
            glow::SRC_ALPHA
        );
        assert_eq!(
            gl.get_parameter_i32(glow::BLEND_EQUATION_ALPHA) as u32,
            glow::MAX
        );
        assert_eq!(gl.get_parameter_i32(glow::UNPACK_ALIGNMENT), 1);
    }
    // Solo cambió lo que está en la zona y también en el recorte de quien llama.
    let foto = l.leer();
    for (x, y, p) in foto.enumerate_pixels() {
        let y = ALTO - 1 - y;
        let toca = (40..170).contains(&x) && (20..100).contains(&y);
        assert_eq!(p.0 != [255, 0, 255, 255], toca, "({x}, {y}) {p:?}");
        assert_eq!(p.0[3], 255, "la escena es opaca");
    }
}

#[test]
fn la_zona_corrida_pinta_lo_mismo() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(500, 400).unwrap();
    let mut e = Escena::nueva(l.gl(), l.cabecera()).unwrap();
    e.ventana(ANCHO as f32, ALTO as f32);
    e.quieta(true);
    e.poner(YO, en(0., 0.03, 0.12, 8.));
    e.abrir();
    let toma = |e: &mut Escena, x: i32, y: i32| {
        l.enlazar();
        e.pintar(l.gl(), Zona { x, y, ..TODA });
        let arriba = 400 - y as u32 - ALTO;
        image::imageops::crop_imm(&l.leer(), x as u32, arriba, ANCHO, ALTO).to_image()
    };
    let (a, b) = (toma(&mut e, 0, 0), toma(&mut e, 131, 77));
    let otros = distintos(&a, &b);
    assert!(otros < 64, "solo redondeo en alguna orilla: {otros}");
}

#[test]
fn aguanta_basura() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, l) = nueva();
    let malo = Poner {
        desde: Some((f32::NAN, f32::INFINITY)),
        lugar: Some((f32::NAN, 0.1)),
        radio: Some(f32::INFINITY),
        prof: Some(f32::NAN),
        brillo: Some(-7.),
        alfa: Some(f32::NAN),
        aro: Some(([f32::NAN; 3], f32::NAN)),
        membrana: Some(true),
        fija: None,
    };
    e.poner(1, malo);
    e.poner(
        1,
        Poner {
            prof: Some(-3.),
            radio: Some(-1.),
            ..Default::default()
        },
    );
    e.poner(2, en(0.1, 0.1, 0.05, 9.));
    e.hilo(
        1,
        1,
        2,
        Hilo {
            fuerza: f32::NAN,
            trafico: f32::INFINITY,
            color: [f32::NAN; 3],
        },
    );
    e.hilo(
        2,
        1,
        999,
        Hilo {
            fuerza: 1.,
            trafico: 1.,
            color: AGUA,
        },
    );
    e.hilo(
        3,
        2,
        2,
        Hilo {
            fuerza: 1.,
            trafico: 1.,
            color: AGUA,
        },
    );
    e.tomar(1, f32::NAN, 5.);
    e.raton(f32::NAN, f32::INFINITY);
    e.golpear(0., 0.);
    e.golpear(f32::NAN, 1.);
    e.anillo(f32::NAN);
    e.aviso_membrana([f32::NAN; 3], f32::NAN);
    e.abrir();
    for dt in [f32::NAN, f32::INFINITY, -1., 0., 1e9, 0.016] {
        e.paso(dt);
    }
    pasos(&mut e, 1., 1. / 60.);
    e.reventar();
    pasos(&mut e, 0.3, 1. / 60.);
    for c in [1, 2] {
        let p = e.lugar(c).unwrap();
        assert!(
            [p.x, p.y, p.r, p.alfa].iter().all(|v| v.is_finite()),
            "{c}: {p:?}"
        );
    }
    for z in [(0, 0), (-5, 10), (1, 1), (3, 900)] {
        l.enlazar();
        e.pintar(
            l.gl(),
            Zona {
                x: 0,
                y: 0,
                ancho: z.0,
                alto: z.1,
            },
        );
    }
    e.ventana(0., f32::NAN);
    assert!(e.a_escena(1., 1.).0.is_finite());
    foto(&mut e, &l);
}

#[test]
fn las_fotos_malas_se_ignoran_y_las_buenas_no_se_quedan() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, l) = nueva();
    e.poner(1, en(0., 0.05, 0.2, 8.));
    pasos(&mut e, 2., 1. / 60.);
    let vidrio = foto(&mut e, &l);
    let mil = vec![0u8; 1000];
    for mala in [
        (&mil[..], 256),
        (&mil[..], 0),
        (&[][..], 0),
        (&mil[..], u32::MAX),
    ] {
        e.foto(l.gl(), 1, Some(mala));
    }
    e.foto(l.gl(), 999, Some((&[255; 4], 1)));
    assert_eq!(distintos(&vidrio, &foto(&mut e, &l)), 0);

    let texturas = |l: &Lienzo| {
        (1..400)
            .filter(|n| unsafe {
                l.gl()
                    .is_texture(glow::NativeTexture(std::num::NonZeroU32::new(*n).unwrap()))
            })
            .count()
    };
    let antes = texturas(&l);
    let roja: Vec<u8> = [255, 0, 0, 255].repeat(64 * 64);
    for _ in 0..20 {
        e.foto(l.gl(), 1, Some((&roja, 64)));
    }
    assert_eq!(
        texturas(&l),
        antes + 1,
        "cambiar de foto no deja la anterior"
    );
    let con = foto(&mut e, &l);
    let p = con.get_pixel(160, 86).0;
    assert!(p[0] > 180 && p[1] < 110, "se ve la foto: {p:?}");
    e.quitar(1);
    pasos(&mut e, 2., 1. / 60.);
    foto(&mut e, &l);
    assert_eq!(texturas(&l), antes, "al irse la persona, se va su foto");
    e.destruir(l.gl());
    assert_eq!(texturas(&l), 1, "solo queda la del lienzo");
}

#[test]
fn todas_las_calidades_y_mas_gente_de_la_que_cabe() {
    if lienzo::se_salta() {
        return;
    }
    let (mut e, l) = nueva();
    for i in 0..40u64 {
        let a = i as f32 * 0.7;
        e.poner(
            i,
            en(
                a.cos() * 0.4,
                a.sin() * 0.2,
                0.03 + i as f32 * 0.0005,
                7. + i as f32 * 0.2,
            ),
        );
    }
    e.velar(0.5);
    pasos(&mut e, 1., 1. / 60.);
    let fotos = [Calidad::Alta, Calidad::Media, Calidad::Baja].map(|c| {
        e.calidad(c);
        foto(&mut e, &l)
    });
    for f in &fotos {
        let distintos: std::collections::HashSet<_> = f.pixels().map(|p| p.0).collect();
        assert!(distintos.len() > 2000, "hay una escena, no un color plano");
    }
}

#[test]
fn los_sombreadores_sirven_en_webgl2() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(16, 16).unwrap();
    let gl = l.gl();
    // OpenGL de escritorio puede compilar GLSL ES 3.00, que es el de WebGL2, si trae esta extensión.
    if !gl.version().is_embedded
        && !gl
            .supported_extensions()
            .contains("GL_ARB_ES3_compatibility")
    {
        println!("esta gráfica no compila GLSL ES; no se probó");
        return;
    }
    let mut e = Escena::nueva(gl, "#version 300 es").unwrap();
    e.completar(gl);
    assert_eq!(e.queja(), None);
    e.pintar(
        gl,
        Zona {
            x: 0,
            y: 0,
            ancho: 16,
            alto: 16,
        },
    );
    assert_eq!(unsafe { gl.get_error() }, glow::NO_ERROR);
}
