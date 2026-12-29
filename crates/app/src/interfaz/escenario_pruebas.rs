use super::*;
use comun::api::{Idioma, JuegoEnSala, Motor, Suceso};
use mentira::Mentira;

const ASPECTO: f32 = 1180. / 760.;

fn t() -> &'static Frases {
    textos::para(Idioma::Es)
}
fn estado(escena: &str) -> Estado {
    (*Mentira::escena(escena).unwrap().estado()).clone()
}
fn armar(e: &Estado) -> Escenario {
    Reparto::default().acomodar(e, t(), ASPECTO)
}
fn de<'a>(r: &'a Escenario, nombre: &str) -> &'a Puesto {
    r.puestos
        .iter()
        .find(|p| p.nombre == nombre)
        .unwrap_or_else(|| panic!("falta {nombre}: {r:?}"))
}
fn id(n: u8) -> Id {
    Id([n; 32])
}

#[test]
fn la_casa_pone_a_cada_quien_en_su_lugar() {
    let r = armar(&estado("casa"));
    assert!(!r.abierta && r.hebras.is_empty());
    assert_eq!(de(&r, "Camila").sitio.lugar, (0., 0.03));
    // Quien tiene su burbuja abierta va primero y con membrana.
    let v = de(&r, "Valentina");
    assert_eq!(v.sitio, DESPIERTOS[0]);
    assert!(v.membrana && v.detalle.as_deref() == Some("En su burbuja"));
    let b = de(&r, "Bruno");
    assert_eq!((b.sitio, b.brillo), (DORMIDOS[0], 0.));
    assert!(!b.se_arrastra && de(&r, "Diego").se_arrastra);
    assert_eq!(de(&r, "Agregar").sitio.lugar, DESPIERTOS[3].lugar);
}

/// Un aviso que espera respuesta va sobre el agua, donde flotan quienes duermen.
#[test]
fn quienes_duermen_le_hacen_lugar_al_aviso() {
    let mut e = estado("casa");
    let base = e.amigos.iter().find(|a| a.nombre == "Bruno").cloned();
    let base = base.unwrap();
    for n in 100..104 {
        e.amigos.push(Amigo {
            id: id(n),
            nombre: format!("Amigo {n}"),
            ..base.clone()
        });
    }
    let medida = eframe::egui::vec2(900., 600.);
    let aviso = Rect::from_min_size(
        eframe::egui::pos2(137., 426.),
        eframe::egui::vec2(626., 56.),
    );
    let antes = Reparto::default().acomodar(&e, t(), 1.5);
    let mut r = antes.clone();
    r.hacer_lugar(aviso, medida);
    let escala = 300. / TAN;
    let bajo = |p: &Puesto| 300. + (p.sitio.radio - p.sitio.lugar.1) * escala;
    let (mut subieron, mut duermen) = (0, 0);
    for (a, b) in antes.puestos.iter().zip(&r.puestos) {
        if a.clase != Rotulo::Dormido || a.quien == Quien::Mas {
            assert_eq!(a, b, "{} no estorba", a.nombre);
            continue;
        }
        duermen += 1;
        subieron += (a.sitio != b.sitio) as u32;
        assert!(bajo(b) <= aviso.top() - 11.9, "{}: {}", b.nombre, bajo(b));
        assert_eq!(a.sitio.lugar.0, b.sitio.lugar.0);
        for otro in r.puestos.iter().filter(|o| o.quien != b.quien) {
            let (x, y) = (
                b.sitio.lugar.0 - otro.sitio.lugar.0,
                b.sitio.lugar.1 - otro.sitio.lugar.1,
            );
            let junto = b.sitio.radio + otro.sitio.radio;
            assert!(x.hypot(y) > junto, "{} toca a {}", b.nombre, otro.nombre);
        }
    }
    assert_eq!((duermen, subieron), (6, 6));
    // Con lugar de sobra no se mueve nadie.
    let mut r = antes.clone();
    r.hacer_lugar(aviso.translate(eframe::egui::vec2(0., 100.)), medida);
    assert_eq!(r, antes);
}

#[test]
fn quien_llama_se_acerca_aunque_el_mar_este_lleno() {
    let mut e = estado("solicitud");
    let base = e.amigos[0].clone();
    for n in 100..112 {
        e.amigos.push(Amigo {
            id: id(n),
            nombre: format!("Amigo {n}"),
            ..base.clone()
        });
    }
    let r = armar(&e);
    let m = de(&r, "Mateo");
    assert_eq!(m.llama, Some(Llamada::Amistad));
    assert!((m.sitio.radio / DESPIERTOS[0].radio - 1.25).abs() < 1e-5 && m.aro == 1.);
    // 3 despiertos + 12 + Mateo = 16 para 7 lugares.
    assert_eq!(r.sobran.len(), 9);
    assert_eq!(de(&r, "y 9 más").quien, Quien::Mas);
}

#[test]
fn la_sala_dice_el_retraso_y_el_camino() {
    let r = armar(&estado("sala"));
    assert!(r.abierta && r.anillo == 1.);
    let lejos = |n: &str| {
        let (x, y) = de(&r, n).sitio.lugar;
        x.hypot(y + 0.025)
    };
    assert!(lejos("Marisol") < lejos("Diego") && lejos("Diego") < lejos("Bruno"));
    let hilo = |n: &str| {
        let q = de(&r, n).quien;
        r.hebras.iter().find(|h| h.hasta == q).unwrap()
    };
    assert_eq!(hilo("Bruno").color, AMBAR);
    assert_eq!(hilo("Marisol").color, AGUA);
    // Valentina sigue fuera, junto al borde.
    assert!(de(&r, "Valentina").sitio.lugar.0.abs() > 0.39);
}

#[test]
fn por_el_anfitrion_el_hilo_sale_de_el_y_perdido_no_hay() {
    let mut e = estado("sala");
    let s = e.sala.as_mut().unwrap();
    s.soy_anfitrion = false;
    s.anfitrion = s.gente[0].id;
    s.gente[1].camino = Camino::Anfitrion;
    s.gente[2].camino = Camino::Perdido;
    let (host, otro, perdido) = (s.gente[0].id, s.gente[1].id, s.gente[2].id);
    let r = armar(&e);
    let h = |id| r.hebras.iter().find(|h| h.hasta == Quien::Persona(id));
    assert_eq!(h(otro).unwrap().desde, Quien::Persona(host));
    assert_eq!(h(perdido), None);
    let p = r
        .puestos
        .iter()
        .find(|p| p.quien == Quien::Persona(perdido));
    let p = p.unwrap();
    assert_eq!((p.brillo, p.detalle.as_deref()), (0., Some("Sin conexión")));
    let (x, y) = p.sitio.lugar;
    assert!(x.hypot(y - 0.02) > 0.23, "no está al filo");
    // Un invitado no puede invitar.
    assert!(
        !r.puestos
            .iter()
            .any(|p| p.quien == Quien::Mas || p.se_arrastra)
    );
}

/// Con cualquier cantidad de gente y cualquier retraso, nadie se encima ni se sale de la membrana.
#[test]
fn caben_dieciseis_sin_encimarse() {
    let base = estado("sala");
    for n in 1..=15usize {
        for ms in [1, 40, 150, 900] {
            let mut e = base.clone();
            let s = e.sala.as_mut().unwrap();
            let m = s.gente[0].clone();
            s.gente = (0..n)
                .map(|i| Miembro {
                    id: id(i as u8 + 50),
                    nombre: format!("P{i}"),
                    // Unos cerca y otros lejos es el peor caso para quien queda en medio.
                    ms: Some(if i % 2 == 0 { ms } else { 150 }),
                    ..m.clone()
                })
                .collect();
            let r = armar(&e);
            let dentro: Vec<_> = r
                .puestos
                .iter()
                .filter(|p| p.nombre.starts_with('P') || matches!(p.quien, Quien::Yo | Quien::Mas))
                .collect();
            assert_eq!(dentro.len(), n + 1 + (n < 8) as usize);
            for (i, a) in dentro.iter().enumerate() {
                let (x, y) = a.sitio.lugar;
                let filo = x.hypot(y - 0.02) + a.sitio.radio;
                assert!(filo <= 0.292, "{} se sale con {n} y {ms} ms", a.nombre);
                for b in &dentro[i + 1..] {
                    let d = (x - b.sitio.lugar.0).hypot(y - b.sitio.lugar.1);
                    let falta = a.sitio.radio + b.sitio.radio - d;
                    assert!(
                        falta < 0.002,
                        "{} y {} se enciman {falta} con {n} y {ms} ms",
                        a.nombre,
                        b.nombre
                    );
                }
            }
        }
    }
}

#[test]
fn tocar_la_burbuja_de_otro_me_deja_en_casa() {
    let m = Mentira::nueva();
    let valentina = m.estado().amigos[2].id;
    m.mandar(comun::api::Orden::Entrar(valentina));
    let e = m.estado();
    assert_eq!(e.sala.as_ref().unwrap().fase, Fase::Tocando);
    let r = armar(&e);
    assert!(!r.abierta && de(&r, "Valentina").aro > 0.5);
    m.avanzar(std::time::Duration::from_secs(4));
    let r = armar(&m.estado());
    assert!(r.abierta && de(&r, "Mateo").sitio.radio < 0.06);
    assert!(!m.sucesos().iter().any(|s| matches!(s, Suceso::Toco(_))));
}

#[test]
fn se_ve_quien_esta_listo_y_quien_aloja() {
    use Insignia::{Aloja, Listo};
    let mut e = estado("juego");
    let insignia = |e: &Estado, quien: &str| de(&armar(e), quien).insignia;
    assert_eq!(insignia(&e, "Marisol"), Some(Listo));
    assert_eq!(insignia(&e, "Bruno"), None);
    // Quien ya lo abrió también.
    let s = e.sala.as_mut().unwrap();
    s.gente.iter_mut().for_each(|m| m.jugando = true);
    assert_eq!(insignia(&e, "Bruno"), Some(Listo));
    // Alojar dice más que estar listo, y solo aloja uno: puedo ser yo, y puede no ser quien abrió la burbuja.
    let (yo, marisol) = (e.yo.id, e.amigos[0].id);
    for quien in [marisol, yo] {
        e.sala.as_mut().unwrap().aloja = Some(comun::api::Aloja { quien, lista: true });
        let r = armar(&e);
        let alojan = r.puestos.iter().filter(|p| p.insignia == Some(Aloja));
        let alojan: Vec<_> = alojan.map(|p| p.quien).collect();
        let suyo = if quien == yo {
            Quien::Yo
        } else {
            Quien::Persona(quien)
        };
        assert_eq!(alojan, [suyo]);
        assert_eq!(insignia(&e, "Bruno"), Some(Listo));
    }
    let s = e.sala.as_mut().unwrap();
    (s.juego, s.aloja) = (None::<JuegoEnSala>, None);
    assert_eq!(insignia(&e, "Marisol"), None);
}

/// La tarjeta de quien comparte cuelga de su burbuja, dentro de la mía, y con «Ahora no» ya no sale.
#[test]
fn quien_comparte_una_capsula_llama_desde_adentro() {
    let mut e = estado("oferta");
    let r = armar(&e);
    let suyo = de(&r, "Valentina");
    assert_eq!(suyo.llama, Some(Llamada::Comparte));
    assert_eq!(suyo.capsula.as_deref(), Some("Torneo de Canicas"));
    assert_eq!(r.puestos.iter().filter(|p| p.llama.is_some()).count(), 1);
    e.sala.as_mut().unwrap().oferta.as_mut().unwrap().apartada = true;
    assert!(armar(&e).puestos.iter().all(|p| p.llama.is_none()));
}

#[test]
fn en_una_ventana_angosta_nadie_se_sale() {
    for escena in ["casa", "sala", "tocan"] {
        for aspecto in [0.8, 1.2, 1.5, 2.4] {
            let r = Reparto::default().acomodar(&estado(escena), t(), aspecto);
            let borde = escena::TAN * aspecto;
            for p in &r.puestos {
                let (x, _) = p.sitio.lugar;
                assert!(
                    x.abs() + p.sitio.radio < borde,
                    "{escena} a {aspecto}: {p:?}"
                );
            }
        }
    }
}
