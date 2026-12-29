//! Elegir: el interruptor y la pastilla de opciones.
use super::{Toque, boton::bruma, poner, renglon_de};
use crate::{
    letra::Peso,
    resorte::{Resorte, resorte},
    tema::{Estilo, con, letra, mezclar},
    vidrio::{Sombra, Vidrio},
};
use eframe::egui::{
    Align2, Color32, EventFilter, Id, Key, Modifiers, Rect, Response, Role, Sense, Ui, Widget,
    WidgetInfo, pos2, vec2,
};

/// Encendido o apagado. Cambia `valor` y marca la respuesta como cambiada.
pub struct Interruptor<'a> {
    valor: &'a mut bool,
    nombre: &'a str,
    activo: bool,
    id: Option<Id>,
}
impl<'a> Interruptor<'a> {
    pub fn nuevo(valor: &'a mut bool, nombre: &'a str) -> Self {
        Interruptor {
            valor,
            nombre,
            activo: true,
            id: None,
        }
    }
    pub fn activo(self, activo: bool) -> Self {
        Interruptor { activo, ..self }
    }
    pub fn id(self, id: Id) -> Self {
        Interruptor {
            id: Some(id),
            ..self
        }
    }
}
impl Widget for Interruptor<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let medida = vec2(56., 32.);
        let (caja, base) = ui.allocate_exact_size(medida, Sense::hover());
        let id = self.id.unwrap_or(base.id.with("interruptor"));
        let vivo = self.activo && ui.is_enabled();
        let mut t = Toque::con_sentido(ui, caja, id, self.activo, Sense::click(), || {
            WidgetInfo::selected(Role::Switch, vivo, *self.valor, self.nombre)
        });
        if t.r.clicked() {
            *self.valor = !*self.valor;
            super::cambio(ui.ctx(), *self.valor);
            t.r.mark_changed();
        }
        let e = Estilo::de(ui.ctx());
        let x = resorte(
            ui.ctx(),
            id.with("bolita"),
            *self.valor as u8 as f32,
            Resorte::DESLIZA,
        );
        let si = x.clamp(0., 1.);
        let blanco = Color32::WHITE;
        let apagado = Vidrio {
            filo: (1.5, mezclar(e.c.linea, e.c.suave, 0.45)),
            ..bruma(&e.c, 16., t.encima * 0.6)
        };
        let encendido = Vidrio {
            paradas: [
                (0., Color32::from_rgb(0x2b, 0x9c, 0xcb)),
                (0.47, Color32::from_rgb(0x1a, 0x8a, 0xbb)),
                (0.51, Color32::from_rgb(0x0f, 0x78, 0xa9)),
                (1., Color32::from_rgb(0x4f, 0xc6, 0xec)),
            ],
            filo: (1.5, con(blanco, 0.55)),
            linea: (0., 1., con(Color32::from_rgb(0x0c, 0x5f, 0x86), 0.55)),
            claridad: 1. + 0.06 * t.encima,
            ..Vidrio::liso(16., blanco)
        };
        let gota = Vidrio {
            paradas: [
                (0., blanco),
                (0.5, Color32::from_rgb(0xe6, 0xf5, 0xfb)),
                (0.8, Color32::from_rgb(0xcf, 0xec, 0xf7)),
                (1., Color32::from_rgb(0xe9, 0xfb, 0xff)),
            ],
            linea: (0., 1., con(Color32::from_rgb(0x0c, 0x4e, 0x70), 0.35)),
            sombras: [
                Sombra::nueva(con(Color32::from_rgb(0x06, 0x36, 0x52), 0.35), 1.5, 4.),
                Sombra::NO,
                Sombra::NO,
            ],
            reflejo: 0.8,
            ..Vidrio::liso(13., blanco)
        };
        // La gota se estira hacia donde va, como si resbalara.
        let estira = (x - *self.valor as u8 as f32).abs().min(1.);
        let ancho = 24. + 6. * (estira * (1. - estira) * 4.).min(1.) + 3. * t.presion;
        let recorrido = caja.width() - 8. - 24.;
        let centro = pos2(
            caja.left() + 4. + 12. + recorrido * x.clamp(-0.05, 1.05),
            caja.center().y,
        );
        let mut p = ui.painter().clone();
        if !t.activo {
            p.multiply_opacity(0.5);
        }
        apagado.hacia(&encendido, si).pintar(&p, &e.vidriera, caja);
        gota.pintar(
            &p,
            &e.vidriera,
            Rect::from_center_size(centro, vec2(ancho, 24.)),
        );
        t.anillo(ui.painter(), &e, caja, 16.);
        t.r
    }
}

/// De dos a cuatro opciones en una pastilla; la elegida se desliza como una burbuja. Las flechas cambian de opción.
pub struct Opciones<'a> {
    elegida: &'a mut usize,
    nombres: &'a [&'a str],
    id: Option<Id>,
}
impl<'a> Opciones<'a> {
    pub fn nuevas(elegida: &'a mut usize, nombres: &'a [&'a str]) -> Self {
        Opciones {
            elegida,
            nombres,
            id: None,
        }
    }
    pub fn id(self, id: Id) -> Self {
        Opciones {
            id: Some(id),
            ..self
        }
    }
}
impl Widget for Opciones<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        const ALTO: f32 = 44.;
        const MARGEN: f32 = 4.;
        let e = Estilo::de(ui.ctx());
        let n = self.nombres.len().max(1);
        let textos: Vec<_> = self
            .nombres
            .iter()
            .map(|s| {
                renglon_de(
                    ui.painter(),
                    s,
                    Peso::Media,
                    letra::TEXTO,
                    Color32::PLACEHOLDER,
                    240.,
                )
            })
            .collect();
        // Todas del mismo ancho, el de la más larga: así la burbuja no cambia de tamaño al moverse.
        // Si así no caben, cada una del suyo.
        let suyos = textos.iter().map(|g| (g.size().x.max(36.) + 32.).round());
        let parte = suyos.clone().fold(68., f32::max);
        let cabe = ui.available_width() - 2. * MARGEN;
        let anchos: Vec<f32> = if parte * n as f32 > cabe && suyos.clone().sum::<f32>() <= cabe {
            suyos.collect()
        } else {
            vec![parte.min(cabe / n as f32).round(); n]
        };
        let ancho = anchos.iter().sum::<f32>() + 2. * MARGEN;
        let (caja, mut total) = ui.allocate_exact_size(vec2(ancho, ALTO), Sense::hover());
        let id = self.id.unwrap_or(total.id.with("opciones"));
        let sitio = |x: f32| {
            let i = (x.max(0.) as usize).min(n - 1);
            let (va, suyo) = (x - i as f32, anchos[i]);
            let otro = anchos[(i + 1).min(n - 1)];
            let antes: f32 = anchos[..i].iter().sum();
            Rect::from_min_size(
                caja.min + vec2(MARGEN + antes + suyo * va, MARGEN),
                vec2(suyo + (otro - suyo) * va.max(0.), ALTO - 2. * MARGEN),
            )
        };

        let antes = *self.elegida;
        let mut toques = vec![];
        for (i, nombre) in self.nombres.iter().enumerate() {
            let suya = i == antes;
            // Un solo alto en el recorrido del tabulador: la elegida.
            let sentido = if suya { Sense::click() } else { Sense::CLICK };
            let info = || WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), suya, *nombre);
            let t = Toque::con_sentido(ui, sitio(i as f32), id.with(i), true, sentido, info);
            if t.r.clicked() {
                *self.elegida = i;
            }
            if suya && t.r.has_focus() {
                *self.elegida = con_flechas(ui, t.r.id, i, n, 1);
            }
            toques.push(t);
        }
        if *self.elegida != antes {
            if toques.get(antes).is_some_and(|t| t.r.has_focus()) {
                ui.memory_mut(|m| m.request_focus(id.with(*self.elegida)));
            }
            total.mark_changed();
        }

        let p = ui.painter();
        Vidrio {
            filo: (1., e.c.linea),
            ..Vidrio::liso(ALTO / 2., e.c.bruma)
        }
        .pintar(p, &e.vidriera, caja);
        let x = resorte(
            ui.ctx(),
            id.with("burbuja"),
            *self.elegida as f32,
            Resorte::DESLIZA,
        );
        let burbuja = Vidrio {
            paradas: if e.c.noche > 0.5 {
                let (a, b) = (e.c.clara, mezclar(e.c.clara, e.c.agua, 0.22));
                [(0., b), (0.47, mezclar(a, b, 0.4)), (0.53, a), (1., b)]
            } else {
                [
                    (0., Color32::WHITE),
                    (0.47, Color32::from_rgb(0xef, 0xfa, 0xfe)),
                    (0.53, e.c.clara),
                    (1., Color32::from_rgb(0xe8, 0xfa, 0xff)),
                ]
            },
            filo: (
                1.,
                con(Color32::WHITE, if e.c.noche > 0.5 { 0.18 } else { 0.95 }),
            ),
            linea: (0., 1., con(e.c.agua, 0.42)),
            sombras: [
                Sombra::nueva(con(Color32::from_rgb(0x0c, 0x48, 0x6c), 0.20), 2., 6.),
                Sombra::NO,
                Sombra::NO,
            ],
            ..Vidrio::liso(ALTO / 2. - MARGEN, Color32::WHITE)
        };
        burbuja.pintar(p, &e.vidriera, sitio(x.clamp(-0.06, n as f32 - 0.94)));
        for (i, (g, t)) in textos.into_iter().zip(&toques).enumerate() {
            let cerca = (1. - (x - i as f32).abs()).clamp(0., 1.);
            let color = mezclar(mezclar(e.c.suave, e.c.honda, t.encima), e.c.honda, cerca);
            poner(
                p,
                sitio(i as f32).center(),
                Align2::CENTER_CENTER,
                g,
                letra::TEXTO,
                color,
            );
            t.anillo(p, &e, sitio(i as f32), ALTO / 2. - MARGEN);
        }
        total.rect = caja;
        total
    }
}

/// A cuál de `n` opciones llevan las flechas desde la `i`, que tiene el foco. `salto`: cuántas hay de un renglón al siguiente.
pub fn con_flechas(ui: &Ui, id: Id, i: usize, n: usize, salto: usize) -> usize {
    let flechas = EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        ..Default::default()
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, flechas));
    let va = |k| ui.input_mut(|x| x.consume_key(Modifiers::NONE, k));
    let mut i = i;
    for (tecla, pasos) in [
        (Key::ArrowRight, 1),
        (Key::ArrowDown, salto),
        (Key::ArrowLeft, n - 1),
        (Key::ArrowUp, n - salto),
    ] {
        if va(tecla) {
            i = (i + pasos) % n;
        }
    }
    i
}

/// Un renglón de ajustes: la frase a la izquierda y el control a la derecha.
pub fn ajuste(
    ui: &mut Ui,
    texto: &str,
    detalle: Option<&str>,
    control: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let e = Estilo::de(ui.ctx());
    let ancho = ui.available_width();
    ui.horizontal(|ui| {
        ui.set_min_size(vec2(ancho, 56.));
        let hueco = Rect::from_min_size(ui.max_rect().min, vec2(ancho, 56.));
        let renglon = |ui: &Ui, cabe| {
            let p = ui.painter();
            renglon_de(p, texto, Peso::Normal, letra::TEXTO, e.c.tinta, cabe)
        };
        let nombre = renglon(ui, ancho).size().x;
        let r = ui
            .with_layout(
                eframe::egui::Layout::right_to_left(eframe::egui::Align::Center),
                |ui| {
                    // Muy angosto, antes se corta el nombre del ajuste que las opciones.
                    ui.set_max_width((ancho - nombre - 16.).max(ancho * 0.7));
                    control(ui)
                },
            )
            .inner;
        let libre = r.rect.left() - 16. - hueco.left();
        let g = renglon(ui, libre);
        let centro = r.rect.center().y;
        match detalle {
            None => {
                poner(
                    ui.painter(),
                    pos2(hueco.left(), centro),
                    Align2::LEFT_CENTER,
                    g,
                    letra::TEXTO,
                    e.c.tinta,
                );
            }
            Some(dice) => {
                let zona = Rect::from_center_size(
                    pos2(hueco.left() + libre / 2., centro),
                    vec2(libre.max(0.), 44.),
                );
                let id = ui.scope_id().with(("ajuste", texto));
                let leido = ui.interact(zona, id, Sense::hover());
                leido.widget_info(|| {
                    WidgetInfo::labeled(Role::Label, true, format!("{texto}: {dice}"))
                });
                let d = renglon_de(
                    ui.painter(),
                    dice,
                    Peso::Normal,
                    letra::DETALLE,
                    e.c.suave,
                    libre,
                );
                poner(
                    ui.painter(),
                    pos2(hueco.left(), centro - 11.),
                    Align2::LEFT_CENTER,
                    g,
                    letra::TEXTO,
                    e.c.tinta,
                );
                poner(
                    ui.painter(),
                    pos2(hueco.left(), centro + 12.),
                    Align2::LEFT_CENTER,
                    d,
                    letra::DETALLE,
                    e.c.suave,
                );
            }
        }
        r
    })
    .inner
}
