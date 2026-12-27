//! El trailer: 46 segundos en una sola toma. La tabla está en docs/video.md; la música va a 84 pulsos por minuto y los golpes de
//! imagen caen en el pulso.
use crate::{
    camara::Camara,
    cursor::{Blanco, Contesta, Cursor, Paso, clave},
    curva::tramo,
    director::juego,
    rodaje::{Acto, Obra, PASO, Rodaje},
    rotulista::{Sitio, Titulo},
};
use comun::api::{Escudo, Idioma, Motivo, Orden, Presencia, Puerta};
use eframe::egui::{Id, Vec2, vec2};
use escena::{Poner, YO};

const PULSO: f64 = 60. / 84.;
const DURA: f64 = 46. + 3. * PASO;
/// Con título, la ventana es muy ancha: la burbuja queda a la derecha y las palabras tienen su lugar.
const MAR: Vec2 = vec2(2400., 900.);
/// Con el cursor, los botones de los lados tienen que verse.
const CASA: Vec2 = vec2(1600., 900.);
const SALA: Vec2 = vec2(1760., 900.);

/// Los segundos en que la ventana mide otra cosa. Se cambia con la orilla retirada: el mar sigue igual y no se nota.
const VENTANAS: [(f64, f64, Vec2); 2] = [(12.1, 17.62, CASA), (29.82, 34.9, SALA)];
/// Cuándo empieza a subir la orilla, cuándo está, cuándo empieza a irse y cuándo ya no está. Con el Escudo abierto estorba: se va
/// en cuanto se toca su botón.
const ORILLA: [[f64; 4]; 3] = [
    [12.1, 12.85, 17.14, 17.6],
    [22.0, 22.6, 25.95, 26.6],
    [29.82, 30.2, 30.45, 31.15],
];
/// El golpe en que crece la burbuja.
const GOLPE: f64 = 24. * PULSO;
const ESCUDO: f64 = 42.5 * PULSO;
const NOCHE: f64 = 48. * PULSO;
const REVIENTA: f64 = 45.10;

/// Un clic cuya respuesta se ve en ese segundo.
fn toca(aprieta: f64, contesta: f64, que: Contesta) -> Paso {
    Paso::Toca(aprieta, contesta - PASO, que)
}

pub fn obra(idioma: Idioma) -> anyhow::Result<Obra> {
    let t = textos::para(idioma);
    let gel = || Blanco::Id(Id::unique("orilla-centro"));
    let jugar = Blanco::Id(Id::unique("orilla-juego"));
    let luna = "carrera-lunar".to_owned();
    let portada = Blanco::Id(Id::unique(("portada", Some(&luna))));
    let mano = vec![
        // Abrir mi burbuja.
        Paso::Entra(12.9, Blanco::Punto(610., 330.)),
        Paso::Va(12.95, 15., gel(), vec2(66., 8.)),
        toca(
            23. * PULSO,
            GOLPE,
            Contesta::Orden(|o| *o == Orden::AbrirSala),
        ),
        Paso::Sale(17.3),
        // Elegir juego, y a jugar.
        Paso::Entra(22.05, Blanco::Punto(430., 640.)),
        Paso::Va(22.05, 22.68, gel(), vec2(66., 8.)),
        toca(22.71, 32. * PULSO, Contesta::Abre(t.juegos.into())),
        Paso::Va(23.1, 24.05, portada, vec2(14., 10.)),
        toca(
            24.13,
            34. * PULSO,
            Contesta::Orden(|o| matches!(o, Orden::ElegirJuego(_))),
        ),
        Paso::Va(24.55, 25.45, jugar, vec2(74., 8.)),
        toca(25.56, 36. * PULSO, Contesta::Orden(|o| *o == Orden::Jugar)),
        Paso::Sale(25.95),
        // El Escudo.
        Paso::Entra(29.72, Blanco::Punto(560., 640.)),
        Paso::Va(
            29.83,
            30.2,
            Blanco::Id(Id::unique("orilla-escudo")),
            vec2(34., 4.),
        ),
        toca(30.21, ESCUDO, Contesta::Abre(t.escudo.into())),
        Paso::Va(
            30.75,
            31.5,
            Blanco::Dice(juego("Carrera Lunar", idioma).into()),
            vec2(-250., 16.),
        ),
        Paso::Va(
            31.75,
            32.3,
            Blanco::Dice(t.siempre_cerrado.into()),
            vec2(-60., 12.),
        ),
        Paso::Va(
            32.45,
            32.9,
            Blanco::Dice(t.intentos_detenidos(2)),
            vec2(-60., 10.),
        ),
        Paso::Va(33.4, 34., Blanco::Dice(t.cerrar.into()), vec2(4., 4.)),
        toca(34.13, NOCHE, Contesta::Cierra),
        Paso::Sale(34.4),
    ];
    Ok(Obra {
        dura: DURA,
        cuadros_por_segundo: 60,
        salida: [1920, 1080],
        ventana,
        densidad: 2.4,
        escena: "casa",
        camara: Camara::nueva(&[
            // Mar: yo solo.
            (0., -252., 438., 1260.),
            (5.2, -226., 428., 1130.),
            // Se abre: los amigos.
            (7.6, -345., 446., 1560.),
            (10.4, -328., 442., 1480.),
            // Mano: toda la interfaz, y luego el botón.
            (12.1, 0., 450., 1598.),
            (12.8, 0., 451., 1594.),
            (15., 0., 575., 1150.),
            (16.85, 0., 584., 1118.),
            // Mar: la burbuja empuja a la cámara.
            (18.7, -400., 450., 1600.),
            (21.6, -390., 454., 1560.),
            // Mano: el juego.
            (23.1, 0., 513., 1370.),
            (24.2, 0., 516., 1360.),
            (25.6, 0., 499., 1420.),
            // Mar: ahí están.
            (27.15, -400., 450., 1600.),
            (29.1, -388., 454., 1550.),
            // Mano: el Escudo.
            (30.3, 82., 450., 1594.),
            (31.4, -208., 552., 1236.),
            (34.35, -204., 556., 1222.),
            // Mar: la noche.
            (36.4, -400., 450., 1600.),
            (39.3, -386., 454., 1545.),
            // La marca.
            (41.2, 0., 450., 1600.),
            (DURA, 0., 450., 1590.),
        ]),
        titulos: titulos(idioma),
        mano: Cursor::nuevo(mano)?,
        carga: None,
        actos: actos(),
        cada: Box::new(cada),
        velo: |t| {
            if t < 10. {
                ([1., 1., 1.], 0.55 * (1. - tramo(t, 0., 1.7)) as f32)
            } else {
                (
                    [0.012, 0.055, 0.105],
                    tramo(t, REVIENTA + 0.2, DURA - 0.1) as f32,
                )
            }
        },
        bucle: 0.,
    })
}

fn titulos(idioma: Idioma) -> Vec<Titulo> {
    let en = idioma == Idioma::En;
    let grande = |de, a, es, ingles, noche| Titulo {
        de,
        a,
        texto: if en { ingles } else { es },
        talla: 104.,
        sitio: Sitio::Izquierda,
        noche,
        marca: false,
    };
    let al_centro = |de, y, talla, texto| Titulo {
        de,
        a: DURA + 9.,
        texto,
        talla,
        sitio: Sitio::Centro(y),
        noche: true,
        marca: false,
    };
    vec![
        grande(
            0.9,
            5.3,
            "¿Te acuerdas\nde jugar todos\nen la misma casa?",
            "Remember when\nyou all played\nin the same house?",
            false,
        ),
        grande(
            6.1,
            10.5,
            "Tus amigos\nya no viven\na la vuelta.",
            "Your friends\nno longer live\nnext door.",
            false,
        ),
        grande(
            17.9,
            22.4,
            "Una burbuja.\nLa misma red.",
            "One bubble.\nThe same\nnetwork.",
            false,
        ),
        grande(
            26.38,
            29.7,
            "Abren el juego\ny ahí están.",
            "Open the game,\nand there\nthey are.",
            false,
        ),
        grande(
            30.85,
            34.25,
            "Se ve\ntu juego,\nno tu PC.",
            "They see\nyour game,\nnot your PC.",
            false,
        ),
        grande(
            35.4,
            39.4,
            "Con los\nde siempre.",
            "With the\nsame old crew.",
            true,
        ),
        Titulo {
            marca: true,
            ..al_centro(40.55, 796., 150., "")
        },
        al_centro(
            41.,
            914.,
            44.,
            if en {
                "Free. No accounts. Windows and Linux."
            } else {
                "Gratis. Sin cuentas. Windows y Linux."
            },
        ),
        al_centro(41.25, 976., 36., "burbuja-lan.pages.dev"),
    ]
}

fn actos() -> Vec<Acto> {
    fn a(t: f64, f: impl FnOnce(&mut Rodaje) -> anyhow::Result<()> + 'static) -> Acto {
        (t, Box::new(f))
    }
    /// Entra, la membrana ondula por su lado y su hilo se enciende.
    fn entra(t: f64, nombre: &'static str) -> [Acto; 3] {
        [
            a(t, move |r| r.director.entrar(nombre)),
            a(t + 0.16, move |r| {
                let quien = clave(r.director.quien(nombre)?);
                r.toma.estudio.fondo.con(|e| {
                    if let Some(l) = e.lugar(quien) {
                        let (x, y) = e.a_escena(l.x, l.y);
                        e.golpear(x, y);
                    }
                });
                Ok(())
            }),
            a(t + 0.42, move |r| r.director.enlazar(nombre)),
        ]
    }
    let despierta =
        |t, n: &'static str| a(t, move |r| r.director.presencia(n, Presencia::Despierto));
    let mut v = vec![
        a(-9., |r| {
            r.director.esconder();
            r.director
                .cambiar(|e, _| e.red = comun::api::Conexion::Buscando);
            Ok(())
        }),
        a(5.7, |r| {
            r.director
                .cambiar(|e, _| e.red = comun::api::Conexion::Lista);
            Ok(())
        }),
        a(5.75, |r| r.director.aparecer("Marisol")),
        a(5.95, |r| r.director.aparecer("Diego")),
        a(6.15, |r| r.director.aparecer("Valentina")),
        a(6.35, |r| r.director.aparecer("Inés")),
        // Los lugares de afuera se reparten en este orden: Inés se queda esperando del lado derecho.
        a(16.8, |r| {
            r.director.cambiar(|e, _| e.amigos.rotate_right(1));
            Ok(())
        }),
        despierta(10. * PULSO, "Marisol"),
        despierta(12. * PULSO, "Diego"),
        despierta(13. * PULSO, "Valentina"),
        despierta(15. * PULSO, "Inés"),
        a(34.5 * PULSO, |r| r.director.listo("Marisol")),
        a(35. * PULSO, |r| r.director.listo("Diego")),
        a(35.5 * PULSO, |r| r.director.listo("Valentina")),
        a(38. * PULSO, |r| {
            r.director.dice("Marisol", "Ya los veo", "I can see you")
        }),
        a(40. * PULSO, |r| {
            r.director.dice("Diego", "Yo también", "Me too")
        }),
        a(29.5, |r| {
            escudo(r);
            Ok(())
        }),
        a(45. * PULSO, |r| {
            r.director.cambiar(|e, _| {
                if let Some(s) = &mut e.sala {
                    s.escudo.detenidos = 2;
                }
            });
            Ok(())
        }),
        a(REVIENTA, |r| {
            r.director.cambiar(|e, s| {
                e.sala = None;
                s.push(comun::api::Suceso::Revento { por: None });
            });
            Ok(())
        }),
    ];
    v.extend(entra(26. * PULSO, "Marisol"));
    v.extend(entra(28. * PULSO, "Valentina"));
    v.extend(entra(30. * PULSO, "Diego"));
    v.extend(entra(52. * PULSO, "Inés"));
    v
}

/// Lo que el Escudo ve con el juego abierto: una sola puerta.
pub fn escudo(r: &Rodaje) {
    let en = r.idioma == Idioma::En;
    let dice = |es, ingles| if en { ingles } else { es };
    let puerta = |puerto, udp, programa: &str, motivo| Puerta {
        puerto,
        udp,
        programa: programa.into(),
        abierta: motivo == Motivo::Sala,
        motivo,
        tocada: false,
    };
    let puertas = vec![
        puerta(27015, true, juego("Carrera Lunar", r.idioma), Motivo::Sala),
        puerta(
            631,
            false,
            dice("Impresora de la casa", "Home printer"),
            Motivo::Trabajo,
        ),
        puerta(
            1900,
            true,
            dice("Música en la red", "Music sharing"),
            Motivo::Trabajo,
        ),
    ];
    r.director.cambiar(|e, _| {
        if let Some(s) = &mut e.sala {
            s.escudo = Escudo {
                puertas,
                detenidos: 1,
                bloqueados_por_windows: vec![],
            };
        }
    });
}

fn ventana(t: f64) -> Vec2 {
    let otra = VENTANAS.iter().find(|v| (v.0..v.1).contains(&t));
    otra.map_or(MAR, |v| v.2)
}

fn cada(r: &mut Rodaje, t: f64) -> anyhow::Result<()> {
    let sube = ORILLA
        .iter()
        .map(|[a, b, c, d]| tramo(t, *a, *b) - tramo(t, *c, *d));
    let orilla = sube.fold(0., f64::max);
    r.toma.retiro = 1. - orilla as f32;
    // La pastilla del juego cambia de día a noche de golpe: los letreros se apagan y vuelven ya con luz de noche.
    // Desde que se abre el Escudo ya están apagados, para que ningún dicho se asome detrás de la hoja.
    let apagon = tramo(t, ESCUDO, ESCUDO + 0.35) - tramo(t, NOCHE + 0.52, NOCHE + 1.);
    r.toma.letreros = 1. - (apagon + tramo(t, 39.35, 39.85)) as f32;
    // Amanece; y en la noche la escena tarda un poco más que la luz, así que llega a los dos segundos.
    let amanece = 0.14 * (1. - tramo(t, -0.5, 3.));
    r.toma.estudio.noche = (amanece + tramo(t, NOCHE, NOCHE + 0.9)) as f32;
    let corre = 0.12 + 0.83 * tramo(t, 36. * PULSO, 37. * PULSO);
    r.director.trafico(corre as f32, t);
    // La burbuja «+» es de la interfaz: en el mar no va.
    let mas = Poner {
        alfa: Some(if orilla > 0.02 { 1. } else { 0. }),
        ..Default::default()
    };
    r.toma.estudio.fondo.con(|e| e.poner(1, mas));
    if (GOLPE..28. * PULSO).contains(&t) {
        // Su lugar de afuera queda bajo el título: espera más arriba.
        let quien = clave(r.director.quien("Valentina")?);
        let arriba = Poner {
            lugar: Some((-0.42, 0.29)),
            ..Default::default()
        };
        r.toma.estudio.fondo.con(|e| e.poner(quien, arriba));
    }
    if t > 39.3 {
        alejar(r, t)?;
    }
    Ok(())
}

/// La burbuja se va haciendo chica con todos adentro. Cada quien va a su lugar con un resorte que llega tarde; la membrana no
/// tiene resorte, así que se le resta lo mismo.
fn alejar(r: &mut Rodaje, t: f64) -> anyhow::Result<()> {
    const LEJOS: f64 = 0.42;
    /// Lo que se atrasa el lugar y el radio de una burbuja respecto a lo que se le pide.
    const TARDA: (f64, f64) = (8.6 / 26., 13. / 90.);
    let k = |t| (1. - (1. - LEJOS) * tramo(t, 39.4, 41.)) as f32;
    let (lugar, radio) = (k(t), k(t - TARDA.0 + TARDA.1));
    r.toma.cerca = k(t - TARDA.0);
    // Los mismos lugares que reparte la interfaz con cuatro personas.
    let mut todos = vec![(YO, (0., -0.025), 0.078)];
    for (i, (nombre, ms)) in [
        ("Marisol", 9.),
        ("Valentina", 23.),
        ("Diego", 42.),
        ("Inés", 67.),
    ]
    .into_iter()
    .enumerate()
    {
        let d = 0.172 + 0.036 * ((ms - 10.) / 140f32).max(0.);
        let (sen, cos) = (180. - 60. * i as f32).to_radians().sin_cos();
        todos.push((
            clave(r.director.quien(nombre)?),
            (d * cos, d * sen - 0.025),
            0.055,
        ));
    }
    let alfa = Some(if t > REVIENTA { 0. } else { 1. });
    r.toma.estudio.fondo.con(|e| {
        for (quien, (x, y), tamano) in todos {
            let p = Poner {
                lugar: Some((x * lugar, 0.02 + (y - 0.02) * lugar)),
                radio: Some(tamano * radio),
                alfa,
                ..Default::default()
            };
            e.poner(quien, p);
        }
    });
    Ok(())
}
