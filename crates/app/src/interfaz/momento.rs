//! El momento de usar una cápsula: su vidrio deja la hoja, baja a mi burbuja por detrás de las caras, toca el agua y se abre en dos;
//! entre las mitades queda el juego. Dura .95 s, y solo los primeros .16 hacen esperar.
use super::{
    escenario::Quien,
    hojas::{VidrioVisto, que_lleva},
    mundo::{Mundo, donde},
    portada::sello,
    sala::{Abre, centro_pastilla},
    vista::Vista,
};
use crate::{
    fondo::Fondo,
    piezas::{
        Orilla, Pincel,
        capsula::{self, Adentro, Lamina, Pose, Tono},
        sin_recorte,
    },
    resorte::{Resorte, entra, entre, olvidar, resorte_desde},
    tema::{Estilo, con, hex, mezclar, otro_cuadro},
};
use comun::api::{ClaseCapsula, Estado};
use eframe::egui::{
    Color32, Context, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Ui, Vec2,
    epaint::Vertex, layers::ShapeIdx, lerp, pos2, vec2,
};
use escena::MEMBRANA_CHICA;
use std::{
    f32::consts::{PI, TAU},
    ops::Range,
    sync::Arc,
};

/// Cuándo pasa cada cosa, en segundos.
const SALE: f32 = 0.04;
/// El botón grande ya dice lo que sigue, y contesta.
const CONTESTA: f32 = 0.16;
const LLEGA: f32 = 0.46;
const ABRE: f32 = 0.50;
const ACABA: f32 = 0.95;
/// Lo que tarda en desvanecerse la que no se abre en dos.
const SE_VA: f32 = 0.16;
/// Lo que tarda en verse la pastilla si no vuela nada.
const APARECE: f32 = 0.12;
/// Lo más que espera en el agua a que haya pastilla.
const ESPERA: f64 = 1.5;
/// Cómo se separan las mitades.
const ABRIRSE: Resorte = Resorte {
    tarda: 0.28,
    freno: 0.74,
};
/// La altura de pastilla con que se midió todo: en una ventana chica encoge junto.
const ALTO: f32 = 56.;

/// Una cápsula que va de su hoja a la pastilla del juego.
pub struct Vuelo {
    id: String,
    /// De dónde sale. Con «menos movimiento», de ninguna parte: no vuela nada.
    sale: Option<(Pos2, f32)>,
    /// Si su hoja no enseñaba la portada, sino lo que hace: la de instalar y la de encender.
    ensena: Option<ClaseCapsula>,
    /// La que acepté de un amigo: su juego ya está puesto, y el vidrio se deshace sobre la pastilla.
    corta: bool,
    /// Cómo estaba todo al usarla: el botón grande sigue así hasta que contesta.
    pub antes: Arc<Estado>,
    /// Cuándo salió, y esa misma hora más lo que ha esperado en el agua.
    nacio: f64,
    desde: f64,
    /// Sus segundos en este cuadro, cuánto se ve y la caja de la pastilla.
    t: f32,
    alfa: f32,
    lugar: Rect,
    /// El motor ya la puso.
    puesta: bool,
    /// Acaba de tocar el agua.
    pub toca: bool,
    /// El botón grande ya cambió.
    contesta: bool,
    /// Desde cuándo se desvanece porque no se pudo.
    se_va: Option<f64>,
}

impl Vuelo {
    pub fn nuevo(
        ctx: &Context,
        id: &str,
        sale: Option<&VidrioVisto>,
        ensena: Option<ClaseCapsula>,
        antes: Arc<Estado>,
    ) -> Self {
        let ahora = ctx.time();
        let sale = sale.filter(|v| v.id == id && !Estilo::de(ctx).quieto);
        if sale.is_some() {
            ctx.data_mut(|d| d.insert_temp(id_vuela(), id.to_owned()));
        }
        otro_cuadro(ctx);
        Vuelo {
            id: id.into(),
            sale: sale.map(|v| (v.centro, v.d)),
            ensena,
            corta: false,
            antes,
            nacio: ahora,
            desde: ahora,
            t: 0.,
            alfa: 1.,
            lugar: Rect::NOTHING,
            puesta: false,
            toca: false,
            contesta: false,
            se_va: None,
        }
    }
    pub fn corta(self) -> Self {
        Vuelo {
            corta: true,
            ..self
        }
    }

    pub fn en_el_aire(&self) -> bool {
        self.sale.is_some()
    }
    /// Apenas sale: va a sonar al tocar el agua, y el toque que la mandó no suena además.
    pub fn sale_ahora(&self) -> bool {
        self.en_el_aire() && !self.corta && self.t == 0.
    }

    /// El motor contestó que no se pudo: se desvanece donde va.
    pub fn falla(&mut self, ahora: f64) {
        self.se_va.get_or_insert(ahora);
    }

    /// Pone su hora al día. `caja`: la de la pastilla, si se ve. Dice si todavía queda algo que ver: con otra hoja encima, ya no.
    pub fn avanza(&mut self, ctx: &Context, e: &Estado, caja: Option<Rect>, hoja: bool) -> bool {
        let (ahora, vuela) = (ctx.time(), self.sale.is_some());
        let suya = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
        self.puesta = suya.is_some_and(|c| c.id == self.id);
        // Hasta entonces, la que hay es la del juego de antes.
        let caja = caja.filter(|_| self.puesta);
        let mut t = (ahora - self.desde) as f32;
        let llega = if vuela { LLEGA } else { 0. };
        if caja.is_none() && !self.corta && self.t <= llega && t > llega {
            // La espera en el agua, con su luz: mientras, su hora no avanza.
            (t, self.desde) = (llega, ahora - f64::from(llega));
            if ahora - self.nacio > ESPERA {
                self.falla(ahora);
            }
        }
        self.toca = vuela && self.t < LLEGA && t >= LLEGA;
        self.t = t;
        let queda = |desde: f64| 1. - (ahora - desde) as f32 / SE_VA;
        self.alfa = self.se_va.map_or(1., queda).max(0.);
        let (centro, alto) = centro_pastilla(ctx.viewport_rect());
        self.lugar = caja.unwrap_or(Rect::from_center_size(centro, Vec2::splat(alto)));
        let dura = if vuela { ACABA } else { APARECE };
        // Ya abierta y sin pastilla, no queda nada que enseñar.
        let hay = self.alfa > 0. && t < dura && (t < ABRE || self.corta || caja.is_some());
        if hay && !hoja {
            otro_cuadro(ctx);
        } else {
            ctx.data_mut(|d| d.remove::<String>(id_vuela()));
        }
        hay && !hoja
    }

    /// Si el botón grande es todavía el de antes: no ha pasado su momento, o el motor no la ha puesto.
    pub fn espera(&mut self, ctx: &Context, orilla: &Orilla) -> bool {
        let lista = self.puesta || self.se_va.is_some();
        if !self.contesta && lista && (self.sale.is_none() || self.t >= CONTESTA) {
            self.contesta = true;
            orilla.contesta_ya(ctx);
        }
        !self.contesta
    }

    /// Cuánto se ve la pastilla, y lo que le presta la cápsula que se abre.
    pub fn presta(&self) -> (f32, Option<Abre>) {
        let t = self.t;
        if self.corta || self.sale.is_none() && !self.puesta {
            return (1., None);
        }
        if self.sale.is_none() {
            return (entre(0., APARECE, t), None);
        }
        if let Some(desde) = self.se_va {
            // Es la misma que se estaba yendo.
            let quedaba = self.la_de_antes((desde - self.nacio) as f32);
            return (lerp(quedaba..=1., 1. - self.alfa), None);
        }
        if t < ABRE {
            return (0., None);
        }
        let (abre, k) = (ABRIRSE.a_los(t - ABRE), self.k());
        let (x, medio, radio) = (
            self.lugar.center().x,
            self.medio(),
            self.lugar.height() / 2.,
        );
        let llega = abre.clamp(0., 1.);
        let disco = pos2(
            lerp(x - self.chica() * CORRE..=x - medio + radio, llega),
            self.lugar.center().y,
        );
        let abre = Abre {
            ancho: 2. * medio,
            disco: (disco, 2. * lerp(DISCO * k..=radio - 7., llega)),
            cuerpo: ((t - ABRE) / 0.08).min(1.),
            nombre: entre(0.60, 0.74, t),
        };
        (1., Some(abre))
    }

    /// Cuánto se ve la pastilla del juego que había.
    pub fn se_quita(&self) -> f32 {
        let habia = self.sale.is_some() && !self.corta && self.se_va.is_none();
        if habia { self.la_de_antes(self.t) } else { 0. }
    }
    fn la_de_antes(&self, t: f32) -> f32 {
        (1. - t / SE_VA).clamp(0., 1.)
    }

    // --- Dónde va ---

    /// Lo que encoge todo con la pastilla.
    fn k(&self) -> f32 {
        self.lugar.height() / ALTO
    }
    /// La mitad de la cápsula ya acostada, y la mitad de lo que mide mientras se abre.
    fn chica(&self) -> f32 {
        capsula::alto(self.lugar.height()) / 2.
    }
    fn medio(&self) -> f32 {
        lerp(
            self.chica()..=self.lugar.width() / 2.,
            ABRIRSE.a_los(self.t - ABRE),
        )
    }
    /// Qué tanto del camino lleva.
    fn v(&self) -> f32 {
        entre(SALE, LLEGA, self.t)
    }
    /// Baja casi derecho y sube a la pastilla por debajo de las caras.
    fn camino(&self, a: Pos2, v: f32) -> Pos2 {
        let (b, u) = (self.lugar.center(), 1. - v);
        let por = pos2(a.x - 4., b.y + 52. * self.k());
        let suma = a.to_vec2() * u * u + por.to_vec2() * 2. * u * v + b.to_vec2() * v * v;
        suma.to_pos2()
    }
    fn mide(&self, d: f32) -> f32 {
        let hinchada = d * (1. + 0.04 * entre(0., 0.08, self.t));
        lerp(hinchada..=self.lugar.height(), entre(0.08, 1., self.v()))
    }

    // --- Cómo se ve ---

    /// Lo que va en el agua, detrás de la pastilla: la estela, los anillos y la luz.
    pub fn debajo(&self, ui: &Ui, caras: &[Cara]) {
        let Some((a, d)) = self.sale else { return };
        let p = ui.painter();
        let desde = siguiente(p);
        {
            let t = Pincel::nuevo(p).tenue(self.alfa);
            self.estela(&t, a, self.mide(d));
            let noche = Estilo::de(p.ctx()).c.noche;
            self.en_el_agua(&t, self.camino(a, self.v()), noche);
        }
        por_detras(p, desde, caras, self.se_descubren());
    }

    fn estela(&self, t: &Pincel, a: Pos2, d: f32) {
        let (v, alfa) = (self.v(), 1. - entre(0.44, 0.56, self.t));
        if alfa <= 0. {
            return;
        }
        for i in 1..=12 {
            let q = v - i as f32 * 0.036;
            if q <= 0. {
                break;
            }
            let color = if i < 4 { Color32::WHITE } else { hex(0xb4eefe) };
            let i = i as f32;
            let radio = d * 0.58 * (1. - i / 15.);
            let color = con(color, 0.40 * (1. - i / 13.) * alfa);
            t.mancha(self.camino(a, q), Vec2::splat(radio), color);
        }
        // Las burbujitas que va dejando.
        for i in 0..9 {
            let q = v - 0.10 - i as f32 * 0.062;
            if q <= 0. {
                break;
            }
            let al = |n: usize| azar(i + n) - 0.5;
            let i = i as f32;
            let corre = vec2(al(1) * d * 0.7, al(31) * d * 0.5 - 1.6 * i);
            let (centro, r) = (self.camino(a, q) + corre, 2. + 3.2 * (al(61) + 0.5));
            let alfa = alfa * (1. - i / 9.);
            let color = |c, a| con(hex(c), a * alfa);
            t.circulo(
                centro,
                &[(0., color(0xd6f6ff, 0.45)), (r, color(0x2896cd, 0.70))],
            );
            let chispa = centro - vec2(0.3, 0.4) * r;
            t.mancha(chispa, Vec2::splat(0.7 * r), color(0xffffff, 0.98));
        }
    }

    /// Toca el agua: dos anillos que se abren y una luz que sube.
    fn en_el_agua(&self, t: &Pincel, centro: Pos2, noche: f32) {
        let k = self.k();
        // En el agua oscura el blanco entero se ve como una raya: de noche van como un reflejo.
        let tinta = mezclar(Color32::WHITE, hex(0xc4eefa), noche);
        let anillo = con(tinta, 1. - 0.4 * noche);
        for (tarda, fuerza) in [(0., 0.95), (0.09, 0.65)] {
            let q = (self.t - LLEGA - tarda) / 0.42;
            if q <= 0. || q >= 1. {
                continue;
            }
            let medio = self.lugar.center() + vec2(0., 24. * k);
            let radios = vec2(60. + 150. * entra(q), 12. + 30. * entra(q)) * k;
            let orilla: Vec<Pos2> = (0..72)
                .map(|i| medio + Vec2::angled(TAU * i as f32 / 72.) * radios)
                .collect();
            let color = anillo.gamma_multiply(fuerza * (1. - q));
            t.linea_de(&orilla, 3.4 * (1. - q), color);
        }
        let luz = entre(0.36, 0.50, self.t) * (1. - entre(0.76, ACABA, self.t));
        if luz > 0. {
            let medio = self.medio();
            let halo = vec2(medio + 54. * k, 78. * k);
            t.mancha(centro, halo, con(hex(0x6edcfc), 0.80 * luz));
            t.mancha(
                centro,
                vec2(0.95 * medio, 44. * k),
                con(Color32::WHITE, 0.90 * luz),
            );
        }
    }

    /// El vidrio, encima de todo menos de las caras. No contesta toques.
    pub fn encima(&self, v: &mut Vista, ctx: &Context, caras: &[Cara]) {
        let Some((a, d)) = self.sale else { return };
        let mut p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("vuelo")));
        p.set_opacity(self.alfa);
        let (t, desde) = (self.t, siguiente(&p));
        if t >= ABRE && !self.corta {
            let (d, centro) = (self.lugar.height(), self.lugar.center());
            let queda = 1. - entre(0.76, ACABA, t);
            let sale = vec2(self.medio() - self.chica(), 0.);
            capsula::lamina(&p, Lamina::Vaso, centro - sale, d, 90., 0.92 * queda);
            capsula::lamina(&p, Lamina::Tapa, centro + sale, d, 90., queda);
            return;
        }
        let (centro, d) = (self.camino(a, self.v()), self.mide(d));
        let giro = 90. * entre(0.12, 0.96, self.v());
        let adentro = match v.e.capsulas.iter().find(|c| c.id == self.id) {
            Some(c) => que_lleva(v, c),
            None => Adentro::Nada,
        };
        // Conforme se va su hoja se cierra, y lo que enseñaba ahí se vuelve la portada.
        let sale = entre(0., SE_VA, t);
        let (ensenaba, tapa, luz) = match self.ensena {
            None => (None, 0., 0.),
            Some(ClaseCapsula::Receta) => (Some(Adentro::Instrucciones), 0., 0.),
            Some(ClaseCapsula::Servidor) => (Some(Adentro::Servidor), 0., 0.8),
            Some(ClaseCapsula::Programa) => (Some(Adentro::Nada), 1., 0.5),
        };
        let pose = Pose {
            tapa: tapa * (1. - sale),
            separa: 0.42,
            gira: 14.,
            luz: luz * (1. - sale),
            sombra: 1. - sale,
            acostada: giro,
            ..Pose::default()
        };
        let pinta =
            |que: &Adentro, alfa| capsula::pintar(&p, centro, d, que, &Pose { alfa, ..pose });
        let entra = ensenaba.map_or(1., |que| {
            pinta(&que, 1. - sale);
            sale
        });
        if self.corta {
            pinta(&adentro, entra * (1. - (t - LLEGA) / SE_VA).clamp(0., 1.));
        } else {
            // La portada se vuelve el disco de la pastilla.
            let gota = entre(0.34, 0.48, t);
            pinta(&adentro, entra * (1. - gota));
            pinta(&Adentro::Nada, gota);
            if let Adentro::Juego {
                nombre,
                imagen,
                tono,
            } = &adentro
                && gota > 0.
            {
                // La inicial, la que tendrá la pastilla: el juego puede llamarse distinto que su cápsula.
                let suyo = v.e.sala.as_ref().filter(|_| self.puesta);
                let suyo = suyo.and_then(|s| s.juego.as_ref());
                let nombre = suyo.map_or(nombre, |j| &j.nombre);
                let mut p = p.clone();
                p.multiply_opacity(gota);
                let lado = 2. * DISCO * self.k() * d / self.lugar.height();
                let disco = centro - vec2(self.chica() * CORRE * gota, 0.);
                sello(&p, disco, lado, nombre, *imagen, *tono);
            }
            capsula::lamina(&p, Lamina::VasoFrente, centro, d, giro, 0.8 * gota);
        }
        por_detras(&p, desde, caras, self.se_descubren());
    }

    /// La hoja tapaba las caras: conforme se va, el vidrio pasa a quedar detrás de ellas.
    fn se_descubren(&self) -> f32 {
        (self.t / SE_VA).clamp(0., 1.)
    }
}

/// El radio del disco en el vidrio, y cuánto se corre hacia el vaso, en mitades de la cápsula acostada.
const DISCO: f32 = 25.;
const CORRE: f32 = 0.30;

/// Una serie fija de números revueltos, de 0 a 1.
fn azar(i: usize) -> f32 {
    ((i as f64 * 12.9898).sin() * 43_758.545_3).rem_euclid(1.) as f32
}

/// Lo que se asoma de la que me comparten: es la de la sala, y su juego ya está puesto.
pub fn la_que_comparten(v: &mut Vista) -> Option<Adentro> {
    let sala = v.e.sala.as_ref()?;
    let nombre = &sala.oferta.as_ref()?.nombre;
    let mio = sala.juego.as_ref().and_then(|j| j.mio.as_ref());
    let suyo = v.e.juegos.iter().find(|j| Some(&j.id) == mio);
    Some(Adentro::Juego {
        nombre: nombre.clone(),
        imagen: suyo.and_then(|j| v.caras.portada(j.imagen.as_deref()?)),
        tono: Tono::de(nombre),
    })
}

// --- El vidrio en su hoja ---

/// Aquí se apunta cuál va volando.
fn id_vuela() -> Id {
    Id::unique("vidrio-en-vuelo")
}
/// Esa cápsula ya salió: en su hoja, que se está cerrando, no se pinta otra.
fn vuela(ctx: &Context, id: &str) -> bool {
    ctx.data(|d| d.get_temp::<String>(id_vuela())).as_deref() == Some(id)
}

/// De dónde viene el vidrio de una hoja.
#[derive(Clone)]
struct Viaje {
    de: Option<VidrioVisto>,
    id: String,
    /// Lo más que se ha visto su hoja, y en qué pasada se pintó por última vez.
    vista: f32,
    pasada: u64,
}

/// El vidrio grande de una hoja, con el centro y el `D` de su lugar. Si se acaba de ver en otro, como en la repisa, viaja de allá:
/// con su tamaño, por delante de lo que se lee y sin desvanecerse. Si ya salió volando, no se pinta.
pub fn vidrio_de_hoja(
    ui: &Ui,
    visto: &mut Option<VidrioVisto>,
    id: &str,
    (centro, d): (Pos2, f32),
    lleva: &Adentro,
    pose: &Pose,
) {
    let ctx = ui.ctx();
    if vuela(ctx, id) {
        return;
    }
    let (clave, pasada) = (Id::unique("vidrio-de-hoja"), ctx.cumulative_pass_nr());
    let viaje = ctx.data(|d| d.get_temp::<Viaje>(clave));
    let mut viaje = (viaje.filter(|v| v.id == id && v.pasada + 1 >= pasada)).unwrap_or_else(|| {
        olvidar(ctx, clave);
        let lejos = |v: &VidrioVisto| v.centro.distance(centro) + (v.d - d).abs() > 1.;
        Viaje {
            de: visto.take().filter(|v| v.id == id && lejos(v)),
            id: id.into(),
            vista: 0.,
            pasada,
        }
    });
    // Entre su burbuja y la hoja, la tapa pasa por arriba de lo que se desplaza.
    let mut p = if pose.burbuja > 0. && pose.burbuja < 1. {
        sin_recorte(ui)
    } else {
        ui.painter().clone()
    };
    let (mut en, mut mide, mut pose) = (centro, d, *pose);
    if let Some(de) = &viaje.de {
        let x = resorte_desde(ctx, clave, 0., 1., Resorte::HOJA);
        if x == 1. {
            viaje.de = None;
        } else {
            // Mientras su hoja aparece ya se ve entero. Si la cierran a medio camino, se va con ella.
            let ve = p.opacity();
            viaje.vista = viaje.vista.max(ve);
            // Encima de la hoja y debajo de los avisos.
            p = ctx.layer_painter(LayerId::new(Order::Middle, clave));
            p.set_opacity(if ve < viaje.vista {
                ve / viaje.vista
            } else {
                1.
            });
            (en, mide) = (de.centro.lerp(centro, x), lerp(de.d..=d, x));
            // En la repisa, donde es más chica, estaba asomada: se cierra por el camino. La que está en uso no tiene tapa.
            let asomada = de.d < d && pose.burbuja == 0.;
            let asoma = if asomada { (1. - x).max(0.) } else { 0. };
            pose = Pose {
                burbuja: pose.burbuja,
                vaho: pose.vaho,
                ..Pose::asomada(asoma)
            };
        }
    }
    viaje.pasada = pasada;
    ctx.data_mut(|d| d.insert_temp(clave, viaje));
    capsula::pintar(&p, en, mide, lleva, &pose);
    *visto = Some(VidrioVisto {
        id: id.into(),
        centro: en,
        d: mide,
    });
}

// --- Las caras van delante ---

/// El centro de una burbuja y su radio.
pub type Cara = (Pos2, f32);

/// Dónde están las de todos en este cuadro.
pub fn caras(ctx: &Context, fondo: &Fondo, mundo: &Mundo) -> Vec<Cara> {
    let gente = mundo.ahora.puestos.iter().filter(|p| p.quien != Quien::Mas);
    gente
        .filter_map(|p| {
            let l = donde(ctx, fondo, p)?.ahora;
            let k = if p.membrana { MEMBRANA_CHICA } else { 1. };
            Some((pos2(l.x, l.y), l.r / k))
        })
        .collect()
}

pub fn siguiente(p: &Painter) -> ShapeIdx {
    p.ctx().graphics_mut(|g| g.entry(p.layer_id()).next_idx())
}
/// Cambia lo que se pintó con `p` a partir de `desde`.
fn retocar(p: &Painter, desde: ShapeIdx, mut como: impl FnMut(&mut Shape)) {
    let hasta = siguiente(p);
    p.ctx().graphics_mut(|g| {
        let lista = g.entry(p.layer_id());
        for i in desde.0..hasta.0 {
            lista.mutate_shape(ShapeIdx(i), |s| como(&mut s.shape));
        }
    });
}

/// Lo que se pintó con `p` a partir de `desde` no se ve donde hay una cara. `cuanto`, de 0 a 1. La escena está debajo de todo lo que
/// se pinta aquí: para que algo pase por detrás de una burbuja hay que recortárselo.
fn por_detras(p: &Painter, desde: ShapeIdx, caras: &[Cara], cuanto: f32) {
    retocar(p, desde, |s| match s {
        Shape::Mesh(m) => {
            let caja = m.calc_bounds();
            for &(cara, r) in caras.iter().filter(|c| caja.distance_to_pos(c.0) < c.1) {
                *m = Arc::new(calar(m, cara, [ORILLA * r, r], [1. - cuanto, 1.], GAJOS));
            }
        }
        // La inicial de un juego sin portada: entera o nada, según dónde va su centro.
        Shape::Text(t) => {
            let centro = t.visual_bounding_rect().center();
            let tapa = |&(cara, r): &Cara| 1. - entre(ORILLA * r, r, centro.distance(cara));
            t.opacity_factor *= 1. - cuanto * caras.iter().map(tapa).fold(0., f32::max);
        }
        _ => {}
    });
}
/// Y al revés: de lo que se pintó queda solo lo que cae en ese círculo.
pub fn en_un_disco(p: &Painter, desde: ShapeIdx, centro: Pos2, r: f32) {
    let medio = 0.5 / p.pixels_per_point();
    retocar(p, desde, |s| {
        if let Shape::Mesh(m) = s {
            let orilla = [r - medio, r + medio];
            *m = Arc::new(calar(m, centro, orilla, [1., 0.], 2 * GAJOS));
        }
    });
}

/// Desde qué parte del radio ya no se ve nada: más afuera está la orilla de vidrio de la burbuja, y se trasluce.
const ORILLA: f32 = 0.84;
/// En cuántos gajos se parte lo que toca una cara.
const GAJOS: i32 = 16;

/// La misma malla, con cuánto queda de ella adentro de un círculo y cuánto afuera. Entre `a` y `b`, su orilla, cambia poco a poco. Cada
/// triángulo que la toca se parte en gajos alrededor del centro, y cada gajo, en lo que cae adentro, en la orilla y afuera.
fn calar(m: &Mesh, centro: Pos2, [a, b]: [f32; 2], queda: [f32; 2], gajos: i32) -> Mesh {
    let hacia = |k: i32| Vec2::angled(TAU * k as f32 / gajos as f32);
    let mut calada = Mesh::with_texture(m.texture_id);
    let mut agrega = |pedazo: &[Vertex], cuanto: &dyn Fn(Pos2) -> f32| {
        let n = calada.vertices.len() as u32;
        calada.vertices.extend(pedazo.iter().map(|v| Vertex {
            color: v.color.gamma_multiply(cuanto(v.pos)),
            ..*v
        }));
        for i in 2..pedazo.len() as u32 {
            calada.add_triangle(n, n + i - 1, n + i);
        }
    };
    let (mut gajo, mut anillo, mut otro) = (vec![], vec![], vec![]);
    for t in m.triangles() {
        let t = t.map(|i| m.vertices[i as usize]);
        let puntos = t.map(|v| v.pos);
        let adentro = puntos.iter().all(|p| p.distance(centro) <= a);
        if adentro || Rect::from_points(&puntos).distance_to_pos(centro) >= b {
            let suyo = queda[usize::from(!adentro)];
            if suyo > 0. {
                agrega(&t, &|_| suyo);
            }
            continue;
        }
        for k in los_que_toca(&t, centro, gajos) {
            let (u, v) = (hacia(k), hacia(k + 1));
            recortar(&t, &mut otro, |p| -u.rot90().dot(p - centro));
            recortar(&otro, &mut gajo, |p| v.rot90().dot(p - centro));
            // A qué distancia del centro está algo, en este gajo: las orillas de cada pedazo son rectas.
            let mira = (u + v) * 2. / (u + v).length_sq();
            let lejos = |p: Pos2| mira.dot(p - centro);
            for (desde, hasta, hay) in [(0., a, queda[0]), (a, b, 1.), (b, f32::MAX, queda[1])] {
                if hay == 0. {
                    continue;
                }
                recortar(&gajo, &mut otro, |p| lejos(p) - desde);
                recortar(&otro, &mut anillo, |p| hasta - lejos(p));
                agrega(&anillo, &|p| {
                    lerp(queda[0]..=queda[1], entre(a, b, lejos(p)))
                });
            }
        }
    }
    calada
}

/// Los gajos alrededor de `centro` donde cae algo de ese triángulo.
fn los_que_toca(t: &[Vertex; 3], centro: Pos2, gajos: i32) -> Range<i32> {
    let mira = t.map(|v| (v.pos - centro).angle());
    let gira = |i: usize| (mira[(i + 1) % 3] - mira[i] + 3. * PI).rem_euclid(TAU) - PI;
    let (segundo, tercero) = (gira(0), gira(0) + gira(1));
    // El que da la vuelta completa tiene el centro adentro.
    if (tercero + gira(2)).abs() > 1. {
        return 0..gajos;
    }
    let gajo = |giro: f32| ((mira[0] + giro) / TAU * gajos as f32).floor() as i32;
    gajo(segundo.min(tercero).min(0.))..gajo(segundo.max(tercero).max(0.)) + 1
}

/// Deja en `queda` la parte de un polígono donde `lado` no es negativo.
fn recortar(poligono: &[Vertex], queda: &mut Vec<Vertex>, lado: impl Fn(Pos2) -> f32) {
    queda.clear();
    for (i, a) in poligono.iter().enumerate() {
        let b = &poligono[(i + 1) % poligono.len()];
        let (x, y) = (lado(a.pos), lado(b.pos));
        if x >= 0. {
            queda.push(*a);
        }
        if (x < 0.) != (y < 0.) {
            let t = x / (x - y);
            queda.push(Vertex {
                pos: a.pos.lerp(b.pos, t),
                uv: a.uv.lerp(b.uv, t),
                color: a.color.lerp_to_gamma(b.color, t),
            });
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Cuántos triángulos cubren ese punto, y con qué alfa.
    fn en(m: &Mesh, p: Pos2) -> (usize, f32) {
        let suyos = m.triangles().filter_map(|t| {
            let t = t.map(|i| m.vertices[i as usize]);
            let doble = |a: Pos2, b: Pos2, c: Pos2| (b - a).rot90().dot(c - a);
            let toda = doble(t[0].pos, t[1].pos, t[2].pos);
            let peso = [1, 2, 0].map(|i| doble(t[i].pos, t[(i + 1) % 3].pos, p) / toda);
            let adentro = toda != 0. && peso.iter().all(|w| *w >= 0.);
            adentro.then(|| (0..3).map(|i| peso[i] * f32::from(t[i].color.a())).sum())
        });
        suyos.fold((0, 0.), |(n, _), alfa| (n + 1, alfa))
    }

    #[test]
    fn calar_quita_lo_que_tapa_la_cara_y_nada_mas() {
        let caja = Rect::from_min_size(pos2(10., 20.), Vec2::splat(100.));
        let mut m = Mesh::default();
        m.add_rect_with_uv(
            caja,
            Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.)),
            Color32::WHITE,
        );
        // En medio, a medias en una orilla, más grande que todo y lejos.
        let lados = [
            (60., 70., 20.),
            (14., 50., 30.),
            (110., 20., 300.),
            (400., 70., 50.),
        ];
        for (x, y, r) in lados {
            let centro = pos2(x, y);
            for cuanto in [0.5, 1.] {
                let calada = calar(&m, centro, [ORILLA * r, r], [1. - cuanto, 1.], GAJOS);
                assert!(calada.indices.len() < 3 * 300, "{}", calada.indices.len());
                // El dibujo no se corre ni se estira.
                for v in &calada.vertices {
                    let suyo = caja.min + v.uv.to_vec2() * caja.size();
                    assert!(suyo.distance(v.pos) < 0.01, "{suyo:?} {:?}", v.pos);
                }
                for i in 0..50 * 50 {
                    let p = caja.min + vec2((i % 50) as f32 + 0.51, (i / 50) as f32 + 0.53) * 2.;
                    let (cuantos, alfa) = en(&calada, p);
                    let lejos = p.distance(centro) / r;
                    let que = format!("{centro:?} {r} {cuanto}, {p:?}: {cuantos} {alfa}");
                    if lejos > 1.01 {
                        assert!(cuantos == 1 && alfa > 254., "{que}");
                    } else if lejos < ORILLA - 0.02 {
                        assert!(cuantos <= 1 && alfa <= 255. * (1. - cuanto) + 1., "{que}");
                    }
                }
            }
            // Y al revés, queda nada más lo de adentro.
            let disco = calar(&m, centro, [r - 0.5, r + 0.5], [1., 0.], 2 * GAJOS);
            for i in 0..50 * 50 {
                let p = caja.min + vec2((i % 50) as f32 + 0.51, (i / 50) as f32 + 0.53) * 2.;
                let (que, lejos) = (en(&disco, p), p.distance(centro));
                assert!(
                    lejos > 0.99 * r - 0.5 || que.0 == 1 && que.1 > 254.,
                    "{p:?} {que:?}"
                );
                assert!(lejos < r + 0.5 || que.1 == 0., "{p:?} {que:?}");
            }
        }
    }
}
