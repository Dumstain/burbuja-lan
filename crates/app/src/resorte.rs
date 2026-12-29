//! Movimiento: resortes para lo que tiene cuerpo y fundidos cortos para lo demás, guardados por identificador.
//!
//! Se avanzan con la solución exacta del resorte, así que se ven igual a 60 que a 144 cuadros y no explotan si un
//! cuadro tarda. Mientras algo se mueve piden otro cuadro; quietos, no gastan nada.
use crate::tema::{Estilo, otro_cuadro};
use eframe::egui::{Context, Id, IdMap};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resorte {
    /// Segundos que tarda en llegar, a ojo.
    pub tarda: f32,
    /// 1 llega sin pasarse; menos, rebota.
    pub freno: f32,
}
impl Resorte {
    pub const PRESION: Resorte = Resorte {
        tarda: 0.08,
        freno: 0.9,
    };
    pub const HOJA: Resorte = Resorte {
        tarda: 0.38,
        freno: 0.82,
    };
    pub const VISITA: Resorte = Resorte {
        tarda: 0.40,
        freno: 0.72,
    };
    pub const AVISO: Resorte = Resorte {
        tarda: 0.34,
        freno: 0.8,
    };
    /// La burbuja de las opciones y la bolita del interruptor.
    pub const DESLIZA: Resorte = Resorte {
        tarda: 0.30,
        freno: 0.74,
    };

    /// Dónde va uno que salió de 0 hacia 1 hace `t` segundos, para movimientos con hora fija.
    pub fn a_los(self, t: f32) -> f32 {
        avanzar(self, 0., 0., 1., t.max(0.)).0
    }
}

#[derive(Clone, Copy, Debug)]
struct Estado {
    x: f32,
    v: f32,
    /// En qué pasada se avanzó por última vez, para no avanzar dos veces en el mismo cuadro.
    pasada: u64,
}

/// Van juntos para poder soltar los de lo que ya no se dibuja: con la ventana abierta toda la tarde pasan por ella muchas
/// personas, hojas y avisos.
#[derive(Clone, Default)]
struct Todos {
    estados: IdMap<Estado>,
    barrida: u64,
}
/// Cada cuántas pasadas se sueltan los que nadie tocó en ese rato.
const OLVIDO: u64 = 512;

fn con_todos<R>(ctx: &Context, f: impl FnOnce(&mut Todos) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default(Id::unique("resortes"))))
}

fn sacar(ctx: &Context, id: Id) -> Option<Estado> {
    con_todos(ctx, |t| t.estados.get(&id).copied())
}

fn guardar(ctx: &Context, id: Id, e: Estado) {
    con_todos(ctx, |t| {
        t.estados.insert(id, e);
        if e.pasada >= t.barrida + OLVIDO {
            t.barrida = e.pasada;
            t.estados.retain(|_, x| x.pasada + OLVIDO > e.pasada);
        }
    });
}

/// Avanza `dt` segundos y devuelve la nueva posición y velocidad.
fn avanzar(r: Resorte, x: f32, v: f32, meta: f32, dt: f32) -> (f32, f32) {
    // Con 5.2 radianes por «tarda» queda a menos del 2 % de la meta cuando se cumple el tiempo.
    let w = 5.2 / r.tarda.max(1e-3);
    let (d, z) = (x - meta, r.freno);
    if z < 0.999 {
        let wd = w * (1. - z * z).sqrt();
        let e = (-z * w * dt).exp();
        let (s, c) = (wd * dt).sin_cos();
        let b = (v + z * w * d) / wd;
        (
            meta + e * (d * c + b * s),
            e * (v * c - (z * w * b + wd * d) * s),
        )
    } else {
        let e = (-w * dt).exp();
        let b = v + w * d;
        (meta + e * (d + b * dt), e * (v - w * b * dt))
    }
}

fn paso(ctx: &Context) -> (f32, u64) {
    (Estilo::de(ctx).dt.clamp(0., 0.1), ctx.cumulative_pass_nr())
}

/// El valor de un resorte que va hacia `meta`. La primera vez aparece ya en `inicio`.
pub fn resorte_desde(ctx: &Context, id: Id, inicio: f32, meta: f32, r: Resorte) -> f32 {
    let id = id.with("resorte");
    let (dt, pasada) = paso(ctx);
    let mut e = sacar(ctx, id).unwrap_or(Estado {
        x: inicio,
        v: 0.,
        pasada,
    });
    if Estilo::de(ctx).quieto {
        (e.x, e.v) = (meta, 0.);
    } else if e.pasada != pasada && (e.x, e.v) != (meta, 0.) {
        (e.x, e.v) = avanzar(r, e.x, e.v, meta, dt);
        if (e.x - meta).abs() < 4e-4 && e.v.abs() < 1e-2 {
            (e.x, e.v) = (meta, 0.);
        }
    }
    e.pasada = pasada;
    guardar(ctx, id, e);
    if e.x != meta || e.v != 0. {
        otro_cuadro(ctx);
    }
    e.x
}

/// Como [`resorte_desde`], pero la primera vez aparece en su sitio.
pub fn resorte(ctx: &Context, id: Id, meta: f32, r: Resorte) -> f32 {
    resorte_desde(ctx, id, meta, meta, r)
}

/// De 0 a 1 en `tarda` segundos, suave en los dos extremos. No es movimiento: con «menos movimiento» se conserva.
pub fn fundido(ctx: &Context, id: Id, si: bool, tarda: f32) -> f32 {
    fundido_desde(ctx, id, si, si, tarda)
}

/// Como [`fundido`], pero la primera vez arranca en `inicio`.
pub fn fundido_desde(ctx: &Context, id: Id, inicio: bool, si: bool, tarda: f32) -> f32 {
    let id = id.with("fundido");
    let (dt, pasada) = paso(ctx);
    let meta = si as u8 as f32;
    let mut e = sacar(ctx, id).unwrap_or(Estado {
        x: inicio as u8 as f32,
        v: 0.,
        pasada,
    });
    if e.pasada != pasada {
        let p = dt / tarda.max(1e-3);
        e.x = if meta > e.x {
            (e.x + p).min(meta)
        } else {
            (e.x - p).max(meta)
        };
        e.pasada = pasada;
    }
    guardar(ctx, id, e);
    if e.x != meta {
        otro_cuadro(ctx);
    }
    e.x * e.x * (3. - 2. * e.x)
}

/// Olvida un resorte y su fundido: la próxima vez arrancan de nuevo.
pub fn olvidar(ctx: &Context, id: Id) {
    con_todos(ctx, |t| {
        t.estados.remove(&id.with("resorte"));
        t.estados.remove(&id.with("fundido"));
    });
}

/// Olvida los de todo lo que no se dibujó en la última pasada.
pub fn olvidar_lo_que_no_se_ve(ctx: &Context) {
    let pasada = ctx.cumulative_pass_nr();
    con_todos(ctx, |t| t.estados.retain(|_, e| e.pasada + 1 >= pasada));
}

#[cfg(test)]
pub fn cuantos(ctx: &Context) -> usize {
    con_todos(ctx, |t| t.estados.len())
}

/// Salida brusca al principio y larga al final (la curva `entra` del diseño), para movimientos con hora fija.
pub fn entra(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}

/// De 0 a 1 entre dos horas, suave en los dos extremos.
pub fn entre(desde: f32, hasta: f32, t: f32) -> f32 {
    let x = ((t - desde) / (hasta - desde)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::tema::Colores;
    use eframe::egui::RawInput;
    use std::sync::Arc;

    #[test]
    fn llega_igual_a_cualquier_ritmo() {
        for r in [
            Resorte::PRESION,
            Resorte::HOJA,
            Resorte::VISITA,
            Resorte {
                tarda: 0.3,
                freno: 1.,
            },
        ] {
            let correr = |cuadros: f32| {
                let (mut x, mut v) = (0., 0.);
                for _ in 0..(r.tarda * cuadros).round() as u32 {
                    (x, v) = avanzar(r, x, v, 1., 1. / cuadros);
                }
                x
            };
            let (a, b) = (correr(300.), correr(3000.));
            assert!((a - b).abs() < 0.02, "{r:?}: {a} {b}");
            assert!((b - 1.).abs() < 0.05, "{r:?} no llegó a tiempo: {b}");
        }
    }

    #[test]
    fn no_explota_con_un_cuadro_larguisimo() {
        let (x, v) = avanzar(Resorte::HOJA, 0., 500., 1., 30.);
        assert!((x - 1.).abs() < 1e-3 && v.abs() < 1e-3);
    }

    fn cuadro<R>(ctx: &Context, t: f64, quieto: bool, f: impl Fn(&Context) -> R) -> (R, bool) {
        Estilo {
            quieto,
            ..Estilo::nuevo(Colores::dia(), Arc::default())
        }
        .poner(ctx);
        let mut r = None;
        let sale = ctx.run_ui(
            RawInput {
                time: Some(t),
                ..Default::default()
            },
            |ui| r = Some(f(ui.ctx())),
        );
        let pide = sale
            .viewport_output
            .values()
            .any(|v| v.repaint_delay.is_zero());
        sale.drop_without_applying_deltas();
        (r.unwrap(), pide)
    }

    #[test]
    fn se_duerme_al_llegar_y_respeta_la_quietud() {
        let ctx = Context::default();
        let id = Id::unique("x");
        let mut ultimo = (0., true);
        let mut t = 0.;
        let valor = |meta: f32| move |c: &Context| resorte_desde(c, id, 0., meta, Resorte::HOJA);
        for _ in 0..90 {
            t += 1. / 60.;
            ultimo = cuadro(&ctx, t, false, valor(1.));
        }
        assert_eq!(ultimo.0, 1.);
        assert!(!ultimo.1, "sigue pidiendo cuadros");
        // De vuelta: con movimiento tarda; sin él, llega en el acto.
        let (x, pide) = cuadro(&ctx, t + 1. / 60., false, valor(0.));
        assert!(x > 0.5 && pide, "{x}");
        let (x, _) = cuadro(&ctx, t + 2. / 60., true, valor(0.));
        assert_eq!(x, 0.);
    }

    /// Los que siguen en pantalla no se sueltan; los de lo que se fue, sí.
    #[test]
    fn lo_que_ya_no_se_dibuja_se_suelta() {
        let ctx = Context::default();
        let fijo = Id::unique("fijo");
        let mut mas = 0;
        for n in 0..3_000 {
            let t = n as f64 / 60.;
            let (x, _) = cuadro(&ctx, t, false, |c| {
                fundido(c, Id::unique(("pasa", n)), true, 0.2);
                resorte(c, fijo, (n > 1_000) as u8 as f32, Resorte::HOJA)
            });
            assert!(n < 1_100 || x == 1.);
            mas = mas.max(cuantos(&ctx));
        }
        assert!(mas <= 2 * OLVIDO as usize + 2, "{mas}");
        // Lo que no estaba en la última pasada empieza de nuevo.
        cuadro(&ctx, 51., false, |c| {
            assert!(cuantos(c) > 2);
            olvidar_lo_que_no_se_ve(c);
            assert_eq!(cuantos(c), 2);
        });
    }

    #[test]
    fn dos_consultas_en_un_cuadro_dan_lo_mismo() {
        let ctx = Context::default();
        let id = Id::unique("y");
        cuadro(&ctx, 0., false, |c| resorte(c, id, 0., Resorte::HOJA));
        let ((a, b), _) = cuadro(&ctx, 1. / 60., false, |c| {
            (
                resorte(c, id, 1., Resorte::HOJA),
                resorte(c, id, 1., Resorte::HOJA),
            )
        });
        assert!(a > 0. && a == b, "{a} {b}");
    }
}
