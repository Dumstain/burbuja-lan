//! «Ver todo lo que podrá hacer» baja de pantalla en pantalla: a quien solo toca ese botón no se le queda nada sin leer.
use super::{respiro::doble, *};
use std::collections::BTreeMap;

/// Las de siempre, y lo que queda libre en 1366×768 al 125 %, al 150 % y al 175 %.
const VENTANAS: [Vec2; 5] = [
    MEDIDAS[0],
    MEDIDAS[1],
    vec2(1093., 566.),
    vec2(960., 492.),
    vec2(853., 432.),
];

/// Los renglones de lo que se desplaza, en su orden, y si cada uno se lee: entero y sin desvanecer.
fn renglones(m: &Mesa) -> BTreeMap<(usize, usize), (String, bool)> {
    // Lo que se pintó antes que el título quedó debajo de la hoja.
    let titulo = &m.en_la_hoja()[0].0;
    let es = |f: &Shape| matches!(f, Shape::Text(t) if t.galley.text() == titulo);
    let desde = m.formas.iter().position(es).unwrap();
    let (mut todos, mut van) = (BTreeMap::new(), 0);
    for (i, forma) in m.formas.iter().enumerate().skip(desde) {
        let recorte = m.recortes[i];
        // Lo que no se desplaza se recorta a la ventana.
        let Shape::Text(t) = forma else { continue };
        if recorte.size() == m.medida {
            continue;
        }
        van += 1;
        for (n, r) in t.galley.rows.iter().enumerate() {
            let suyo = r.rect().translate(t.pos.to_vec2());
            let entero = recorte.top() <= suyo.top() && suyo.bottom() <= recorte.bottom();
            let velado = m.formas[i..].iter().any(|f| vela(f, suyo));
            todos.insert((van, n), (r.text(), entero && !velado));
        }
    }
    todos
}

/// Si es uno de los desvanecidos de la hoja, cuatro puntas de color de lado a lado, y le quita algo a ese renglón.
fn vela(forma: &Shape, renglon: Rect) -> bool {
    let Shape::Mesh(v) = forma else { return false };
    let suya = v.calc_bounds();
    let [a, _, b, _] = v.vertices[..] else {
        return false;
    };
    let junto = suya.intersect(renglon);
    let cuanto = |y: f32| {
        let en = (y - suya.top()) / suya.height();
        a.color.lerp_to_gamma(b.color, en).a()
    };
    suya.width() > 500.
        && junto.is_positive()
        && cuanto(junto.top()).max(cuanto(junto.bottom())) > 12
}

type Toca = fn(&mut Mesa);

/// Toca el botón hasta que se quite. Devuelve cuántas veces, y lo que nunca se leyó.
fn baja_con_su_boton(m: &mut Mesa, toca: Toca) -> (usize, Vec<String>) {
    let t = m.t();
    let (mut leidos, mut toques) = (renglones(m), 0);
    while m.dice(t.ver_lo_que_hara) {
        assert!(!m.activo(t.instalar) && toques < 60, "{toques}");
        toca(m);
        m.pasar(0.7);
        for (cual, (dice, se_lee)) in renglones(m) {
            leidos.entry(cual).or_insert((dice, false)).1 |= se_lee;
        }
        toques += 1;
    }
    assert!(m.activo(t.instalar) && m.activo(t.ahora_no));
    let falta = leidos.into_values().filter(|r| !r.1).map(|r| r.0);
    (toques, falta.collect())
}
fn con_un_clic(m: &mut Mesa) {
    m.clic(m.caja(m.t().ver_lo_que_hara).center());
}

/// Con un clic, con dos seguidos o con `Enter`, que se queda en él hasta el final.
#[test]
fn con_ese_boton_se_lee_todo() {
    let formas: [(&str, Toca); 3] = [
        ("un clic", con_un_clic),
        ("un doble clic", |m| {
            doble(m, m.caja(m.t().ver_lo_que_hara).center(), 2);
        }),
        ("Enter", |m| {
            assert_eq!(m.enfocado(), m.t().ver_lo_que_hara);
            m.tecla(Key::Enter);
        }),
    ];
    for (n, medida) in VENTANAS.into_iter().enumerate() {
        for (k, (como, toca)) in formas.into_iter().enumerate() {
            let idioma = IDIOMAS[(n + k) % 2];
            let mut m = Mesa::me_la_comparten("oferta-reemplaza", idioma, medida);
            m.tecla(Key::Tab);
            let (toques, falta) = baja_con_su_boton(&mut m, toca);
            assert_eq!(falta, [""; 0], "{como} {idioma:?} {medida:?}");
            assert!((1..12).contains(&toques), "{como} {medida:?}: {toques}");
        }
        for (k, cual) in RARAS[1..6].iter().enumerate() {
            let idioma = IDIOMAS[(n + k) % 2];
            let mut m = Mesa::en("ocho-en-casa", idioma, medida);
            let _c = m.la_suelto(cual);
            let (_, falta) = baja_con_su_boton(&mut m, con_un_clic);
            assert_eq!(falta, [""; 0], "{cual} {idioma:?} {medida:?}");
        }
    }
}
