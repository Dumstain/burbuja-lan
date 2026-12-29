//! La pestaña de las cápsulas: la repisa, lo que hay cuando no se tiene ninguna, y la pregunta antes de quitar una.
use super::{
    Hoja, Memoria, PorQuitar, VidrioVisto,
    ajeno::como_se_llama,
    de_cerca,
    juegos::{flecha, llano, nada_con_ese_nombre},
    preguntas::peligro_o_no,
};
use crate::{
    iconos::{self, Icono},
    interfaz::{
        escenario, horizonte,
        mandados::Asunto,
        vista::{ParaQue, Pedido, Vista, colores, texto},
    },
    letra::{Peso, trabajo},
    piezas::{
        Esquina, Gel, Toque, a_la_medida, bruma,
        capsula::{self, Adentro, Pose, Tono, tonos},
        enfocar, entrada, estampa, lista_con_respiro, medido, parrafo, poner, que_baja, renglon_de,
    },
    resorte::{Resorte, fundido, resorte},
    tema::{Colores, Estilo, con, letra},
    vidrio::{Sombra, Vidrio},
};
use comun::api::{Capsula, Entrada, Estado, Juego, Orden};
use eframe::egui::{
    Align, Align2, Color32, FontId, Galley, Id, Painter, Pos2, Rect, Response, Role, Sense, Ui,
    Vec2, pos2, vec2,
};
use std::sync::Arc;
use textos::Frases;

/// Lo que tarda en irse el vaho cuando aparece el juego.
pub const VAHO: f32 = 0.45;

/// El botón de cada una, en la repisa.
pub fn id(capsula: &str) -> Id {
    Id::unique(("capsula", capsula))
}

/// Si es la de la burbuja donde estoy, la haya puesto yo u otra persona.
pub fn en_uso(e: &Estado, capsula: &str) -> bool {
    let sala = e.sala.as_ref().filter(|s| escenario::adentro(s));
    let puesta = sala.and_then(|s| s.capsula.as_ref());
    puesta.is_some_and(|p| p.id == capsula && p.entrada != Entrada::FaltaCapsula)
}

/// Mientras se buscan los juegos instalados todavía no se sabe.
pub fn falta_el_juego(v: &Vista, c: &Capsula) -> bool {
    c.falta_juego && !v.buscando_juegos()
}

/// Las mías: primero la que está en uso, y las demás como las da el motor. La que ya pedí quitar no sale, aunque el motor tarde.
pub fn mias<'a>(v: &Vista<'a>) -> Vec<&'a Capsula> {
    let se_queda = |c: &&Capsula| !(v.mandados).esperan(&Asunto::QuitarCapsula(c.id.clone()));
    let mut mias: Vec<&Capsula> = v.e.capsulas.iter().filter(se_queda).collect();
    mias.sort_by_key(|c| !en_uso(v.e, &c.id));
    mias
}

/// La única que tengo: la pestaña enseña su hoja, sin repisa.
pub fn sola<'a>(v: &Vista<'a>) -> Option<&'a Capsula> {
    match mias(v)[..] {
        [c] => Some(c),
        _ => None,
    }
}

/// Lo que se ve adentro de una: la portada de su juego o, si no tiene, un pedazo de mundo.
pub fn que_lleva(v: &mut Vista, c: &Capsula) -> Adentro {
    lleva(v, c, tono(v.e, &c.id, &c.nombre))
}
/// El color de una de las mías: se reparten en el orden del motor, para que dos vecinas no se parezcan.
pub fn tono(e: &Estado, id: &str, nombre: &str) -> Tono {
    let mias = tonos(e.capsulas.iter().map(|c| c.nombre.as_str()));
    let suyo = e.capsulas.iter().zip(mias).find(|(c, _)| c.id == id);
    suyo.map_or(Tono::de(nombre), |(_, t)| t)
}

fn lleva(v: &mut Vista, c: &Capsula, tono: Tono) -> Adentro {
    let suyo =
        |j: &&Juego| j.capsula.as_ref() == Some(&c.id) || j.nombre.eq_ignore_ascii_case(&c.nombre);
    let juego = v.e.juegos.iter().find(suyo);
    Adentro::Juego {
        nombre: c.nombre.clone(),
        imagen: juego.and_then(|j| v.caras.portada(j.imagen.as_deref()?)),
        tono,
    }
}

// --- Cómo está ---

/// Unas palabras centradas que dicen cómo está una cápsula.
pub struct Marca {
    pub dice: &'static str,
    pub peso: Peso,
    /// Con su grosor. Es para quien no ve los colores.
    pub icono: Option<(Icono, f32)>,
    pub color: Color32,
}

/// Está puesta en la burbuja donde estoy.
pub fn puesta(e: &Estado, t: &Frases, c: &Colores) -> Marca {
    let mia = e.sala.as_ref().is_some_and(|s| s.soy_anfitrion);
    Marca {
        dice: if mia {
            t.en_tu_burbuja
        } else {
            t.en_esta_burbuja
        },
        peso: Peso::Media,
        icono: Some((Icono::Palomita, 2.4)),
        color: c.honda,
    }
}

impl Marca {
    /// El icono tiene aire propio en su cuadro: se corre un poco para que el grupo se vea centrado.
    const CORRE: f32 = 3.;

    fn lado(talla: f32) -> f32 {
        if talla > letra::DETALLE { 20. } else { 17. }
    }
    /// Lo que ocupa el icono, con su aire.
    fn antes(&self, talla: f32) -> f32 {
        self.icono
            .map_or(0., |_| Self::lado(talla) - Self::CORRE + 5.)
    }
    /// Con icono va en un renglón. Sin él, en los que haga falta.
    pub fn armar(&self, p: &Painter, talla: f32, ancho: f32) -> Arc<Galley> {
        let (ancho, renglones) = match self.icono {
            Some(_) => (f32::INFINITY, 1),
            None => (ancho, 3),
        };
        centrado(
            p,
            self.dice,
            self.peso.id(talla),
            self.color,
            ancho,
            renglones,
        )
    }
    /// Ya armada. `arriba`: a media columna, donde empieza el renglón.
    pub fn pintar(&self, p: &Painter, arriba: Pos2, talla: f32, g: Arc<Galley>) {
        let (lado, antes) = (Self::lado(talla), self.antes(talla));
        if let Some((icono, grosor)) = self.icono {
            let x = arriba.x - (antes + g.size().x) / 2. - Self::CORRE + lado / 2.;
            let centro = pos2(x, arriba.y + g.size().y / 2.);
            iconos::pintar(p, icono, centro, lado, grosor, self.color);
        }
        p.galley(arriba + vec2(antes / 2., 0.), g, self.color);
    }
}

/// Un texto que se pinta por la mitad de su primer renglón.
pub fn centrado(
    p: &Painter,
    que: &str,
    fuente: FontId,
    color: Color32,
    ancho: f32,
    renglones: usize,
) -> Arc<Galley> {
    let mut texto = trabajo(que, fuente, color, ancho, renglones);
    texto.halign = Align::Center;
    p.layout_job(texto)
}

/// Lo que se dice de una bajo su nombre, en la repisa.
fn marcas(v: &Vista, c: &Capsula, col: &Colores) -> Vec<Marca> {
    let t = v.t;
    let usa = en_uso(v.e, &c.id);
    let mut dice = vec![];
    if usa {
        dice.push(puesta(v.e, t, col));
    }
    if falta_el_juego(v, c) {
        dice.push(Marca {
            dice: t.falta_el_juego,
            peso: Peso::Media,
            icono: Some((Icono::Atencion, 2.1)),
            color: col.ojo,
        });
    } else if c.directa && !usa {
        dice.push(Marca {
            dice: t.sin_escribir,
            peso: Peso::Normal,
            icono: None,
            color: col.suave,
        });
    }
    dice
}

/// Como la nombra un lector de pantalla: «Left 4 Dead 2, en tu burbuja».
fn completo(c: &Capsula, marcas: &[Marca]) -> String {
    marcas.iter().fold(como_se_llama(c), |dice, marca| {
        format!("{dice}, {}", marca.dice.to_lowercase())
    })
}

// --- La pestaña ---

pub fn cuerpo(ui: &mut Ui, v: &mut Vista, m: &mut Memoria) {
    let mias = mias(v);
    if let [c] = mias[..] {
        ui.add_space(15. - 8. * que_baja(ui.ctx().viewport_rect()));
        return de_cerca::cuerpo(ui, v, m, c, true);
    }
    if mias.is_empty() {
        return ninguna(ui, v);
    }
    let claves = mias.iter().map(|c| &c.id);
    lista_con_respiro(ui, Id::unique("mis-capsulas"), claves, |ui| {
        ui.spacing_mut().item_spacing.y = 0.;
        repisa(ui, v, m, &mias);
    });
}

/// Lo primero que ve quien no tiene ninguna: para qué sirve una, y cómo se instala.
fn ninguna(ui: &mut Ui, v: &mut Vista) {
    let (t, c) = (v.t, colores(ui));
    let baja = que_baja(ui.ctx().viewport_rect());
    let d = 118. - 14. * baja;
    let pose = Pose::abierta();
    ui.add_space(17. - 8. * baja);
    entrada(ui, 0, |ui| {
        let suyo = Id::unique("ninguna-capsula");
        let mide = medido(ui.ctx(), suyo);
        let vidrio = capsula::alto(d) + pose.separa * capsula::unidad(d) + 24.;
        let medida = vec2(ui.available_width(), mide.max(vidrio));
        let (caja, _) = ui.allocate_exact_size(medida, Sense::hover());
        let piso = pos2(caja.left() + de_cerca::IZQUIERDA / 2., caja.bottom() - 14.);
        let centro = capsula::de_pie(piso, d, &pose);
        capsula::pintar(ui.painter(), centro, d, &Adentro::Nada, &pose);
        let derecha = Rect::from_min_max(
            pos2(
                caja.left() + de_cerca::IZQUIERDA + de_cerca::AIRE,
                caja.center().y - mide / 2.,
            ),
            caja.max,
        );
        a_la_medida(ui, suyo, derecha, |ui| {
            parejo(ui, t.sin_capsulas_titulo, c.tinta);
            ui.add_space(10.);
            parrafo(ui, t.sin_capsulas, Peso::Normal, letra::TEXTO, c.tinta);
            ui.add_space(20.);
            if ui.add(Gel::chico(t.instalar_capsula)).clicked() {
                v.pedir(Pedido::Elegir(ParaQue::Capsula));
            }
            ui.add_space(12.);
            texto(ui, t.o_suelta_aqui);
        });
    });
}

/// Un título que, si no cabe en un renglón, se parte en partes parecidas.
fn parejo(ui: &mut Ui, que: &str, color: Color32) -> Response {
    let ancho = ui.available_width();
    let alto = |ancho: f32| {
        let texto = trabajo(que, Peso::Normal.id(letra::TITULO), color, ancho, 9);
        ui.painter().layout_job(texto).size().y
    };
    let entero = alto(ancho);
    let angosto = (1..12)
        .map(|n| ancho * (1. - n as f32 * 0.04))
        .take_while(|a| alto(*a) <= entero)
        .last();
    ui.scope(|ui| {
        ui.set_max_width(angosto.unwrap_or(ancho));
        parrafo(ui, que, Peso::Normal, letra::TITULO, color)
    })
    .inner
}

/// Dónde se apoya la primera fila, desde donde empieza lo que se desplaza. Arriba le cabe la burbuja de la que está en uso.
const PISO: f32 = 138.;

/// Cuántas columnas lleva una repisa de `n`, y el ancho de su vidrio.
fn reparte(n: usize) -> (usize, f32) {
    match n {
        5 => (5, 68.),
        0..=4 => (n.max(1), 70.),
        _ => (4, 70.),
    }
}

/// La repisa. Tocar una la enseña de cerca: nunca cambia lo que se está jugando. Las que instaló la persona llevan su basurero. Las
/// flechas pasan a la vecina.
fn repisa(ui: &mut Ui, v: &mut Vista, m: &mut Memoria, mias: &[&Capsula]) {
    let e = Estilo::de(ui.ctx());
    let tonos = tonos(v.e.capsulas.iter().map(|c| c.nombre.as_str()));
    let busca = llano(m.juegos.buscar.trim());
    let lista: Vec<&Capsula> = (mias.iter().copied())
        .filter(|c| llano(&c.nombre).contains(&busca))
        .collect();
    if lista.is_empty() {
        ui.add_space(4.);
        return nada_con_ese_nombre(ui, v);
    }
    let (columnas, d) = reparte(mias.len());
    let ancho = ui.available_width();
    let paso = ancho / columnas as f32;
    let filas = lista.len().div_ceil(columnas);
    let mut pasa = None;
    for (n, fila) in lista.chunks(columnas).enumerate() {
        let mut rotulos: Vec<Rotulo> = (fila.iter())
            .map(|c| Rotulo::nuevo(ui, v, c, (paso - 6.).min(150.), &e.c))
            .collect();
        // Solo si de verdad se tocan dos vecinas, renglón contra renglón, la fila va sin iconos; y si ni así, se parten.
        let chocan = |r: &[Rotulo]| r.windows(2).any(|r| r[0].choca(&r[1], paso));
        if chocan(&rotulos) {
            rotulos.iter_mut().for_each(|r| r.sin_iconos(ui.painter()));
        }
        if chocan(&rotulos) {
            rotulos.iter_mut().for_each(|r| r.partir(ui.painter()));
        }
        let largo = rotulos.iter().map(Rotulo::alto).fold(0., f32::max);
        // Con buscador la cabeza deja su aire; sin él, esta empieza 6 más abajo de lo que se dibujó.
        let piso = match n {
            0 if mias.len() > super::juegos::CON_BUSCADOR => PISO,
            0 => PISO - 6.,
            _ => 14. + capsula::alto(d),
        };
        // Bajo la última quedan 26, y la hoja pone 30.
        let sobra = if n + 1 == filas { 4. } else { 0. };
        entrada(ui, 1 + n, |ui| {
            let medida = vec2(ancho, piso + BAJO_LA_TABLA + largo - sobra);
            let (caja, _) = ui.allocate_exact_size(medida, Sense::hover());
            let piso = caja.top() + piso;
            let se_ve = ui.is_rect_visible(caja.expand(20.));
            let mut puestas = vec![];
            for (k, (c, rotulo)) in fila.iter().zip(rotulos).enumerate() {
                let usa = en_uso(v.e, &c.id);
                let id = id(&c.id);
                let x = caja.left() + paso * k as f32;
                let alto = if usa {
                    capsula::ancho_burbuja(d)
                } else {
                    capsula::alto(d)
                };
                let zona = Rect::from_min_max(
                    pos2(x, piso - alto),
                    pos2(x + paso, piso + BAJO_LA_TABLA + rotulo.alto()),
                );
                let mut t = Toque::nuevo(ui, zona, id, true, &rotulo.completo, Role::Button);
                let i = n * columnas + k;
                if t.r.has_focus()
                    && let Some(a) = flecha(ui, id, i, lista.len(), columnas)
                {
                    pasa = lista.get(a);
                }
                // La de la orilla no saca su burbuja del margen.
                let margen = caja.left() + capsula::ancho_burbuja(d) / 2.;
                let x = x + paso / 2.;
                let x = if usa { x.max(margen) } else { x };
                let burbuja = en_su_burbuja(ui, id, usa);
                let asomada = |cuanto: f32| Pose {
                    burbuja,
                    ..Pose::asomada(if usa { 0. } else { cuanto })
                };
                let basurero = (!c.incluida).then(|| {
                    // Va donde queda la tapa ya levantada: así no se mueve bajo el ratón.
                    let pose = asomada(1.);
                    let centro = capsula::de_pie(pos2(x, piso), d, &pose);
                    let esquina = capsula::esquina(centro, d, &pose);
                    let dice = v.t.quitar_esa_capsula(&como_se_llama(c));
                    Esquina::nueva(ui, &mut t, esquina, Icono::Basura, &dice)
                });
                let asoma = basurero.as_ref().map_or(0., |b| b.asoma);
                let pose = Pose {
                    vaho: con_vaho(ui, id, !usa && falta_el_juego(v, c)),
                    ..asomada(t.encima.max(t.foco).max(asoma))
                };
                let centro = capsula::de_pie(pos2(x, piso), d, &pose);
                let quita = basurero.as_ref().is_some_and(|b| b.tocada);
                if quita || t.r.clicked() {
                    // Al regresar, el foco vuelve a ella.
                    ui.memory_mut(|m| m.request_focus(id));
                }
                if quita {
                    preguntar_si_se_quita(v, m, c);
                } else if t.r.clicked() {
                    m.vidrio = Some(VidrioVisto {
                        id: c.id.clone(),
                        centro,
                        d,
                    });
                    de_cerca::abrir(v, m, c);
                }
                puestas.push((*c, t, basurero, pose, x, rotulo));
            }
            if !se_ve {
                return;
            }
            let centros: Vec<f32> = puestas.iter().map(|p| p.4).collect();
            capsula::tabla(ui.painter(), caja.x_range(), piso, &centros, d);
            for (c, t, basurero, pose, x, rotulo) in puestas {
                let suyo = v.e.capsulas.iter().position(|otra| otra.id == c.id);
                let tono = suyo.and_then(|i| tonos.get(i).copied());
                let adentro = lleva(v, c, tono.unwrap_or(Tono::de(&c.nombre)));
                let p = ui.painter();
                // Apretada se encoge sin despegarse de la tabla.
                let chica = d * (1. - 0.03 * t.presion);
                let centro = capsula::de_pie(pos2(x, piso), chica, &pose);
                capsula::pintar(p, centro, chica, &adentro, &pose);
                let vidrio = capsula::caja(centro, chica, &pose);
                t.anillo(p, &e, vidrio, vidrio.width() / 2.);
                rotulo.pintar(p, pos2(x, piso + BAJO_LA_TABLA));
                if let Some(b) = basurero {
                    b.pintar(p, &e, Vec2::ZERO);
                }
            }
        });
    }
    if let Some(c) = pasa {
        enfocar(ui, id(&c.id));
    }
}

/// Qué tanto está en su burbuja la que lleva ese `id`: al ponerla o soltarla, va y viene.
pub fn en_su_burbuja(ui: &Ui, id: Id, usa: bool) -> f32 {
    resorte(
        ui.ctx(),
        id.with("burbuja"),
        usa as u8 as f32,
        Resorte::VISITA,
    )
}
/// Qué tanto vaho lleva la de ese `id`. Sin su juego no hay portada, y empañadas del todo quedaban iguales.
pub fn con_vaho(ui: &Ui, id: Id, falta: bool) -> f32 {
    0.5 * fundido(ui.ctx(), id.with("vaho"), falta, VAHO)
}

/// Del apoyo a su rótulo.
const BAJO_LA_TABLA: f32 = 18.;

/// El comienzo más largo de un nombre que cabe con sus «…», en palabra entera si la hay. Se corta el nombre y no lo dibujado, que en
/// árabe va al revés.
fn recorta(nombre: &str, cabe: impl Fn(&str) -> bool) -> String {
    let corto = |hasta: usize| format!("{}…", nombre[..hasta].trim_end());
    let letras: Vec<usize> = nombre.char_indices().map(|(i, _)| i).collect();
    let caben = letras.partition_point(|i| cabe(&corto(*i)));
    let hasta = letras[caben.max(1) - 1];
    let palabra = nombre[..hasta].rfind(' ');
    let a_media = !nombre[hasta..].starts_with(' ');
    corto(palabra.filter(|_| a_media).unwrap_or(hasta))
}

/// Lo que se lee bajo una cápsula: su nombre y cómo está.
struct Rotulo {
    nombre: Arc<Galley>,
    marcas: Vec<(Marca, Arc<Galley>)>,
    completo: String,
    ancho: f32,
}
impl Rotulo {
    const TALLA: f32 = letra::DETALLE;

    fn nuevo(ui: &Ui, v: &Vista, c: &Capsula, ancho: f32, col: &Colores) -> Rotulo {
        let fuente = Peso::Media.id(Self::TALLA);
        let en_tres = |n: &str| centrado(ui.painter(), n, fuente.clone(), col.tinta, ancho, 3);
        let entero = como_se_llama(c);
        let mut nombre = en_tres(&entero);
        if nombre.elided {
            nombre = en_tres(&recorta(&entero, |n| !en_tres(n).elided));
        }
        let marcas = marcas(v, c, col);
        let completo = completo(c, &marcas);
        let armada = |marca: Marca| {
            let g = marca.armar(ui.painter(), Self::TALLA, f32::INFINITY);
            (marca, g)
        };
        Rotulo {
            nombre,
            marcas: marcas.into_iter().map(armada).collect(),
            completo,
            ancho,
        }
    }
    fn sin_iconos(&mut self, p: &Painter) {
        for (marca, g) in &mut self.marcas {
            marca.icono = None;
            *g = marca.armar(p, Self::TALLA, f32::INFINITY);
        }
    }
    fn partir(&mut self, p: &Painter) {
        for (marca, g) in &mut self.marcas {
            *g = marca.armar(p, Self::TALLA, self.ancho);
        }
    }
    /// De dónde a dónde va cada renglón, y cuánto sale a cada lado.
    fn renglones(&self) -> Vec<(f32, f32, f32)> {
        let marcas = self.marcas.iter().map(|(m, g)| (g, m.antes(Self::TALLA)));
        let (mut y, mut todos) = (0., vec![]);
        for (g, antes) in std::iter::once((&self.nombre, 0.)).chain(marcas) {
            for r in &g.rows {
                todos.push((y, y + r.size.y, (antes + r.size.x) / 2.));
                y += r.size.y;
            }
        }
        todos
    }
    /// Un renglón de esta queda a menos de 10 de uno de la vecina.
    fn choca(&self, vecina: &Rotulo, paso: f32) -> bool {
        let suyos = vecina.renglones();
        let toca = |a: &(f32, f32, f32), b: &(f32, f32, f32)| {
            a.0 < b.1 && b.0 < a.1 && a.2 + b.2 + 10. > paso
        };
        (self.renglones().iter()).any(|a| suyos.iter().any(|b| toca(a, b)))
    }
    fn alto(&self) -> f32 {
        let marcas = self.marcas.iter().map(|(_, g)| g.size().y);
        self.nombre.size().y + marcas.sum::<f32>()
    }
    fn pintar(self, p: &Painter, arriba: Pos2) {
        let mut y = arriba.y + self.nombre.size().y;
        p.galley(arriba, self.nombre, Color32::PLACEHOLDER);
        for (marca, g) in self.marcas {
            let alto = g.size().y;
            marca.pintar(p, pos2(arriba.x, y), Self::TALLA, g);
            y += alto;
        }
    }
}

// --- La que está puesta, junto al buscador ---

/// La pastilla de la que está en uso: se ve aunque la repisa vaya abajo. Su texto, y lo que mide de ancho.
fn pastilla(ui: &Ui, c: &Capsula) -> (Arc<Galley>, f32) {
    let honda = colores(ui).honda;
    let g = renglon_de(
        ui.painter(),
        &como_se_llama(c),
        Peso::Media,
        letra::TEXTO,
        honda,
        190.,
    );
    let ancho = (7. + 42. + 10. + g.size().x + 10. + 20. + 18.).round();
    (g, ancho)
}
/// Lo que ocupa a la derecha del buscador, con su aire. Nada, si no hay ninguna puesta.
pub fn lugar_de_la_puesta(ui: &Ui, v: &Vista) -> f32 {
    let puesta = mias(v).into_iter().find(|c| en_uso(v.e, &c.id));
    puesta.map_or(0., |c| pastilla(ui, c).1 + 12.)
}
/// `derecha`: la esquina de arriba a la derecha.
pub fn la_puesta(ui: &mut Ui, v: &mut Vista, m: &mut Memoria, derecha: Pos2) {
    const ALTO: f32 = 56.;
    let Some(c) = mias(v).into_iter().find(|c| en_uso(v.e, &c.id)) else {
        return;
    };
    let e = Estilo::de(ui.ctx());
    let (g, ancho) = pastilla(ui, c);
    let caja = Rect::from_min_size(derecha - vec2(ancho, 0.), vec2(ancho, ALTO));
    let dice = completo(c, &[puesta(v.e, v.t, &e.c)]);
    let t = Toque::nuevo(
        ui,
        caja,
        Id::unique("capsula-puesta"),
        true,
        &dice,
        Role::Button,
    );
    let p = ui.painter();
    bruma(&e.c, ALTO / 2., t.encima).pintar(p, &e.vidriera, t.encogida(caja, 0.975));
    let y = caja.center().y;
    disco(p, &e, pos2(caja.left() + 28., y), &que_lleva(v, c));
    let x = caja.left() + 7. + 42. + 10.;
    let ancho = g.size().x;
    let centro = Align2::LEFT_CENTER;
    poner(p, pos2(x, y), centro, g, letra::TEXTO, e.c.honda);
    let palomita = pos2(x + ancho + 20., y);
    iconos::pintar(p, Icono::Palomita, palomita, 20., 2.4, e.c.honda);
    t.anillo(p, &e, caja, ALTO / 2.);
    if t.r.clicked() {
        ui.memory_mut(|m| m.request_focus(t.r.id));
        de_cerca::abrir(v, m, c);
    }
}

/// Lo que lleva una cápsula, en un círculo con su aro.
fn disco(p: &Painter, e: &Estilo, centro: Pos2, lleva: &Adentro) {
    const LADO: f32 = 42.;
    let caja = Rect::from_center_size(centro, Vec2::splat(LADO));
    let sombra = con(Color32::from_rgb(10, 80, 120), 0.22);
    Vidrio {
        linea: (0., 2., Color32::WHITE),
        sombras: [Sombra::nueva(sombra, 2., 6.), Sombra::NO, Sombra::NO],
        ..Vidrio::liso(LADO / 2., Color32::WHITE)
    }
    .pintar(p, &e.vidriera, caja);
    if let Adentro::Juego {
        nombre,
        imagen,
        tono,
    } = lleva
    {
        match imagen {
            Some(i) => estampa(p, caja, LADO / 2., *i),
            None => horizonte::pintar(p, e, caja, LADO / 2., nombre, *tono),
        }
    }
}

// --- Quitar una ---

/// Pregunta antes de quitarla. Con «Ahora no» se regresa a donde se pidió.
pub fn preguntar_si_se_quita(v: &mut Vista, m: &mut Memoria, c: &Capsula) {
    m.por_quitar = Some(PorQuitar {
        id: c.id.clone(),
        nombre: como_se_llama(c),
        vecina: vecina(v, c),
    });
    v.pedir(Pedido::Preguntar(Hoja::QuitarCapsula));
}

/// La que toma su lugar en la repisa si se quita, o la de antes si era la última.
fn vecina(v: &Vista, c: &Capsula) -> Option<String> {
    let mias = mias(v);
    let i = mias.iter().position(|otra| otra.id == c.id)?;
    let otra = mias.get(i + 1).or_else(|| mias.get(i.checked_sub(1)?))?;
    Some(otra.id.clone())
}

/// Quitar una cápsula: sin su archivo no hay regreso.
pub fn quitar(ui: &mut Ui, v: &mut Vista, que: Option<&PorQuitar>) {
    let t = v.t;
    let Some(p) = que else { return };
    entrada(ui, 0, |ui| texto(ui, t.quitar_capsula_texto));
    ui.add_space(8.);
    entrada(ui, 1, |ui| {
        if peligro_o_no(ui, v, t.quitar) {
            let suya = p.id.clone();
            v.mandar_para(
                Orden::QuitarCapsula(suya.clone()),
                Asunto::QuitarCapsula(suya),
            );
            v.pedir(Pedido::Regresar(p.vecina.as_deref().map(id)));
        }
    });
}
