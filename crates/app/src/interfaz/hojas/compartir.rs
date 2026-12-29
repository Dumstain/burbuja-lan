//! La cápsula de la burbuja, de quien la puso a los demás: compartirla con todos, ver la que me comparten o pedirla.
use crate::{
    iconos::{self, Icono},
    interfaz::{
        identidad,
        mandados::Asunto,
        palabras,
        vista::{Pedido, Vista, colores, con_icono, con_icono_a},
    },
    letra::Peso,
    piezas::{Blanco, Gel, a_la_medida, cara, medido, parrafo, renglon_de},
    resorte::{fundido, fundido_desde},
    tema::{Estilo, hex, letra, mezclar},
    vidrio::Vidrio,
};
use comun::{
    Id,
    api::{Entrada, Estado, EstadoServidor, Orden},
};
use eframe::egui::{
    self, Align2, Color32, Painter, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use textos::Frases;

/// Cómo va llegando la cápsula que puse a cada quien de mi burbuja.
pub struct Reparto {
    tienen: Vec<Id>,
    /// Le falta, y se le puede mandar.
    pueden: Vec<Id>,
    /// Le falta, y su Burbuja no sabe recibirla.
    no_pueden: Vec<Id>,
    /// Ya la compartí.
    pub ofrecida: bool,
}

/// Nada, si la de la burbuja no se comparte desde aquí.
pub fn reparto(e: &Estado) -> Option<Reparto> {
    let s = e.sala.as_ref()?;
    let r = s.capsula.as_ref()?.reparto.as_ref()?;
    let gente = s.gente.iter().map(|m| m.id);
    let (tienen, faltan): (Vec<Id>, Vec<Id>) = gente.partition(|id| r.tienen.contains(id));
    let (no_pueden, pueden) = (faltan.into_iter()).partition(|id| r.no_pueden.contains(id));
    Some(Reparto {
        tienen,
        pueden,
        no_pueden,
        ofrecida: r.ofrecida,
    })
}

impl Reparto {
    fn cuantos(&self) -> usize {
        self.tienen.len() + self.pueden.len() + self.no_pueden.len()
    }
    /// No hay nadie más en la burbuja.
    pub fn solo(&self) -> bool {
        self.cuantos() == 0
    }
    /// Todavía sirve compartirla. Con nadie adentro también: le llega a quien entre.
    pub fn por_mandar(&self) -> bool {
        !self.ofrecida && (self.solo() || !self.pueden.is_empty())
    }
}

const PERSONA: f32 = 58.;
const ENTRE_PERSONAS: f32 = 15.;

/// Las caras de quienes están adentro, con lo que le pasa a cada quien.
pub fn caras(ui: &mut Ui, v: &mut Vista, r: &Reparto) {
    const CARA: f32 = 44.;
    const NOMBRE: f32 = 20.;
    const POR_FILA: usize = 5;
    let t = v.t;
    let Some(s) = &v.e.sala else { return };
    let e = Estilo::de(ui.ctx());
    let paso = PERSONA + ENTRE_PERSONAS;
    let ancho = s.gente.len().min(POR_FILA) as f32 * paso - ENTRE_PERSONAS;
    for (n, fila) in s.gente.chunks(POR_FILA).enumerate() {
        if n > 0 {
            ui.add_space(8.);
        }
        let medida = vec2(ancho, CARA + 3. + NOMBRE);
        let (caja, _) = ui.allocate_exact_size(medida, Sense::hover());
        for (i, m) in fila.iter().enumerate() {
            let esquina = caja.min + vec2(paso * i as f32, 0.);
            let suya = Rect::from_min_size(esquina, vec2(PERSONA, medida.y));
            let nombre = identidad::llamar(v.e, m.id, t);
            let como = if r.tienen.contains(&m.id) {
                Como::Tiene
            } else if r.no_pueden.contains(&m.id) {
                Como::NoPuede
            } else if r.ofrecida {
                Como::Espera
            } else {
                Como::Falta
            };
            let dice = match como {
                Como::Tiene => format!("{nombre}, {}", t.ya_la_tiene),
                Como::Espera => format!("{nombre}, {}", t.falta_que_acepte),
                Como::Falta => format!("{nombre}, {}", t.no_la_tiene),
                Como::NoPuede => t.necesita_actualizar(&format!("{nombre},")),
            };
            let id = egui::Id::unique(("reparto", m.id));
            ui.interact(suya, id, Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, &dice));
            let p = ui.painter();
            let centro = pos2(suya.center().x, suya.top() + CARA / 2.);
            cara(p, centro, CARA, v.caras.cara(&m.foto, v.motor));
            como.pintar(p, &e, id, centro + vec2(18., 15.));
            // Se pasa un poco de su lugar: hay aire de sobra hasta el de junto.
            let sitio = PERSONA + ENTRE_PERSONAS - 4.;
            let tinta = e.c.tinta;
            let g = renglon_de(p, &nombre, Peso::Normal, letra::DETALLE, tinta, sitio);
            let abajo = pos2(suya.center().x, suya.top() + CARA + 3.);
            let donde = Align2::CENTER_TOP.anchor_size(abajo, g.size());
            p.galley(donde.min, g, tinta);
        }
    }
}

/// Cómo está una persona con la cápsula que puse.
#[derive(Clone, Copy, PartialEq)]
enum Como {
    Falta,
    NoPuede,
    /// Se la mandé, y todavía no dice que sí.
    Espera,
    Tiene,
}
impl Como {
    const TODOS: [Como; 4] = [Como::Falta, Como::NoPuede, Como::Espera, Como::Tiene];

    /// Su sello. Al cambiar, el nuevo aparece sobre el de antes.
    fn pintar(self, p: &Painter, e: &Estilo, id: egui::Id, centro: Pos2) {
        let llega = |c: Como| fundido(p.ctx(), id.with(("sello", c as u8)), c == self, 0.16);
        for antes in Self::TODOS.into_iter().filter(|c| *c != self) {
            if llega(antes) > 0. {
                antes.sello(p, e, centro, 1.);
            }
        }
        self.sello(p, e, centro, llega(self));
    }

    fn sello(self, p: &Painter, e: &Estilo, centro: Pos2, alfa: f32) {
        const LADO: f32 = 22.;
        let c = &e.c;
        let ambar = mezclar(hex(0xfdf3dc), hex(0x3a3018), c.noche);
        let (arriba, abajo, color, icono) = match self {
            Como::Falta => (c.porcelana, c.porcelana, c.suave, Icono::Minimizar),
            Como::NoPuede => (ambar, ambar, c.ojo, Icono::Girar),
            Como::Espera => (hex(0xe9f9ff), hex(0xa9e4fa), hex(0x0c5f86), Icono::Puntos),
            Como::Tiene => (
                hex(0x5fae3c),
                hex(0x3a7d22),
                Color32::WHITE,
                Icono::Palomita,
            ),
        };
        let con_linea = matches!(self, Como::Falta | Como::NoPuede);
        let medio = |k| (k, mezclar(arriba, abajo, k));
        let mut p = p.clone();
        p.multiply_opacity(alfa);
        Vidrio {
            paradas: [0., 0.33, 0.66, 1.].map(medio),
            filo: (if con_linea { 1.6 } else { 0. }, color),
            linea: (0., 2., c.porcelana),
            ..Vidrio::liso(LADO / 2., arriba)
        }
        .pintar(
            &p,
            &e.vidriera,
            Rect::from_center_size(centro, Vec2::splat(LADO)),
        );
        iconos::pintar(&p, icono, centro, 15., 2.8, color);
    }
}

/// Lo que se dice de todas ellas: cuántas la tienen, y quién falta.
pub fn frase(ui: &mut Ui, v: &Vista, r: &Reparto) {
    let (t, c) = (v.t, colores(ui));
    let cuenta = || {
        let (tienen, todos) = (r.tienen.len() as u32, r.cuantos() as u32);
        if tienen == 0 {
            t.nadie_la_tiene.to_owned()
        } else {
            format!("{}.", t.ya_la_tienen(tienen, todos))
        }
    };
    let dice = match r.pueden.as_slice() {
        [] if r.no_pueden.is_empty() => {
            con_icono(ui, Icono::Palomita, t.todos_la_tienen, c.bien);
            return;
        }
        [] => cuenta(),
        [uno] => {
            let nombre = identidad::en_medio(v.e, *uno, t);
            match (r.ofrecida, r.tienen.is_empty()) {
                (true, _) => t.se_la_mande(&nombre),
                (_, true) => cuenta(),
                _ => format!("{} {}", cuenta(), t.le_falta(&nombre)),
            }
        }
        varios => {
            let nombres = palabras::nombres(v.e, varios, t);
            let nombres = nombres.trim_end_matches('.');
            match (r.ofrecida, r.tienen.is_empty()) {
                (true, _) => t.se_la_mande_a_varios(nombres),
                (_, true) => cuenta(),
                _ => format!("{} {}", cuenta(), t.les_falta(nombres)),
            }
        }
    };
    let llega = recien_dicha(ui, &dice);
    ui.scope(|ui| {
        ui.multiply_opacity(llega);
        parrafo(ui, &dice, Peso::Normal, letra::TEXTO, c.tinta);
    });
    let dice = match r.no_pueden.as_slice() {
        [] => return,
        [uno] => t.necesita_actualizar(&identidad::llamar(v.e, *uno, t)),
        varios => t.necesitan_actualizar(&palabras::nombres(v.e, varios, t)),
    };
    ui.add_space(4.);
    con_icono_a(ui, 8., Icono::Atencion, &dice, c.ojo);
}

/// Al cambiar, la frase nueva aparece en su lugar. De 0 a 1.
fn recien_dicha(ui: &Ui, dice: &str) -> f32 {
    let (ctx, id) = (ui.ctx(), egui::Id::unique("frase-del-reparto"));
    let pasada = ctx.cumulative_pass_nr();
    let antes = ctx.data_mut(|d| {
        let antes = d.get_temp::<(String, u64)>(id);
        d.insert_temp(id, (dice.to_owned(), pasada));
        antes
    });
    let seguia = antes.is_none_or(|(otra, cuando)| otra == dice || cuando + 1 < pasada);
    fundido_desde(ctx, id.with(dice), seguia, true, 0.16)
}

/// «Compartir con todos», cuántos ya la tienen y a quién no le puede llegar, en «Cómo jugar». No pone nada si la de la burbuja no
/// se comparte desde aquí. No ocupa más que su propio lugar: el aire de antes y después lo pone quien la llama.
pub fn compartir(ui: &mut Ui, v: &mut Vista) {
    let Some(r) = reparto(v.e) else { return };
    // El título dice el nombre del juego, y lo que se comparte es la cápsula.
    let puesta = v.e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    let cual = v.t.la_capsula(puesta.map_or("", |c| &c.nombre));
    con_icono(ui, Icono::Capsula, &cual, colores(ui).honda);
    ui.add_space(4.);
    if r.solo() {
        if r.ofrecida {
            con_icono(ui, Icono::Palomita, v.t.compartida, colores(ui).bien);
        } else {
            boton(ui, v);
        }
        return;
    }
    let dicho = |ui: &mut Ui, v: &mut Vista| {
        frase(ui, v, &r);
        if r.por_mandar() {
            ui.add_space(8.);
            boton(ui, v);
        }
    };
    const JUNTAS: usize = 3;
    if r.cuantos() > JUNTAS {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            caras(ui, v, &r);
            ui.add_space(8.);
            dicho(ui, v);
        });
        return;
    }
    // Con pocas, lo que se dice va a su lado, a media altura.
    let id = egui::Id::unique("reparto-de-pocos");
    let (de_caras, de_frase) = (id.with("caras"), id.with("frase"));
    let [mide, mide_frase] = [de_caras, de_frase].map(|id| medido(ui.ctx(), id));
    let medida = vec2(ui.available_width(), mide.max(mide_frase));
    let (caja, _) = ui.allocate_exact_size(medida, Sense::hover());
    let ancho = r.cuantos() as f32 * (PERSONA + ENTRE_PERSONAS) - ENTRE_PERSONAS;
    let en = |x: f32, alto: f32| {
        Rect::from_min_max(pos2(caja.left() + x, caja.center().y - alto / 2.), caja.max)
    };
    a_la_medida(ui, de_caras, en(0., mide), |ui| caras(ui, v, &r));
    a_la_medida(ui, de_frase, en(ancho + 24., mide_frase), |ui| dicho(ui, v));
}

fn boton(ui: &mut Ui, v: &mut Vista) {
    let puesta = v.e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    let dice = v.t.compartir_con_todos;
    // Con el servidor caído, lo que sigue es volver a encenderlo.
    let r = if puesta.is_some_and(|c| c.servidor == Some(EstadoServidor::Cayo)) {
        ui.add(Blanco::nuevo(dice))
    } else {
        ui.add(Gel::chico(dice))
    };
    if r.clicked() {
        v.mandar(Orden::CompartirCapsula);
    }
}

/// La que me comparten, para verla aunque ya haya dicho «Ahora no»; o, si me falta y nadie la comparte, a quién pedírsela.
pub fn conseguir(ui: &mut Ui, v: &mut Vista) {
    let (t, c) = (v.t, colores(ui));
    let Some(s) = &v.e.sala else { return };
    if let Some(o) = &s.oferta {
        let dice = t.comparte(&identidad::llamar(v.e, o.de, t), &o.nombre);
        con_icono(ui, Icono::Capsula, &dice, c.honda);
        ui.add_space(4.);
        let trae = v.mandados.esperan(&Asunto::MirarOferta);
        if ui.add(Gel::chico(t.ver).activo(!trae)).clicked() {
            v.mandar_para(Orden::MirarOferta, Asunto::MirarOferta);
        }
        return;
    }
    let capsula = s.capsula.as_ref();
    let Some(falta) = capsula.filter(|c| c.entrada == Entrada::FaltaCapsula) else {
        return;
    };
    let dice = if palabras::aloja(s, v.e.yo.id) {
        t.te_falta_para_alojar(&falta.nombre)
    } else {
        t.con_la_capsula(&falta.nombre)
    };
    con_icono(ui, Icono::Capsula, &dice, c.honda);
    ui.add_space(4.);
    let a_quien = identidad::en_medio(v.e, s.anfitrion, t);
    if ui.add(Gel::chico(&t.pedirsela(&a_quien))).clicked() {
        let (orden, asunto) = pedirla(v.e, t);
        v.mandar_para(orden, asunto);
        v.pedir(Pedido::Cerrar);
    }
}

/// Pedirla es decirlo en la burbuja: lo oye quien la puso, tenga la versión que tenga.
pub fn pedirla(e: &Estado, t: &Frases) -> (Orden, Asunto) {
    let capsula = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    let dice = t.me_la_compartes(capsula.map_or("", |c| &c.nombre));
    (Orden::Decir(dice.clone()), Asunto::Decir(dice))
}
