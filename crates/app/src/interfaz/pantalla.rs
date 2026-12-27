//! Dibujar un cuadro: la escena, lo que se lee sobre ella, la orilla y las hojas.
use super::{
    Interfaz,
    escenario::{Llamada, Quien},
    hojas::{Hoja, Memoria},
    mundo::Gesto,
    palabras::{self, Central},
    rotulos,
    sala::{self, Decir, Hablar},
    vista::{Pedido, Vista},
};
use crate::{
    fondo::Fondo,
    iconos::Icono,
    piezas::{self, Adorno, Gel, Hojas, Lateral, Orilla},
    resorte::fundido,
    tema::{Estilo, medida},
    vidrio::Vidrio,
};
use comun::api::{Estado, Fase, Orden};
use eframe::egui::{Context, Id, Key, Modifiers, Rect, Ui, vec2};
use sonido::Sonido;
use std::{cell::RefCell, sync::Arc};

macro_rules! vista {
    ($i:expr, $e:expr) => {
        Vista {
            e: $e,
            t: textos::para($e.ajustes.idioma),
            caras: &mut $i.caras,
            motor: &*$i.motor,
            mandados: &$i.mandados,
            servicios: &*$i.servicios,
            copia: $i.copia,
            quitando: $i.quitando.ocupado(),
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
        fondo.con(|s| s.velar(if hoja { VELO } else { 0. }));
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
        if let Some(si) = self.avisos.mostrar(&ctx, self.hojas.cual().is_some()) {
            self.contesto_aviso(&ctx, si);
        }
        if let Some(si) = piezas::cambiado(&ctx) {
            self.sonidos.push((Sonido::Cambio(si), 0.));
        } else if piezas::tocado(&ctx) && !self.sonidos.iter().any(|(s, _)| *s == Sonido::Hoja) {
            self.sonidos.push((Sonido::Gota, 0.));
        }
    }

    fn naciendo(&mut self, ui: &mut Ui, e: &Arc<Estado>) {
        let mut v = vista!(self, e);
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
        let mut v = vista!(self, e);
        let velo = fundido(&ctx, Id::unique("velo-rotulos"), hoja, 0.18);

        let gesto = self.mundo.tocar(ui, fondo, hoja);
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
            .and_then(|(c, n)| Some((sala::hacer_lugar(&ctx, c, self.avisos.ocupa())?, n)));
        if let Some(((caja, alfa), nombre)) = &pastilla {
            let alfa = alfa * abierta * (1. - velo * 0.6);
            let r = sala::pastilla(ui, &mut v, *caja, nombre, alfa);
            if r.clicked() {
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
        rotulos::nombres(ui, fondo, &self.mundo, v.t, &ocupado, como);

        orilla(ui, &mut v, hoja);

        self.mundo.limpiar_dichos(ctx.time());
        rotulos::dichos(ui, fondo, &self.mundo, &ocupado);
        rotulos::leer_dichos(ui, &self.mundo);
        if !hoja
            && let Some((de, llama, si)) =
                rotulos::tarjetas(ui, fondo, &mut self.mundo, v.t, &ocupado)
        {
            v.pedir(match (llama, si) {
                (Llamada::Amistad, acepta) => {
                    let o = Orden::ContestarSolicitud { de, acepta };
                    Pedido::Orden(o, super::Asunto::Nada)
                }
                (Llamada::Toca, pasa) => {
                    let o = Orden::ContestarToque { de, pasa };
                    Pedido::Orden(o, super::Asunto::Nada)
                }
                (Llamada::Invita, true) => Pedido::EntrarA {
                    orden: Orden::Entrar(de),
                    de: Some(de),
                },
                (Llamada::Invita, false) => {
                    Pedido::Orden(Orden::RechazarInvitacion(de), super::Asunto::Nada)
                }
            });
        }

        // `Enter` sin nada enfocado: decir algo.
        let suelto = me_oyen && !hoja && !diciendo && ctx.memory(|m| m.focused().is_none());
        if suelto && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            self.decir.abrir();
        }
        match self.decir.mostrar(ui, &mut v) {
            Some(Hablar::Digo(texto)) => {
                v.mandar_para(Orden::Decir(texto.clone()), super::Asunto::Decir(texto));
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
        if self
            .hojas
            .cual()
            .is_some_and(|h| !h.sigue(&v, &self.memoria))
        {
            self.hojas.cerrar(&ctx);
        }
        let pedidos = con_hojas(&ctx, &mut self.hojas, v, &mut self.memoria);
        self.cumplir(&ctx, pedidos);
        self.olvidar_lo_cerrado();
    }

    /// Lo que solo vale mientras su hoja está abierta.
    fn olvidar_lo_cerrado(&mut self) {
        let cual = self.hojas.cual().copied();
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
        if cual != Some(Hoja::Quitar) {
            self.memoria.borrar_perfil = false;
        }
        if cual != Some(Hoja::Escudo) {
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
        |ui, h| {
            let (v, m) = &mut *todo.borrow_mut();
            h.llenar(ui, v, m);
        },
    );
    todo.into_inner().0.pedidos
}

/// Cuánto se apaga la escena detrás de una hoja.
const VELO: f32 = 0.8;

fn techo(ui: &Ui) -> Rect {
    let v = ui.ctx().viewport_rect();
    Rect::from_min_size(v.min, vec2(v.width(), medida::TECHO - 8.))
}

/// `hoja`: hay una encima, y la acción principal es la suya.
fn orilla(ui: &mut Ui, v: &mut Vista, hoja: bool) {
    let t = v.t;
    let o = Orilla::nueva(ui);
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

    let central = Central::de(v.e);
    let (texto, nota) = (central.texto(v.e, t), palabras::nota(v.e, t));
    // Con mi juego puesto es otro botón: el foco que devuelve la hoja de Juegos no cae en el que lo abre.
    let juego = v.e.sala.as_ref().and_then(|s| s.juego.as_ref());
    let id = match juego.and_then(|j| j.mio.as_ref()) {
        Some(_) => "orilla-juego",
        None => "orilla-centro",
    };
    let gel = Gel::nuevo(&texto)
        .id(Id::unique(id))
        .corto(central.corto(t))
        .activo(!hoja && !central.espera())
        .late(matches!(central, Central::Abrir { late: true, .. }))
        .icono((central == Central::YaListo).then_some(Icono::Palomita));
    let r = o.centro(ui, gel, nota.as_deref());
    if r.clicked() {
        match central {
            Central::AbrirBurbuja => v.pedir(Pedido::ConConfianza(vec![Orden::AbrirSala])),
            Central::ElegirJuego | Central::Donde(_) => {
                v.pedir(Pedido::Abrir(Hoja::Juegos, r.rect));
            }
            Central::Jugar(_) | Central::Abrir { .. } => v.mandar(Orden::Jugar),
            Central::EstoyListo => v.mandar(Orden::Listo(true)),
            Central::YaListo => v.mandar(Orden::Listo(false)),
            Central::ActivarRed => v.mandar(Orden::ReintentarTarjeta),
            // Las que solo esperan están apagadas.
            _ => {}
        }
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
