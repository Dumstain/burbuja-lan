use glow::HasContext as _;
use lienzo::Lienzo;

fn limpiar(l: &Lienzo, caja: [i32; 4], color: [f32; 4]) {
    l.enlazar();
    let gl = l.gl();
    unsafe {
        gl.enable(glow::SCISSOR_TEST);
        gl.scissor(caja[0], caja[1], caja[2], caja[3]);
        gl.clear_color(color[0], color[1], color[2], color[3]);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.disable(glow::SCISSOR_TEST);
        assert_eq!(gl.get_error(), glow::NO_ERROR);
    }
}

#[test]
fn lee_con_el_origen_arriba_a_la_izquierda() {
    if lienzo::se_salta() {
        return;
    }
    // Ancho impar: si alguien alinea los renglones a 4 u 8 bytes, se nota.
    let l = Lienzo::nuevo(7, 5).unwrap();
    assert_eq!(
        l.leer().get_pixel(3, 3).0,
        [0, 0, 0, 0],
        "empieza transparente"
    );
    limpiar(&l, [0, 0, 7, 5], [0., 0., 1., 1.]);
    // En OpenGL la esquina (0, 4) es la de arriba a la izquierda.
    limpiar(&l, [0, 4, 2, 1], [1., 0., 0., 0.2]);
    let foto = l.leer();
    assert_eq!(foto.dimensions(), (7, 5));
    assert_eq!(foto.get_pixel(0, 0).0, [255, 0, 0, 51]);
    assert_eq!(foto.get_pixel(1, 0).0, [255, 0, 0, 51]);
    assert_eq!(foto.get_pixel(2, 0).0, [0, 0, 255, 255]);
    assert_eq!(foto.get_pixel(0, 1).0, [0, 0, 255, 255]);
    assert_eq!(foto.get_pixel(6, 4).0, [0, 0, 255, 255]);
}

#[test]
fn dos_lienzos_no_se_mezclan() {
    if lienzo::se_salta() {
        return;
    }
    let a = Lienzo::nuevo(4, 4).unwrap();
    let b = Lienzo::nuevo(4, 4).unwrap();
    limpiar(&a, [0, 0, 4, 4], [1., 0., 0., 1.]);
    limpiar(&b, [0, 0, 4, 4], [0., 1., 0., 1.]);
    assert_eq!(a.leer().get_pixel(1, 1).0, [255, 0, 0, 255]);
    drop(a);
    assert_eq!(b.leer().get_pixel(1, 1).0, [0, 255, 0, 255]);
}

#[test]
fn tamanos_imposibles_dan_error() {
    assert!(Lienzo::nuevo(0, 10).is_err());
    assert!(Lienzo::nuevo(10, 0).is_err());
    assert!(Lienzo::nuevo(u32::MAX, 2).is_err());
}

#[test]
fn los_sombreadores_compilan_con_la_cabecera() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    println!("{}", l.grafica());
    let gl = l.gl();
    unsafe {
        let s = gl.create_shader(glow::FRAGMENT_SHADER).unwrap();
        let cuerpo = "precision highp float;\nout vec4 sale;\nvoid main(){ sale = vec4(1.); }";
        gl.shader_source(s, &format!("{}{cuerpo}", l.cabecera()));
        gl.compile_shader(s);
        assert!(
            gl.get_shader_compile_status(s),
            "{}",
            gl.get_shader_info_log(s)
        );
        gl.delete_shader(s);
    }
}
