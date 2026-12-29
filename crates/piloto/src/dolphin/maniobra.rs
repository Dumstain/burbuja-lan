//! Los pasos que haría la persona, los mismos en todos los sistemas.
//!
//! Antes de cada uno se vuelve a mirar qué ventanas hay. Si Dolphin dice o pregunta algo, hasta ahí se llega: le toca a la persona, y
//! cuando conteste se puede pedir lo mismo otra vez.
use super::palabras::{
    self, ALOJAR, COMENZAR, CONECTAR, EMPEZAR, HERRAMIENTAS, Idioma, PERDIDA, PREPARAR, SALA,
};
#[cfg(test)]
use crate::apoyo::{Instant, sleep};
use crate::{
    Juego, Persona, Sala, Tropiezo,
    manos::{Cosa, Manos, Papel, Ventana},
};
use std::{collections::HashMap, time::Duration};
#[cfg(not(test))]
use std::{thread::sleep, time::Instant};
use tracing::info;

/// Cada cuánto se vuelve a mirar.
const CADA: Duration = Duration::from_millis(30);
/// Una ventana recién nacida puede no decir todavía qué es.
const RECIEN_NACIDA: Duration = Duration::from_millis(300);
/// Si en este tiempo contesta que todo sigue igual, es que no le llegó ningún toque.
const SIGUE_IGUAL: Duration = Duration::from_millis(1500);
/// Al entrar o salir de pantalla completa, la partida puede desaparecer un momento más corto que este: Dolphin le pone su nombre cada segundo.
const UN_INSTANTE: Duration = Duration::from_millis(1500);
/// Lo que Burbuja espera su turno de regresar al frente. Al abrirse la sala, Windows le puede estar preguntando a la persona por el Firewall.
const UN_RATO: Duration = Duration::from_secs(60);
/// Recién terminada una partida, Dolphin a veces truena al empezar otra: le pasó a 2 de 44 sin espera, y a ninguna de 92 con un segundo.
const REVANCHA: Duration = Duration::from_secs(3);

/// Si ya no hay que seguir.
pub type Alto = Box<dyn Fn() -> bool + Send>;

/// Cuál de las ventanas de Dolphin es.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cual {
    Principal,
    /// Donde se elige con quién jugar, antes de la sala.
    Preparar,
    Sala,
    Juego,
    Pregunta,
    /// Una que abrió la persona desde la sala, como la de repartir los controles: hasta que la cierre, a la sala no se le toca nada.
    Encima,
    Otra,
}

/// Las ventanas que hay en un momento.
struct Vista<Mano>(Vec<(Cual, Ventana<Mano>)>);

impl<Mano> Vista<Mano> {
    fn una(&self, cual: Cual) -> Option<&Cosa<Mano>> {
        let (_, ventana) = self.0.iter().find(|(c, _)| *c == cual)?;
        Some(&ventana.cosa)
    }

    /// Donde se ve la partida: según los ajustes de Dolphin es otra ventana, o la principal.
    fn juego(&self) -> Option<&Ventana<Mano>> {
        let mut todas = self.0.iter();
        let este = todas.find(|(cual, ventana)| match cual {
            Cual::Juego => true,
            Cual::Principal => es_de_juego(&ventana.cosa.nombre),
            _ => false,
        })?;
        Some(&este.1)
    }

    /// La misma, si nada la tapa. En Windows lo dice ella; en Linux hay que fijarse en las demás.
    fn libre(&self, cual: Cual) -> Result<&Cosa<Mano>, Tropiezo> {
        let ventana = self
            .una(cual)
            .ok_or_else(|| tardo("la ventana que hay que tocar"))?;
        match ventana.activa && self.una(Cual::Encima).is_none() {
            true => Ok(ventana),
            false => Err(tardo("que se cierre otra ventana de Dolphin")),
        }
    }
}

/// Lo que se va sabiendo de la sala abierta. En cuanto no hay sala, se olvida.
#[derive(Default)]
struct DeSala {
    /// Se abrió aquí y no ha tenido partida: no hay una de antes que esperar.
    nueva: bool,
    /// Desde cuándo se ve sin partida.
    quieta: Option<Instant>,
    /// Ya se había dado por buena, y desde entonces pudo acabarse.
    vieja: bool,
    /// Quien aloja, si aquí se entró a la suya.
    anfitrion: Option<String>,
    /// Dolphin dijo que se perdió la conexión.
    cortada: bool,
}

/// Si se ve la partida.
enum Partida {
    No,
    Si,
    /// Desde cuándo ya no.
    SeFue(Instant),
}

/// A quién le toca estar al frente, mientras no lo esté.
enum Turno {
    Partida,
    /// Y desde cuándo.
    Burbuja(Instant),
}

pub struct Maniobra<M: Manos> {
    manos: M,
    pub alto: Alto,
    idioma: Idioma,
    /// Las ventanas que ya se reconocieron, por su número.
    conocidas: HashMap<u64, Cual>,
    /// Una que no se reconoce, y desde cuándo se ve.
    duda: Option<(u64, Instant)>,
    /// La opción del menú, si ya se tomó.
    comenzar: Option<M::Mano>,
    /// Aquí se entra a la sala de otro.
    invitado: bool,
    de_sala: DeSala,
    partida: Partida,
    turno: Option<Turno>,
}

impl<M: Manos> Maniobra<M> {
    pub fn tomar(proceso: u32, alto: Alto) -> Result<Self, Tropiezo> {
        let mut m = Maniobra {
            manos: M::tomar(proceso)?,
            alto,
            idioma: Idioma::default(),
            conocidas: HashMap::new(),
            duda: None,
            comenzar: None,
            invitado: false,
            de_sala: DeSala::default(),
            partida: Partida::No,
            turno: None,
        };
        // Abrir puede tardar. Reconocerlo, ya abierto, no.
        m.hasta(30, |m, v| match m.barras(v)?.is_empty() {
            true => Err(tardo("la ventana de Dolphin")),
            false => Ok(()),
        })?;
        let idiomas = palabras::leer(&m.manos.textos());
        let (numero, idioma) = m.hasta(3, |m, v| {
            let barras = m.barras(v)?;
            for (numero, menus) in &barras {
                if let Some(idioma) = palabras::reconocer(&idiomas, menus) {
                    return Ok((*numero, idioma.clone()));
                }
            }
            // Sin decir cuáles vio: podría ser otro programa.
            Err(raro("los menús"))
        })?;
        info!("idioma de Dolphin: «{}»", idioma.codigo);
        m.idioma = idioma;
        m.conocidas.insert(numero, Cual::Principal);
        Ok(m)
    }

    pub fn alojar(&mut self, juego: &str, puerto: u16) -> Result<(), Tropiezo> {
        let salio = self.abrir_la_suya(juego, puerto);
        self.y_regresar(salio)
    }

    fn abrir_la_suya(&mut self, juego: &str, puerto: u16) -> Result<(), Tropiezo> {
        self.invitado = false;
        let falta = self.preparar(ALOJAR)?;
        if falta {
            self.elegir_juego(juego)?;
            self.abrir_sala(ALOJAR)?;
        }
        let salio = self.hasta(5, |m, _| match m.manos.escucha(puerto) {
            true => Ok(()),
            false => Err(tardo("que la sala escuche en su puerto")),
        });
        match salio {
            Err(Tropiezo::Tardo(_)) if !falta => Err(Tropiezo::SalaDeAntes),
            salio => salio,
        }
    }

    /// `ya`: quien lo pide ya supo que había entrado.
    pub fn entrar(&mut self, ya: bool) -> Result<(), Tropiezo> {
        let salio = self.entrar_a_la_de_otro(ya);
        self.y_regresar(salio)
    }

    fn entrar_a_la_de_otro(&mut self, ya: bool) -> Result<(), Tropiezo> {
        self.invitado = true;
        self.de_sala.vieja |= ya;
        if self.preparar(CONECTAR)? {
            self.abrir_sala(CONECTAR)?;
        } else if self.de_sala.vieja {
            return Err(Tropiezo::SalaDeAntes);
        }
        self.hasta(10, |m, v| match (m.leer(v)?, v.una(Cual::Sala)) {
            (Some(sala), _) if sala.personas.len() > 1 => Ok(()),
            (None, Some(_)) => Err(Tropiezo::SalaDeAntes),
            _ => Err(tardo("ver a quien aloja")),
        })
    }

    /// Lo que sigue se hace en Burbuja, y Dolphin la tapó al abrirse. Si le pregunta algo a la persona, el frente se le queda.
    fn y_regresar(&mut self, salio: Result<(), Tropiezo>) -> Result<(), Tropiezo> {
        if !matches!(salio, Err(Tropiezo::Pregunta(_))) {
            self.turno = Some(Turno::Burbuja(Instant::now()));
        }
        salio
    }

    /// `None`: no hay sala, o ya se acabó.
    pub fn sala(&mut self) -> Result<Option<Sala>, Tropiezo> {
        self.hasta(3, Self::leer)
    }

    pub fn se_corto(&self) -> bool {
        self.de_sala.cortada
    }

    pub fn sin_sala(&mut self) -> Result<bool, Tropiezo> {
        self.hasta(3, |_, v| Ok(v.una(Cual::Sala).is_none()))
    }

    /// La caja del retraso es la única de números que hay en la sala.
    pub fn retraso(&mut self, bufer: u32) -> Result<(), Tropiezo> {
        if self.invitado {
            return Err(raro("el retraso lo pone quien aloja"));
        }
        self.hasta(5, |m, v| {
            v.libre(Cual::Sala)?;
            let caja = m.buscar(v, Cual::Sala, |_, c| c.papel == Papel::Numero)?;
            let caja = caja.ok_or_else(|| raro("la caja del retraso"))?;
            m.seguir()?;
            match m.manos.poner(&caja.mano, bufer)? {
                true => Ok(()),
                false => Err(tardo("que cambie el retraso")),
            }
        })?;
        info!("retraso de la sala: {bufer}");
        Ok(())
    }

    pub fn empezar(&mut self, cuantos: usize) -> Result<(), Tropiezo> {
        if self.sala()?.is_none() {
            return Err(raro("no hay sala"));
        }
        self.hasta(20, |m, v| {
            let personas = m.leer(v)?.unwrap_or_default().personas;
            if personas.len() < cuantos.max(1) {
                return Err(tardo("que estén todos"));
            }
            // Si a alguien le falta el juego, Dolphin pregunta si de verdad se quiere empezar.
            if personas.iter().any(|p| p.juego != Juego::Bien) {
                return Err(tardo("que todos tengan el juego"));
            }
            let quieta = m.de_sala.quieta;
            let quieta = quieta.is_some_and(|desde| desde.elapsed() > REVANCHA);
            match m.de_sala.nueva || quieta {
                true => Ok(()),
                false => Err(tardo("que acabe la partida de antes")),
            }
        })?;
        self.tocar_boton(Cual::Sala, EMPEZAR, Self::jugando)?;
        self.hasta(15, |m, v| match m.jugando(v)? {
            true => Ok(()),
            false => Err(tardo("que empiece la partida")),
        })?;
        info!("empezó la partida");
        Ok(())
    }

    /// Deja a la vista la ventana para preparar el juego en red, en una de sus pestañas. Falso si no hace falta: ya hay sala.
    fn preparar(&mut self, pestana: &str) -> Result<bool, Tropiezo> {
        let (mut tocada, mut estaba) = (None::<Instant>, None::<Instant>);
        let falta = self.hasta(15, |m, v| {
            if v.una(Cual::Sala).is_some() {
                return Ok(Some(false));
            }
            if v.una(Cual::Preparar).is_some() {
                // Si ya estaba, puede que se haya detenido justo después de tocar su botón: la sala estaría por abrirse.
                let desde = *estaba.get_or_insert_with(Instant::now);
                if tocada.is_some() || desde.elapsed() > SIGUE_IGUAL {
                    return Ok(Some(true));
                }
            } else if tocada.is_none_or(|t| t.elapsed() > Duration::from_secs(4)) {
                if !m.comenzar(v)? {
                    return Ok(None);
                }
                tocada = Some(Instant::now());
            }
            Err(tardo("la ventana para preparar el juego en red"))
        })?;
        if !falta.ok_or_else(|| raro("la opción del juego en red"))? {
            return Ok(false);
        }
        info!("ventana para preparar el juego en red");
        self.hasta(4, |m, v| {
            let todas = m.buscar(v, Cual::Preparar, |_, c| c.papel == Papel::Pestanas)?;
            let todas = todas.ok_or_else(|| raro("las pestañas"))?;
            let mut todas = m.manos.hijos(&todas.mano)?.into_iter();
            let esta = todas.find(|c| c.papel == Papel::Pestana && m.idioma.es(pestana, &c.nombre));
            m.elegir(esta.ok_or_else(|| raro("el nombre de las pestañas"))?)
        })?;
        info!("pestaña «{pestana}»");
        Ok(true)
    }

    /// Toca la opción del menú que abre la ventana para preparar, o le vuelve a llenar la lista si ya estaba. De más no hace daño. Falso si
    /// el menú no la tiene.
    fn comenzar(&mut self, v: &Vista<M::Mano>) -> Result<bool, Tropiezo> {
        let opcion = match self.comenzar.take() {
            Some(opcion) => Some(opcion),
            None => self.opcion(v)?,
        };
        if let Some(opcion) = &opcion {
            self.tocar(opcion)?;
        }
        self.comenzar = opcion;
        Ok(self.comenzar.is_some())
    }

    fn opcion(&mut self, v: &Vista<M::Mano>) -> Result<Option<M::Mano>, Tropiezo> {
        let mut menus = self.menus(v.libre(Cual::Principal)?)?.into_iter();
        let menu = menus.find(|c| self.idioma.es(HERRAMIENTAS, &c.nombre));
        let menu = menu.ok_or_else(|| raro("el menú de herramientas"))?;
        // En Windows hay que abrirlo, y se ve: si no la tiene, no se busca sin parar. Unas veces más, por si lo que se leyó fue otro menú que
        // se estaba cerrando.
        for _ in 0..3 {
            self.seguir()?;
            let opciones = self.manos.opciones(&menu.mano)?;
            if opciones.is_empty() {
                return Err(tardo("que se abra el menú de herramientas"));
            }
            let mut opciones = opciones.into_iter();
            if let Some(opcion) = opciones.find(|c| self.idioma.es(COMENZAR, &c.nombre)) {
                info!("opción del juego en red");
                return Ok(Some(opcion.mano));
            }
        }
        Ok(None)
    }

    fn elegir_juego(&mut self, juego: &str) -> Result<(), Tropiezo> {
        let (mut llena, mut espera) = (Instant::now(), Duration::from_millis(250));
        self.hasta(20, |m, v| {
            let lista = m.buscar(v, Cual::Preparar, |_, c| c.papel == Papel::Lista)?;
            let lista = lista.ok_or_else(|| raro("la lista de juegos"))?;
            let mut juegos = m.manos.hijos(&lista.mano)?.into_iter();
            if let Some(este) = juegos.find(|c| c.nombre.contains(juego)) {
                return m.elegir(este);
            }
            // Dolphin la llena una sola vez, al abrir la ventana, y puede que todavía estuviera leyendo los juegos. Cada vez se espera el
            // doble: en algunos escritorios de Linux, al volver a llenarla la ventana se pone al frente.
            if llena.elapsed() > espera {
                m.comenzar(v)?;
                (llena, espera) = (Instant::now(), espera * 2);
                info!("se vuelve a llenar la lista de juegos");
            }
            Err(Tropiezo::SinJuego)
        })?;
        info!("juego elegido");
        Ok(())
    }

    fn abrir_sala(&mut self, boton: &str) -> Result<(), Tropiezo> {
        self.tocar_boton(Cual::Preparar, boton, |_, v| {
            Ok(v.una(Cual::Preparar).is_none() || v.una(Cual::Sala).is_some())
        })?;
        info!("botón «{boton}»");
        self.hasta(20, |_, v| match v.una(Cual::Sala) {
            Some(_) => Ok(()),
            None => Err(tardo("la sala")),
        })?;
        self.de_sala.nueva = true;
        info!("sala abierta");
        Ok(())
    }

    /// Toca un botón una sola vez. Que el sistema conteste con un error no quiere decir que el toque no llegó: solo se repite si Dolphin
    /// contesta un rato que todo sigue igual. `ya` dice si llegó.
    fn tocar_boton(
        &mut self,
        donde: Cual,
        boton: &str,
        ya: impl Fn(&mut Self, &Vista<M::Mano>) -> Result<bool, Tropiezo>,
    ) -> Result<(), Tropiezo> {
        for _ in 0..8 {
            let este = self.hasta(4, |m, v| {
                v.libre(donde)?;
                let este = m.boton(v, donde, boton)?;
                este.ok_or_else(|| raro(&format!("el botón «{boton}»")))
            })?;
            match self.tocar(&este.mano) {
                Err(Tropiezo::Tardo(error)) => info!("no se sabe si se tocó «{boton}»: {error}"),
                listo => return listo,
            }
            let mut igual = None;
            let llego = self.hasta(20, |m, v| {
                if ya(m, v)? {
                    return Ok(true);
                }
                let desde: Instant = *igual.get_or_insert_with(Instant::now);
                match desde.elapsed() > SIGUE_IGUAL {
                    true => Ok(false),
                    false => Err(tardo("saber si se tocó")),
                }
            })?;
            if llego {
                return Ok(());
            }
        }
        Err(tardo("que se deje tocar"))
    }

    fn leer(&mut self, v: &Vista<M::Mano>) -> Result<Option<Sala>, Tropiezo> {
        if v.una(Cual::Sala).is_none() {
            return Ok(None);
        }
        let tabla = self.buscar(v, Cual::Sala, |_, c| c.papel == Papel::Tabla)?;
        let tabla = tabla.ok_or_else(|| raro("la tabla de la sala"))?;
        let mut personas = Vec::new();
        for [nombre, dice] in self.manos.celdas(&tabla.mano)? {
            let juego = self.idioma.juego(&dice);
            // Sin lo que dice: si cambiaran las columnas, podría ser el nombre de alguien.
            let juego = juego.ok_or_else(|| raro("un estado del juego que no se conoce"))?;
            let nombre = presentable(&nombre);
            personas.push(Persona { nombre, juego });
        }
        if self.invitado && self.se_acabo(v, &personas)? {
            return Ok(None);
        }
        let jugando = self.jugando(v)?;
        Ok(Some(Sala { personas, jugando }))
    }

    /// A quien entró no se le cierra la ventana cuando la sala se acaba. Si quien aloja la cierra, sale de la tabla, donde siempre es el
    /// primero. Si se le cae, Dolphin lo escribe en el chat a los 45 segundos.
    fn se_acabo(&mut self, v: &Vista<M::Mano>, hay: &[Persona]) -> Result<bool, Tropiezo> {
        // Recién llegado, uno se ve solo.
        let primero = (hay.len() > 1).then(|| &hay[0].nombre);
        match (&self.de_sala.anfitrion, primero) {
            (Some(anfitrion), primero) if primero != Some(anfitrion) => return Ok(true),
            (None, Some(primero)) => self.de_sala.anfitrion = Some(primero.clone()),
            _ => {}
        }
        let mut letreros = Vec::new();
        self.buscar(v, Cual::Sala, |_, c| {
            letreros.extend((c.papel == Papel::Letrero).then(|| c.mano.clone()));
            false
        })?;
        self.de_sala.cortada = letreros.iter().any(|letrero| {
            let chat = self.manos.texto(letrero);
            chat.lines().any(|l| self.idioma.es(PERDIDA, l))
        });
        Ok(self.de_sala.cortada)
    }

    /// Si hay partida. Quien aloja lo ve en su botón, que se apaga. A quien entró Dolphin no se lo enseña: queda la ventana del juego.
    fn jugando(&mut self, v: &Vista<M::Mano>) -> Result<bool, Tropiezo> {
        let jugando = match self.boton(v, Cual::Sala, EMPEZAR)? {
            Some(empezar) => !empezar.activa,
            None => v.juego().is_some(),
        };
        if jugando {
            (self.de_sala.nueva, self.de_sala.quieta) = (false, None);
        } else {
            self.de_sala.quieta.get_or_insert_with(Instant::now);
        }
        Ok(jugando)
    }

    /// Mira lo que hay abierto y prueba, una y otra vez, hasta que salga o se acaben los segundos. Lo que faltó la última vez es lo que
    /// se dice al final.
    fn hasta<T>(
        &mut self,
        segundos: u64,
        mut probar: impl FnMut(&mut Self, &Vista<M::Mano>) -> Result<T, Tropiezo>,
    ) -> Result<T, Tropiezo> {
        use Tropiezo::*;
        let desde = Instant::now();
        loop {
            self.seguir()?;
            let salio = self.mirar().and_then(|v| probar(self, &v));
            if !self.manos.vive() {
                return Err(SeCerro);
            }
            match salio {
                Err(Tardo(_) | NoSeParece(_) | SinJuego)
                    if desde.elapsed() < Duration::from_secs(segundos) =>
                {
                    sleep(CADA);
                }
                salio => return salio,
            }
        }
    }

    fn seguir(&self) -> Result<(), Tropiezo> {
        match (self.alto)() {
            true => Err(Tropiezo::Detenido),
            false => Ok(()),
        }
    }

    fn tocar(&mut self, que: &M::Mano) -> Result<(), Tropiezo> {
        self.seguir()?;
        self.manos.tocar(que)
    }

    fn elegir(&mut self, que: Cosa<M::Mano>) -> Result<(), Tropiezo> {
        self.seguir()?;
        match self.manos.elegir(&que.mano)? {
            true => Ok(()),
            false => Err(tardo("que se deje elegir")),
        }
    }

    /// Las ventanas de ahora. Con una que no se conoce no se hace nada más: es algo que Dolphin le dice a la persona.
    fn mirar(&mut self) -> Result<Vista<M::Mano>, Tropiezo> {
        let mut vista = Vista(Vec::new());
        let ventanas = self.manos.ventanas()?;
        // Windows le puede dar a una pregunta el número de una que ya se cerró.
        let sigue = |numero: &u64| ventanas.iter().any(|v| v.numero == *numero);
        let conocidas = &mut self.conocidas;
        conocidas.retain(|numero, cual| *cual != Cual::Otra || sigue(numero));
        for ventana in ventanas {
            let cual = self.cual(&ventana);
            if matches!(cual, Cual::Preparar | Cual::Sala | Cual::Juego) {
                self.conocidas.insert(ventana.numero, cual);
            }
            vista.0.push((cual, ventana));
        }
        if vista.una(Cual::Sala).is_none() {
            self.de_sala = DeSala::default();
        }
        let duda = vista.0.iter().find(|(cual, _)| *cual == Cual::Pregunta);
        let Some((_, ventana)) = duda else {
            self.duda = None;
            return self.turnar(&vista).map(|()| vista);
        };
        match self.duda {
            Some((numero, desde)) if numero == ventana.numero => {
                if desde.elapsed() > RECIEN_NACIDA {
                    match self.que_dice(&ventana.cosa)? {
                        Some(dice) => return Err(Tropiezo::Pregunta(dice)),
                        None => self.conocidas.insert(numero, Cual::Otra),
                    };
                }
            }
            _ => self.duda = Some((ventana.numero, Instant::now())),
        }
        Err(tardo("conocer una ventana nueva"))
    }

    /// La partida nace detrás de Burbuja, que es lo que la persona acaba de tocar, y ahí ni se ve ni le hace caso a sus botones. Sale al
    /// frente una sola vez, y cuando se acaba regresa Burbuja.
    fn turnar(&mut self, v: &Vista<M::Mano>) -> Result<(), Tropiezo> {
        let partida = v.juego().map(|j| j.numero);
        self.partida = match (partida, &self.partida) {
            (Some(_), antes) => {
                // Sin sala, es un juego que la persona abrió por su cuenta.
                if matches!(antes, Partida::No) && v.una(Cual::Sala).is_some() {
                    self.turno = Some(Turno::Partida);
                }
                Partida::Si
            }
            (None, Partida::No) => Partida::No,
            (None, Partida::SeFue(desde)) if desde.elapsed() > UN_INSTANTE => {
                self.turno = Some(Turno::Burbuja(Instant::now()));
                Partida::No
            }
            (None, antes) => {
                if let Partida::Si = antes {
                    self.partida = Partida::SeFue(Instant::now());
                }
                return Err(tardo("saber si se acabó la partida"));
            }
        };
        let ya = match (&self.turno, partida) {
            (Some(Turno::Partida), Some(numero)) => self.manos.al_frente(numero),
            (Some(Turno::Burbuja(desde)), _) => {
                self.manos.de_regreso() || desde.elapsed() > UN_RATO
            }
            _ => return Ok(()),
        };
        if ya {
            self.turno = None;
        }
        Ok(())
    }

    fn cual(&self, ventana: &Ventana<M::Mano>) -> Cual {
        let titulo = &ventana.cosa.nombre;
        match ventana.clase.as_str() {
            "MainWindow" => Cual::Principal,
            "NetPlaySetupDialog" => Cual::Preparar,
            "NetPlayDialog" => Cual::Sala,
            "RenderWidget" => Cual::Juego,
            "PadMappingDialog" | "GameListDialog" | "GameDigestDialog" => Cual::Encima,
            // En Linux, un Qt viejo no dice la clase. Queda el título, que se borra mientras la ventana está minimizada.
            "" => match self.conocidas.get(&ventana.numero) {
                Some(cual) => *cual,
                None if self.idioma.es(PREPARAR, titulo) => Cual::Preparar,
                None if self.idioma.es(SALA, titulo) => Cual::Sala,
                None if es_de_juego(titulo) => Cual::Juego,
                None if ventana.cosa.papel == Papel::Aviso => Cual::Pregunta,
                None => Cual::Otra,
            },
            clase if no_pregunta(clase) => Cual::Otra,
            // Ya se vio que solo enseña cuánto falta.
            _ if self.conocidas.get(&ventana.numero) == Some(&Cual::Otra) => Cual::Otra,
            _ => Cual::Pregunta,
        }
    }

    /// Lo que dice una ventana, tal cual. `None` si solo enseña cuánto falta para algo.
    fn que_dice(&mut self, ventana: &Cosa<M::Mano>) -> Result<Option<String>, Tropiezo> {
        let mut letreros = Vec::new();
        let avance = dentro(&mut self.manos, &ventana.mano, |c| {
            if c.papel == Papel::Letrero && !c.nombre.trim().is_empty() {
                letreros.push(c.nombre.trim().to_string());
            }
            c.papel == Papel::Avance
        })?;
        if avance.is_some() {
            return Ok(None);
        }
        if letreros.is_empty() {
            letreros.push(ventana.nombre.clone());
        }
        Ok(Some(letreros.join("\n").chars().take(1000).collect()))
    }

    /// Los menús de cada ventana que podría ser la principal.
    fn barras(&mut self, v: &Vista<M::Mano>) -> Result<Vec<(u64, Vec<String>)>, Tropiezo> {
        let mut barras = Vec::new();
        for (cual, ventana) in &v.0 {
            if matches!(cual, Cual::Principal | Cual::Otra) {
                let menus = self.menus(&ventana.cosa)?.into_iter().map(|c| c.nombre);
                barras.push((ventana.numero, menus.collect()));
            }
        }
        barras.retain(|(_, menus): &(_, Vec<String>)| !menus.is_empty());
        Ok(barras)
    }

    fn menus(&mut self, ventana: &Cosa<M::Mano>) -> Result<Vec<Cosa<M::Mano>>, Tropiezo> {
        let hijos = self.manos.hijos(&ventana.mano)?;
        match hijos.iter().find(|c| c.papel == Papel::Barra) {
            Some(barra) => self.manos.hijos(&barra.mano),
            None => Ok(Vec::new()),
        }
    }

    fn boton(
        &mut self,
        v: &Vista<M::Mano>,
        donde: Cual,
        dice: &str,
    ) -> Result<Option<Cosa<M::Mano>>, Tropiezo> {
        // Quien entró no lo tiene, pero sí uno que dice cómo se llama el juego, y eso lo escribe quien aloja.
        if self.invitado && dice == EMPEZAR {
            return Ok(None);
        }
        self.buscar(v, donde, |idioma, c| {
            c.papel == Papel::Boton && idioma.es(dice, &c.nombre)
        })
    }

    fn buscar(
        &mut self,
        v: &Vista<M::Mano>,
        donde: Cual,
        mut es: impl FnMut(&Idioma, &Cosa<M::Mano>) -> bool,
    ) -> Result<Option<Cosa<M::Mano>>, Tropiezo> {
        match v.una(donde) {
            Some(ventana) => dentro(&mut self.manos, &ventana.mano, |c| es(&self.idioma, c)),
            None => Ok(None),
        }
    }
}

/// El primero que cumpla, de afuera hacia adentro. No entra a las tablas ni a las listas, que pueden tener miles de renglones.
fn dentro<M: Manos>(
    manos: &mut M,
    raiz: &M::Mano,
    mut es: impl FnMut(&Cosa<M::Mano>) -> bool,
) -> Result<Option<Cosa<M::Mano>>, Tropiezo> {
    let mut capa = vec![raiz.clone()];
    for _ in 0..6 {
        let mut otra = Vec::new();
        for de in capa {
            for cosa in manos.hijos(&de)? {
                if es(&cosa) {
                    return Ok(Some(cosa));
                }
                if !matches!(cosa.papel, Papel::Tabla | Papel::Lista) {
                    otra.push(cosa.mano);
                }
            }
        }
        capa = otra;
    }
    Ok(None)
}

/// «Dolphin 2612 | JIT64 SC | OpenGL | HLE | DBUEBL», igual en todos los idiomas.
fn es_de_juego(titulo: &str) -> bool {
    titulo.contains(" | ")
}

/// Un nombre lo escribe otra persona: sin controles ni marcas de dirección, y del largo que deja Dolphin.
fn presentable(nombre: &str) -> String {
    let marca = |c| matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let vale = |c: &char| !c.is_control() && !marca(*c);
    nombre.chars().filter(vale).take(30).collect()
}

/// Las que abre la persona o salen solas y no esperan nada: ajustes, mandos, registros, menús, letreros, globos de ayuda y avances.
fn no_pregunta(clase: &str) -> bool {
    let finales = [
        "Window",
        "Widget",
        "Manager",
        "Browser",
        "Menu",
        "Label",
        "Tip",
        "Container",
        "ProgressDialog",
        "PropertiesDialog",
        "AboutDialog",
    ];
    finales.iter().any(|f| clase.ends_with(f))
}

fn tardo(que: &str) -> Tropiezo {
    Tropiezo::Tardo(que.into())
}

fn raro(que: &str) -> Tropiezo {
    Tropiezo::NoSeParece(que.into())
}

#[cfg(test)]
mod falso;
#[cfg(test)]
pub use falso::{Manitas, falso};
#[cfg(test)]
mod pruebas;
