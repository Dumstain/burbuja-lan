//! La mano: un cursor que va a las piezas de verdad, las toca y comprueba que contestaron.
use crate::{curva::tramo, rodaje::Rodaje};
use anyhow::{Context as _, bail, ensure};
use app::estudio::Pieza;
use comun::{Id as Persona, api::Orden};
use eframe::egui::{Event, Id, Pos2, Rect, Vec2, accesskit::Role, pos2, vec2};

/// A dónde va la mano. Se busca otra vez en cada cuadro: si la pieza se mueve, la mano la sigue.
#[derive(Clone)]
pub enum Blanco {
    Id(Id),
    /// Lo que se llama o dice así; dentro de la hoja, si hay una abierta. Si hay varios, el de más abajo.
    Dice(String),
    /// La burbuja de una persona, por su nombre.
    Burbuja(&'static str),
    /// El «sí» de la tarjeta de quien toca.
    Visita,
    /// Un punto de la ventana, contado a lo ancho desde el centro y a lo alto desde arriba.
    Punto(f32, f32),
}

/// Qué tiene que pasar después de un clic para darlo por bueno.
#[derive(Clone)]
pub enum Contesta {
    /// La interfaz pidió algo así.
    Orden(fn(&Orden) -> bool),
    /// Se abre la hoja con ese título.
    Abre(String),
    /// Se cierra la hoja que había.
    Cierra,
    /// Solo se nota mirando: copiar algo no cambia el estado ni abre nada.
    ALaVista,
}

#[derive(Clone)]
pub enum Paso {
    /// Aparece en ese punto.
    Entra(f64, Blanco),
    /// De un segundo a otro va hacia el blanco. Los dos números finales corren el toque desde el centro, en puntos.
    Va(f64, f64, Blanco, Vec2),
    /// Aprieta en un segundo y suelta en otro.
    Toca(f64, f64, Contesta),
    /// Aprieta y no suelta hasta el `Suelta` que siga.
    Toma(f64),
    Suelta(f64, Contesta),
    /// Se va fundiendo.
    Sale(f64),
}

impl Paso {
    fn empieza(&self) -> f64 {
        match self {
            Paso::Entra(t, _)
            | Paso::Va(t, ..)
            | Paso::Toca(t, ..)
            | Paso::Toma(t)
            | Paso::Suelta(t, _)
            | Paso::Sale(t) => *t,
        }
    }
}

struct Viaje {
    de: f64,
    a: f64,
    origen: Pos2,
    blanco: Blanco,
    corre: Vec2,
}

/// Un clic que todavía no contesta.
struct Espera {
    hasta: f64,
    que: Contesta,
}

/// Lo más que la mano puede quedarse a la vista sin hacer nada.
const OCIO: f64 = 1.5;
const TARDA_EN_VERSE: f64 = 0.22;
/// Lo más que puede tardar en notarse un clic.
const PACIENCIA: f64 = 0.4;
/// Lo que dura la onda, y hasta dónde llega.
const ONDA: f64 = 0.55;

#[derive(Default)]
pub struct Cursor {
    pasos: Vec<Paso>,
    sigue: usize,
    /// En puntos de la ventana.
    punta: Option<Pos2>,
    viaje: Option<Viaje>,
    apretado: Option<f64>,
    suelta: Option<(f64, Contesta)>,
    soltado: f64,
    /// Desde cuándo se ve o se va.
    vista: (f64, bool),
    onda: Option<(f64, Pos2)>,
    esperas: Vec<Espera>,
    /// Cuándo y dónde se ha tocado, en puntos de la ventana.
    pub toques: Vec<(f64, Pos2)>,
}

/// Cómo se ve la mano en un cuadro, en píxeles del video.
pub struct Visto {
    pub punta: Pos2,
    pub alfa: f32,
    pub escala: f32,
    /// Dónde fue el clic respecto a la punta, su radio y su fuerza.
    pub onda: (f32, f32, f32, f32),
}
impl Visto {
    pub fn caja(&self) -> Rect {
        Rect::from_center_size(self.punta, Vec2::splat(180.))
    }
}

impl Cursor {
    pub fn nuevo(pasos: Vec<Paso>) -> anyhow::Result<Cursor> {
        ensure!(
            pasos.is_sorted_by(|a, b| a.empieza() <= b.empieza()),
            "los pasos de la mano no van en orden"
        );
        Ok(Cursor {
            pasos,
            soltado: f64::NEG_INFINITY,
            ..Default::default()
        })
    }

    pub fn termino(&self) -> anyhow::Result<()> {
        ensure!(
            self.sigue == self.pasos.len(),
            "a la mano le faltaron pasos"
        );
        ensure!(
            self.esperas.is_empty(),
            "el último clic no llegó a contestar"
        );
        Ok(())
    }

    /// Mueve la mano al segundo `t` y le cuenta a la interfaz lo que hizo. Va antes de dibujar el cuadro.
    pub fn mover(&mut self, r: &mut Rodaje, t: f64) -> anyhow::Result<()> {
        while let Some(p) = self.pasos.get(self.sigue).filter(|p| p.empieza() <= t) {
            self.sigue += 1;
            match p.clone() {
                Paso::Entra(_, b) => {
                    self.punta = Some(lugar(r, &b)?.center());
                    self.viaje = None;
                    self.vista = (t, true);
                }
                Paso::Va(de, a, blanco, corre) => {
                    let origen = self.punta.context("la mano todavía no entra")?;
                    lugar(r, &blanco)?;
                    self.viaje = Some(Viaje {
                        de,
                        a,
                        origen,
                        blanco,
                        corre,
                    });
                }
                Paso::Toca(_, suelta, que) => {
                    ensure!(suelta - t > 0.1, "un clic no puede durar menos de .12 s");
                    self.apretar(r, t)?;
                    self.suelta = Some((suelta, que));
                }
                Paso::Toma(_) => self.apretar(r, t)?,
                Paso::Suelta(_, que) => self.suelta = Some((t, que)),
                Paso::Sale(_) => self.vista = (t, false),
            }
        }
        if let Some(v) = &self.viaje {
            // Lo que se tocó puede desaparecer: la mano se queda donde estaba.
            match lugar(r, &v.blanco) {
                Ok(caja) => {
                    let meta = caja.center() + v.corre;
                    let k = tramo(t, v.de, v.a) as f32;
                    let d = meta - v.origen;
                    let arco = d.rot90() * 0.07 * (k * std::f32::consts::PI).sin();
                    self.punta = Some(v.origen + d * k + arco);
                }
                Err(e) if t < v.a => return Err(e.context(format!("en {t:.2}, a medio camino"))),
                Err(_) => self.viaje = None,
            }
        }
        let Some(p) = self.punta else { return Ok(()) };
        let llego = self.viaje.as_ref().map_or(self.vista.0, |v| v.a);
        let usada = llego.max(self.soltado);
        let ociosa = self.vista.1 && self.apretado.is_none() && t - usada > OCIO;
        ensure!(
            !ociosa,
            "en {t:.2} la mano lleva más de {OCIO} s sin hacer nada"
        );
        let e = &mut r.toma.estudio;
        if self.vista.1 {
            e.raton(p.x, p.y);
        } else if self.vista.0 == t {
            e.evento(Event::PointerGone);
        }
        if self.apretado == Some(t) {
            e.boton(p.x, p.y, true);
        }
        if let Some((_, que)) = self.suelta.take_if(|(cuando, _)| *cuando <= t) {
            ensure!(
                self.apretado.take().is_some(),
                "la mano suelta sin haber apretado"
            );
            e.boton(p.x, p.y, false);
            self.soltado = t;
            // Lo que se abrió o cambió ya no es lo que se tocó.
            self.viaje = None;
            self.esperas.push(Espera {
                hasta: t + PACIENCIA,
                que,
            });
        }
        Ok(())
    }

    fn apretar(&mut self, r: &Rodaje, t: f64) -> anyhow::Result<()> {
        let v = self
            .viaje
            .as_ref()
            .context("la mano aprieta sin haber ido a nada")?;
        ensure!(t >= v.a, "en {t:.2} la mano aprieta antes de llegar");
        let caja = lugar(r, &v.blanco)?;
        ensure!(
            caja.contains(caja.center() + v.corre),
            "en {t:.2} la mano aprieta fuera de la pieza"
        );
        self.apretado = Some(t);
        self.toques.push((t, caja.center() + v.corre));
        self.onda = None;
        Ok(())
    }

    /// Comprueba lo que se está esperando. Va después de dibujar el cuadro.
    pub fn comprobar(&mut self, r: &Rodaje, t: f64) -> anyhow::Result<()> {
        if self.soltado == t {
            self.onda = self.punta.map(|p| (t, p));
        }
        self.esperas.retain(|e| !contesto(r, &e.que));
        if let Some(e) = self.esperas.iter().find(|e| e.hasta < t) {
            let que = match &e.que {
                Contesta::Orden(_) => "pedir nada".to_owned(),
                Contesta::Abre(h) => format!("abrir «{h}» (hay {:?})", hoja(r)),
                Contesta::Cierra | Contesta::ALaVista => "cerrar la hoja".to_owned(),
            };
            bail!(
                "el clic de {:.2} no sirvió: no llegó a {que}",
                e.hasta - PACIENCIA
            );
        }
        Ok(())
    }

    /// Dónde está la punta, en puntos de la ventana.
    pub fn punta(&self) -> Option<Pos2> {
        self.punta
    }

    /// `ve`: de puntos de la ventana a píxeles del video.
    pub fn visto(&self, t: f64, ve: impl Fn(Pos2) -> Pos2) -> Option<Visto> {
        let punta = ve(self.punta?);
        let pasa = tramo(t, self.vista.0, self.vista.0 + TARDA_EN_VERSE) as f32;
        let alfa = if self.vista.1 { pasa } else { 1. - pasa };
        let aprieta = match self.apretado {
            Some(desde) => tramo(t, desde, desde + 0.09),
            None => 1. - tramo(t, self.soltado, self.soltado + 0.16),
        };
        // Si la mano se va, se lleva su onda: no se queda encima de lo que se abrió.
        let onda = self.onda.map_or((0., 0., 0., 0.), |(desde, donde)| {
            let x = ((t - desde) / ONDA).clamp(0., 1.) as f32;
            let d = ve(donde) - punta;
            (
                d.x,
                d.y,
                8. + 46. * (1. - (1. - x).powi(3)),
                (1. - x).powi(2) * 0.9 * alfa,
            )
        });
        (alfa > 0.001).then_some(Visto {
            punta,
            alfa,
            escala: 1. - 0.12 * aprieta as f32,
            onda,
        })
    }
}

pub fn contesto(r: &Rodaje, que: &Contesta) -> bool {
    match que {
        Contesta::Orden(cual) => r.director.pidieron(*cual),
        Contesta::Abre(titulo) => hoja(r).is_some_and(|h| h == *titulo),
        Contesta::Cierra => hoja(r).is_none(),
        Contesta::ALaVista => true,
    }
}

/// El título de la hoja abierta.
fn hoja(r: &Rodaje) -> Option<String> {
    let mut piezas = r.toma.estudio.piezas().iter();
    let h = piezas.find(|p| p.papel == Role::Dialog);
    h.map(|p| p.nombre.clone())
}

pub fn clave(id: Persona) -> u64 {
    let [a, b, c, d, e, f, g, h, ..] = id.0;
    u64::from_le_bytes([a, b, c, d, e, f, g, h]) | 1 << 63
}

/// Dónde está ahora, en puntos de la ventana.
fn lugar(r: &Rodaje, b: &Blanco) -> anyhow::Result<Rect> {
    let e = &r.toma.estudio;
    match b {
        Blanco::Id(id) => {
            let pieza = e
                .ctx()
                .read_response(*id)
                .with_context(|| format!("no está {id:?}"))?;
            ensure!(pieza.enabled(), "{id:?} está apagada");
            Ok(pieza.rect)
        }
        Blanco::Dice(que) => {
            // Un renglón con detalle se llama «Left 4 Dead 2, 27015 (UDP)».
            let suya = |p: &&Pieza| {
                let resto = p.nombre.strip_prefix(que.as_str());
                p.activa && resto.is_some_and(|r| r.is_empty() || r.starts_with(", "))
            };
            let tapado = hoja(r).is_some();
            let hay = e
                .piezas()
                .iter()
                .filter(suya)
                .filter(|p| p.de_hoja || !tapado);
            let hay = hay.map(|p| p.caja);
            hay.max_by(|a, b| a.top().total_cmp(&b.top()))
                .with_context(|| {
                    let nombres: Vec<_> = e.piezas().iter().map(|p| p.nombre.as_str()).collect();
                    format!("nada dice «{que}»; hay {nombres:?}")
                })
        }
        Blanco::Visita => {
            let dice = textos::para(r.idioma).dejar_pasar;
            lugar(r, &Blanco::Dice(dice.into()))
        }
        Blanco::Burbuja(nombre) => {
            let quien = clave(r.director.quien(nombre)?);
            let l = e.fondo.con(|s| s.lugar(quien)).flatten();
            let l = l.with_context(|| format!("no se ve la burbuja de {nombre}"))?;
            Ok(Rect::from_center_size(
                pos2(l.x, l.y),
                Vec2::splat(2. * l.r),
            ))
        }
        Blanco::Punto(x, y) => {
            let centro = pos2(e.medida().x / 2. + x, *y);
            Ok(Rect::from_center_size(centro, vec2(1., 1.)))
        }
    }
}
