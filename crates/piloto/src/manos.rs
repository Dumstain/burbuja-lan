//! Lo único que cambia de un sistema a otro: leer las ventanas de un programa y tocarlas por la accesibilidad.
use crate::Tropiezo;
use std::path::PathBuf;

/// Qué es una cosa de la pantalla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Papel {
    Ventana,
    /// Una ventana que dice o pregunta algo. Solo donde el sistema las distingue.
    Aviso,
    Barra,
    /// Lo que va en una barra de menús, o dentro de un menú.
    Menu,
    Boton,
    Pestanas,
    Pestana,
    Lista,
    Renglon,
    Tabla,
    Letrero,
    /// Una caja con un número.
    Numero,
    /// Cuánto falta para algo.
    Avance,
    Otro,
}

/// Una cosa como estaba al leerla.
#[derive(Clone, Debug)]
pub struct Cosa<Mano> {
    pub papel: Papel,
    pub nombre: String,
    /// Falso si está apagada. Una ventana, si otra la tapa hasta que se le conteste.
    pub activa: bool,
    /// De dónde se le agarra.
    pub mano: Mano,
}

#[derive(Clone, Debug)]
pub struct Ventana<Mano> {
    /// Siempre el mismo para la misma ventana.
    pub numero: u64,
    /// Cómo le dice el programa por dentro. Vacía si no se sabe.
    pub clase: String,
    pub cosa: Cosa<Mano>,
}

/// Lo que se lee de un texto largo. Lo escriben otros, así que no se lee entero.
pub const TROZO: i32 = 2000;

/// Las manos de un sistema, sobre un solo proceso.
///
/// Un error que puede quitarse solo, porque el programa está ocupado o la cosa ya no está, es [`Tropiezo::Tardo`]: quien llama lo
/// intenta otra vez. Ninguna llamada se queda esperando para siempre.
pub trait Manos: Sized {
    type Mano: Clone;

    fn tomar(proceso: u32) -> Result<Self, Tropiezo>;
    /// Si sigue abierto, y es el mismo: el sistema vuelve a usar los números de proceso.
    fn vive(&mut self) -> bool;
    /// Las carpetas donde ese programa guarda sus idiomas.
    fn textos(&self) -> Vec<PathBuf>;
    /// Sus ventanas a la vista, y ninguna de otro.
    fn ventanas(&mut self) -> Result<Vec<Ventana<Self::Mano>>, Tropiezo>;
    /// Lo que hay a la vista directamente dentro.
    fn hijos(&mut self, de: &Self::Mano) -> Result<Vec<Cosa<Self::Mano>>, Tropiezo>;
    /// Lo que ofrece un menú de la barra. Si hay que abrirlo para saberlo, lo deja cerrado.
    fn opciones(&mut self, menu: &Self::Mano) -> Result<Vec<Cosa<Self::Mano>>, Tropiezo>;
    /// Lo que dicen las dos primeras columnas de cada renglón.
    fn celdas(&mut self, tabla: &Self::Mano) -> Result<Vec<[String; 2]>, Tropiezo>;
    /// El último [`TROZO`] de un texto largo, como el de un chat. Vacío si no es de esos, o si no contesta.
    fn texto(&mut self, de: &Self::Mano) -> String;
    /// Toca un botón o una opción.
    fn tocar(&mut self, que: &Self::Mano) -> Result<(), Tropiezo>;
    /// Elige una pestaña o un renglón, y dice si quedó elegido. Hacerlo dos veces es lo mismo que una.
    fn elegir(&mut self, que: &Self::Mano) -> Result<bool, Tropiezo>;
    /// Deja ese número en su caja, y dice si quedó. Hacerlo dos veces es lo mismo que una.
    fn poner(&mut self, donde: &Self::Mano, numero: u32) -> Result<bool, Tropiezo>;
    /// Si ese proceso tiene abierto ese puerto UDP.
    fn escucha(&mut self, puerto: u16) -> bool;
    /// Si Burbuja está al frente, le deja el lugar a esa ventana suya. Cierto si ya no hay nada que hacer; falso si la persona está en otro
    /// programa, que a ese no se le quita. Solo hace falta en Windows, que no deja que uno se ponga encima del que ella está usando.
    fn al_frente(&mut self, _ventana: u64) -> bool {
        true
    }
    /// Al revés: si al frente está este programa, regresa Burbuja. Contesta igual.
    fn de_regreso(&mut self) -> bool {
        true
    }
}

/// Un renglón por cada cosa de sus ventanas, metido según lo adentro que esté.
#[cfg(feature = "pruebas")]
pub fn mirar<M: Manos>(manos: &mut M) -> Result<String, Tropiezo> {
    fn anotar<M: Manos>(manos: &mut M, cosa: &Cosa<M::Mano>, hondo: usize, todo: &mut String) {
        let apagada = if cosa.activa { "" } else { " apagada" };
        let largo = match cosa.papel {
            Papel::Letrero => manos.texto(&cosa.mano),
            _ => String::new(),
        };
        let largo = if largo == cosa.nombre { "" } else { &largo };
        let nombre = format!("{} {largo}", cosa.nombre).replace('\n', "|");
        let nombre = nombre.trim();
        let sangria = " ".repeat(hondo * 2);
        *todo += &format!("{sangria}{:?} «{nombre}»{apagada}\n", cosa.papel);
        if hondo < 9 {
            for hijo in manos.hijos(&cosa.mano).iter().flatten().take(30) {
                anotar(manos, hijo, hondo + 1, todo);
            }
        }
    }
    let mut todo = String::new();
    for ventana in manos.ventanas()? {
        todo += &format!("{} ", ventana.clase);
        anotar(manos, &ventana.cosa, 0, &mut todo);
    }
    Ok(todo)
}

/// La mano de la persona: un botón, o un menú y una de sus opciones, por como se llaman. Falso si no lo hay.
#[cfg(feature = "pruebas")]
pub fn apretar<M: Manos>(manos: &mut M, camino: &[&str]) -> Result<bool, Tropiezo> {
    let es = |c: &Cosa<M::Mano>, dice: &str| c.nombre.replace('&', "").trim() == dice;
    let ventanas = manos.ventanas()?.into_iter();
    let mut faltan: Vec<M::Mano> = ventanas.map(|v| v.cosa.mano).collect();
    while let Some(de) = faltan.pop() {
        for cosa in manos.hijos(&de)? {
            let este = match *camino {
                [boton] if cosa.papel == Papel::Boton && es(&cosa, boton) => Some(cosa.clone()),
                [menu, opcion] if cosa.papel == Papel::Menu && es(&cosa, menu) => {
                    let mut opciones = manos.opciones(&cosa.mano)?.into_iter();
                    opciones.find(|c| es(c, opcion))
                }
                _ => None,
            };
            if let Some(este) = este {
                return manos.tocar(&este.mano).map(|()| true);
            }
            if !matches!(cosa.papel, Papel::Tabla | Papel::Lista) {
                faltan.push(cosa.mano);
            }
        }
    }
    Ok(false)
}
