//! La interfaz entera contra el motor de mentira, sin gráfica: se toca, se escribe y se mira qué pidió y qué enseña.
use super::*;
use crate::{
    fondo::Fondo,
    letra,
    piezas::{self, Techo},
    tema::{Colores, Estilo},
    ventana::Accion,
};
use comun::api::{Idioma, Suceso};
use eframe::egui::{
    Event, HoveredFile, Id, Key, Modifiers, MouseWheelSource, MouseWheelUnit, OutputCommand,
    PointerButton, Pos2, RawInput, Shape, TouchPhase, accesskit, pos2, vec2,
};
use eframe::epaint::ClippedShape;
use falsos::{Falsos, Titere};
use mentira::Mentira;
use servicios::{Avance, QueArchivo};
use std::time::Duration;

#[path = "pruebas_archivos.rs"]
mod archivos;
#[path = "pruebas_avatares.rs"]
mod avatares;
#[path = "pruebas_avisos.rs"]
mod avisos;
#[path = "pruebas_capsulas.rs"]
mod capsulas;
#[path = "pruebas_cerca.rs"]
mod cerca;
#[path = "pruebas_chica.rs"]
mod chica;
#[path = "pruebas_compartir.rs"]
mod compartir;
#[path = "pruebas_contrato.rs"]
mod contrato;
#[path = "pruebas_dobles.rs"]
mod dobles;
#[path = "pruebas_emulador.rs"]
mod emulador;
#[path = "pruebas_enlaces.rs"]
mod enlaces;
#[path = "pruebas_falsos.rs"]
mod falsos;
#[path = "pruebas_foco.rs"]
mod foco;
#[cfg(feature = "estudio")]
#[path = "pruebas_gasto.rs"]
mod gasto;
#[path = "pruebas_guardada.rs"]
mod guardada;
#[path = "pruebas_horas.rs"]
mod horas;
#[path = "pruebas_instalar.rs"]
mod instalar;
#[path = "pruebas_juegos.rs"]
mod juegos;
#[path = "pruebas_momento.rs"]
mod momento;
#[path = "pruebas_mudanza.rs"]
mod mudanza;
#[path = "pruebas_novedad.rs"]
mod novedad;
#[path = "pruebas_partida.rs"]
mod partida;
#[path = "pruebas_preguntas.rs"]
mod preguntas;
#[path = "pruebas_quitar.rs"]
mod quitar;
#[path = "pruebas_respiro.rs"]
mod respiro;
#[path = "pruebas_rotulos.rs"]
mod rotulos;
#[path = "pruebas_sala.rs"]
mod sala;
#[path = "pruebas_soltando.rs"]
mod soltando;
#[path = "pruebas_sonidos.rs"]
mod sonidos;
#[path = "pruebas_tarjetas.rs"]
mod tarjetas;
#[path = "pruebas_version.rs"]
mod version;

struct Mesa {
    ctx: Context,
    fondo: Fondo,
    reloj: f64,
    motor: Arc<Mentira>,
    i: Interfaz,
    falsos: Falsos,
    sonidos: Vec<Sonido>,
    /// Lo último que se copió.
    copiado: String,
    /// Lo que un lector de pantalla puede leer o tocar ahora.
    leido: Vec<(accesskit::Role, String, Rect, bool)>,
    /// Lo que un lector de pantalla anuncia solo.
    anuncia: Vec<String>,
    /// Lo que se pintó de verdad, y si salió cortado con «…».
    pintado: Vec<(String, bool)>,
    /// Todo lo que se pintó, con su lugar, y el recorte de cada cosa.
    formas: Vec<Shape>,
    recortes: Vec<Rect>,
    /// Cada letrero y el pedazo suyo que se ve: lo que se desplaza queda recortado.
    a_la_vista: Vec<(String, Rect)>,
    /// Pidió cerrar la ventana.
    cerro: bool,
    /// Con «menos movimiento».
    quieto: bool,
    /// La última página que se abrió.
    pagina: String,
    /// Dibujar también el techo, y lo que se le pidió.
    con_techo: bool,
    al_techo: Option<Accion>,
    /// El último cuadro pidió otro enseguida: algo se está moviendo.
    pide: bool,
    medida: Vec2,
    /// Lo que se trae arrastrando.
    en_el_aire: Vec<HoveredFile>,
}

impl Mesa {
    fn nueva(escena: &str) -> Mesa {
        Mesa::con(escena, Idioma::Es, Copia::AlDia)
    }

    /// El idioma va dicho: el del sistema cambia de una computadora a otra.
    fn con(escena: &str, idioma: Idioma, copia: Copia) -> Mesa {
        Mesa::ante(escena, idioma, copia, Fondo::default())
    }

    /// Sin escena no hay burbujas ni nombres: a casi nada de aquí le hacen falta.
    fn ante(escena: &str, idioma: Idioma, copia: Copia, fondo: Fondo) -> Mesa {
        let ctx = Context::default();
        letra::instalar(&ctx);
        ctx.enable_accesskit();
        let motor = Arc::new(Mentira::escena(escena).unwrap());
        hablar(&motor, idioma);
        let falsos = Falsos::default();
        falsos.copia.set(copia);
        let caras = Caras::inmediatas(&ctx);
        let mut m = Mesa {
            i: Interfaz::nueva(motor.clone(), Box::new(falsos.clone()), caras),
            ctx,
            fondo,
            reloj: 0.,
            motor,
            falsos,
            sonidos: vec![],
            copiado: String::new(),
            leido: vec![],
            anuncia: vec![],
            pintado: vec![],
            formas: vec![],
            recortes: vec![],
            a_la_vista: vec![],
            cerro: false,
            quieto: false,
            pagina: String::new(),
            con_techo: false,
            al_techo: None,
            pide: false,
            medida: vec2(1180., 760.),
            en_el_aire: vec![],
        };
        m.pasar(0.1);
        m
    }

    fn cuadro(&mut self, eventos: Vec<Event>) {
        const DT: f32 = 1. / 30.;
        self.reloj += DT as f64;
        self.motor.avanzar(Duration::from_secs_f32(DT));
        Estilo {
            dt: DT,
            quieto: self.quieto,
            ..Estilo::nuevo(Colores::dia(), Arc::default())
        }
        .poner(&self.ctx);
        self.i.logica(&self.ctx, self.reloj);
        let entrada = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), self.medida)),
            time: Some(self.reloj),
            events: eventos,
            hovered_files: self.en_el_aire.clone(),
            focused: true,
            ..Default::default()
        };
        let frase = self.i.frase();
        let mut sale = self.ctx.run_ui(entrada, |ui| {
            self.i.cuadro(ui, &self.fondo);
            if self.con_techo {
                let t = Techo {
                    frase: &frase,
                    minimizar: "minimizar",
                    agrandar: "agrandar",
                    cerrar: "cerrar la ventana",
                    agrandada: false,
                };
                self.al_techo = piezas::techo(ui, t).or(self.al_techo);
            }
        });
        sale.textures_delta.clear();
        for c in &sale.platform_output.commands {
            match c {
                OutputCommand::CopyText(t) => self.copiado.clone_from(t),
                OutputCommand::OpenUrl(u) => self.pagina.clone_from(&u.url),
                _ => {}
            }
        }
        self.cerro |= sale
            .viewport_output
            .values()
            .any(|v| v.commands.contains(&ViewportCommand::Close));
        self.pide = (sale.viewport_output.values()).any(|v| v.repaint_delay.is_zero());
        self.pintado = sale
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some((t.galley.text().to_owned(), t.galley.elided)),
                _ => None,
            })
            .collect();
        self.formas = sale.shapes.iter().map(|s| s.shape.clone()).collect();
        self.recortes = sale.shapes.iter().map(|s| s.clip_rect).collect();
        let se_ve = |s: &ClippedShape| match &s.shape {
            Shape::Text(t) => {
                let suyo = t.visual_bounding_rect().intersect(s.clip_rect);
                (suyo.is_positive()).then(|| (t.galley.text().to_owned(), suyo))
            }
            _ => None,
        };
        self.a_la_vista = sale.shapes.iter().filter_map(se_ve).collect();
        self.sonidos.extend(self.i.sonidos().iter().map(|s| s.0));
        if let Some(arbol) = &sale.platform_output.accesskit_update {
            let nodo = |n: &accesskit::Node| {
                let nombre = n.label().or(n.value()).unwrap_or_default().to_owned();
                let b = n.bounds().unwrap_or_default();
                let caja = Rect::from_min_max(
                    pos2(b.x0 as f32, b.y0 as f32),
                    pos2(b.x1 as f32, b.y1 as f32),
                );
                (n.role(), nombre, caja, !n.is_disabled())
            };
            self.leido = arbol.nodes.iter().map(|(_, n)| nodo(n)).collect();
            let vivos = arbol.nodes.iter().map(|(_, n)| n);
            let vivos = vivos.filter(|n| n.live() == Some(accesskit::Live::Polite));
            self.anuncia = vivos.map(|n| nodo(n).1).collect();
        }
    }

    fn pasar(&mut self, segundos: f32) {
        for _ in 0..(segundos * 30.).ceil() as u32 {
            self.cuadro(vec![]);
        }
    }

    fn dice(&self, texto: &str) -> bool {
        self.leido.iter().any(|n| n.1.contains(texto))
    }

    /// Toca el botón que se llama así; si hay varios en la lista de una hoja, el de más abajo.
    fn tocar(&mut self, nombre: &str) {
        let boton = |n: &&(accesskit::Role, String, Rect, bool)| {
            n.1 == nombre && n.3 && n.0 != accesskit::Role::Label && n.0 != accesskit::Role::Heading
        };
        // El que dice que sí a una pregunta tarda en contestar.
        if !self.leido.iter().any(|n| boton(&n)) {
            self.pasar(0.6);
        }
        // Los de la orilla quedan detrás de la hoja.
        let orilla = if self.hoja().is_some() { 610. } else { 760. };
        // Lo que está más abajo en una hoja larga se alcanza con la rueda.
        for _ in 0..12 {
            let suyos: Vec<_> = self.leido.iter().filter(boton).collect();
            if suyos.is_empty() || suyos.iter().any(|n| n.2.center().y < orilla) {
                break;
            }
            self.cuadro(vec![
                Event::PointerMoved(pos2(590., 400.)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., -120.),
                    phase: TouchPhase::Move,
                    source: MouseWheelSource::Trackpad,
                    modifiers: Modifiers::NONE,
                },
            ]);
            self.pasar(0.3);
        }
        let hay = self.leido.iter().filter(boton);
        let hay = hay
            .filter(|n| n.2.center().y < orilla)
            .max_by(|a, b| a.2.top().total_cmp(&b.2.top()));
        let p = hay
            .unwrap_or_else(|| panic!("no hay «{nombre}» en {:?}", self.nombres()))
            .2
            .center();
        self.clic(p);
        self.pasar(0.5);
    }

    fn clic(&mut self, p: Pos2) {
        self.cuadro(vec![Event::PointerMoved(p)]);
        self.cuadro(vec![boton(p, true)]);
        self.cuadro(vec![boton(p, false)]);
    }

    /// Si hay dos, el que contesta: el otro está detrás de la hoja.
    fn caja(&self, nombre: &str) -> Rect {
        let suyos = self.leido.iter().filter(|n| n.1 == nombre);
        let suyo = suyos.min_by_key(|n| !n.3);
        suyo.unwrap_or_else(|| panic!("no hay «{nombre}»")).2
    }

    fn nombres(&self) -> Vec<&str> {
        self.leido.iter().map(|n| n.1.as_str()).collect()
    }

    fn tecla(&mut self, key: Key) {
        self.cuadro(vec![tecla(key, true, false)]);
        self.cuadro(vec![tecla(key, false, false)]);
        self.pasar(0.3);
    }

    fn escribir(&mut self, texto: &str) {
        self.cuadro(vec![Event::Text(texto.into())]);
        self.pasar(0.1);
    }

    fn hoja(&self) -> Option<Hoja> {
        self.i.hojas.cual().copied()
    }

    fn sin_leer_confianza(&mut self) {
        let ajustes = Ajustes {
            leyo_confianza: false,
            ..self.motor.estado().ajustes.clone()
        };
        self.motor.mandar(Orden::Ajustar(ajustes));
        self.pasar(0.1);
    }

    fn amigo(&self, nombre: &str) -> Persona {
        let e = self.motor.estado();
        e.amigos.iter().find(|a| a.nombre == nombre).unwrap().id
    }
}

fn boton(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn tecla(key: Key, pressed: bool, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers: Modifiers::NONE,
    }
}

fn hablar(motor: &Mentira, idioma: Idioma) {
    let ajustes = Ajustes {
        idioma,
        ..motor.estado().ajustes.clone()
    };
    motor.mandar(Orden::Ajustar(ajustes));
}

/// Lo que termina un acceso directo en este sistema.
const ACCESO: &str = if cfg!(windows) { "lnk" } else { "desktop" };

/// Una carpeta que se borra sola.
struct Carpeta(PathBuf);
impl Carpeta {
    fn con(nombre: &str, archivo: &str) -> (Carpeta, PathBuf) {
        let c = std::env::temp_dir().join(format!("burbuja-i-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        let ruta = c.join(archivo);
        std::fs::write(&ruta, "muestra").unwrap();
        (Carpeta(c), ruta)
    }
}
impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn nacer_con_teclado_pone_el_nombre_y_se_instala_una_vez() {
    let mut m = Mesa::con("nacer", Idioma::Es, Copia::Falta);
    // Sin nombre, `Enter` no hace nada.
    m.tecla(Key::Enter);
    assert!(!m.motor.estado().yo.nacido);
    // Perdió el foco con `Enter`: el tabulador lo regresa.
    m.ctx
        .memory_mut(|x| x.request_focus(Id::unique("nacer-nombre")));
    m.escribir("  Lucía ");
    m.tecla(Key::Enter);
    m.pasar(0.3);
    let e = m.motor.estado();
    assert!(e.yo.nacido && e.yo.nombre == "Lucía", "{:?}", e.yo);
    assert_eq!(m.falsos.instalo.get(), 1);
    assert!(m.dice("Abrir mi burbuja"));
}

/// Con las letras de verdad, a lo que queda libre en 1366×768 al 150 % y en una todavía más chica.
#[test]
fn al_nacer_la_tarjeta_del_menu_no_tapa_la_pregunta() {
    for idioma in [Idioma::Es, Idioma::En] {
        for (ancho, alto) in [(853., 432.), (911., 464.), (960., 492.), (900., 600.)] {
            let mut m = Mesa::con("nacer", idioma, Copia::Falta);
            m.medida = vec2(ancho, alto);
            m.pasar(0.2);
            let t = textos::para(idioma);
            let que = format!("{idioma:?} {ancho}×{alto}");
            let suya = |papel, nombre: &str| {
                let n = m.leido.iter().find(|n| n.0 == papel && n.1 == nombre);
                n.unwrap_or_else(|| panic!("{que}: no hay «{nombre}»")).2
            };
            let titulo = suya(accesskit::Role::Heading, t.nacer_pregunta);
            let tarjeta = suya(accesskit::Role::Label, t.menu_inicio_explicado);
            assert!(!titulo.intersects(tarjeta), "{que}: {titulo:?} {tarjeta:?}");
            assert!(titulo.left() >= 20., "{que}: {titulo:?}");
            let entera = (t.nacer_pregunta.to_owned(), false);
            assert!(m.pintado.contains(&entera), "{que}: {:?}", m.pintado);
        }
    }
}

#[test]
fn la_primera_burbuja_espera_a_que_lea_el_aviso() {
    let mut m = Mesa::nueva("casa");
    m.sin_leer_confianza();
    m.tocar("Abrir mi burbuja");
    assert_eq!(m.hoja(), Some(Hoja::AntesDeEmpezar));
    // Cerrarlo no es aceptar.
    m.tecla(Key::Escape);
    m.pasar(0.3);
    assert!(m.hoja().is_none() && m.motor.estado().sala.is_none());
    m.tocar("Abrir mi burbuja");
    m.pasar(0.3);
    m.tocar("Entendido");
    let e = m.motor.estado();
    assert!(e.sala.is_some() && e.ajustes.leyo_confianza);
    assert_eq!(m.hoja(), None);
}

#[test]
fn un_enlace_de_fuera_pregunta_y_nunca_entra_solo() {
    let mut m = Mesa::nueva("casa");
    m.sin_leer_confianza();
    let de = m.amigo("Valentina");
    let enlace =
        comun::enlace::de_burbuja(&de, &[7; 16], "Valentina", &Default::default(), Idioma::Es);
    m.i.enlace_de_fuera(enlace.clone());
    m.pasar(1.);
    assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
    assert!(m.motor.estado().sala.is_none());
    m.tocar("Ahora no");
    assert!(m.hoja().is_none() && m.motor.estado().sala.is_none());

    m.i.enlace_de_fuera(enlace);
    m.pasar(1.);
    m.tocar("Entrar");
    // Falta el aviso de confianza, que releva a la pregunta.
    assert_eq!(m.hoja(), Some(Hoja::AntesDeEmpezar));
    assert!(m.motor.estado().sala.is_none());
    m.pasar(0.3);
    m.tocar("Entendido");
    assert!(m.motor.estado().sala.is_some());
}

#[test]
fn un_enlace_roto_solo_avisa() {
    let mut m = Mesa::nueva("casa");
    for malo in ["burbuja://roto", "https://ejemplo.com", "\u{202e}\0", ""] {
        m.i.enlace_de_fuera(malo.into());
        m.pasar(0.3);
        assert!(m.hoja().is_none() && m.motor.estado().sala.is_none());
    }
    assert!(m.dice("Ese enlace no es de Burbuja"), "{:?}", m.nombres());
    assert!(m.sonidos.contains(&Sonido::Error));
}

#[test]
fn el_enlace_espera_a_que_tenga_nombre() {
    let mut m = Mesa::nueva("nacer");
    m.llega_un_enlace(9);
    m.pasar(0.5);
    assert_eq!(m.hoja(), None);
    m.escribir("Ana");
    m.tecla(Key::Enter);
    m.pasar(0.5);
    assert_eq!(m.hoja(), Some(Hoja::EnlaceDeFuera));
}

#[test]
fn un_numero_mal_escrito_se_dice_bajo_el_campo() {
    let mut m = Mesa::nueva("casa");
    m.i.abrir(&m.ctx.clone(), Hoja::Agregar);
    m.pasar(0.6);
    let campo = Id::unique("agregar-campo");
    m.ctx.memory_mut(|x| x.request_focus(campo));
    m.escribir("4539 1488 0343 6468");
    m.tecla(Key::Enter);
    assert!(m.i.memoria.agregar.queja.is_some());
    assert!(m.motor.estado().enviadas.is_empty());
    // Al corregir, la queja se va.
    m.ctx.memory_mut(|x| x.request_focus(campo));
    m.escribir("1");
    assert!(m.i.memoria.agregar.queja.is_none());
    m.i.memoria.agregar.texto = "4539 1488 0343 6467".into();
    m.ctx.memory_mut(|x| x.request_focus(campo));
    m.pasar(0.1);
    m.tecla(Key::Enter);
    assert_eq!(m.motor.estado().enviadas.len(), 1);
    assert!(m.i.memoria.agregar.texto.is_empty());
}

#[test]
fn quien_llama_suena_pide_atencion_una_vez_y_con_hoja_se_anuncia() {
    let mut m = Mesa::nueva("casa");
    m.i.abrir(&m.ctx.clone(), Hoja::Tu);
    m.pasar(0.5);
    assert!(!m.i.atencion());
    assert!(m.motor.poner_escena("solicitud"));
    hablar(&m.motor, Idioma::Es);
    m.pasar(0.3);
    assert!(m.dice("Mateo quiere agregarte"), "{:?}", m.nombres());
    assert!(m.sonidos.contains(&Sonido::Invitacion), "{:?}", m.sonidos);
    assert!(m.i.atencion() && !m.i.atencion());
}

#[test]
fn la_hoja_de_la_sala_se_cierra_si_la_sala_se_cierra() {
    let mut m = Mesa::nueva("sala");
    m.tocar("Escudo");
    assert_eq!(m.hoja(), Some(Hoja::Escudo));
    m.motor.mandar(Orden::Salir);
    m.pasar(0.5);
    assert_eq!(m.hoja(), None);
    assert!(m.motor.estado().sala.is_none());
}

#[test]
fn salir_yo_no_es_noticia_y_que_se_reviente_si() {
    let mut m = Mesa::nueva("sala");
    m.tocar("Salir");
    m.pasar(0.3);
    m.tocar("Cerrar mi burbuja");
    assert!(m.motor.estado().sala.is_none());
    assert!(m.sonidos.contains(&Sonido::Reventar));
    assert!(!m.dice("La burbuja se reventó."), "{:?}", m.nombres());
    let mut m = Mesa::nueva("sala");
    m.motor.mandar(Orden::Salir);
    m.pasar(0.5);
    assert!(m.dice("La burbuja se reventó."));
}

#[test]
fn enter_en_la_sala_habla_y_escape_se_arrepiente() {
    let mut m = Mesa::nueva("sala");
    m.tecla(Key::Enter);
    assert!(m.i.decir.abierto());
    m.escribir("hola");
    m.tecla(Key::Escape);
    assert!(!m.i.decir.abierto() && m.i.mundo.dichos.is_empty());
    m.tecla(Key::Enter);
    m.tecla(Key::Enter);
    assert_eq!(m.i.mundo.dichos.len(), 1);
    assert_eq!(m.i.mundo.dichos[0].texto, "hola");
    m.pasar(7.);
    assert!(m.i.mundo.dichos.is_empty());
}

#[test]
fn un_problema_se_dice_y_se_olvida_solo() {
    let mut m = Mesa::nueva("sin-tarjeta");
    m.pasar(1.);
    let p = m
        .motor
        .estado()
        .problema
        .clone()
        .expect("esta escena trae un problema");
    let dice = m.i.frases().problema(&p);
    assert!(m.dice(&dice), "{:?}", m.nombres());
    m.pasar(OLVIDA as f32 + 1.);
    assert!(m.motor.estado().problema.is_none());
}

/// Con cada escena, todo lo que se puede tocar tiene nombre, mide lo suficiente y se alcanza con el tabulador.
#[test]
fn todo_se_alcanza_con_teclado_y_tiene_nombre() {
    let toca = |r: accesskit::Role| {
        use accesskit::Role as R;
        matches!(r, R::Button | R::Switch | R::RadioButton | R::TextInput)
    };
    for escena in mentira::ESCENAS {
        let mut m = Mesa::nueva(escena);
        m.pasar(1.);
        for n in m.leido.iter().filter(|n| toca(n.0)) {
            assert!(
                !n.1.is_empty() || n.0 == accesskit::Role::TextInput,
                "{escena}: {n:?}"
            );
            assert!(n.2.width() >= 40. && n.2.height() >= 32., "{escena}: {n:?}");
        }
        let vivos = m.leido.iter().filter(|n| toca(n.0) && n.3).count();
        let mut vistos = std::collections::HashSet::new();
        for _ in 0..vivos + 3 {
            m.tecla(Key::Tab);
            vistos.extend(m.ctx.memory(|x| x.focused()));
        }
        assert!(
            vistos.len() >= vivos.min(3),
            "{escena}: {} de {vivos}",
            vistos.len()
        );
    }
}

/// Órdenes y estados al azar sobre cada escena, con las hojas abiertas: nada se cae.
#[test]
fn ninguna_hoja_se_cae_en_ninguna_escena() {
    for escena in mentira::ESCENAS {
        let mut m = Mesa::nueva(escena);
        if !m.motor.estado().yo.nacido {
            continue;
        }
        let alguien = m
            .motor
            .estado()
            .amigos
            .first()
            .map_or(Persona([3; 32]), |a| a.id);
        for h in [
            Hoja::Agregar,
            Hoja::Lista,
            Hoja::Invitar,
            Hoja::Persona(alguien),
            Hoja::Persona(Persona([200; 32])),
            Hoja::Juegos,
            Hoja::UnJuego,
            Hoja::UnaCapsula,
            Hoja::InstalarCapsula,
            Hoja::ProgramaCapsula,
            Hoja::Atajo,
            Hoja::ComoJugar,
            Hoja::Escudo,
            Hoja::Tu,
            Hoja::AntesDeEmpezar,
            Hoja::EnlaceDeFuera,
            Hoja::DejarBurbuja,
            Hoja::CerrarBurbuja,
            Hoja::VersionNueva,
            Hoja::QuitarAmigo(alguien),
            Hoja::QuitarAmigo(Persona([200; 32])),
            Hoja::QuitarCapsula,
            Hoja::Quitar,
            Hoja::BorrarPerfil,
        ] {
            m.i.abrir(&m.ctx.clone(), h);
            m.pasar(0.15);
        }
    }
}

#[test]
fn el_techo_lleva_el_nombre_del_programa() {
    let mut m = Mesa::nueva("casa");
    m.con_techo = true;
    m.pasar(0.1);
    let (nombre, apellido) = comun::marca();
    for parte in [nombre, apellido] {
        assert!(m.pintado.contains(&(parte.clone(), false)), "{parte}");
    }
}
