//! Dibujar un cuadro: la escena, lo que se lee sobre ella, la orilla y las hojas.
use super::{
    Asunto, Interfaz,
    escenario::{Llamada, Quien},
    hojas::{Hoja, Memoria},
    momento,
    mundo::Gesto,
    palabras::{self, Antes, Central},
    partida::{self, Chico, Sigue},
    rotulos,
    sala::{self, Decir, Hablar},
    vista::{Pedido, Vista},
};
use crate::{
    fondo::Fondo,
    iconos::Icono,
    piezas::{
        self, Adorno, Blanco, Gel, Hojas, Lateral, Orilla, recien_cambio, sin_contestar, ya_paso,
    },
    resorte::fundido,
    tema::{Estilo, medida},
    vidrio::Vidrio,
};
use comun::api::{Estado, Fase, Orden};
use eframe::egui::{Context, Id, Key, Modifiers, Rect, Role, Ui, WidgetInfo, vec2};
use sonido::Sonido;
use std::{cell::RefCell, sync::Arc};

macro_rules! vista {
    ($i:expr, $e:expr, $antes:expr) => {
        Vista {
            e: $e,
            t: textos::para($e.ajustes.idioma),
            caras: &mut $i.caras,
            motor: &*$i.motor,
            mandados: &$i.mandados,
            servicios: &*$i.servicios,
            copia: $i.copia,
            quitando: $i.quitando.ocupado(),
            antes: $antes,
            leida: true,
            pedidos: vec![],
        }
    };
}

impl Interfaz {
    /// Dibuja la pantalla que toca. Antes hay que haber llamado a [`Interfaz::logica`].
    pub fn cuadro(&mut self, ui: &mut Ui, fondo: &Fondo) {
        let ctx = ui.ctx().clone();
        let e = self.visto.clone();
        let estilo = Estilo::de(&ctx);
        let medida = ctx.viewport_rect().size();
        self.caras.recibir();
        if let Some(n) = &mut self.nacer {
            let escenario = n.escenario(&e.yo.foto, medida);
            self.mundo
                .montar(escenario, fondo, &mut self.caras, &*self.motor);
        } else {
            let t = textos::para(e.ajustes.idioma);
            let donde = (medida, self.avisos.ocupa());
            self.mundo
                .poner(&e, t, donde, fondo, &mut self.caras, &*self.motor);
        }
        for de in std::mem::take(&mut self.golpes) {
            self.mundo.golpe(de, fondo);
        }
        let hoja = self.hojas.cual().is_some();
        self.mirar_lo_que_traen(&ctx);
        let tapada = hoja || self.soltando.esta();
        fondo.con(|s| s.velar(if tapada { VELO } else { 0. }));
        fondo.pintar(ui, &estilo.c, estilo.quieto, estilo.dt);

        if self.nacer.is_some() {
            self.naciendo(ui, &e);
        } else {
            self.dentro(ui, fondo, &e, hoja);
        }
        if self.invita_a_soltar(&ctx) {
            let caja = ctx.viewport_rect().shrink(4.);
            Vidrio::anillo(14., 0., 4., estilo.c.agua).pintar(ui.painter(), &estilo.vidriera, caja);
        }
        self.soltando.mostrar(&ctx, textos::para(e.ajustes.idioma));
        let tapada = self.hojas.cual().is_some() || self.soltando.esta();
        if let Some(si) = self.avisos.mostrar(&ctx, tapada) {
            self.contesto_aviso(&ctx, si);
        }
        // La cápsula que apenas sale suena al tocar el agua.
        let vuela = self.vuelo.as_ref().is_some_and(|v| v.sale_ahora());
        let callado = vuela || self.sonidos.iter().any(|(s, _)| *s == Sonido::Hoja);
        if let Some(si) = piezas::cambiado(&ctx) {
            self.sonidos.push((Sonido::Cambio(si), 0.));
        } else if piezas::tocado(&ctx) && !callado {
            self.sonidos.push((Sonido::Gota, 0.));
        }
    }

    fn naciendo(&mut self, ui: &mut Ui, e: &Arc<Estado>) {
        let mut v = vista!(self, e, Antes::default());
        if let Some(n) = &mut self.nacer {
            self.instalar |= n.mostrar(ui, &mut v);
        }
        let pedidos = con_hojas(ui.ctx(), &mut self.hojas, v, &mut self.memoria);
        self.cumplir(ui.ctx(), pedidos);
        self.olvidar_lo_cerrado();
    }

    fn dentro(&mut self, ui: &mut Ui, fondo: &Fondo, e: &Arc<Estado>, hoja: bool) {
        let ctx = ui.ctx().clone();
        self.preguntar_lo_que_toque(&ctx);
        let antes = Antes {
            tarda: self.tarda(&ctx),
            podia: self.podia,
        };
        let de_antes = self.vuelo.as_ref().map(|v| v.antes.clone());
        let mut v = vista!(self, e, antes);
        let tapada = hoja || self.soltando.esta();
        let velo = fundido(&ctx, Id::unique("velo-rotulos"), tapada, 0.18);

        let gesto = self.mundo.tocar(ui, fondo, v.t, hoja);
        // Antes que todo lo que se lee: en una ventana muy baja la loma llega hasta la pastilla del juego.
        let loma = Orilla::nueva(ui);
        let abierta = fondo.con(|s| s.membrana().alfa).unwrap_or(1.);
        let mut ocupado = vec![techo(ui)];
        ocupado.extend(self.avisos.ocupa());
        let en_sala = self.mundo.ahora.abierta;
        // Mientras entro no hay quien me oiga.
        let fase = e.sala.as_ref().map(|s| s.fase);
        let me_oyen = en_sala
            && matches!(
                fase,
                Some(Fase::Abierta | Fase::SinTarjeta | Fase::Reconectando)
            );
        if !me_oyen || hoja {
            self.decir.cerrar();
        }
        let diciendo = self.decir.abierto();
        // El campo para hablar se pone donde va el juego si la ventana es chica.
        let pastilla = sala::sitio_pastilla(ui, &v)
            .filter(|_| en_sala)
            .filter(|(c, _)| !diciendo || !c.expand(6.).intersects(Decir::sitio(ui)))
            .and_then(|(c, n)| {
                let tapada = !hoja && self.mundo.tapan(c);
                Some((sala::hacer_lugar(&ctx, c, self.avisos.ocupa(), tapada)?, n))
            });
        let ve = abierta * (1. - velo * 0.6);
        let caja = pastilla.as_ref().map(|((caja, _), _)| *caja);
        self.vuelo.take_if(|v| !v.avanza(&ctx, e, caja, tapada));
        let vuelo = self.vuelo.as_ref();
        let caras = vuelo.map_or(vec![], |_| momento::caras(&ctx, fondo, &self.mundo));
        if let Some(vuelo) = vuelo {
            vuelo.debajo(ui, &caras);
            if vuelo.toca {
                self.sonidos.push((Sonido::Gota, 0.));
            }
        }
        let se_quita = ve * vuelo.map_or(0., |v| v.se_quita());
        if let (Some(antes), Some(((_, alfa), _)), true) = (&de_antes, &pastilla, se_quita > 0.) {
            v.e = antes;
            if let Some((caja, nombre)) = sala::sitio_pastilla(ui, &v) {
                sala::pastilla(ui, &mut v, caja, &nombre, se_quita * alfa, None);
            }
            v.e = e;
        }
        // Puede salir donde estaba el botón que abrió la burbuja, o el de una hoja que se cerró: el segundo toque no es suyo.
        let dice = pastilla.as_ref().filter(|_| !hoja);
        let dice = dice.map_or("", |(_, nombre)| nombre);
        let recien = recien_cambio(&ctx, Id::unique("pastilla-recien"), dice);
        if let Some(((caja, alfa), nombre)) = &pastilla {
            let (presta, abre) = vuelo.map_or((1., None), |v| v.presta());
            let alfa = alfa * presta * ve;
            // La que trae una cápsula tardó en llegar: contesta desde que se ve.
            let calla = recien && abre.is_none();
            // Mientras se quita la de antes, el lugar es suyo.
            let r = (alfa > 0. || se_quita == 0.).then(|| {
                sin_contestar(&ctx, calla, || {
                    sala::pastilla(ui, &mut v, *caja, nombre, alfa, abre)
                })
            });
            if r.is_some_and(|r| r.clicked()) {
                let con_capsula = e.sala.as_ref().is_some_and(|s| s.capsula.is_some());
                let cual = if con_capsula {
                    Hoja::ComoJugar
                } else {
                    Hoja::Juegos
                };
                v.pedir(Pedido::Abrir(cual, *caja));
            }
            ocupado.push(*caja);
        }
        if diciendo {
            ocupado.push(Decir::sitio(ui));
        }
        let como = (velo * 0.75, diciendo);
        rotulos::nombres(ui, fondo, &self.mundo, &ocupado, como);

        let espera = self.vuelo.as_mut().is_some_and(|v| v.espera(&ctx, &loma));
        if let Some(antes) = de_antes.as_ref().filter(|_| espera) {
            v.e = antes;
        }
        orilla(ui, &mut v, &loma, tapada || espera);
        v.e = e;
        if let Some(vuelo) = &self.vuelo {
            vuelo.encima(&mut v, &ctx, &caras);
        }

        self.mundo.limpiar_dichos(ctx.time());
        rotulos::dichos(ui, fondo, &self.mundo, &ocupado);
        rotulos::leer_dichos(ui, &self.mundo);
        let ofrecida = momento::la_que_comparten(&mut v);
        let ofrecida = (ofrecida.as_ref(), v.mandados.esperan(&Asunto::MirarOferta));
        if !hoja
            && let Some((de, llama, si)) =
                rotulos::tarjetas(ui, fondo, &mut self.mundo, v.t, &ocupado, ofrecida)
        {
            v.pedir(match (llama, si) {
                (Llamada::Amistad, acepta) => {
                    let o = Orden::ContestarSolicitud { de, acepta };
                    Pedido::Orden(o, Asunto::Nada)
                }
                (Llamada::Toca, pasa) => {
                    let o = Orden::ContestarToque { de, pasa };
                    Pedido::Orden(o, Asunto::Nada)
                }
                (Llamada::Invita, true) => Pedido::EntrarA {
                    orden: Orden::Entrar(de),
                    de: Some(de),
                },
                (Llamada::Invita, false) => {
                    Pedido::Orden(Orden::RechazarInvitacion(de), Asunto::Nada)
                }
                (Llamada::Comparte, true) => Pedido::Orden(Orden::MirarOferta, Asunto::MirarOferta),
                (Llamada::Comparte, false) => Pedido::Orden(Orden::RechazarOferta, Asunto::Nada),
            });
        }

        // `Enter` sin nada enfocado: decir algo.
        let suelto = me_oyen && !hoja && !diciendo && ctx.memory(|m| m.focused().is_none());
        if suelto && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.decir.abrir();
        }
        match self.decir.mostrar(ui, &mut v) {
            Some(Hablar::Digo(texto)) => {
                v.mandar_para(Orden::Decir(texto.clone()), Asunto::Decir(texto));
            }
            Some(Hablar::Tu(caja)) => v.pedir(Pedido::Abrir(Hoja::Tu, caja)),
            None => {}
        }

        match gesto {
            Some(Gesto::Toco(Quien::Yo, _)) if me_oyen => self.decir.abrir(),
            Some(Gesto::Toco(Quien::Yo, caja)) => v.pedir(Pedido::Abrir(Hoja::Tu, caja)),
            Some(Gesto::Toco(Quien::Mas, caja)) => {
                let cual = match (en_sala, self.mundo.ahora.sobran.is_empty()) {
                    (true, _) => Hoja::Invitar,
                    (_, true) => Hoja::Agregar,
                    _ => Hoja::Lista,
                };
                v.pedir(Pedido::Abrir(cual, caja));
            }
            Some(Gesto::Toco(Quien::Persona(id), caja)) => {
                let conocida = e.amigos.iter().any(|a| a.id == id)
                    || e.sala
                        .as_ref()
                        .is_some_and(|s| s.gente.iter().any(|m| m.id == id));
                if conocida {
                    v.pedir(Pedido::Abrir(Hoja::Persona(id), caja));
                }
            }
            Some(Gesto::Metio(id)) => v.pedir(Pedido::ConConfianza(vec![Orden::Invitar(id)])),
            None => {}
        }

        self.memoria.sobran.clone_from(&self.mundo.ahora.sobran);
        let sigue = |h: &Hoja| h.sigue(e, v.mandados, &self.memoria);
        self.hojas.podar(sigue);
        if !self.hojas.cual().is_none_or(sigue) && !self.hojas.volver(&ctx) {
            self.hojas.cerrar(&ctx);
        }
        // La hoja desde la que se usó una cápsula se va como estaba.
        if let Some(antes) = de_antes.as_ref().filter(|_| !hoja) {
            v.e = antes;
        }
        let pedidos = con_hojas(&ctx, &mut self.hojas, v, &mut self.memoria);
        self.cumplir(&ctx, pedidos);
        self.olvidar_lo_cerrado();
    }

    /// Ya se esperó bastante a que conteste el juego de quien aloja: se puede entrar igual.
    fn tarda(&self, ctx: &Context) -> bool {
        let (Some((quien, desde)), Some(s)) = (self.creando, &self.visto.sala) else {
            return false;
        };
        let mut juegan = s.gente.iter().filter(|m| m.jugando);
        let suyo = juegan.clone().any(|m| m.id == quien);
        // Llegué con la partida empezada: ese rato ya lo esperaron los demás.
        let empezada = !self.recientes.vi_empezar(quien) && juegan.any(|m| m.id != quien);
        empezada || ya_paso(ctx, desde, if suyo { PACIENCIA } else { SIN_VERSE })
    }

    /// Lo que solo vale mientras su hoja está abierta.
    fn olvidar_lo_cerrado(&mut self) {
        let cual = self.hojas.cual().copied();
        // Lo que se vio en una hoja que ya no está no viaja a la siguiente.
        if cual.is_none() && !self.hojas.se_va() {
            self.memoria.vidrio = None;
        }
        if cual != Some(Hoja::AntesDeEmpezar) {
            self.por_confianza.clear();
        }
        if cual != Some(Hoja::DejarBurbuja) {
            self.memoria.por_entrar = None;
        }
        if cual != Some(Hoja::VersionNueva) {
            self.cerrar_pregunta_de_version();
        }
        if cual != Some(Hoja::Invitar) {
            self.memoria.enlace_viejo = None;
        }
        let es_la_pestana = cual == Some(Hoja::Juegos) && self.visto.capsulas.len() == 1;
        if cual != Some(Hoja::UnaCapsula) && !es_la_pestana {
            self.memoria.ya_la_tenia = false;
        }
        if cual != Some(Hoja::Quitar) {
            self.memoria.borrar_perfil = false;
        }
        // Mientras se va, la hoja sigue diciendo quién te oyó.
        if cual != Some(Hoja::Escudo) && !self.hojas.se_va() {
            self.memoria.escudo.oyeron = None;
        }
        if cual != Some(Hoja::Agregar) {
            self.memoria.agregar.queja = None;
            self.memoria.agregar.habia = None;
        }
    }
}

/// Dibuja la hoja abierta encima de lo demás. Devuelve lo que se pidió en este cuadro, en ella o debajo.
fn con_hojas(ctx: &Context, hojas: &mut Hojas<Hoja>, v: Vista, m: &mut Memoria) -> Vec<Pedido> {
    let todo = RefCell::new((v, m));
    hojas.mostrar(
        ctx,
        |h| {
            let (v, m) = &*todo.borrow();
            h.pagina(v, m)
        },
        |ui, h, parte| {
            let (v, m) = &mut *todo.borrow_mut();
            h.llenar(ui, parte, v, m);
        },
    );
    todo.into_inner().0.pedidos
}

/// Cuánto se apaga la escena detrás de una hoja.
const VELO: f32 = 0.8;

/// Lo que se espera, en segundos, a que conteste el juego de quien aloja antes de dejar entrar igual.
const PACIENCIA: f64 = 60.;
/// Lo mismo si ni se ve abierto. Al minuto su Burbuja suelta el turno: el botón no dice otra cosa un instante antes.
const SIN_VERSE: f64 = 90.;

fn techo(ui: &Ui) -> Rect {
    let v = ui.ctx().viewport_rect();
    Rect::from_min_size(v.min, vec2(v.width(), medida::TECHO - 8.))
}

/// `hoja`: hay una encima, y la acción principal es la suya.
fn orilla(ui: &mut Ui, v: &mut Vista, o: &Orilla, hoja: bool) {
    let t = v.t;
    match &v.e.sala {
        None => {
            let cara = v.cara(&v.e.yo.foto);
            let tu = Lateral::nuevo(t.casa_tu, Adorno::Cara(cara)).id(Id::unique("orilla-tu"));
            abre(v, Hoja::Tu, o.izquierda(ui, tu));
        }
        Some(_) => {
            let salir = Lateral::nuevo(t.salir, Adorno::Icono(Icono::Puerta));
            let r = o.izquierda(ui, salir.id(Id::unique("orilla-salir")));
            if palabras::deja_a_alguien(v.e) {
                abre(v, Hoja::CerrarBurbuja, r);
            } else if r.clicked() {
                v.mandar(Orden::Salir);
            }
        }
    }

    let (central, contesta) = v.central();
    let texto = central.texto(v.e, t);
    // Con mi juego puesto es otro botón: el foco que devuelve la hoja de Juegos no cae en el que lo abre.
    let juego = v.e.sala.as_ref().and_then(|s| s.juego.as_ref());
    let id = match juego.and_then(|j| j.mio.as_ref()) {
        Some(_) if !matches!(central, Central::Donde(_)) => "orilla-juego",
        _ => "orilla-centro",
    };
    let gel = Gel::nuevo(&texto)
        .id(Id::unique(id))
        .corto(central.corto(t))
        .activo(!hoja && contesta)
        .late(matches!(central, Central::Abrir { late: true, .. }))
        .icono((central == Central::YaListo).then_some(Icono::Palomita));
    let listo = v.e.sala.as_ref().is_some_and(|s| s.listo);
    let cual = central.chico(v.e);
    let chico = cual.map(|c| {
        let (id, dice) = match c {
            Chico::Listo => ("orilla-listo", t.estoy_listo),
            Chico::Detener => ("orilla-detener", t.detener),
            Chico::OtroJuego => ("orilla-otro", t.elegir_otro),
            Chico::Pasos => ("orilla-pasos", t.pasos_a_mano),
        };
        let b = Blanco::chico(dice).id(Id::unique(id)).activo(!hoja);
        match c {
            Chico::Listo if listo => b.icono(Icono::Palomita),
            Chico::Listo => b.icono(Icono::Aro),
            _ => b,
        }
    });
    let notas = central.notas(v.e, t, o.cabe(ui, &gel));
    let nota = o.las_que_caben(ui, &notas, chico.as_ref());
    let nota = Some(nota.as_str()).filter(|n| !n.is_empty());
    // Con un emulador cambia sola, según quién entra y qué trae.
    let avisa = partida::hay_piloto(v.e);
    let (r, chico) = o.centro(ui, gel, nota, avisa, chico);
    if let (Some(cual), Some(r)) = (cual, chico) {
        if cual == Chico::Listo {
            r.widget_info(|| WidgetInfo::selected(Role::Button, !hoja, listo, t.estoy_listo));
        }
        if r.clicked() {
            match cual {
                Chico::Listo => v.mandar(Orden::Listo(!listo)),
                Chico::Detener => v.mandar(Orden::Detener),
                Chico::OtroJuego => v.elegir_mi_juego(Sigue::Nada),
                Chico::Pasos => v.pedir(Pedido::Abrir(Hoja::ComoJugar, r.rect)),
            }
        }
    }
    if r.clicked() {
        v.tocar_central(&central, r.rect);
    }

    match v.e.sala.as_ref().filter(|s| super::adentro(s)) {
        Some(s) => {
            let escudo = Lateral::nuevo(t.escudo, Adorno::Icono(Icono::Escudo))
                .punto(s.fase == Fase::Abierta)
                .id(Id::unique("orilla-escudo"));
            abre(v, Hoja::Escudo, o.derecha(ui, escudo));
        }
        None => {
            let juegos = Lateral::nuevo(t.juegos, Adorno::Icono(Icono::Mando));
            abre(
                v,
                Hoja::Juegos,
                o.derecha(ui, juegos.id(Id::unique("orilla-juegos"))),
            );
        }
    }
}

fn abre(v: &mut Vista, hoja: Hoja, r: eframe::egui::Response) {
    if r.clicked() {
        v.pedir(Pedido::Abrir(hoja, r.rect));
    }
}
