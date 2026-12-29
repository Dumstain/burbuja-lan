//! Instalar una cápsula y encender su programa: lo que se lee antes de decir que sí, aunque quien la hizo no quiera que se lea.
use super::{respiro::MEDIDAS, *};
use comun::api::{Capsula, ParaJuego};
use hojas::Origen;
use std::sync::{
    Mutex,
    mpsc::{Sender, channel},
};

#[path = "pruebas_bajar.rs"]
mod bajar;

const IDIOMAS: [Idioma; 2] = [Idioma::Es, Idioma::En];
/// Las que nadie querría que se leyeran, y dos de las de siempre.
const RARAS: [&str; 7] = [
    "al-tope",
    "sin-espacios",
    "en-blanco",
    "otras-letras",
    "impostora",
    "Fortaleza Polar",
    "isla-de-cubos",
];

impl Mesa {
    fn en(escena: &str, idioma: Idioma, medida: Vec2) -> Mesa {
        let mut m = Mesa::con(escena, idioma, Copia::AlDia);
        m.medida = medida;
        m
    }
    fn t(&self) -> &'static Frases {
        self.i.frases()
    }

    /// La hoja de instalar la que alguien comparte en esa escena.
    fn me_la_comparten(escena: &str, idioma: Idioma, medida: Vec2) -> Mesa {
        let mut m = Mesa::en(escena, idioma, medida);
        let i = &mut m.i;
        i.mandados
            .mandar(&*i.motor, Orden::MirarOferta, Asunto::MirarOferta);
        m.pasar(1.5);
        assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula));
        m
    }
    /// La de un archivo que se llama así.
    #[must_use]
    fn la_suelto(&mut self, nombre: &str) -> Carpeta {
        let hilo = format!("{:?}", std::thread::current().id());
        let (carpeta, ruta) = Carpeta::con(&hilo, &format!("{nombre}.burbuja"));
        self.i.soltar(&self.ctx.clone(), ruta);
        self.pasar(1.5);
        carpeta
    }
    /// Una hecha a mano.
    fn pregunta_por(&mut self, de: Origen, capsula: Capsula) {
        self.i.memoria.por_instalar = Some(PorInstalar {
            de,
            capsula,
            reemplaza: None,
            juegos: vec![],
        });
        let ya = self.hoja() == Some(Hoja::InstalarCapsula);
        self.i.abrir(&self.ctx.clone(), Hoja::InstalarCapsula);
        self.pasar(if ya { 0.1 } else { 0.8 });
    }
    fn en_pregunta(&self) -> &PorInstalar {
        assert_eq!(self.hoja(), Some(Hoja::InstalarCapsula));
        self.i.memoria.por_instalar.as_ref().unwrap()
    }
    /// Los letreros de la hoja: lo que se pintó antes que su título quedó debajo de ella.
    fn en_la_hoja(&self) -> &[(String, Rect)] {
        let titulo = |v: &(String, Rect)| v.0.starts_with(['¿', 'I']) && v.0.ends_with('?');
        let desde = self.a_la_vista.iter().position(titulo);
        &self.a_la_vista[desde.expect("no hay título")..]
    }

    /// Con la rueda, como llega en Windows y en Linux: no se pasa del final.
    fn baja(&mut self, cuanto: f32) {
        self.rueda_de(MouseWheelSource::Unknown, -cuanto);
    }

    /// Cómo se llama lo que tiene el foco.
    fn enfocado(&self) -> &str {
        let id = self.ctx.memory(|x| x.focused()).expect("nadie tiene foco");
        let caja = self.ctx.read_response(id).unwrap().rect;
        let suyo = |n: &&(accesskit::Role, String, Rect, bool)| {
            !n.1.is_empty() && n.2.center().distance(caja.center()) < 2.
        };
        let nodo = self.leido.iter().find(suyo);
        &nodo
            .unwrap_or_else(|| panic!("nadie en {caja}: {:?}", self.leido))
            .1
    }
    /// Lo que se va enfocando con el tabulador, desde donde está.
    fn recorre(&mut self, cuantos: usize) -> Vec<String> {
        let mut v = vec![self.enfocado().to_owned()];
        for _ in 1..cuantos {
            self.tecla(Key::Tab);
            v.push(self.enfocado().to_owned());
        }
        v
    }
}

/// Con qué palabras se dice cada permiso. A uno nuevo hay que ponerle las suyas para que esto compile.
fn palabras(p: &Permiso, t: &Frases) -> Vec<String> {
    let llena = |linea: &String| {
        let l = linea.replace("{host_ip}", t.hueco_ip_anfitrion);
        let l = l.replace("{host}", t.hueco_anfitrion);
        l.replace("{my_ip}", t.hueco_mi_ip)
            .replace("{my_name}", t.hueco_mi_nombre)
            .replace("{network}", t.hueco_red)
    };
    let puede = |que| format!("{} {que}", t.puede);
    let no_puede = |que| format!("{} {que}", t.no_puede);
    match p {
        Permiso::Escuchar { puertos } => {
            let se_lee = |p: &String| {
                let (clase, n) = p.split_once('/').unwrap();
                format!("{n} ({})", clase.to_uppercase())
            };
            puertos.iter().map(se_lee).collect()
        }
        Permiso::CodigoEncerrado => vec![
            t.servidor_encerrado.into(),
            no_puede(t.leer_archivos),
            no_puede(t.salir_a_internet),
        ],
        Permiso::AbrirPrograma { nombre, linea, .. } => {
            let mut v = vec![
                t.programa_con_permisos.into(),
                t.abrira(nombre),
                puede(t.cambiar_archivos),
                puede(t.salir_a_internet),
            ];
            if let Some(l) = linea {
                v.extend([t.lo_abre_asi.into(), llena(l)]);
            }
            v
        }
        Permiso::Argumentos { lineas } => {
            let rotulo = std::iter::once(t.abre_asi.to_owned());
            rotulo.chain(lineas.iter().map(llena)).collect()
        }
        Permiso::Manejar(e) => vec![t.maneja(e.nombre())],
    }
}
/// Lo que la hoja no dice de lo que pide.
fn calla(m: &Mesa, permisos: &[Permiso]) -> Vec<String> {
    let t = m.t();
    let todas = permisos.iter().flat_map(|p| palabras(p, t));
    todas.filter(|frase| !m.dice(frase)).collect()
}

/// Al tope de todo: treinta y dos puertos y noventa argumentos de trescientas letras.
#[test]
fn la_tramposa_se_lee_entera_y_no_se_acepta_sin_llegar_al_final() {
    for idioma in IDIOMAS {
        for medida in MEDIDAS {
            for con_la_rueda in [true, false] {
                let mut m = Mesa::me_la_comparten("oferta-tramposa", idioma, medida);
                let (t, que) = (m.t(), format!("{idioma:?} {medida:?} {con_la_rueda}"));
                let antes = m.motor.estado().capsulas.len();
                let permisos = m.en_pregunta().capsula.permisos.clone();
                assert_eq!(calla(&m, &permisos), [""; 0], "{que}");
                let suyos = m.en_la_hoja();
                let cortado = |p: &&(String, bool)| p.1 && suyos.iter().any(|s| s.0 == p.0);
                assert_eq!(m.pintado.iter().find(cortado), None, "{que}");

                for tecla in [Key::Enter, Key::Space, Key::Tab, Key::Tab, Key::Tab] {
                    m.tecla(tecla);
                    assert_ne!(m.enfocado(), t.instalar, "{que}");
                }
                let boton = m.caja(t.instalar);
                m.clic(boton.center());
                m.pasar(1.);
                assert_eq!(m.hoja(), Some(Hoja::InstalarCapsula), "{que}");
                assert!(!m.activo(t.instalar), "{que}");
                assert_eq!(m.motor.estado().capsulas.len(), antes, "{que}");

                if con_la_rueda {
                    // Casi al final todavía no es el final.
                    while m.dice(t.ver_lo_que_hara) {
                        assert!(!m.activo(t.instalar), "{que}");
                        m.baja(900.);
                    }
                } else {
                    // Son muchas pantallas, y cada `Enter` baja una: el foco no se mueve de ahí.
                    m.enfocar(t.ver_lo_que_hara);
                    for _ in 0..3 {
                        m.tecla(Key::Enter);
                        m.pasar(0.4);
                        assert_eq!(m.enfocado(), t.ver_lo_que_hara, "{que}");
                        assert!(!m.activo(t.instalar), "{que}");
                    }
                    m.baja(1e6);
                }
                assert!(m.activo(t.instalar), "{que}");
                m.enfocar(t.instalar);
                m.tecla(Key::Enter);
                m.pasar(1.);
                assert_eq!(m.motor.estado().capsulas.len(), antes + 1, "{que}");
            }
        }
    }
}

/// En las tres clases, venga de quien venga. Y lo que no pide no se dice.
#[test]
fn cada_permiso_deja_su_frase() {
    let escucha = Permiso::Escuchar {
        puertos: vec!["tcp/28900".into(), "udp/27000-27010".into()],
    };
    let recibe = Permiso::Argumentos {
        lineas: vec![
            "+connect {host_ip}:28900 +name \"{my_name}\"".into(),
            "--red {network} --de {host}".into(),
        ],
    };
    let abre = |linea: Option<&str>| Permiso::AbrirPrograma {
        nombre: "Fortaleza Polar Server".into(),
        busca: vec!["server.exe".into()],
        linea: linea.map(Into::into),
    };
    let clases = [
        None,
        Some(Permiso::CodigoEncerrado),
        Some(abre(None)),
        Some(abre(Some("--listen {my_ip}"))),
    ];
    for idioma in IDIOMAS {
        for medida in MEDIDAS {
            let mut m = Mesa::me_la_comparten("oferta-servidor", idioma, medida);
            let (t, amigo) = (m.t(), m.en_pregunta().de.clone());
            let base = m.en_pregunta().capsula.clone();
            for de in [amigo, Origen::Archivo("D:/x.burbuja".into())] {
                for corre in &clases {
                    for (puertos, linea) in
                        [(true, true), (true, false), (false, true), (false, false)]
                    {
                        let pide = [
                            puertos.then_some(&escucha),
                            corre.as_ref(),
                            linea.then_some(&recibe),
                        ];
                        let permisos: Vec<_> = pide.into_iter().flatten().cloned().collect();
                        let que = format!("{idioma:?} {medida:?} {de:?} {permisos:?}");
                        let capsula = Capsula {
                            permisos: permisos.clone(),
                            ..base.clone()
                        };
                        m.pregunta_por(de.clone(), capsula);
                        assert_eq!(calla(&m, &permisos), [""; 0], "{que}");

                        let receta = corre.is_none();
                        let programa = matches!(corre, Some(Permiso::AbrirPrograma { .. }));
                        let recibe_algo = t.puertos_a_la_vista("\0");
                        let recibe_algo = recibe_algo.split('\0').next().unwrap();
                        for (frase, toca) in [
                            (recibe_algo, puertos),
                            (t.abre_asi, linea),
                            // De una receta nunca se dice «No puede»: no hay nada encerrado de qué hablar.
                            (t.no_puede, *corre == Some(Permiso::CodigoEncerrado)),
                            (t.programa_con_permisos, programa),
                            // Lo que recibe el juego también es correr algo.
                            (t.solo_instrucciones, receta && !linea),
                            (t.cambia_como_abre, receta && linea),
                            // Vale para todas, también las de un archivo.
                            (t.de_confianza, true),
                        ] {
                            assert_eq!(m.dice(frase), toca, "«{frase}» en {que}");
                        }
                        // Lo que Burbuja llena sola no se enseña como código.
                        assert!(!m.dice("{"), "{:?}", m.nombres());
                    }
                }
            }
        }
    }
}

/// Lo que se ve encima de cada botón, o asomándose por él, es solo lo suyo. Y la advertencia queda entera.
#[test]
fn nada_tapa_un_boton() {
    for idioma in IDIOMAS {
        for medida in [vec2(853., 432.), MEDIDAS[0], MEDIDAS[1]] {
            for cual in RARAS {
                let mut m = Mesa::en("ocho-en-casa", idioma, medida);
                let _c = m.la_suelto(cual);
                let t = m.t();
                for baja in [0., 500., 1e6] {
                    m.baja(baja);
                    let que = format!("«{cual}» {idioma:?} {medida:?} {baja}");
                    let mira = |nombre: &str, suyos: &[(String, Rect)]| {
                        let caja = m.caja(nombre).shrink(1.);
                        let ajeno = |v: &&(String, Rect)| v.0 != nombre && v.1.intersects(caja);
                        let encima: Vec<_> = suyos.iter().filter(ajeno).collect();
                        assert!(encima.is_empty(), "{que}: en «{nombre}» {encima:?}");
                    };
                    for boton in [t.instalar, t.ahora_no, t.cerrar, t.de_confianza] {
                        mira(boton, m.en_la_hoja());
                    }
                    if m.dice(t.ver_lo_que_hara) {
                        assert!(!m.activo(t.instalar), "{que}");
                        // Este va flotando sobre lo que falta por leer: es él quien lo tapa.
                        let suyos = m.en_la_hoja();
                        let suyo = suyos.iter().rposition(|v| v.0 == t.ver_lo_que_hara);
                        mira(t.ver_lo_que_hara, &suyos[suyo.expect(&que)..]);
                    }
                }
                // Abajo está todo, en la ventana, y ya se puede contestar.
                let ventana = Rect::from_min_size(pos2(0., 0.), medida);
                for boton in [t.instalar, t.ahora_no, t.de_confianza] {
                    let caja = m.caja(boton);
                    assert!(
                        ventana.contains_rect(caja),
                        "{cual} {medida:?} {boton} {caja:?}"
                    );
                }
                assert!(m.activo(t.instalar), "{cual} {medida:?}");
            }
        }
    }
}

/// Una que abre un programa, con lo mismo hecho a todos sus textos.
fn con(texto: impl Fn(&str) -> String, base: &Capsula) -> Capsula {
    Capsula {
        nombre: texto("Isla"),
        autor: texto("Ana"),
        resumen: texto("Sola."),
        permisos: vec![
            Permiso::Escuchar {
                puertos: vec![texto("udp/2")],
            },
            Permiso::AbrirPrograma {
                nombre: texto("Barco"),
                busca: vec![],
                linea: Some(texto("--a")),
            },
            Permiso::Argumentos {
                lineas: vec![texto("+b")],
            },
        ],
        incluida: false,
        ..base.clone()
    }
}

/// Las que vienen con el programa las firma «Burbuja». Una de fuera puede escribir lo mismo.
#[test]
fn la_que_firma_como_nosotros_no_parece_nuestra() {
    let mut m = Mesa::nueva("casa");
    let mia = m
        .motor
        .estado()
        .capsulas
        .iter()
        .find(|c| c.incluida)
        .cloned();
    let mia = mia.unwrap();
    let t = m.t();
    let ajena = Capsula {
        incluida: false,
        ..mia.clone()
    };
    m.pregunta_por(Origen::Archivo("D:/x.burbuja".into()), ajena);
    assert!(m.dice(&t.firma_ajena(&mia.autor, &mia.version)));
    assert!(!m.dice(&t.hecha_por(&mia.autor, &mia.version)));
    assert!(!m.dice(&t.viene_con(&mia.version)));
}

/// El formato no deja pasar saltos, letras que volteen lo que sigue ni textos vacíos. Si un día pasan, tampoco engañan.
#[test]
fn ni_los_saltos_ni_lo_que_no_se_ve_cambian_lo_que_se_lee() {
    let mut m = Mesa::nueva("casa");
    let base = m.motor.estado().capsulas[0].clone();
    let t = m.t();
    let raro = |que: &str| format!("\n{que}\n\n\n\u{202e}\u{2800}\u{200b}\t{que}\r");
    let archivo = Origen::Archivo("D:/a\u{202e}gpj\n.burbuja".into());
    m.pregunta_por(archivo.clone(), con(raro, &base));
    for frase in [
        &t.instalar_titulo("Isla Isla"),
        "a gpj .burbuja",
        &t.hecha_por("Ana Ana", &base.version),
        "Sola. Sola.",
        &t.abrira("Barco Barco"),
        // En una orden lo raro se nota: ahí cada letra cuenta.
        "\u{fffd}--a\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}--a\u{fffd}",
    ] {
        assert!(m.dice(frase), "«{frase}» {:?}", m.nombres());
    }
    let invisible = |c: char| c.is_control() || matches!(c, '\u{200b}' | '\u{202e}' | '\u{2800}');
    let paso = m.pintado.iter().find(|p| p.0.contains(invisible));
    assert_eq!(paso, None);

    // Vacía, se le dice por su identificador, y todo lo que pide sigue ahí.
    m.i.hojas.cerrar(&m.ctx.clone());
    m.pasar(0.5);
    m.pregunta_por(archivo, con(|_| String::new(), &base));
    for frase in [
        &*t.instalar_titulo(&base.id),
        &*t.sin_autor(&base.version),
        t.programa_con_permisos,
        t.lo_abre_asi,
        t.abre_asi,
    ] {
        assert!(m.dice(frase), "«{frase}» {:?}", m.nombres());
    }
}

/// Los signos que van encima o debajo de una letra se apilan sin fin: ninguno llega a tapar lo de otro renglón.
#[test]
fn lo_que_se_apila_en_una_letra_no_tapa_lo_demas() {
    let mut m = Mesa::nueva("casa");
    let base = m.motor.estado().capsulas[0].clone();
    let apila = |que: &str| format!("{que}{}", "\u{301}\u{323}".repeat(60));
    m.pregunta_por(Origen::Archivo("D:/x.burbuja".into()), con(apila, &base));
    let alto = |s: &Shape| match s {
        Shape::Text(t) => t.galley.mesh_bounds.height() - t.galley.size().y,
        _ => 0.,
    };
    assert!(m.formas.iter().any(|s| alto(s) > 100.), "ya no se apilan");
    // El botón de bajar flota sobre lo que falta por leer.
    let flota = m.t().ver_lo_que_hara;
    let suyos = m.en_la_hoja().iter().filter(|v| v.0 != flota);
    let suyos: Vec<_> = suyos.collect();
    for (i, a) in suyos.iter().enumerate() {
        for b in &suyos[i + 1..] {
            let junto = a.1.intersect(b.1);
            // Medio renglón de 23: un cuarto que se sale cada uno.
            assert!(!junto.is_positive() || junto.height() < 12., "{a:?} {b:?}");
        }
    }
}

/// Ya puestas no gastan: ni la luz del vidrio, ni los hilos, ni el agua piden otro cuadro.
#[test]
fn quietas_no_piden_cuadros() {
    let quieta = |mut m: Mesa| {
        m.pasar(3.);
        for _ in 0..15 {
            m.cuadro(vec![]);
            assert!(!m.pide, "{:?}", m.nombres());
        }
    };
    for escena in ["oferta-servidor", "oferta-reemplaza"] {
        quieta(Mesa::me_la_comparten(escena, Idioma::Es, MEDIDAS[0]));
    }
    let mut m = Mesa::nueva("sala");
    m.i.preguntar_programa("fortaleza-polar".into(), "D:/polar/servidor.exe".into());
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::ProgramaCapsula));
    quieta(m);
    // Con un archivo en el aire los pide egui, sea el que sea. La hoja no agrega los suyos.
    let quien_pide = |ruta: &str, sale: bool| {
        let mut m = Mesa::nueva("casa");
        m.en_el_aire = vec![HoveredFile {
            path: Some(ruta.into()),
            ..Default::default()
        }];
        m.pasar(4.);
        assert_eq!(m.dice(m.i.frases().sueltala), sale);
        m.ctx.repaint_causes()
    };
    assert_eq!(
        quien_pide("D:/Isla.burbuja", true),
        quien_pide("D:/foto.png", false)
    );
}

/// Con cuáles de mis juegos se va a usar, y a cuál cápsula le quita el lugar.
#[test]
fn dice_con_que_juegos_se_va_a_usar() {
    let mut m = Mesa::nueva("casa");
    let t = m.t();
    let capsula = m.motor.estado().capsulas[0].clone();
    let para = |juego: &str, quita: Option<&str>| ParaJuego {
        juego: juego.into(),
        quita: quita.map(Into::into),
    };
    let (suyo, reglas) = (&*capsula.nombre, "Rally con Reglas");
    m.pregunta_por(Origen::Archivo("D:/x.burbuja".into()), capsula.clone());
    for (juegos, usa, quita) in [
        (vec![], None, None),
        // Es el que se llama igual que ella: sobra decirlo.
        (vec![para(suyo, None)], None, None),
        (
            vec![para(suyo, Some(reglas))],
            Some(suyo.to_owned()),
            Some(suyo),
        ),
        (
            vec![para("Rally", Some(reglas)), para("Karts", None)],
            Some("Rally, Karts".into()),
            Some("Rally"),
        ),
    ] {
        m.i.memoria.por_instalar.as_mut().unwrap().juegos = juegos;
        m.pasar(0.2);
        assert_eq!(m.dice("Se va a usar con:"), usa.is_some());
        assert_eq!(m.dice("va a ocupar el lugar"), quita.is_some());
        assert!(usa.is_none_or(|j| m.dice(&t.se_usara_con(&j))));
        assert!(quita.is_none_or(|j| m.dice(&t.quita_a(j, reglas))));
    }
}

/// Título, «Ver todo», Instalar, Ahora no y Cerrar.
#[test]
fn con_el_tabulador_se_recorre_en_orden() {
    let mut m = Mesa::me_la_comparten("oferta-tramposa", Idioma::Es, MEDIDAS[1]);
    let t = m.t();
    let titulo = t.instalar_titulo(&m.en_pregunta().capsula.nombre);
    let espera = [&*titulo, t.ver_lo_que_hara, t.ahora_no, t.cerrar];
    assert_eq!(m.recorre(4), espera);

    // La de siempre cabe entera, también en la ventana chica.
    for idioma in IDIOMAS {
        let mut m = Mesa::me_la_comparten("oferta-servidor", idioma, MEDIDAS[1]);
        let t = m.t();
        let titulo = t.instalar_titulo(&m.en_pregunta().capsula.nombre);
        let espera = [&*titulo, t.instalar, t.ahora_no, t.cerrar];
        assert_eq!(m.recorre(4), espera);
    }
}

/// La que ya tengo no se vuelve a instalar: se abre, y dice que ya está.
#[test]
fn la_que_ya_tengo_se_abre_y_lo_dice() {
    let mut m = Mesa::nueva("ocho-en-casa");
    let t = m.t();
    let suya = m.motor.estado().capsulas[0].clone();
    let _c = m.la_suelto(&suya.id);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    assert!(m.dice(&suya.nombre) && m.dice(t.ya_la_tienes) && !m.dice(t.instalar));
    // Con las demás debajo, y sin repetirlo si se abre de otra forma.
    m.tecla(Key::Escape);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    assert!(!m.i.memoria.ya_la_tenia);
}

/// Si es la única, la pestaña ya es su hoja: no se le abre otra igual encima.
#[test]
fn con_una_sola_se_queda_en_la_pestana() {
    let mut m = Mesa::nueva("sin-capsulas");
    let t = m.t();
    let _c = m.la_suelto("isla-de-cubos");
    m.tocar(t.instalar);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    assert!(m.dice(t.quitar_de_esta_pc) && !m.dice(t.ya_la_tienes));
    let _c = m.la_suelto("isla-de-cubos");
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    assert!(m.dice(t.ya_la_tienes));
    m.tecla(Key::Escape);
    m.pasar(1.);
    m.ver_capsulas();
    assert!(m.dice(t.quitar_de_esta_pc) && !m.dice(t.ya_la_tienes));
    // Con otra ya hay repisa a donde regresar.
    let _c = m.la_suelto("Fortaleza Polar");
    m.tocar(t.instalar);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
}

/// Instala, publica la foto y luego contesta, como el de verdad: aquí, justo después de que alguien vio la de antes.
struct Ansioso {
    motor: Arc<Mentira>,
    pedido: Mutex<Vec<(Orden, Sender<Resultado>)>>,
}
impl Motor for Ansioso {
    fn estado(&self) -> Arc<Estado> {
        let antes = self.motor.estado();
        for (orden, dice) in self.pedido.lock().unwrap().drain(..) {
            let _ = dice.send(self.motor.mandar(orden).recv().unwrap());
        }
        antes
    }
    fn mandar(&self, orden: Orden) -> Receiver<Resultado> {
        if !matches!(orden, Orden::InstalarCapsula(_)) {
            return self.motor.mandar(orden);
        }
        let (dice, oye) = channel();
        self.pedido.lock().unwrap().push((orden, dice));
        oye
    }
    fn sucesos(&self) -> Vec<Suceso> {
        self.motor.sucesos()
    }
    fn imagen(&self, foto: &comun::api::Foto) -> Option<PathBuf> {
        self.motor.imagen(foto)
    }
    fn al_cambiar(&self, _: Arc<dyn Fn() + Send + Sync>) {}
    fn apagar(&self) {}
}

#[test]
fn la_recien_instalada_se_queda_abierta_aunque_la_respuesta_le_gane_a_la_foto() {
    let mut m = Mesa::nueva("ocho-en-casa");
    let motor = Arc::new(Ansioso {
        motor: m.motor.clone(),
        pedido: Mutex::default(),
    });
    let caras = Caras::inmediatas(&m.ctx);
    m.i = Interfaz::nueva(motor, Box::new(m.falsos.clone()), caras);
    let _c = m.la_suelto("isla-de-cubos");
    let nombre = m.en_pregunta().capsula.nombre.clone();
    m.tocar("Instalar");
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    assert!(m.dice(&nombre) && !m.dice("Ya la tienes"));
}

/// Desde un archivo larguísimo leído hasta el final: su hoja, y luego la lista, empiezan arriba.
#[test]
fn despues_de_instalar_nada_queda_a_medio_bajar() {
    let mut m = Mesa::nueva("ocho-en-casa");
    let _c = m.la_suelto("al-tope");
    m.baja(1e6);
    m.tocar("Instalar");
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::UnaCapsula));
    m.tecla(Key::Escape);
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::Juegos));
    let t = m.t();
    let (arriba, pestana) = (m.caja(t.juegos), m.caja(t.capsulas));
    assert!(arriba.top() > 40. && pestana.top() > 40. && pestana.bottom() < 300.);
}

/// La que se acepta sale volando de donde se veía: se apunta dónde quedó.
#[test]
fn el_vidrio_queda_apuntado() {
    for (escena, medida) in [
        ("oferta-servidor", MEDIDAS[0]),
        ("oferta-tramposa", MEDIDAS[1]),
    ] {
        let m = Mesa::me_la_comparten(escena, Idioma::Es, medida);
        let visto = m.i.memoria.vidrio.as_ref().unwrap();
        assert_eq!(visto.id, m.en_pregunta().capsula.id);
        let hoja = Rect::from_center_size(pos2(medida.x / 2., medida.y / 2.), vec2(620., medida.y));
        assert!(hoja.contains(visto.centro) && visto.centro.x < medida.x / 2. - 150.);
        assert!((70. ..=120.).contains(&visto.d), "{}", visto.d);
    }
}

/// La orden que se va a correr, tal cual para quien escucha, y nada escondido para quien la ve.
#[test]
fn encender_ensena_la_orden_entera() {
    for medida in MEDIDAS {
        let mut m = Mesa::en("sala", Idioma::Es, medida);
        let t = m.t();
        let larga = "--mundo=archipielago ".repeat(400);
        for (programa, recibe) in [
            (r"D:\polar\servidor.exe", "--listen 10.77.0.2"),
            (
                "D:\\Mis juegos\\\u{202e}exe.tpircs\\servidor.exe",
                "--listen 10.77.0.2",
            ),
            (r"D:\polar\servidor.exe", larga.trim_end()),
        ] {
            let comillas = if programa.contains(' ') { "\"" } else { "" };
            let orden = format!("{comillas}{programa}{comillas} {recibe}");
            m.i.memoria.por_encender = Some(PorEncender {
                id: "fortaleza-polar".into(),
                nombre: "Servidor\n\u{202e}polar".into(),
                ruta: programa.into(),
                orden: orden.clone(),
            });
            m.i.abrir(&m.ctx.clone(), Hoja::ProgramaCapsula);
            m.pasar(1.);
            assert!(m.leido.iter().any(|n| n.1 == orden), "{:?}", m.nombres());
            assert!(m.dice(t.programa_permisos) && m.dice(t.se_va_a_correr));
            assert!(
                m.dice(&t.encender_titulo("Servidor polar")),
                "{:?}",
                m.nombres()
            );
            // El programa en su renglón, y abajo lo que recibe.
            let suya = format!("{}\n{recibe}", programa.replace('\u{202e}', "\u{fffd}"));
            assert!(m.pintado.contains(&(suya, false)), "{:?}", m.pintado);
            let corta = recibe.len() < 100;
            assert_eq!(m.activo(t.encender), corta);
            m.baja(1e6);
            assert!(m.activo(t.encender) && m.dice(t.otro_archivo));
            m.tecla(Key::Escape);
            m.pasar(0.5);
        }
    }
}
