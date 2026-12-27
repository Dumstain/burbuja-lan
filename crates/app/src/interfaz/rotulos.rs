//! Lo que se lee sobre la escena: nombres, insignias, dichos y las tarjetas de quien llama. Se acomoda con el lugar donde
//! cada burbuja va a quedar, no con el de este instante: así nada brinca mientras flotan.
use super::{
    acomodo::{self, Estorbo, Forma, PROHIBIDO, Puesta, hueco, las_que_caben},
    escenario::{Llamada, Puesto, Quien},
    mundo::{Donde, Mundo, donde, id_de},
};
use crate::{
    fondo::Fondo,
    iconos::{self, Icono},
    piezas::{Junto, RespuestaVisita, Rotulo, Visita, dicho, ola, turno, ya_respiro},
    tema::{Estilo, con, medida},
    vidrio::{Sombra, Vidrio},
};
use comun::Id as Persona;
use eframe::egui::{
    Color32, Id, Painter, Pos2, Rect, Role, Sense, Ui, Vec2, WidgetInfo, accesskit,
    emath::TSTransform, pos2, vec2,
};
use escena::Letrero;
use textos::Frases;

/// Una tarjeta ya acomodada. Se queda donde está mientras no cambie nada de lo que la puso ahí.
#[derive(Clone, Copy, PartialEq)]
pub struct Colgada {
    pub id: Id,
    /// Con qué se calculó: ventana, burbuja y medida de la tarjeta.
    llave: (Vec2, Pos2, Vec2),
    caja: Rect,
    punta: Pos2,
    angosta: bool,
    /// Cuántas llamaban al acomodarla.
    entre: usize,
    /// En una ventana chica solo cuelgan las que no tapan a nadie; las demás esperan su turno.
    cuelga: bool,
    /// Desde cuándo se ve ahí sin una hoja encima, y en qué pasada se dibujó por última vez.
    desde: f64,
    pasada: u64,
}

impl Colgada {
    /// La caja de la que cuelga de verdad.
    pub fn a_la_vista(&self) -> Option<Rect> {
        self.cuelga.then_some(self.caja)
    }
}

fn lugares<'a>(ui: &Ui, fondo: &Fondo, mundo: &'a Mundo) -> Vec<(&'a Puesto, Donde)> {
    let puestos = mundo.ahora.puestos.iter();
    puestos
        .filter_map(|p| Some((p, donde(ui.ctx(), fondo, p)?)))
        .collect()
}

fn circulo(d: &Donde) -> Forma {
    Forma::Circulo(d.meta, d.meta_r)
}

/// Lo que un nombre no pisa de una burbuja. Mi cristal es el más grande y brilla más allá de su orilla.
fn cristal(quien: Quien, d: &Donde) -> Forma {
    let crece = if quien == Quien::Yo { 1.18 } else { 1. };
    Forma::Circulo(d.meta, d.meta_r * crece)
}

/// Lo que un nombre ya puesto les quita a los que siguen. `punto`: la orilla de abajo de su burbuja. El que quedó a un lado está a la altura de
/// los nombres vecinos, y como cada burbuja flota a su aire, dos que apenas se libran acaban encimados.
fn puesto(caja: Rect, punto: Pos2) -> Forma {
    let a_un_lado = caja.center().y < punto.y;
    Forma::Caja(caja.expand2(if a_un_lado {
        vec2(10., 12.)
    } else {
        Vec2::ZERO
    }))
}

/// Lo que la burbuja se ha apartado de su lugar: lo que cuelga de ella la sigue.
fn va(d: &Donde) -> Vec2 {
    pos2(d.ahora.x, d.ahora.y) - d.meta
}

/// Los nombres bajo cada burbuja y su insignia. `ocupado`: otras cajas que no se deben tapar; `velo` de 0 a 1 los apaga;
/// `escribo`: está abierto el campo para decir algo.
pub fn nombres(
    ui: &mut Ui,
    fondo: &Fondo,
    mundo: &Mundo,
    t: &Frases,
    ocupado: &[Rect],
    (velo, escribo): (f32, bool),
) {
    // Lo que yo digo, y el campo donde lo escribo, van donde va mi nombre.
    let hablo = escribo || mundo.dichos.iter().any(|d| d.de == Quien::Yo);
    let calla = (hablo && mundo.ahora.abierta).then_some(Quien::Yo);
    let ventana = ui.ctx().viewport_rect();
    let sitios = lugares(ui, fondo, mundo);
    let mut formas: Vec<Forma> = ocupado.iter().copied().map(Forma::Caja).collect();
    let cuelgan = mundo.tarjetas.values().filter(|_| velo == 0.);
    let tarjetas: Vec<Rect> = cuelgan.filter_map(Colgada::a_la_vista).collect();
    formas.extend(tarjetas.iter().copied().map(Forma::Caja));
    let fijas = formas.len();
    formas.extend(sitios.iter().map(|(p, d)| cristal(p.quien, d)));
    let listos = sitios.iter().filter(|(p, _)| p.listo);
    formas.extend(
        listos.map(|(_, d)| Forma::Caja(caja_insignia(d).expand2(vec2(BORDE_INSIGNIA, 0.)))),
    );
    let mut leidos: Vec<Rect> = vec![];
    for (i, (p, d)) in sitios.iter().enumerate() {
        let alfa = d.ahora.alfa * (1. - velo) * d.llego();
        // El nombre de quien llama ya está en su tarjeta.
        let con_tarjeta = velo == 0. && mundo.tarjetas.get(&p.quien).is_some_and(|c| c.cuelga);
        // Y el de quien quedó debajo de una, o de un aviso, solo asomaría a pedazos.
        let tapa = |p: Pos2| tarjetas.iter().chain(ocupado).any(|c| c.contains(p));
        if alfa < 0.02 || con_tarjeta || tapa(d.meta) || calla == Some(p.quien) {
            continue;
        }
        ui.scope(|ui| {
            ui.multiply_opacity(alfa);
            ui.with_visual_transform(TSTransform::from_translation(va(d)), |ui| {
                let otras: Vec<Forma> = formas
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| *k != fijas + i)
                    .map(|(_, f)| *f)
                    .collect();
                // Lo que flota sobre el agua se hunde un poco: el nombre se aparta más.
                let baja = if p.clase == Rotulo::Dormido { 4. } else { 0. };
                let punto = d.meta + vec2(0., d.meta_r + baja);
                let libre = |y0, y1| hueco(&otras, ventana, punto.x, y0, y1);
                // «Listo» ya lo dice la palomita; el lector de pantalla sí lo lee.
                let detalle = p.detalle.as_deref().filter(|d| *d != t.listo);
                let pintor = ui.painter().clone();
                let junto = Junto {
                    radio: d.meta_r + baja,
                    libre: &libre,
                    importa: detalle == Some(t.le_falta_red),
                };
                // La «+» se entiende sin su palabra: si la tapa una tarjeta, no se le busca otro lugar.
                if p.quien != Quien::Mas || !tapa(punto + vec2(0., 16.)) {
                    let caja = p.clase.pintar_en(
                        &pintor,
                        punto,
                        &p.nombre,
                        detalle,
                        p.se_confunde,
                        &junto,
                    );
                    formas.push(puesto(caja, punto));
                    if alfa > 0.5 && caja.is_positive() {
                        leidos.push(caja.translate(va(d)));
                    }
                }
                if p.quien == Quien::Mas {
                    let e = Estilo::de(ui.ctx());
                    let lado = (d.meta_r * 0.9).clamp(18., 40.);
                    iconos::pintar(&pintor, Icono::Mas, d.meta, lado, 2.2, e.c.rotulo);
                }
                if p.listo {
                    insignia(&pintor, d);
                }
            });
        });
    }
    // La escena se pinta después de armar el cuadro: alcanza a saber dónde quedaron.
    fondo.con(|s| {
        s.letreros(leidos.iter().map(|c| Letrero {
            centro: (c.center().x, c.center().y),
            medida: (c.width(), (c.height() - 2. * SOBRA).max(0.)),
        }));
    });
}

/// Lo que un renglón mide de más arriba y abajo de sus letras, con todo y acentos. Entre un nombre y mi burbuja hay tan
/// poco que, contándolo, el hilo no alcanzaría a volver.
const SOBRA: f32 = 2.;

/// El filo blanco de la palomita y el poco aire que un nombre le puede robar a su vecina: es parte de la burbuja, y ningún
/// nombre se le arrima más que a ella. Solo a lo ancho: de alto, la ventana más chica no lo tiene.
const BORDE_INSIGNIA: f32 = 6.;

fn caja_insignia(d: &Donde) -> Rect {
    let lado = (d.meta_r * 0.52).clamp(20., 32.);
    let centro = d.meta + Vec2::angled(-0.72) * d.meta_r * 0.96;
    Rect::from_center_size(centro, Vec2::splat(lado))
}

/// La palomita de quien está listo, en la orilla de su burbuja.
fn insignia(p: &Painter, d: &Donde) {
    let e = Estilo::de(p.ctx());
    let caja = caja_insignia(d);
    let (centro, lado) = (caja.center(), caja.width());
    let verde = Color32::from_rgb(0x3a, 0x7d, 0x22);
    Vidrio {
        paradas: [
            (0., Color32::from_rgb(0x8f, 0xd6, 0x6c)),
            (0.47, Color32::from_rgb(0x5c, 0xa8, 0x3d)),
            (0.53, verde),
            (1., Color32::from_rgb(0x6d, 0xbd, 0x4a)),
        ],
        filo: (1., con(Color32::WHITE, 0.5)),
        linea: (0., 2., Color32::WHITE),
        sombras: [
            Sombra::nueva(con(Color32::from_rgb(6, 50, 80), 0.35), 2., 6.),
            Sombra::NO,
            Sombra::NO,
        ],
        ..Vidrio::liso(lado / 2., verde)
    }
    .pintar(p, &e.vidriera, caja);
    iconos::pintar(p, Icono::Palomita, centro, lado * 0.72, 2.6, Color32::WHITE);
}

/// Lo que dice cada quien. `ocupado`: las cajas que lo mío no debe tapar.
pub fn dichos(ui: &mut Ui, fondo: &Fondo, mundo: &Mundo, ocupado: &[Rect]) {
    let ahora = ui.ctx().time();
    let sitios = lugares(ui, fondo, mundo);
    for d in &mundo.dichos {
        if let Some((_, donde)) = sitios.iter().find(|(p, _)| p.quien == d.de) {
            // Encima de mí siempre hay alguien: lo mío sale por abajo.
            let abajo = d.de == Quien::Yo && mundo.ahora.abierta;
            let signo = if abajo { 1. } else { -1. };
            let punta = pos2(donde.ahora.x, donde.ahora.y + signo * donde.ahora.r);
            let piso = abajo.then(|| piso(ui.ctx().viewport_rect(), donde.ahora.y, ocupado));
            dicho(ui, punta, &d.texto, (ahora - d.desde) as f32, piso);
        }
    }
}

/// Hasta dónde puede bajar lo que digo, si estoy a la altura `yo`: ni sobre la pastilla ni sobre el botón de la orilla.
fn piso(ventana: Rect, yo: f32, ocupado: &[Rect]) -> f32 {
    let debajo = ocupado.iter().map(|c| c.top()).filter(|y| *y > yo);
    debajo.fold(ola(ventana), f32::min) - 8.
}

/// Lo que se dice, para un lector de pantalla: se anuncia solo, sin que haya que ir a buscarlo.
pub fn leer_dichos(ui: &Ui, mundo: &Mundo) {
    let centro = ui.ctx().viewport_rect().center();
    let caja = Rect::from_center_size(centro, Vec2::splat(1.));
    for d in &mundo.dichos {
        let Some(p) = mundo.ahora.puestos.iter().find(|p| p.quien == d.de) else {
            continue;
        };
        let dice = format!("{}: {}", p.nombre, d.texto);
        // Cada dicho estrena nodo: uno que solo cambia de texto puede no anunciarse.
        let id = id_de(d.de).with(("dicho", d.desde.to_bits()));
        let r = ui.interact(caja, id, Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(Role::Status, true, &dice));
        ui.ctx()
            .accesskit_node_builder(id, |n| n.set_live(accesskit::Live::Polite));
    }
}

/// Las tarjetas de quienes llaman. Devuelve la respuesta, si se dio una.
pub fn tarjetas(
    ui: &mut Ui,
    fondo: &Fondo,
    mundo: &mut Mundo,
    t: &Frases,
    ocupado: &[Rect],
) -> Option<(Persona, Llamada, bool)> {
    let ventana = ui.ctx().viewport_rect();
    // Ni sobre el techo ni sobre los botones de abajo.
    let zona = Rect::from_min_max(
        pos2(ventana.left() + 14., ventana.top() + medida::TECHO),
        pos2(
            ventana.right() - 14.,
            ventana.bottom() - medida::ORILLA + 14.,
        ),
    );
    let sitios = lugares(ui, fondo, mundo);
    let mut llaman = vec![];
    for (p, d) in &sitios {
        let (Some(llama), Quien::Persona(persona)) = (p.llama, p.quien) else {
            continue;
        };
        let tarjeta = Tarjeta::de(p, llama, t);
        let llave = (
            ventana.size(),
            d.meta,
            tarjeta.visita(Id::NULL, false).medida(ui),
        );
        llaman.push((tarjeta, *d, llave, (persona, llama)));
    }
    let cuantas = llaman.len();
    let siguen = |(t, _, llave, _): &(Tarjeta, Donde, _, _)| {
        mundo
            .tarjetas
            .get(&t.quien)
            .is_some_and(|c| c.llave == *llave && (c.cuelga || c.entre == cuantas))
    };
    if !llaman.iter().all(siguen) {
        let listas = llaman.iter().map(|(t, d, llave, _)| {
            let estorba = estorbos(&sitios, t.quien, ocupado);
            let en = |angosta| {
                let mide = t.visita(Id::NULL, angosta).medida(ui);
                acomodo::lugares(mide, d.meta, d.meta_r, zona, &estorba)
            };
            // La angosta se lee peor: solo si la ancha estorba de verdad.
            let angostas = en(true).into_iter().map(|p| Puesta {
                malo: p.malo + 0.35,
                ..p
            });
            let mut todos: Vec<_> = en(false).into_iter().chain(angostas).collect();
            // La que ya estaba no se muda porque llegó otra, salvo que estorbe mucho.
            if let Some(c) = mundo.tarjetas.get(&t.quien).filter(|c| c.llave == *llave) {
                for p in todos.iter_mut().filter(|p| c.cuelga && p.caja == c.caja) {
                    p.malo -= 1.;
                }
            }
            todos
        });
        let puestas = las_que_caben(listas.collect());
        // Quien ya tenía tarjeta conserva la suya, con todo y el foco.
        let mut tarjetas = std::mem::take(&mut mundo.tarjetas);
        for ((t, _, llave, _), suya) in llaman.iter().zip(puestas) {
            let (caja, punta) = suya.map_or((Rect::NOTHING, Pos2::ZERO), |p| (p.caja, p.punta));
            let antes = tarjetas.get(&t.quien).copied();
            // Si se mudó, o si apenas sale, hay que volver a leerla.
            let quieta = antes.filter(|c| c.cuelga && c.caja == caja);
            let id = antes.map(|c| c.id).unwrap_or_else(|| {
                turno(ui.ctx(), "visita", &mut mundo.cuenta_tarjetas, |id| {
                    tarjetas.values().any(|c| c.id == id)
                })
            });
            let colgada = Colgada {
                id,
                llave: *llave,
                caja,
                punta,
                angosta: caja.width() < llave.2.x - 1.,
                entre: cuantas,
                cuelga: suya.is_some(),
                desde: quieta.map_or(0., |c| c.desde),
                pasada: quieta.map_or(0, |c| c.pasada),
            };
            tarjetas.insert(t.quien, colgada);
        }
        mundo.tarjetas = tarjetas;
    }
    let mut respuesta = None;
    let (ahora, pasada) = (ui.ctx().time(), ui.ctx().cumulative_pass_nr());
    for (t, d, _, quien) in &llaman {
        // Espera a que la burbuja llegue: salir antes la haría cruzar la pantalla.
        let Some(c) = mundo.tarjetas.get_mut(&t.quien).filter(|c| c.cuelga) else {
            continue;
        };
        if d.llego() < 0.5 || d.ahora.alfa < 0.6 {
            continue;
        }
        if c.pasada + 1 < pasada {
            c.desde = ahora;
        }
        c.pasada = pasada;
        let falta = va(d);
        let visita = Visita {
            leida: ya_respiro(ui.ctx(), c.desde),
            ..t.visita(c.id, c.angosta)
        };
        if let Some(r) = visita.mostrar(ui, c.caja.translate(falta), Some(c.punta + falta)) {
            respuesta = Some((quien.0, quien.1, r == RespuestaVisita::Si));
        }
    }
    respuesta
}

struct Tarjeta<'a> {
    quien: Quien,
    frase: String,
    numero: Option<String>,
    nota: Option<&'a str>,
    si: &'a str,
    no: &'a str,
}
impl<'a> Tarjeta<'a> {
    fn de(p: &Puesto, llama: Llamada, t: &'a Frases) -> Self {
        let (frase, si) = match llama {
            Llamada::Amistad => (t.quiere_agregarte(&p.nombre), t.aceptar),
            Llamada::Invita => (t.te_invita(&p.nombre), t.entrar),
            Llamada::Toca => (t.quiere_entrar(&p.nombre), t.dejar_pasar),
        };
        Tarjeta {
            quien: p.quien,
            frase,
            numero: p.numero.clone(),
            nota: p.repetido.then_some(t.nombre_repetido),
            si,
            no: t.ahora_no,
        }
    }

    fn visita(&self, id: Id, angosta: bool) -> Visita<'_> {
        Visita {
            id,
            frase: &self.frase,
            numero: self.numero.as_deref(),
            nota: self.nota,
            si: self.si,
            no: self.no,
            angosta,
            leida: true,
        }
    }
}

/// Lo que la tarjeta de `quien` no debe tapar, con lo que cuesta cada cosa.
fn estorbos(sitios: &[(&Puesto, Donde)], quien: Quien, ocupado: &[Rect]) -> Vec<Estorbo> {
    let mut todo: Vec<_> = ocupado
        .iter()
        .map(|r| Estorbo::nuevo(Forma::Caja(*r), 1., 12.))
        .collect();
    for (q, d) in sitios {
        if q.quien == quien {
            // Su nombre ya va en la tarjeta, pero hay que verle la cara para decidir.
            todo.push(Estorbo::nuevo(circulo(d), PROHIBIDO, 60.));
            continue;
        }
        let (roce, peso) = match q.quien {
            Quien::Yo => (PROHIBIDO, 14.),
            Quien::Mas => (0.2, 0.8),
            // También está esperando respuesta.
            _ if q.llama.is_some() => (PROHIBIDO, 30.),
            // Quien duerme es a quien menos falta hace ver.
            _ if q.brillo == 0. => (0.2, 1.),
            _ => (PROHIBIDO, 7.),
        };
        todo.push(Estorbo::nuevo(circulo(d), roce, peso));
        // El ancho del nombre va a ojo: al pintarse todavía se puede correr un poco.
        let letras = q
            .nombre
            .chars()
            .count()
            .max(q.detalle.as_ref().map_or(0, |x| x.chars().count()));
        let mide = vec2(
            (letras as f32 * 8.).clamp(40., 180.),
            if q.detalle.is_some() { 40. } else { 20. },
        );
        let arriba = d.meta + vec2(0., d.meta_r + 6.);
        let nombre = Rect::from_min_size(arriba - vec2(mide.x / 2., 0.), mide);
        todo.push(Estorbo::nuevo(Forma::Caja(nombre), roce, peso));
    }
    todo
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::interfaz::escenario::Reparto;
    use comun::api::{Estado, Idioma, Motor};

    fn tarjeta_de(e: &Estado, nombre: &str) -> (String, Option<String>, Option<&'static str>) {
        let t = textos::para(Idioma::Es);
        let r = Reparto::default().acomodar(e, t, 1.5);
        let p = r.puestos.iter().find(|p| p.llama.is_some());
        let p = p.filter(|p| p.nombre == nombre).expect(nombre);
        let tarjeta = Tarjeta::de(p, p.llama.unwrap(), t);
        let v = tarjeta.visita(Id::NULL, false);
        (v.frase.into(), v.numero.map(Into::into), tarjeta.nota)
    }

    /// El número de quien no tiene nombre, en la casa a 1180×760, llegaba hasta x = 522, pegado a mi cristal.
    #[test]
    fn un_nombre_largo_no_se_arrima_a_mi_burbuja() {
        let (meta, meta_r) = (pos2(596., 341.), 125.);
        let ahora = escena::Lugar {
            x: meta.x,
            y: meta.y,
            r: meta_r,
            alfa: 1.,
        };
        let d = Donde {
            ahora,
            meta,
            meta_r,
        };
        let ventana = Rect::from_min_size(Pos2::ZERO, vec2(1180., 760.));
        let hasta = |quien| hueco(&[cristal(quien, &d)], ventana, 449., 208., 222.).1;
        assert!(hasta(Quien::Yo) < 522., "{}", hasta(Quien::Yo));
        assert!(hasta(Quien::Mas) > 522., "{}", hasta(Quien::Mas));
    }

    /// En la sala a 960×492, con un aviso debajo de mí: «Camila», a mi derecha, quedaba a un punto de «Mateo», y al flotar se encimaban.
    #[test]
    fn mi_nombre_a_un_lado_no_se_encima_en_el_de_junto() {
        let ctx = eframe::egui::Context::default();
        crate::letra::instalar(&ctx);
        crate::tema::Estilo::nuevo(crate::tema::Colores::dia(), Default::default()).poner(&ctx);
        let ventana = Rect::from_min_size(Pos2::ZERO, vec2(960., 492.));
        let (yo, el) = ((pos2(480., 263.), 52.7), (pos2(585.5, 189.), 37.2));
        let aviso = Forma::Caja(Rect::from_min_max(pos2(112., 317.), pos2(848., 374.)));
        let cristales = [
            Forma::Circulo(yo.0, yo.1 * 1.18),
            Forma::Circulo(el.0, el.1),
        ];
        let mut cajas = [Rect::NOTHING; 2];
        let mut pinta = |ui: &mut Ui| {
            let nombre = |que, (meta, radio): (Pos2, f32), otras: &[Forma]| {
                let punto = meta + vec2(0., radio);
                let junto = Junto {
                    radio,
                    libre: &|y0, y1| hueco(otras, ventana, punto.x, y0, y1),
                    importa: false,
                };
                (
                    Rotulo::Amigo.pintar_en(ui.painter(), punto, que, None, false, &junto),
                    punto,
                )
            };
            let (mio, punto) = nombre("Camila", yo, &[aviso, cristales[1]]);
            assert!(
                mio.left() > 532. && mio.center().y < 300.,
                "a un lado: {mio}"
            );
            let otras = [aviso, cristales[0], puesto(mio, punto)];
            cajas = [mio, nombre("Mateo", el, &otras).0];
        };
        ctx.run_ui(Default::default(), &mut pinta)
            .textures_delta
            .clear();
        // Lo más que se acercan al flotar, cada uno por su lado.
        let [mio, suyo] = cajas;
        assert!(!mio.expand2(vec2(9., 11.)).intersects(suyo), "{mio} {suyo}");
        // El que va debajo de la suya no estorba más que lo que mide.
        let debajo = Rect::from_min_size(pos2(500., 320.), vec2(50., 20.));
        assert!(matches!(puesto(debajo, pos2(525., 312.)), Forma::Caja(c) if c == debajo));
    }

    /// Con la pastilla del juego puesta, lo que yo decía la tapaba.
    #[test]
    fn lo_que_digo_para_antes_de_lo_que_hay_debajo() {
        let ventana = Rect::from_min_size(Pos2::ZERO, vec2(900., 600.));
        let caja = |y| Rect::from_center_size(pos2(450., y), vec2(300., 44.));
        let (techo, pastilla) = (caja(30.), caja(440.));
        assert_eq!(piso(ventana, 320., &[techo, pastilla]), 410.);
        let sin = piso(ventana, 320., &[techo]);
        assert!(sin > 450. && sin < 600. - 93., "{sin}");
    }

    /// Antes de decir que sí hay que poder saber quién es de verdad: el nombre lo escribe cada quien.
    #[test]
    fn quien_pide_agregarme_ensena_su_numero_y_se_avisa_si_se_llama_como_un_amigo() {
        let estado = |escena| mentira::Mentira::escena(escena).unwrap().estado();
        let e = estado("solicitud");
        let suyo = super::super::palabras::numero(&e.solicitudes[0].numero);
        assert!(suyo.is_some());
        assert_eq!(
            tarjeta_de(&e, "Mateo"),
            ("Mateo quiere agregarte".into(), suyo, None)
        );
        let e = estado("tocayos");
        let suyo = super::super::palabras::numero(&e.solicitudes[0].numero);
        let nota = Some("Ya tienes a otra persona con ese nombre.");
        assert_eq!(
            tarjeta_de(&e, "Diego"),
            ("Diego quiere agregarte".into(), suyo, nota)
        );
    }
}
