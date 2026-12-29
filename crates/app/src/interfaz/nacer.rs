//! El nacimiento: solo el mar y mi burbuja vacía, que se llena con lo que elijo.
use super::{
    escenario::{Escenario, Puesto, Quien},
    figuras::{self, Reja},
    mandados::Asunto,
    servicios::Copia,
    sitios::Sitio,
    vista::Vista,
};
use crate::{
    letra::{self as tipo, Peso},
    piezas::{Campo, Gel, Interruptor, Orilla, Rotulo, poner, renglon_de},
    tema::{Estilo, letra, medida},
    vidrio::{Vidrio, sombras_de_hoja},
};
use comun::api::{Figura, Foto, Orden};
use eframe::egui::{Align2, Id, Key, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, pos2, vec2};
use escena::TAN;

const NOMBRE_MAXIMO: usize = 24;

pub struct Nacer {
    nombre: String,
    /// Ya eligió figura o foto: antes de eso la burbuja va vacía.
    eligio: bool,
    foto: Foto,
    /// Dejarla en el menú Inicio.
    instalar: bool,
    enfocado: bool,
    /// La que tiene el ratón encima: la burbuja la enseña mientras tanto.
    asomada: Option<Figura>,
}
impl Nacer {
    pub fn nuevo(foto: Foto) -> Self {
        Nacer {
            nombre: String::new(),
            eligio: false,
            foto,
            instalar: true,
            enfocado: false,
            asomada: None,
        }
    }

    pub fn escenario(&mut self, foto: &Foto, ventana: Vec2) -> Escenario {
        if self.foto != *foto {
            self.foto = foto.clone();
            self.eligio = true;
        }
        let (alto, radio) = mia(ventana);
        Escenario {
            puestos: vec![Puesto {
                quien: Quien::Yo,
                foto: self
                    .asomada
                    .map(Foto::Figura)
                    .or_else(|| self.eligio.then(|| foto.clone())),
                sitio: Sitio {
                    lugar: (0., alto),
                    radio,
                    prof: 8.,
                },
                brillo: 1.,
                aro: 0.,
                membrana: false,
                se_arrastra: false,
                llama: None,
                insignia: None,
                clase: Rotulo::Yo,
                nombre: String::new(),
                detalle: None,
                importa: false,
                capsula: None,
                numero: None,
                se_confunde: false,
                repetido: false,
            }],
            ..Default::default()
        }
    }

    /// Dibuja la pantalla. Devuelve `true` si al empezar hay que instalar.
    pub fn mostrar(&mut self, ui: &mut Ui, v: &mut Vista) -> bool {
        let t = v.t;
        let ventana = ui.ctx().viewport_rect();
        let l = Lugares::en(ventana);
        let tarjeta = (v.copia == Copia::Falta)
            .then(|| l.tarjeta(|ancho, explicada| armar(ui, v, ancho, explicada).1));
        let mide = |talla| ancho_de(ui, t.nacer_pregunta, talla);
        let donde = l.junto_a(tarjeta.map(|(caja, _)| caja), mide);
        titulo(ui, donde, t.nacer_pregunta, ventana.width() * 0.9);

        let orilla = Orilla::nueva(ui);
        let campo = Campo::nuevo(&mut self.nombre, t.nacer_pregunta, t.nacer_nombre)
            .flota()
            .tope(NOMBRE_MAXIMO)
            .id(Id::unique("nacer-nombre"));
        let r = ui.place(l.campo, campo);
        if !self.enfocado {
            self.enfocado = true;
            r.request_focus();
        }
        let entro = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

        let elegida = self.eligio;
        self.asomada = figuras::elegir(ui, v, l.figuras, elegida);
        if v.pidio_figura() {
            self.eligio = true;
        }
        // Una más, después de la última.
        let camara = l.figuras.centro(Figura::TODAS.len());
        figuras::camara(ui, v, camara, l.figuras.lado);
        if let Some((caja, explicada)) = tarjeta {
            en_el_menu(ui, caja, explicada, &mut self.instalar, v);
        }

        let puede = !self.nombre.trim().is_empty() && !v.mandados.esperan(&Asunto::Nacer);
        let gel = Gel::nuevo(t.empezar)
            .activo(puede)
            .id(Id::unique("empezar"));
        if (orilla.centro(ui, gel, None, false, None).0.clicked() || entro) && puede {
            let nombre = self.nombre.trim().to_owned();
            v.mandar_para(Orden::PonerNombre(nombre), Asunto::Nacer);
            return self.instalar && v.copia == Copia::Falta;
        }
        false
    }
}

/// Mi burbuja: alto y radio, en unidades de la escena. En una ventana baja sube y se encoge para no tocar el campo; en una todavía más
/// baja, que no llega ni a la medida mínima, se encoge por debajo lo que haga falta para que el campo no tape la figura.
fn mia(ventana: Vec2) -> (f32, f32) {
    /// Lo menos que va de su orilla de abajo a la de la ventana.
    const DEBAJO: f32 = 240.;
    let baja = 0.014 * ((700. - ventana.y) / 100.).clamp(0., 1.);
    let angosta = (ventana.x / ventana.y / 1.5).min(1.);
    let (alto, radio) = (0.045 + baja, (0.112 - baja) * angosta);
    let tope = TAN * (2. * DEBAJO / ventana.y - 1.);
    let sobra = (tope - (alto - radio)).clamp(0., radio);
    (alto + sobra / 2., radio - sobra / 2.)
}

struct Lugares {
    ventana: Rect,
    burbuja: (Pos2, f32),
    titulo: Pos2,
    campo: Rect,
    figuras: Reja,
}

impl Lugares {
    /// Se acomoda de abajo hacia arriba: en la ventana más chica nada pisa la orilla.
    fn en(ventana: Rect) -> Lugares {
        let (centro, k) = (ventana.center(), ventana.height() / 2. / TAN);
        let (alto, radio) = mia(ventana.size());
        let burbuja = (pos2(centro.x, centro.y - alto * k), radio * k);
        let abajo = burbuja.0.y + burbuja.1;
        let techo = ventana.top() + medida::TECHO;
        let piso = ventana.bottom() - medida::ORILLA - 6.;
        let holgura = (ventana.width() / 900.).min(ventana.height() / 600.);
        let lado = (46. * holgura).clamp(46., 64.).round();
        let paso = (lado * 1.26).round();
        let figuras_y = (abajo + 116. + lado / 2.).min(piso - lado / 2.);
        let campo_y = (abajo + 62.).min(figuras_y - 66.);
        Lugares {
            ventana,
            burbuja,
            titulo: pos2(centro.x, techo + (burbuja.0.y - burbuja.1 - techo) * 0.5),
            campo: Rect::from_center_size(pos2(centro.x, campo_y), vec2(380., 60.)),
            // Las doce y la cámara, centradas.
            figuras: Reja {
                inicio: pos2(centro.x - paso * Figura::TODAS.len() as f32 / 2., figuras_y),
                paso: vec2(paso, 0.),
                columnas: Figura::TODAS.len() + 1,
                lado,
            },
        }
    }

    /// La tarjeta del menú Inicio, al lado de la burbuja y arriba del campo, y si va con su explicación: en una ventana baja taparía el
    /// título. `mide`: su alto según su ancho, con ella o sin ella.
    fn tarjeta(&self, mide: impl Fn(f32, bool) -> f32) -> (Rect, bool) {
        let (centro, radio) = self.burbuja;
        let hueco = self.ventana.right() - 24. - (centro.x + radio + 28.);
        let ancho = hueco.min(300.);
        let x = centro.x + radio + 28. + ((hueco - ancho) * 0.3).min(60.);
        let caja = |explicada| {
            let alto = mide(ancho, explicada);
            let y = (centro.y - alto / 2.).min(self.campo.top() - 12. - alto);
            Rect::from_min_size(pos2(x, y), vec2(ancho, alto))
        };
        let explicada = !self.a_la_altura_del_titulo(caja(true));
        (caja(explicada), explicada)
    }

    fn a_la_altura_del_titulo(&self, tarjeta: Rect) -> bool {
        tarjeta.top() <= self.titulo.y + 24.
    }

    /// El centro del título y su talla. Va en medio; si la tarjeta, ya sin explicación, todavía llega a su altura, a la izquierda de ella,
    /// lo más cerca del medio que se pueda, y más chico si no cabe. `mide`: su ancho según la talla.
    fn junto_a(&self, tarjeta: Option<Rect>, mide: impl Fn(f32) -> f32) -> (Pos2, f32) {
        let Some(t) = tarjeta.filter(|t| self.a_la_altura_del_titulo(*t)) else {
            return (self.titulo, letra::CIFRAS);
        };
        let (izq, der) = (self.ventana.left() + 24., t.left() - 12.);
        let cabe = mide(letra::CIFRAS) <= der - izq;
        let talla = if cabe { letra::CIFRAS } else { letra::TITULO };
        let x = self.titulo.x.min(der - mide(talla) / 2.);
        (pos2(x, self.titulo.y), talla)
    }
}

fn ancho_de(ui: &Ui, texto: &str, talla: f32) -> f32 {
    let c = Estilo::de(ui.ctx()).c.rotulo;
    let g = renglon_de(ui.painter(), texto, Peso::Fina, talla, c, f32::INFINITY);
    g.size().x
}

fn titulo(ui: &Ui, (centro, talla): (Pos2, f32), texto: &str, ancho: f32) {
    let e = Estilo::de(ui.ctx());
    let p = ui.painter();
    let g = renglon_de(p, texto, Peso::Fina, talla, e.c.rotulo, ancho);
    let nucleo = Rect::from_center_size(centro, vec2(g.size().x * 0.8, 6.));
    Vidrio::bruma(3., 70., e.c.niebla).pintar(p, &e.vidriera, nucleo);
    let medio = Align2::CENTER_CENTER;
    let caja = poner(p, centro, medio, g, talla, e.c.rotulo);
    let r = ui.interact(caja, Id::unique("nacer-titulo"), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Heading, true, texto));
}

const MARGEN: f32 = 20.;

type Letras = std::sync::Arc<eframe::egui::Galley>;
fn armar(ui: &Ui, v: &Vista, ancho: f32, explicada: bool) -> ((Letras, Option<Letras>), f32) {
    let c = Estilo::de(ui.ctx()).c;
    let armar = |texto: &str, peso: Peso, talla, color, ancho| {
        let t = tipo::trabajo(texto, peso.id(talla), color, ancho, 6);
        ui.painter().layout_job(t)
    };
    let libre = ancho - 2. * MARGEN;
    let titulo = armar(
        v.t.menu_inicio,
        Peso::Media,
        letra::TEXTO,
        c.tinta,
        libre - 56. - 14.,
    );
    let dice = explicada.then(|| {
        armar(
            v.t.menu_inicio_explicado,
            Peso::Normal,
            letra::DETALLE,
            c.suave,
            libre,
        )
    });
    let debajo = dice.as_ref().map_or(0., |d| 10. + d.size().y - 2.);
    let alto = MARGEN + titulo.size().y.max(32.) + debajo + MARGEN;
    ((titulo, dice), alto)
}

fn en_el_menu(ui: &mut Ui, caja: Rect, explicada: bool, valor: &mut bool, v: &Vista) {
    let e = Estilo::de(ui.ctx());
    let ((titulo, dice), _) = armar(ui, v, caja.width(), explicada);
    Vidrio {
        filo: (1.5, e.c.canto),
        sombras: sombras_de_hoja(e.c.sombra),
        ..Vidrio::liso(28., e.c.porcelana)
    }
    .pintar(ui.painter(), &e.vidriera, caja);
    let r = ui.interact(caja, Id::unique("menu-inicio"), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, v.t.menu_inicio_explicado));
    let alto = titulo.size().y.max(32.);
    let arriba = caja.top() + MARGEN;
    let mando = Rect::from_center_size(
        pos2(caja.right() - MARGEN - 28., arriba + alto / 2.),
        Vec2::new(56., 32.),
    );
    let y = arriba + (alto - titulo.size().y) / 2.;
    let x = caja.left() + MARGEN;
    ui.painter().galley(pos2(x, y), titulo, e.c.tinta);
    if let Some(dice) = dice {
        let donde = pos2(x, arriba + alto + 10.);
        ui.painter().galley(donde, dice, e.c.suave);
    }
    let id = Id::unique("menu-inicio-si");
    ui.place(mando, Interruptor::nuevo(valor, v.t.menu_inicio).id(id));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_figuras_crecen_con_la_ventana() {
        let lado = |ancho, alto| {
            let v = Rect::from_min_size(Pos2::ZERO, vec2(ancho, alto));
            Lugares::en(v).figuras.lado
        };
        assert_eq!(lado(900., 600.), 46.);
        assert_eq!(lado(1180., 760.), 58.);
        assert_eq!((lado(1920., 1080.), lado(2560., 1440.)), (64., 64.));
    }

    #[test]
    fn nada_se_encima_a_ninguna_medida() {
        for (ancho, alto) in [
            (900., 600.),
            (853., 432.),
            (911., 464.),
            (911., 480.),
            (960., 492.),
            (1093., 566.),
            (1180., 600.),
            (900., 650.),
            (1180., 700.),
            (1180., 760.),
            (1920., 1080.),
            (2560., 1440.),
            (900., 1200.),
        ] {
            let v = Rect::from_min_size(Pos2::ZERO, vec2(ancho, alto));
            let l = Lugares::en(v);
            let (c, r) = l.burbuja;
            let que = format!("{ancho}×{alto}");
            assert!(
                l.titulo.y - 24. > medida::TECHO,
                "{que}: título en el techo"
            );
            assert!(l.titulo.y + 24. < c.y - r, "{que}: título sobre la burbuja");
            let aire = l.campo.top() - (c.y + r);
            if alto >= 600. {
                assert!(aire > 12., "{que}: campo {:?}", l.campo);
            }
            // En las más chicas el campo se apoya en la orilla de la burbuja, sin llegar a la figura.
            assert!(aire > -14.1, "{que}: {r} {aire}");
            // Por debajo de lo que deja una pantalla de 768 al 150 % sigue siendo más grande que las de elegir.
            let menor = if alto >= 480. {
                50.
            } else {
                1.4 * l.figuras.lado / 2.
            };
            assert!(r > menor, "{que}: {r}");
            let (f, medio) = (l.figuras, l.figuras.lado / 2.);
            assert!(f.inicio.y - medio - 5. > l.campo.bottom(), "{que}");
            assert!(f.inicio.y + medio <= alto - medida::ORILLA, "{que}");
            let (primera, camara) = (f.inicio.x, f.centro(Figura::TODAS.len()).x);
            assert!(primera - medio > 40. && f.paso.x > f.lado + 10., "{que}");
            assert!((primera + camara - ancho).abs() < 0.1, "{que}: centradas");
            let (tarjeta, explicada) = l.tarjeta(|_, explicada| if explicada { 156. } else { 88. });
            assert_eq!(explicada, alto > 558., "{que}");
            assert!(tarjeta.bottom() < l.campo.top(), "{que}: {tarjeta:?}");
            // Lo que mide la pregunta en español, que es la más larga.
            let mide = |talla: f32| 12.9 * talla;
            let (titulo, talla) = l.junto_a(Some(tarjeta), mide);
            assert_eq!(titulo.y, l.titulo.y, "{que}");
            let (izq, der) = (titulo.x - mide(talla) / 2., titulo.x + mide(talla) / 2.);
            if alto >= 480. {
                assert_eq!((titulo.x, talla), (ancho / 2., letra::CIFRAS), "{que}");
                assert!(tarjeta.top() > titulo.y + 24., "{que}: {tarjeta:?}");
            } else {
                assert!(
                    izq > 20. && der < tarjeta.left() - 10.,
                    "{que}: {izq} {der}"
                );
            }
            // Sin tarjeta no hay de qué apartarse.
            assert_eq!(l.junto_a(None, mide), (l.titulo, letra::CIFRAS));
        }
    }
}
