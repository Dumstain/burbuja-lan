//! Lo que se acomoda junto a las burbujas, con la escena de verdad: sin ella no hay dónde ponerlo.
use super::*;
use lienzo::Lienzo;
use mundo::donde;

const MEDIDAS: [Vec2; 3] = [vec2(900., 600.), vec2(1180., 760.), vec2(1920., 1080.)];

fn ante_la_escena(l: &Lienzo, escena: &str, medida: Vec2) -> Mesa {
    let fondo = Fondo::nuevo(l.gl());
    let mut m = Mesa::ante(escena, Idioma::Es, Copia::AlDia, fondo);
    m.medida = medida;
    m.pasar(3.);
    m
}

impl Mesa {
    /// Dónde quedó pintado un texto.
    fn escrito(&self, texto: &str) -> Option<Rect> {
        self.formas.iter().find_map(|s| match s {
            Shape::Text(t) if t.galley.text() == texto => Some(t.visual_bounding_rect()),
            _ => None,
        })
    }

    fn burbujas(&self) -> Vec<(&escenario::Puesto, mundo::Donde)> {
        let puestos = self.i.mundo.ahora.puestos.iter();
        let suyo = |p| Some((p, donde(&self.ctx, &self.fondo, p)?));
        puestos.filter_map(suyo).collect()
    }
}

/// Quien llama se tiene que poder ver mientras se decide.
#[test]
fn la_tarjeta_no_tapa_a_quien_llama() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for escena in [
        "solicitud",
        "invitacion",
        "llaman",
        "llaman2",
        "tocayos",
        "tocan",
    ] {
        for medida in MEDIDAS {
            let mut m = ante_la_escena(&l, escena.trim_end_matches('2'), medida);
            if escena == "llaman2" {
                // Se contesta la que está puesta: siguen las otras, y cada quien se queda en su sitio.
                m.tocar("Ahora no");
                m.pasar(3.);
            }
            let tarjetas = m.i.mundo.tarjetas.values();
            let tarjetas: Vec<Rect> = tarjetas.filter_map(|c| c.a_la_vista()).collect();
            assert!(!tarjetas.is_empty(), "{escena} {medida:?}");
            for (p, d) in m.burbujas() {
                let (centro, radio) = (d.meta, d.meta_r);
                // Con la más alta y poco lugar puede morder el filo del cristal, pero no la cara.
                let muerde = |t: &Rect| t.distance_to_pos(centro) < radio * 0.88;
                if p.llama.is_some() && tarjetas.iter().any(muerde) {
                    panic!(
                        "{escena} {medida:?}: {} {centro} {radio} {tarjetas:?}",
                        p.nombre
                    );
                }
            }
        }
    }
}

#[test]
fn ningun_nombre_se_arrima_a_la_palomita_de_otra_persona() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    const AIRE: f32 = 9.;
    let mut malos = vec![];
    for medida in MEDIDAS {
        let mut m = ante_la_escena(&l, "sala-llena", medida);
        // Cada quien por su turno: así la palomita pasa junto a todos los nombres.
        let e = (*m.motor.estado()).clone();
        for turno in 0..e.sala.as_ref().unwrap().gente.len() {
            let mut e = e.clone();
            for (i, p) in e.sala.as_mut().unwrap().gente.iter_mut().enumerate() {
                p.listo = i == turno;
            }
            m.con_estado(e);
            m.pasar(0.4);
            let cortados = m.pintado.iter().filter(|p| p.1).count();
            assert_eq!(cortados, 0, "{medida:?}");
            let burbujas = m.burbujas();
            let (p, d) = burbujas.iter().find(|b| b.0.insignia.is_some()).unwrap();
            let palomita = d.meta + Vec2::angled(-0.72) * d.meta_r * 0.96;
            let lado = (d.meta_r * 0.52).clamp(20., 32.);
            let palomita = Rect::from_center_size(palomita, vec2(lado + 2. * AIRE, lado));
            for (otra, suyo) in burbujas.iter().filter(|b| b.0.quien != p.quien) {
                let Some(letras) = m.escrito(&otra.nombre) else {
                    continue;
                };
                // Cada una flota por su lado: se mide donde se acomodaron.
                let flota = pos2(suyo.ahora.x, suyo.ahora.y) - suyo.meta;
                let letras = letras.translate(-flota);
                if letras.shrink2(vec2(0., 2.)).intersects(palomita) {
                    let (a, b) = (&otra.nombre, &p.nombre);
                    malos.push(format!(
                        "{medida:?}: «{a}» junto a {b}: {letras:?} {palomita:?}"
                    ));
                }
            }
        }
    }
    assert!(malos.is_empty(), "{malos:#?}");
}

#[test]
fn mientras_escribo_mi_nombre_se_esconde() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    for medida in MEDIDAS {
        let mut m = ante_la_escena(&l, "sala", medida);
        let yo = m.motor.estado().yo.nombre.clone();
        assert!(m.escrito(&yo).is_some(), "{medida:?}");
        m.tecla(Key::Enter);
        m.pasar(0.5);
        assert!(
            m.i.decir.abierto() && m.escrito(&yo).is_none(),
            "{medida:?}"
        );
        m.tecla(Key::Escape);
        m.pasar(0.5);
        assert!(m.escrito(&yo).is_some(), "{medida:?}");
    }
}

/// La escena tal como está, sin pintar los nombres.
fn foto(m: &Mesa, l: &Lienzo) -> image::RgbaImage {
    let zona = escena::Zona {
        x: 0,
        y: 0,
        ancho: m.medida.x as i32,
        alto: m.medida.y as i32,
    };
    l.enlazar();
    m.fondo.con(|e| e.pintar(l.gl(), zona));
    l.leer()
}

/// Quien está arriba de mí, en la ventana más chica: entre su burbuja y la mía casi todo lo ocupa su nombre, y aun así se ve
/// que su hilo llega hasta mí.
#[test]
fn el_hilo_de_quien_esta_arriba_se_ve_llegar_hasta_mi() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(900, 600).unwrap();
    for noche in [0., 1.] {
        let m = ante_la_escena(&l, "sala", vec2(900., 600.));
        assert_eq!(m.motor.estado().sala.as_ref().unwrap().gente.len(), 3);
        m.fondo.con(|e| {
            e.quieta(true);
            e.noche(noche);
        });
        let con = foto(&m, &l);
        let burbujas = m.burbujas();
        let de = |nombre: &str| {
            let suya = burbujas.iter().find(|b| b.0.nombre == nombre).unwrap();
            (suya.0.quien, suya.1.ahora)
        };
        let ((diego, arriba), (_, yo)) = (de("Diego"), de(&m.motor.estado().yo.nombre));
        m.fondo.con(|e| e.soltar_hilo(mundo::clave_hilo(diego)));
        let sin = foto(&m, &l);
        // En cada renglón, lo más que cambia la imagen cuando el hilo no está.
        let cambia = |y: u32| {
            let en = |x: u32| (con.get_pixel(x, y).0.iter()).zip(sin.get_pixel(x, y).0);
            let mas = |x: u32| en(x).map(|(a, b)| a.abs_diff(b)).max().unwrap();
            (400..500).map(mas).max().unwrap()
        };
        let letras = m.escrito("Diego").expect("sin nombre");
        let (desde, hasta) = (arriba.y + arriba.r + 2., yo.y - yo.r - 2.);
        assert!(desde < letras.top() && letras.bottom() + 3. < hasta);
        let renglones: Vec<u8> = (desde as u32..hasta as u32).map(cambia).collect();
        let todos = renglones.iter().all(|c| *c >= 8);
        assert!(todos, "noche {noche}: {renglones:?}");
        // Y entre las letras y mi burbuja, con fuerza.
        let debajo = (letras.bottom() as u32..hasta as u32).map(cambia).max();
        assert!(debajo >= Some(30), "noche {noche}: {debajo:?}");
    }
}

/// La escena sabe dónde se va a leer: detrás de un nombre el hilo se atenúa.
#[test]
fn el_hilo_se_atenua_detras_de_los_nombres() {
    if lienzo::se_salta() {
        return;
    }
    let (ancho, alto) = (1180, 760);
    let l = Lienzo::nuevo(ancho, alto).unwrap();
    let m = ante_la_escena(&l, "sala", vec2(ancho as f32, alto as f32));
    let con = foto(&m, &l);
    m.fondo.con(|e| e.letreros([]));
    let sin = foto(&m, &l);
    let cambia = |caja: Rect| {
        let pares = con.enumerate_pixels().zip(sin.pixels());
        let dentro = pares.filter(|((x, y, _), _)| caja.contains(pos2(*x as f32, *y as f32)));
        dentro
            .filter(|((_, _, a), b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 12))
            .count()
    };
    // Diego está arriba de mí: su hilo baja por su nombre.
    let nombre = m.escrito("Diego").expect("sin nombre");
    assert!(cambia(nombre) > 20, "{nombre:?}: {}", cambia(nombre));
    assert_eq!(
        cambia(Rect::from_center_size(pos2(60., 700.), vec2(80., 60.))),
        0
    );
}

/// Un lector de pantalla toca sin mover el ratón ni llevar el foco.
#[test]
fn un_lector_de_pantalla_toca_las_burbujas() {
    if lienzo::se_salta() {
        return;
    }
    let l = Lienzo::nuevo(8, 8).unwrap();
    let mut m = ante_la_escena(&l, "sala-sola", MEDIDAS[1]);
    m.cuadro(vec![Event::AccessKitActionRequest(
        accesskit::ActionRequest {
            action: accesskit::Action::Click,
            target_tree: accesskit::TreeId::ROOT,
            target_node: mundo::id_de(escenario::Quien::Mas).accesskit_id(),
            data: None,
        },
    )]);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Invitar));
}
