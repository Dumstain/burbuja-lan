//! Lo que una hoja o una pantalla tiene a la mano, y lo que puede pedir. Dibujar nunca cambia nada por su cuenta: pide, y
//! `Interfaz` cumple al final del cuadro.
use super::{
    caras::Caras,
    hojas::Hoja,
    mandados::{Asunto, Mandados},
    palabras::{Antes, Central},
    partida::{self, Sigue},
    servicios::{Copia, QueArchivo, Servicios},
};
use crate::{
    iconos::{self, Icono, TRAZO},
    letra::{Peso, trabajo},
    piezas::{Blanco, Cara, Gel, parrafo},
    tema::{Colores, Estilo, letra},
    vidrio::Vidrio,
};
use comun::{
    Id as Persona,
    api::{Emulador, Estado, Foto, Motor, Orden, Permiso},
};
use eframe::egui::{Color32, Context, Id, Rect, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use textos::Frases;

/// Para qué se eligió un archivo.
#[derive(Clone, Debug, PartialEq)]
pub enum ParaQue {
    MiFoto,
    /// Un juego nuevo. Si en la sala preguntan dónde está el juego, contesta con ese.
    Juego,
    /// Dónde está ahora ese juego de mi lista.
    Mover(String),
    Capsula,
    /// El programa que enciende esa cápsula.
    Programa(String),
    /// El juego que abre ese emulador, y lo que se hace al tenerlo.
    DelEmulador(Emulador, Sigue),
}
impl ParaQue {
    pub fn clase(&self, e: &Estado) -> QueArchivo {
        match self {
            ParaQue::MiFoto => QueArchivo::Imagen,
            ParaQue::Capsula => QueArchivo::Capsula,
            ParaQue::Juego | ParaQue::Mover(_) => QueArchivo::Programa,
            ParaQue::DelEmulador(cual, _) => QueArchivo::DelEmulador(*cual),
            ParaQue::Programa(id) => {
                let suya = e.capsulas.iter().find(|c| c.id == *id);
                let mut permisos = suya.into_iter().flat_map(|c| &c.permisos);
                let busca = permisos.find_map(|p| match p {
                    Permiso::AbrirPrograma { busca, .. } => Some(busca.clone()),
                    _ => None,
                });
                QueArchivo::Llamado(busca.unwrap_or_default())
            }
        }
    }
}

pub enum Pedido {
    Orden(Orden, Asunto),
    /// Órdenes que me meten a una burbuja: la primera vez se explica antes qué significa.
    ConConfianza(Vec<Orden>),
    /// Entrar a la burbuja de `de`. Si para eso dejo la mía, se pregunta antes.
    EntrarA {
        orden: Orden,
        de: Option<Persona>,
    },
    /// Cerrar esta Burbuja y dejarle el lugar a la más nueva.
    Relevar,
    Abrir(Hoja, Rect),
    /// Abrir la hoja de Juegos donde están los juegos, aunque la última vez se hayan visto las cápsulas. Si el de la sala no se
    /// encuentra, con la suya encima.
    ElegirJuego(Rect),
    Pasar(Hoja),
    /// Pasar a una pregunta que, contestada o no, regresa a la hoja de donde salió.
    Preguntar(Hoja),
    /// Regresar de esa pregunta con el foco ahí, o en el título: lo que lo tenía se va.
    Regresar(Option<Id>),
    Cerrar,
    Elegir(ParaQue),
    /// Ya leyó el aviso de confianza.
    Entendido,
    /// Quitar Burbuja de esta PC, con mi perfil o sin él.
    Quitar {
        perfil: bool,
    },
    /// Borrar lo mío de esta PC, donde Burbuja no está instalada.
    BorrarPerfil,
    /// Dejar esta Burbuja en el menú Inicio.
    Instalar,
    Licencias,
}

pub struct Vista<'a> {
    pub e: &'a Estado,
    pub t: &'static Frases,
    pub caras: &'a mut Caras,
    pub motor: &'a dyn Motor,
    pub mandados: &'a Mandados,
    pub servicios: &'a dyn Servicios,
    pub copia: Copia,
    /// Ya dijo que se quite Burbuja, y el sistema está preguntando.
    pub quitando: bool,
    /// Lo que el botón del centro recuerda.
    pub antes: Antes,
    /// La hoja abierta ya se pudo leer, y hasta el final si lo pide. Mientras no, el botón que dice que sí está apagado.
    pub leida: bool,
    pub pedidos: Vec<Pedido>,
}

impl Vista<'_> {
    pub fn mandar(&mut self, orden: Orden) {
        self.pedidos.push(Pedido::Orden(orden, Asunto::Nada));
    }
    pub fn mandar_para(&mut self, orden: Orden, asunto: Asunto) {
        self.pedidos.push(Pedido::Orden(orden, asunto));
    }
    pub fn pedir(&mut self, p: Pedido) {
        self.pedidos.push(p);
    }
    /// Si en este cuadro eligió una figura.
    pub fn pidio_figura(&self) -> bool {
        let figura = |p: &Pedido| matches!(p, Pedido::Orden(Orden::PonerFigura(_), _));
        self.pedidos.iter().any(figura)
    }
    /// Se están buscando los juegos instalados, o se acaba de pedir: todavía no se sabe cuál falta.
    pub fn buscando_juegos(&self) -> bool {
        let pedido = |p: &Pedido| matches!(p, Pedido::Orden(Orden::BuscarJuegos, _));
        self.mandados.esperan(&Asunto::BuscarJuegos) || self.pedidos.iter().any(pedido)
    }
    pub fn cara(&mut self, foto: &Foto) -> Cara {
        self.caras.cara(foto, self.motor)
    }

    /// El botón del centro, y si contesta. No si solo dice qué se espera, ni si ya pedí alojar y todavía no se sabe si me tocó, o se
    /// cortó la conexión con quien lo decide.
    pub fn central(&self) -> (Central, bool) {
        let central = Central::de(self.e, self.antes);
        let puedo = self.e.sala.as_ref().is_some_and(|s| s.puedo_alojar);
        let pedido = self.mandados.esperan(&Asunto::Alojar);
        let todavia_no = central == Central::Alojar && (!puedo || pedido);
        let contesta = !central.espera() && !todavia_no;
        (central, contesta)
    }

    /// Lo que pasa al tocarlo, esté en la orilla o en una hoja. Lo que abra nace de `desde`.
    pub fn tocar_central(&mut self, central: &Central, desde: Rect) {
        match central {
            Central::AbrirBurbuja => self.pedir(Pedido::ConConfianza(vec![Orden::AbrirSala])),
            Central::ElegirJuego | Central::Donde(_) => self.pedir(Pedido::ElegirJuego(desde)),
            Central::Alojar if partida::falta_archivo(self.e) => {
                self.elegir_mi_juego(Sigue::Alojar)
            }
            Central::Abrir { .. } if partida::falta_archivo(self.e) => {
                self.elegir_mi_juego(Sigue::Entrar)
            }
            Central::Alojar => self.mandar_para(Orden::Alojar, Asunto::Alojar),
            Central::Abrir { .. } => self.mandar(Orden::Jugar),
            Central::ElegirArchivo(sigue) => self.elegir_mi_juego(*sigue),
            Central::OtraVez(Sigue::Alojar) => self.mandar_para(Orden::Alojar, Asunto::Alojar),
            Central::OtraVez(_) => self.mandar(Orden::Jugar),
            Central::Empezar { .. } => {
                if let Some(o) = partida::empezar(self.e) {
                    self.mandar(o);
                }
            }
            Central::EstoyListo => self.mandar(Orden::Listo(true)),
            Central::YaListo => self.mandar(Orden::Listo(false)),
            Central::ActivarRed => self.mandar(Orden::ReintentarTarjeta),
            // Las que solo esperan están apagadas.
            _ => {}
        }
    }

    /// Pregunta por el archivo de mi juego para el emulador de la sala.
    pub fn elegir_mi_juego(&mut self, sigue: Sigue) {
        let piloto = self.e.sala.as_ref().and_then(|s| s.piloto.as_ref());
        if let Some(p) = piloto {
            self.pedir(Pedido::Elegir(ParaQue::DelEmulador(p.emulador, sigue)));
        }
    }
}

pub fn colores(ui: &Ui) -> Colores {
    Estilo::de(ui.ctx()).c
}

// --- Cosas chicas que comparten las hojas ---

/// Un título pequeño sobre un grupo.
pub fn apartado(ui: &mut Ui, texto: &str) -> Response {
    let c = colores(ui);
    parrafo(ui, texto, Peso::Media, letra::DETALLE, c.suave)
}

/// Texto corrido.
pub fn texto(ui: &mut Ui, que: &str) -> Response {
    let c = colores(ui);
    parrafo(ui, que, Peso::Normal, letra::TEXTO, c.suave)
}

/// Un párrafo con su icono a la izquierda, alineado con el primer renglón.
pub fn con_icono(ui: &mut Ui, icono: Icono, que: &str, color: Color32) -> Response {
    con_icono_a(ui, 12., icono, que, color)
}

/// Lo mismo, con ese aire entre el icono y las palabras.
pub fn con_icono_a(ui: &mut Ui, aire: f32, icono: Icono, que: &str, color: Color32) -> Response {
    const LADO: f32 = 24.;
    let fuente = Peso::Normal.id(letra::TEXTO);
    let ancho = ui.available_width();
    let cabe = ancho - LADO - aire;
    let g = ui
        .painter()
        .layout_job(trabajo(que, fuente, color, cabe, usize::MAX));
    let (caja, r) = ui.allocate_exact_size(vec2(ancho, g.size().y.max(LADO)), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, que));
    let renglon = (letra::TEXTO * 1.35).round();
    let centro = pos2(caja.left() + LADO / 2., caja.top() + renglon / 2.);
    iconos::pintar(ui.painter(), icono, centro, LADO, TRAZO, color);
    let donde = pos2(caja.left() + LADO + aire, caja.top());
    ui.painter().galley(donde, g, color);
    r
}

/// Un recuadro con texto que hay que leer letra por letra antes de decir que sí. Va entero, por largo que sea: la hoja se
/// desplaza, y el botón que lo acepta queda después de la última letra.
pub fn recuadro(ui: &mut Ui, que: &str) -> Response {
    recuadro_hasta(ui, que, usize::MAX)
}

/// Un recuadro que se corta en `renglones`: para lo que solo se consulta.
pub fn recuadro_hasta(ui: &mut Ui, que: &str, renglones: usize) -> Response {
    let e = Estilo::de(ui.ctx());
    let ancho = ui.available_width();
    let fuente = Peso::Normal.id(letra::DETALLE);
    let mut t = trabajo(que, fuente, e.c.tinta, ancho - 36., renglones);
    // Las rutas no tienen espacios donde cortar.
    t.wrap.break_anywhere = true;
    let g = ui.painter().layout_job(t);
    let (caja, r) = ui.allocate_exact_size(vec2(ancho, g.size().y + 26.), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, que));
    Vidrio {
        filo: (1., e.c.linea),
        ..Vidrio::liso(18., e.c.bruma)
    }
    .pintar(ui.painter(), &e.vidriera, caja);
    ui.painter().galley(caja.min + vec2(18., 13.), g, e.c.tinta);
    r
}

/// Botones en fila que pasan al renglón siguiente si no caben.
pub fn fila<R>(ui: &mut Ui, dentro: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10., 10.);
        dentro(ui)
    })
    .inner
}

/// Un botón que copia algo. No hace falta decir «copiado»: por un momento, su icono es una palomita.
pub fn copiar(ui: &mut Ui, dice: &str, icono: Icono, que: &str, gel: bool) -> Response {
    let id = ui.scope_id().with(("copiar", dice, que.len()));
    let icono = if se_hizo(ui.ctx(), id) {
        Icono::Palomita
    } else {
        icono
    };
    let listo = !que.is_empty();
    let r = if gel {
        ui.add(Gel::chico(dice).activo(listo).icono(Some(icono)).id(id))
    } else {
        ui.add(Blanco::nuevo(dice).activo(listo).icono(icono).id(id))
    };
    if r.clicked() {
        ui.ctx().copy_text(que.to_owned());
        hecho(ui.ctx(), id);
    }
    r
}

/// Lo del botón `id` acaba de hacerse: por un momento, su icono es una palomita.
pub fn hecho(ctx: &Context, id: Id) {
    let ahora = ctx.time();
    ctx.data_mut(|d| d.insert_temp(id, ahora));
}
pub fn se_hizo(ctx: &Context, id: Id) -> bool {
    let cuando = ctx.data(|d| d.get_temp::<f64>(id));
    let recien = cuando.is_some_and(|t| ctx.time() - t < 1.8);
    if recien {
        ctx.request_repaint_after_secs(0.3);
    }
    recien
}

/// Un botón que se abre y se cierra para enseñar lo que no hace falta ver siempre.
pub fn plegado(ui: &mut Ui, dice: &str, id: Id, abierto: &mut bool) {
    let icono = if *abierto {
        Icono::Minimizar
    } else {
        Icono::Mas
    };
    let r = ui.add(Blanco::nuevo(dice).icono(icono).id(id));
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, *abierto, dice));
    if r.clicked() {
        *abierto = !*abierto;
    }
}
