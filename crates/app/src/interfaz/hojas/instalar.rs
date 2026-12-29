//! Instalar una cápsula y encender el programa de una: a la izquierda, el vidrio enseña de un vistazo qué queda encerrado y qué no; a la
//! derecha se lee lo mismo con palabras. Aquí es donde la persona decide si confía, así que todo va entero y a la vista: lo que no cabe se
//! alcanza bajando, y mientras no se llegue al final no se puede aceptar.
use super::{
    Memoria, Origen, PorInstalar, VidrioVisto,
    ajeno::{
        a_la_vista, como_se_llama, nombre_de_archivo, partir, pedazos, puerto, quien_la_hizo,
        seguido,
    },
};
use crate::{
    iconos::{self, Icono, TRAZO},
    interfaz::{
        identidad,
        mandados::Asunto,
        vista::{ParaQue, Pedido, Vista, colores},
    },
    letra::{Peso, trabajo},
    piezas::{
        Blanco, Cara, Columna, Gel, Parte, Pieza, cabe,
        capsula::{self, Chapa, Objeto},
        cara, leido, letras, que_baja,
    },
    tema::{Colores, letra},
};
use comun::{
    Id as Persona,
    api::{Orden, Permiso},
};
use eframe::egui::{
    Color32, CornerRadius, Galley, Id, Margin, Painter, Pos2, Rect, Role, Sense, Ui, Vec2,
    WidgetInfo, epaint::text::TextFormat, lerp, pos2, vec2,
};
use std::sync::Arc;
use textos::Frases;

/// La columna del vidrio, y lo que la separa de la otra.
const VIDRIO: f32 = 136.;
const JUNTA: f32 = 24.;
/// El dibujo de cada cosa que podrá tocar, y lo que lo separa de su frase.
const DIBUJO: f32 = 44.;
const AIRE: f32 = 12.;

/// Con qué se arma lo que se lee en una hoja.
struct Taller {
    p: Painter,
    t: &'static Frases,
    c: Colores,
    ancho: f32,
    /// Ver [`que_baja`].
    baja: f32,
}
impl Taller {
    fn nuevo(ui: &Ui, v: &Vista) -> Taller {
        Taller {
            p: ui.painter().clone(),
            t: v.t,
            c: colores(ui),
            ancho: ui.available_width() - VIDRIO - JUNTA,
            baja: que_baja(ui.ctx().viewport_rect()),
        }
    }

    /// Lo que mide algo que encoge en una ventana baja.
    fn entre(&self, grande: f32, chica: f32) -> f32 {
        lerp(grande..=chica, self.baja)
    }

    fn una(&self, dice: &str, peso: Peso, talla: f32, color: Color32, ancho: f32) -> Arc<Galley> {
        let t = trabajo(dice, peso.id(talla), color, ancho, usize::MAX);
        self.p.layout_job(t)
    }
    /// Un párrafo de 17 con partes en `Media`: lo que hay que ver primero.
    fn frase(&self, partes: &[(Peso, &str)], color: Color32, ancho: f32) -> Arc<Galley> {
        let mut t = trabajo("", Peso::Normal.id(letra::TEXTO), color, ancho, usize::MAX);
        let formato = t.sections.remove(0).format;
        for (peso, dice) in partes {
            let font_id = peso.id(letra::TEXTO);
            let formato = TextFormat {
                font_id,
                ..formato.clone()
            };
            t.append(dice, 0., formato);
        }
        self.p.layout_job(t)
    }

    /// Lo que hay que saber, a todo lo ancho, con su icono.
    fn aviso(&self, icono: Icono, dice: &str, color: Color32, ancho: f32) -> Pieza {
        let g = self.una(dice, Peso::Normal, letra::TEXTO, color, ancho - 36.);
        Pieza::con_icono(icono, [24., AIRE], color, g)
    }

    /// Lo más importante de la columna. En color de atención, con su icono.
    fn encabezado(&self, dice: &str, atencion: bool) -> Pieza {
        let talla = letra::NOMBRE;
        if !atencion {
            return Pieza::parrafo(self.una(dice, Peso::Media, talla, self.c.tinta, self.ancho));
        }
        let g = self.una(dice, Peso::Media, talla, self.c.ojo, self.ancho - 32.);
        Pieza::con_icono(Icono::Atencion, [24., 8.], self.c.ojo, g)
    }

    /// Algo mío que podrá tocar, o que no: su dibujo con su chapa, y la frase.
    fn permiso(&self, que: Objeto, sello: Option<Chapa>, dice: &str) -> Pieza {
        let puede = match sello {
            Some(Chapa::Cerrado) => self.t.no_puede,
            _ => self.t.puede,
        };
        let partes = [
            (Peso::Media, puede),
            (Peso::Normal, " "),
            (Peso::Normal, dice),
        ];
        let g = self.frase(&partes, self.c.tinta, self.ancho - DIBUJO - AIRE);
        let lado = self.entre(36., 30.);
        let mide = vec2(self.ancho, g.size().y.max(lado));
        Pieza::nueva(mide, leido(&g), move |p, caja| {
            let centro = pos2(caja.left() + DIBUJO / 2., caja.center().y.round());
            let dibujo = Rect::from_center_size(centro, vec2(DIBUJO, lado));
            capsula::objeto(p, dibujo, que);
            if let Some(sello) = sello {
                capsula::chapa(p, dibujo, sello);
            }
            let y = caja.center().y - g.size().y / 2.;
            letras(p, pos2(caja.left() + DIBUJO + AIRE, y.round()), g);
        })
    }

    /// Una orden entera, en su recuadro. Lo que Burbuja llena se dice con palabras, en una pastilla: nadie sabe qué es `{host_ip}`.
    fn orden(&self, linea: &str) -> Pieza {
        let (x, c) = (16., &self.c);
        let ancho = self.ancho - 2. * x;
        let mut t = trabajo(
            "",
            Peso::Normal.id(letra::DETALLE),
            c.tinta,
            ancho,
            usize::MAX,
        );
        let normal = t.sections.remove(0).format;
        let hueco = TextFormat {
            font_id: Peso::Media.id(letra::DETALLE),
            color: c.honda,
            background: c.clara,
            expand_bg: 0.,
            background_margin: Margin {
                left: 7,
                right: 7,
                top: 1,
                bottom: 2,
            },
            background_corner_radius: CornerRadius::same(8),
            ..normal.clone()
        };
        let mut junto = 0.;
        for (es_hueco, dice) in pedazos(linea, self.t) {
            if es_hueco {
                // Va en un solo renglón.
                t.append(&dice.replace(' ', "\u{a0}"), junto + 1., hueco.clone());
            } else {
                t.append(&a_la_vista(dice), junto, normal.clone());
            }
            junto = es_hueco as u8 as f32;
        }
        let g = self.p.layout_job(t);
        // Si todo cabe en un renglón, el recuadro mide lo que él.
        let suyo = match g.rows.len() {
            1 => (g.size().x + 2. * x).ceil().min(self.ancho),
            _ => self.ancho,
        };
        Pieza::recuadro(suyo, [x, 7., 8.], g)
    }
}

/// La hoja de instalar.
pub fn instalar(ui: &mut Ui, parte: Parte, v: &mut Vista, m: &mut Memoria) {
    let lleva = lleva(ui, m);
    let Some(que) = &m.por_instalar else { return };
    match parte {
        Parte::Cabeza => {}
        Parte::Cuerpo => m.vidrio = Some(lo_que_hara(ui, v, que, lleva)),
        Parte::Pie { .. } => decidir(ui, v, que),
    }
}

fn lo_que_hara(ui: &mut Ui, v: &mut Vista, que: &PorInstalar, lleva: f32) -> VidrioVisto {
    ui.spacing_mut().item_spacing.y = 0.;
    let (ta, capsula) = (Taller::nuevo(ui, v), &que.capsula);
    let (t, c) = (ta.t, ta.c);
    let de_alguien = matches!(que.de, Origen::Amigo(_));

    let entero = ui.available_width();
    let mut arriba = Columna::nueva(entero);
    arriba.pon(0., de_donde(&ta, v, que, entero));
    let junto = ta.entre(8., 4.);
    if let Some(r) = &que.reemplaza {
        let dice = t.reemplaza_a(&como_se_llama(r), &r.version, &seguido(&r.autor));
        arriba.pon(junto, ta.aviso(Icono::Girar, &dice, c.ojo, entero));
    }
    // Con cuáles de mis juegos se pone sola. Si es el que se llama igual que ella, sobra decirlo.
    let suyo = matches!(&*que.juegos, [j] if j.juego == capsula.nombre && j.quita.is_none());
    if !que.juegos.is_empty() && !suyo {
        let juegos: Vec<&str> = que.juegos.iter().map(|j| j.juego.as_str()).collect();
        let dice = t.se_usara_con(&juegos.join(", "));
        arriba.pon(junto, ta.aviso(Icono::Mando, &dice, c.tinta, entero));
        for j in &que.juegos {
            if let Some(otra) = &j.quita {
                let dice = t.quita_a(&j.juego, otra);
                arriba.pon(junto, ta.aviso(Icono::Atencion, &dice, c.ojo, entero));
            }
        }
    }
    let resumen = seguido(&capsula.resumen);
    if !resumen.is_empty() {
        let g = ta.una(&resumen, Peso::Normal, letra::TEXTO, c.tinta, entero);
        arriba.pon(ta.entre(10., 6.), Pieza::parrafo(g));
    }

    let mut derecha = Columna::nueva(ta.ancho);
    // A qué altura quedó cada cosa mía que sí podrá tocar: ahí llega un hilo.
    let mut toca = vec![];
    let entre = ta.entre(6., 3.);
    let hay = |es: fn(&Permiso) -> bool| capsula.permisos.iter().any(es);
    let encerrado = hay(|p| matches!(p, Permiso::CodigoEncerrado));
    let programa = hay(|p| matches!(p, Permiso::AbrirPrograma { .. }));
    // Con lo que recibe un juego, algunos hacen más que conectarse.
    let argumentos = hay(|p| matches!(p, Permiso::Argumentos { lineas } if !lineas.is_empty()));

    for p in &capsula.permisos {
        if let Permiso::AbrirPrograma { nombre, .. } = p {
            derecha.pon(0., ta.encabezado(t.programa_con_permisos, true));
            let frase = t.abrira("\0");
            let (antes, despues) = frase.split_once('\0').unwrap_or((&frase, ""));
            let nombre = seguido(nombre);
            let partes = [
                (Peso::Normal, antes),
                (Peso::Media, &*nombre),
                (Peso::Normal, despues),
            ];
            derecha.pon(4., Pieza::parrafo(ta.frase(&partes, c.ojo, ta.ancho)));
            for (que, dice) in [
                (Objeto::Carpeta, t.cambiar_archivos),
                (Objeto::Globo, t.salir_a_internet),
            ] {
                let renglon = ta.permiso(que, Some(Chapa::Abierto), dice);
                toca.push(derecha.pon(entre, renglon).left_center());
            }
        }
    }
    if encerrado {
        derecha.pon(0., ta.encabezado(t.servidor_encerrado, false));
        for (que, dice) in [
            (Objeto::Carpeta, t.leer_archivos),
            (Objeto::Globo, t.salir_a_internet),
        ] {
            derecha.pon(entre, ta.permiso(que, Some(Chapa::Cerrado), dice));
        }
    }
    let maneja = capsula.permisos.iter().find_map(|p| match p {
        Permiso::Manejar(e) => Some(t.maneja(e.nombre())),
        _ => None,
    });
    if !programa && !encerrado {
        let (dice, atencion) = match &maneja {
            Some(dice) => (dice.as_str(), de_alguien),
            None if argumentos => (t.cambia_como_abre, de_alguien),
            None => (t.solo_instrucciones, false),
        };
        derecha.pon(0., ta.encabezado(dice, atencion));
    }
    for p in &capsula.permisos {
        if let Permiso::Escuchar { puertos } = p {
            // Ninguno se parte entre dos renglones.
            let lista = puertos
                .iter()
                .map(|p| puerto(&seguido(p)).replace(' ', "\u{a0}"));
            let dice = t.puertos_a_la_vista(&lista.collect::<Vec<_>>().join(", "));
            let renglon = ta.permiso(Objeto::Burbuja, None, &dice);
            toca.push(derecha.pon(entre, renglon).left_center());
        }
    }
    for p in &capsula.permisos {
        let (dice, atencion, lineas) = match p {
            // Lo que escribió otra persona para mi juego.
            Permiso::Argumentos { lineas } => (t.abre_asi, de_alguien, &lineas[..]),
            Permiso::AbrirPrograma { linea, .. } => (t.lo_abre_asi, false, linea.as_slice()),
            _ => continue,
        };
        if lineas.is_empty() {
            continue;
        }
        let rotulo = |color| ta.una(dice, Peso::Normal, letra::TEXTO, color, ta.ancho);
        // Con su icono y más juntos: en inglés, la orden de siempre todavía cabe al lado.
        let (rotulo, junto) = if atencion {
            let g = rotulo(c.ojo);
            let icono = [letra::TEXTO, 4.];
            (Pieza::con_icono(Icono::Atencion, icono, c.ojo, g), 8.)
        } else {
            (Pieza::parrafo(rotulo(c.tinta)), 12.)
        };
        let ordenes = lineas.iter().map(|l| ta.orden(l));
        let todas = std::iter::once(rotulo).chain(ordenes).collect();
        derecha.en_fila(ta.entre(9., 4.), junto, todas);
    }

    // Una ayuda, no una advertencia: solo si no obliga a bajar.
    let aire = ta.entre(12., 6.);
    let libre = cabe(ui) - arriba.alto() - aire;
    let nota = match (programa, encerrado) {
        (true, _) => Some(t.la_primera_vez),
        (_, true) => Some(t.solo_mientras),
        _ => None,
    };
    if let Some(dice) = nota {
        let g = ta.una(dice, Peso::Normal, letra::TEXTO, c.suave, ta.ancho);
        if derecha.alto() + 8. + g.size().y <= libre {
            derecha.pon(8., Pieza::parrafo(g));
        }
    }

    let (caja, _) = ui.allocate_exact_size(vec2(entero, arriba.alto() + aire), Sense::hover());
    arriba.pintar(ui, caja.min);
    // Con poco que leer, el vidrio mide lo suyo si cabe.
    let lleno = capsula::alto(ta.entre(116., 100.)) + 14.;
    let baja = ta.baja;
    let (centro, d) = dos(ui, derecha, JUNTA, lleno.min(libre), |p, columna, corre| {
        let toca: Vec<Pos2> = toca.iter().map(|q| *q + corre).collect();
        let puerta = toca.first().copied();
        if programa {
            let (centro, d) = capsula::abierta(columna, baja);
            capsula::suelto(p, centro, d, &toca, lleva);
            return (centro, d);
        }
        let (centro, d) = capsula::cerrada(columna, baja);
        if encerrado {
            capsula::encerrado(p, centro, d, puerta, lleva);
        } else {
            capsula::con_pasos(p, centro, d, puerta, lleva);
        }
        (centro, d)
    });
    let id = capsula.id.clone();
    VidrioVisto { id, centro, d }
}

/// De dónde viene: quién la comparte, con su cara, o cómo se llama su archivo. Debajo, quién la hizo.
fn de_donde(ta: &Taller, v: &mut Vista, que: &PorInstalar, ancho: f32) -> Pieza {
    let t = ta.t;
    let (retrato, dice) = match &que.de {
        Origen::Amigo(de) => {
            let mut quien = identidad::en_medio(v.e, *de, t);
            // Alguien más se llama igual: su número no se puede imitar.
            if let Some(n) = identidad::si_se_confunde(v.e, *de) {
                quien = format!("{quien} ({n})");
            }
            (Some(cara_de(v, *de)), t.te_la_comparte(&quien))
        }
        Origen::Archivo(ruta) => (None, nombre_de_archivo(ruta)),
    };
    let x = if retrato.is_some() { 56. } else { 58. };
    let (hecha, atencion) = quien_la_hizo(t, &que.capsula);
    let color = if atencion { ta.c.ojo } else { ta.c.suave };
    let uno = ta.una(&dice, Peso::Media, letra::TEXTO, ta.c.tinta, ancho - x);
    let dos = ta.una(&hecha, Peso::Normal, letra::TEXTO, color, ancho - x);
    let alto = (uno.size().y + dos.size().y).max(46.);
    let dice = format!("{}. {}", dice.trim_end_matches('.'), leido(&dos));
    Pieza::nueva(vec2(ancho, alto), dice, move |p, caja| {
        let medio = caja.center().y.round();
        match retrato {
            Some(suya) => cara(p, pos2(caja.left() + 22., medio), 44., suya),
            None => capsula::archivo(p, pos2(caja.left() + 23., medio - 1.), 33.),
        }
        let letra_en = caja.min + vec2(x, 0.);
        letras(p, letra_en + vec2(0., uno.size().y), dos);
        letras(p, letra_en, uno);
    })
}

fn cara_de(v: &mut Vista, de: Persona) -> Cara {
    let amigo = v.e.amigos.iter().find(|a| a.id == de).map(|a| &a.foto);
    let gente = v.e.sala.iter().flat_map(|s| &s.gente);
    let foto = amigo.or_else(|| gente.into_iter().find(|m| m.id == de).map(|m| &m.foto));
    foto.map_or(Cara::default(), |f| v.cara(f))
}

/// Los botones y, siempre a su lado, de quién conviene aceptarla.
fn decidir(ui: &mut Ui, v: &mut Vista, que: &PorInstalar) {
    let t = v.t;
    let (orden, asunto) = que.instalar();
    let puede = v.leida && !v.mandados.esperan(&asunto);
    let gel = Gel::chico(t.instalar).id(Id::unique("instalar-gel"));
    if ui.add(gel.activo(puede)).clicked() {
        v.mandar_para(orden, asunto);
    }
    if ui.add(Blanco::nuevo(t.ahora_no)).clicked() {
        if matches!(que.de, Origen::Amigo(_)) {
            v.mandar(Orden::RechazarOferta);
        }
        v.pedir(Pedido::Cerrar);
    }
    ui.add_space(10.);
    let ojo = colores(ui).ojo;
    let fuente = Peso::Normal.id(letra::TEXTO);
    let g = trabajo(t.de_confianza, fuente, ojo, 180., usize::MAX);
    let g = ui.painter().layout_job(g);
    let (caja, r) = ui.allocate_exact_size(g.size() + vec2(32., 0.), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, t.de_confianza));
    let centro = caja.left_center() + vec2(12., 0.);
    iconos::pintar(ui.painter(), Icono::Atencion, centro, 24., TRAZO, ojo);
    letras(ui.painter(), caja.min + vec2(32., 0.), g);
}

/// La hoja de encender el programa de una cápsula: la orden exacta, antes de que corra.
pub fn programa(ui: &mut Ui, parte: Parte, v: &mut Vista, m: &mut Memoria) {
    let (t, lleva) = (v.t, lleva(ui, m));
    let Some(que) = &m.por_encender else { return };
    match parte {
        Parte::Cabeza => {}
        Parte::Cuerpo => {
            let ta = Taller::nuevo(ui, v);
            let mut derecha = Columna::nueva(ta.ancho);
            let g = ta.una(
                t.se_va_a_correr,
                Peso::Media,
                letra::DETALLE,
                ta.c.suave,
                ta.ancho,
            );
            derecha.pon(0., Pieza::parrafo(g));
            derecha.pon(6., exacta(&ta, &que.orden));
            let avisa = ta.aviso(Icono::Atencion, t.programa_permisos, ta.c.ojo, ta.ancho);
            derecha.pon(14., avisa);
            let (minimo, baja) = (ta.entre(228., 190.), ta.baja);
            let (centro, d) = dos(ui, derecha, JUNTA, minimo, |p, columna, _| {
                let (centro, d) = capsula::abierta(columna, baja);
                capsula::suelto(p, centro, d, &[], lleva);
                (centro, d)
            });
            let id = que.id.clone();
            m.vidrio = Some(VidrioVisto { id, centro, d });
        }
        Parte::Pie { .. } => {
            if ui.add(Gel::chico(t.encender).activo(v.leida)).clicked() {
                let orden = Orden::UsarCapsula {
                    id: que.id.clone(),
                    programa: Some(que.ruta.clone()),
                };
                v.mandar_para(orden, Asunto::UsarCapsula);
                v.pedir(Pedido::Cerrar);
            }
            if ui.add(Blanco::nuevo(t.otro_archivo)).clicked() {
                v.pedir(Pedido::Elegir(ParaQue::Programa(que.id.clone())));
            }
        }
    }
}

/// La orden que se va a correr, letra por letra: en el primer renglón el programa y, abajo, lo que recibe.
fn exacta(ta: &Taller, orden: &str) -> Pieza {
    let (programa, recibe) = partir(orden);
    let margen = 18.;
    let ancho = ta.ancho - 2. * margen;
    let fuente = Peso::Normal.id(letra::DETALLE);
    let mut t = trabajo("", fuente, ta.c.tinta, ancho, usize::MAX);
    let normal = t.sections.remove(0).format;
    let media = TextFormat {
        font_id: Peso::Media.id(letra::DETALLE),
        ..normal.clone()
    };
    t.append(&a_la_vista(programa), 0., media);
    if !recibe.is_empty() {
        t.append(&format!("\n{}", a_la_vista(recibe)), 0., normal);
    }
    let g = ta.p.layout_job(t);
    Pieza::recuadro(ta.ancho, [margen, 12., 14.], g).que_dice(orden)
}

/// El vidrio a la izquierda y lo que se lee a la derecha, a media altura si le sobra. `vidrio` recibe su columna, y cuánto hay que correr
/// lo que se midió en la otra; se pinta debajo de ella.
pub fn dos<R>(
    ui: &mut Ui,
    derecha: Columna,
    junta: f32,
    minimo: f32,
    vidrio: impl FnOnce(&Painter, Rect, Vec2) -> R,
) -> R {
    let alto = derecha.alto().max(minimo).round();
    let ancho = ui.available_width();
    let (caja, _) = ui.allocate_exact_size(vec2(ancho, alto), Sense::hover());
    let sobra = ((alto - derecha.alto()) / 2.).round();
    let en = pos2(caja.right() - derecha.ancho, caja.top() + sobra);
    let r = vidrio(ui.painter(), caja.with_max_x(en.x - junta), en.to_vec2());
    derecha.pintar(ui, en);
    r
}

/// Cuánto lleva a la vista: la luz del vidrio llega por partes. Las palabras están desde el principio.
fn lleva(ui: &Ui, m: &Memoria) -> f32 {
    let desde = m.desde.unwrap_or(f64::NEG_INFINITY);
    (ui.ctx().time() - desde) as f32
}
