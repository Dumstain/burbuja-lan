//! Elegir avatar con el ratón y con el teclado, al nacer y en «Tú».
use super::*;
use comun::api::{Figura, Foto};

const DOCE: [&str; 12] = [
    "gota",
    "margarita",
    "pez",
    "mariposa",
    "hoja",
    "globo",
    "planeta",
    "catarina",
    "tortuga",
    "medusa",
    "nube",
    "rana",
];

impl Mesa {
    fn mi_foto(&self) -> Foto {
        self.motor.estado().yo.foto.clone()
    }
    /// La que enseña mi burbuja.
    fn en_mi_burbuja(&self) -> Option<Foto> {
        self.i.mundo.ahora.puestos[0].foto.clone()
    }
    /// Los avatares por renglones, como se ven.
    fn renglones(&self) -> Vec<Vec<&str>> {
        let mut v: Vec<(&str, Rect)> = vec![];
        for n in DOCE {
            v.push((n, self.caja(n)));
        }
        v.sort_by(|a, b| {
            a.1.top()
                .total_cmp(&b.1.top())
                .then(a.1.left().total_cmp(&b.1.left()))
        });
        let mut filas: Vec<(f32, Vec<&str>)> = vec![];
        for (n, caja) in v {
            match filas.last_mut() {
                Some((y, fila)) if *y == caja.top() => fila.push(n),
                _ => filas.push((caja.top(), vec![n])),
            }
        }
        filas.into_iter().map(|f| f.1).collect()
    }
}

#[test]
fn al_nacer_van_los_doce_en_un_renglon_y_en_tu_en_dos() {
    let mut m = Mesa::nueva("nacer");
    m.pasar(0.5);
    assert_eq!(m.renglones(), [DOCE.to_vec()]);
    let camara = m.caja("Usar una foto");
    assert!(camara.left() > m.caja("rana").center().x);
    assert!((camara.center().y - m.caja("rana").center().y).abs() < 0.1);

    let mut m = Mesa::nueva("casa");
    m.tocar("Tú");
    let (arriba, abajo) = DOCE.split_at(6);
    assert_eq!(m.renglones(), [arriba.to_vec(), abajo.to_vec()]);
    assert!(m.caja("Usar una foto").top() > m.caja("rana").bottom());

    let mut m = Mesa::con("casa", Idioma::En, Copia::AlDia);
    m.tocar("You");
    for n in [
        "drop",
        "daisy",
        "fish",
        "butterfly",
        "leaf",
        "balloon",
        "planet",
        "ladybug",
        "turtle",
        "jellyfish",
        "cloud",
        "frog",
    ] {
        assert!(m.dice(n), "{n}");
    }
}

#[test]
fn al_pasar_encima_la_burbuja_lo_ensena_y_sin_tocarlo_regresa() {
    let mut m = Mesa::nueva("nacer");
    m.pasar(0.5);
    assert_eq!(m.en_mi_burbuja(), None);
    let asoma = |m: &mut Mesa, donde: Pos2| {
        m.cuadro(vec![Event::PointerMoved(donde)]);
        m.pasar(0.2);
        m.en_mi_burbuja()
    };
    let (pez, hoja) = (m.caja("pez").center(), m.caja("hoja").center());
    assert_eq!(asoma(&mut m, pez), Some(Foto::Figura(Figura::Pez)));
    assert_eq!(asoma(&mut m, pos2(10., 300.)), None, "no lo tocó");
    m.clic(pez);
    assert_eq!(asoma(&mut m, hoja), Some(Foto::Figura(Figura::Hoja)));
    let lejos = asoma(&mut m, pos2(10., 300.));
    assert_eq!(
        (lejos, m.mi_foto()),
        (Some(Foto::Figura(Figura::Pez)), Foto::Figura(Figura::Pez))
    );
    // De uno a otro no hay huecos por donde se vea el elegido.
    let (a, b) = (m.caja("tortuga"), m.caja("medusa"));
    assert!((a.right() - b.left()).abs() < 1.);
}

#[test]
fn las_flechas_recorren_los_doce_y_el_tabulador_sale() {
    let mut m = Mesa::nueva("casa");
    m.tocar("Tú");
    let foco = |m: &Mesa| m.ctx.memory(|x| x.focused());
    let id = |n: &str| Some(Id::unique(("figura", n)));
    // El tabulador llega al mío, no a los doce.
    let mut paradas: Vec<&str> = vec![];
    for _ in 0..8 {
        m.tecla(Key::Tab);
        paradas.extend(DOCE.iter().filter(|n| foco(&m) == id(n)));
    }
    assert_eq!(paradas, ["tortuga"]);
    m.ctx
        .memory_mut(|x| x.request_focus(Id::unique(("figura", "tortuga"))));
    m.pasar(0.1);
    for (tecla, llega) in [
        (Key::ArrowRight, "medusa"),
        (Key::ArrowLeft, "tortuga"),
        (Key::ArrowUp, "pez"),
        (Key::ArrowDown, "tortuga"),
        (Key::ArrowDown, "pez"),
        (Key::ArrowLeft, "margarita"),
        (Key::ArrowLeft, "gota"),
        (Key::ArrowLeft, "rana"),
        (Key::ArrowRight, "gota"),
    ] {
        m.tecla(tecla);
        assert_eq!(foco(&m), id(llega));
        assert_eq!(String::from(m.mi_foto()), format!("figura:{llega}"));
    }
    m.tecla(Key::Tab);
    assert!(!DOCE.iter().any(|n| foco(&m) == id(n)));

    // Al nacer, en un renglón, arriba y abajo van al de al lado.
    let mut m = Mesa::nueva("nacer");
    m.ctx
        .memory_mut(|x| x.request_focus(Id::unique(("figura", "gota"))));
    m.pasar(0.1);
    m.tecla(Key::ArrowDown);
    assert_eq!(m.en_mi_burbuja(), Some(Foto::Figura(Figura::Margarita)));
}

#[test]
fn la_camara_dice_para_que_es_y_pide_una_imagen() {
    let mut m = Mesa::nueva("nacer");
    m.pasar(0.5);
    let pintado = |m: &Mesa| m.pintado.iter().any(|p| p.0 == "Usar una foto");
    assert!(!pintado(&m));
    m.cuadro(vec![Event::PointerMoved(m.caja("Usar una foto").center())]);
    m.pasar(0.3);
    assert!(pintado(&m));
    m.tocar("Usar una foto");
    assert_eq!(*m.falsos.pidio.borrow(), [QueArchivo::Imagen]);
}
