//! Contrato entre el motor y quien lo mira: la pantalla, la consola o una prueba.
//!
//! El motor publica una [`Estado`] completa cada vez que algo cambia, y [`Suceso`]s para lo que ocurre en un
//! instante (sonidos, animaciones). Quien mira manda [`Orden`]es. Regla de la casa: el estado nunca afirma algo que
//! el motor no sepa. El motor no escribe frases: da códigos, y la pantalla pone las palabras en el idioma que toque.
use crate::Id;
pub use crate::{
    ajustes::{Ajustes, Calidad, Idioma, Luz},
    foto::{Figura, Foto},
};
use serde::{Deserialize, Serialize};
use std::{net::Ipv4Addr, path::PathBuf, sync::Arc};

/// Segundos desde 1970.
pub type Hora = u64;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Estado {
    /// Sube con cada foto nueva.
    pub version: u64,
    pub yo: Yo,
    pub ajustes: Ajustes,
    pub red: Conexion,
    pub amigos: Vec<Amigo>,
    /// Personas que quieren agregarme.
    pub solicitudes: Vec<Solicitud>,
    /// Personas a las que yo quiero agregar.
    pub enviadas: Vec<Enviada>,
    pub invitaciones: Vec<Invitacion>,
    pub sala: Option<Sala>,
    pub juegos: Vec<Juego>,
    pub capsulas: Vec<Capsula>,
    /// Un corte (se fue la luz, mataron el proceso) dejó puesto algo de Burbuja en esta PC, como una regla del firewall.
    /// Se quita con [`Orden::LimpiarRestos`] o al abrir la siguiente sala.
    pub restos: bool,
    /// Lo último que salió mal y sigue importando. Se quita con [`Orden::OlvidarProblema`] o al resolverse.
    pub problema: Option<Problema>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Yo {
    pub id: Id,
    pub nombre: String,
    pub foto: Foto,
    /// 16 cifras seguidas; la pantalla las separa de cuatro en cuatro.
    pub numero: String,
    /// Enlace para que me agreguen.
    pub enlace: String,
    /// Ya eligió nombre. Mientras sea falso se muestra el nacimiento.
    pub nacido: bool,
}

/// Si los amigos pueden encontrarme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conexion {
    #[default]
    Buscando,
    Lista,
    SinInternet,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Amigo {
    pub id: Id,
    pub nombre: String,
    /// Sus 16 cifras seguidas: lo único que distingue a dos personas con el mismo nombre. Vacío mientras se calcula.
    pub numero: String,
    pub foto: Foto,
    pub presencia: Presencia,
    /// Última vez que supe de esa persona.
    pub visto: Option<Hora>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Presencia {
    /// Tiene Burbuja cerrada o no hay forma de llegar.
    Dormido,
    Despierto,
    /// Tiene su burbuja abierta.
    Anfitrion {
        gente: u8,
        juego: Option<String>,
    },
    /// Está dentro de la burbuja de alguien.
    Jugando {
        juego: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solicitud {
    pub de: Id,
    pub nombre: String,
    /// Sus 16 cifras seguidas: lo único que distingue a dos personas con el mismo nombre. Vacío mientras se calcula.
    pub numero: String,
    pub foto: Foto,
    pub cuando: Hora,
}

/// Alguien a quien quiero agregar. Pasa a `amigos` cuando acepta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Enviada {
    /// Lo que escribí: su número o el principio de su llave. Sirve para cancelarla.
    pub clave: String,
    pub paso: PasoEnviada,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PasoEnviada {
    /// Averiguando de quién es ese número.
    Buscando,
    /// Ese número no existe o lleva mucho sin conectarse.
    NoEncontrada,
    /// Alguien más publicó algo falso con ese número. No sirve insistir: hace falta el enlace de la persona.
    Estorbada,
    /// Ya sé quién es; su Burbuja está cerrada. Se le entrega cuando la abra.
    Esperando,
    /// La tiene en su pantalla.
    Entregada,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invitacion {
    pub de: Id,
    pub nombre: String,
    pub foto: Foto,
    pub juego: Option<String>,
    pub gente: u8,
    pub cuando: Hora,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sala {
    /// Quien abrió la burbuja. Quien aloja la partida va aparte, en [`Sala::aloja`].
    pub anfitrion: Id,
    pub nombre_anfitrion: String,
    pub soy_anfitrion: bool,
    pub fase: Fase,
    /// Mi dirección dentro de la burbuja; la red es siempre /24.
    pub mi_ip: Option<Ipv4Addr>,
    /// Los demás. Yo no aparezco.
    pub gente: Vec<Miembro>,
    /// Personas fuera que piden entrar. Solo lo ve el anfitrión.
    pub tocando: Vec<Solicitud>,
    /// A quienes ya invité.
    pub invitados: Vec<Id>,
    /// Enlace para entrar sin tocar. Solo lo tiene el anfitrión.
    pub enlace: Option<String>,
    pub juego: Option<JuegoEnSala>,
    /// Quién aloja la partida, si alguien la aloja. Puede no ser quien abrió la burbuja.
    pub aloja: Option<Aloja>,
    /// Nadie aloja y aquí puedo hacerlo yo: tengo el juego, y la burbuja y la cápsula lo permiten. Si ya lo tengo abierto, no se abre
    /// otro.
    pub puedo_alojar: bool,
    /// Podría alojar, pero mi juego ya está abierto y la cápsula se lo dice al abrirlo: antes hay que cerrarlo.
    pub cierra_para_alojar: bool,
    pub listo: bool,
    pub escudo: Escudo,
    pub capsula: Option<CapsulaEnSala>,
    /// La cápsula que me comparten, mientras no la tenga.
    pub oferta: Option<Oferta>,
    /// El cable de esta sala nació con la conexión en Oculta. Cambiar el ajuste ya no la toca: vale desde la siguiente.
    pub ocultando_ip: bool,
    /// Burbuja maneja el emulador de esta sala: lo pide su cápsula, y la tengo.
    pub piloto: Option<Piloto>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fase {
    /// Soy anfitrión: preparando la red.
    Preparando,
    /// El sistema está preguntando si dejo crear la tarjeta de red.
    Permiso,
    /// Toqué la burbuja de alguien y espero respuesta.
    Tocando,
    /// Me dejaron pasar: conectando con los demás.
    Entrando,
    /// Dentro y funcionando.
    Abierta,
    /// Estoy en la sala, pero sin tarjeta de red (dije que no al permiso o falló): los juegos no se ven.
    SinTarjeta,
    /// Se cortó y estoy volviendo a conectar.
    Reconectando,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Miembro {
    pub id: Id,
    pub nombre: String,
    /// Sus 16 cifras seguidas: lo único que distingue a dos personas con el mismo nombre. Vacío mientras se calcula.
    pub numero: String,
    pub foto: Foto,
    pub ip: Ipv4Addr,
    pub anfitrion: bool,
    pub camino: Camino,
    /// Su conexión está en Oculta: para llegarle solo dio su puente, ninguna dirección.
    pub oculta: bool,
    /// Va por un puente a propósito: por ahí llegan antes que por el otro camino, que sigue abierto.
    pub puente_mas_rapido: bool,
    /// Ida y vuelta en milisegundos, si ya se midió.
    pub ms: Option<u32>,
    /// De 0 a 1: cuánto tráfico hay ahora mismo. Solo para dibujar.
    pub trafico: f32,
    /// Tiene la tarjeta de red puesta: los juegos pueden verla.
    pub con_tarjeta: bool,
    pub listo: bool,
    /// Tiene el juego de la sala abierto.
    pub jugando: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Camino {
    Buscando,
    /// De computadora a computadora.
    Directo,
    /// Por un puente de internet: funciona, con más retraso.
    Puente,
    /// A través del anfitrión, porque no logramos llegar entre nosotros.
    Anfitrion,
    Perdido,
}

/// Lo que la sala va a jugar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JuegoEnSala {
    pub nombre: String,
    /// Cuál de mis juegos es. `None`: hay que decirle a Burbuja dónde está.
    pub mio: Option<String>,
    pub capsula: Option<String>,
    /// Alguien aloja la partida: lo mismo que haber alguien en [`Sala::aloja`].
    pub en_marcha: bool,
    /// Ya se mandó abrir en esta PC y todavía no se ve.
    pub abriendo: bool,
    /// Lo tengo abierto en esta PC.
    pub abierto: bool,
}

/// Quien aloja crea la partida en su juego, y los demás entran con esa persona.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aloja {
    /// Soy yo si es mi llave.
    pub quien: Id,
    /// Su juego ya contesta: se puede entrar.
    pub lista: bool,
}

/// Los emuladores que Burbuja sabe manejar. Es una lista cerrada: una cápsula solo puede nombrar uno.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Emulador {
    /// Su juego en red, para GameCube y Wii.
    Dolphin,
}
impl Emulador {
    pub fn nombre(self) -> &'static str {
        match self {
            Emulador::Dolphin => "Dolphin",
        }
    }
    /// Cómo se llama su programa. Una cápsula que lo pide no puede nombrar otro.
    pub fn programas(self) -> &'static [&'static str] {
        match self {
            Emulador::Dolphin => &["Dolphin.exe", "dolphin-emu", "dolphin.AppImage"],
        }
    }
    /// En qué terminan los archivos de sus juegos: lo que ofrece la ventana de [`Orden::ElegirArchivo`].
    pub fn extensiones(self) -> &'static [&'static str] {
        match self {
            Emulador::Dolphin => &[
                "iso", "gcm", "rvz", "wia", "gcz", "ciso", "wbfs", "tgc", "nfs", "bin", "wad",
                "dol", "elf",
            ],
        }
    }
}

/// Lo que hace Burbuja por la persona en el emulador de la sala: abrirlo, y tocar los botones de su juego en red.
///
/// Aloja quien manda [`Orden::Alojar`] y entra quien manda [`Orden::Jugar`]. Las dos contestan en cuanto el emulador abre; lo que sigue va en
/// `paso`. Repetirlas después de un tropiezo sigue donde iba.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piloto {
    pub emulador: Emulador,
    /// Cómo se llama el archivo de mi juego que está elegido en esta PC, sin su carpeta. Es para mi pantalla: no sale de aquí.
    pub archivo: Option<String>,
    /// Antes de alojar, o de entrar si alguien ya aloja, tengo que elegirlo con [`Orden::ElegirArchivo`]. También si el elegido no sirve
    /// para esta partida.
    pub falta_archivo: bool,
    /// El que está abierto solo enseña el juego de la partida, porque se le dijo cuál es.
    pub solo_ese: bool,
    pub paso: PasoPiloto,
    /// Alojo, y esta persona está más lejos de lo que aguanta mi sala: Burbuja no pudo cambiarle el retraso, y hay que volver a alojar.
    pub lejos: Option<Id>,
    /// La sala de quien aloja, si Burbuja sabe de ella: porque la abrió, o porque ya estoy adentro. De una abierta a mano solo se sabe
    /// [`Aloja::lista`].
    pub partida: Option<Partida>,
}
/// En qué va mi emulador.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum PasoPiloto {
    /// Ahí no hay ninguna sala abierta por Burbuja.
    #[default]
    Quieto,
    /// Abre la sala, si alojo yo, o entra a la de quien aloja. Se puede [`Orden::Detener`].
    Abriendo,
    /// Estoy en la sala, también mientras se juega.
    EnSala,
    /// Toqué «Empezar» y todavía no se ve el juego. Se puede [`Orden::Detener`].
    Empezando,
    /// No pudo seguir: quedan los pasos a mano. Se quita solo cuando la persona lo arregla en el emulador.
    Tropezo(Tropiezo),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tropiezo {
    /// El emulador se cerró a la mitad.
    SeCerro,
    /// Le pregunta o le avisa algo a la persona: lo que dice, tal cual. Puede llevar nombres y rutas: solo es para mi pantalla.
    Pregunta(String),
    /// No reconoce el archivo de mi juego.
    SinJuego,
    /// Tiene abierta la sala de antes, y esa ventana la cierra la persona.
    SalaDeAntes,
    /// No se deja manejar, o tardó mucho en asomarse: con esto no se sabe cuál de las dos.
    SinPermiso,
    /// Sus ventanas no son como se esperaba, o algo no llegó a tiempo.
    NoPudo,
}
/// La sala del emulador, igual para todos los que están en la burbuja.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Partida {
    /// El título que trae escrito el disco de quien aloja. `None`: no se pudo leer.
    pub juego: Option<String>,
    pub ronda: Ronda,
    /// Lo que tarda en verse un botón propio, en milisegundos. `None`: no se sabe.
    pub retraso_ms: Option<u32>,
    /// El Firewall de quien aloja no deja entrar a nadie.
    pub bloqueada: bool,
    /// Quien aloja, yo y los demás de la burbuja, hayan entrado o no a la sala; y al final, quien haya entrado por fuera.
    pub gente: Vec<EnPartida>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ronda {
    /// Todavía no se ha jugado.
    PorEmpezar,
    /// Ya hay un juego andando: quien no entró espera a que termine.
    Jugando,
    /// Terminó, y se puede empezar otra vez.
    Termino,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnPartida {
    /// `None`: está en la sala, y no se sabe quién es de la burbuja.
    pub quien: Option<Id>,
    /// Cómo se llama en la sala. Vacío mientras no entra.
    pub nombre: String,
    /// Ya entró a la sala.
    pub dentro: bool,
    pub como: ComoVa,
}
/// Lo que trae cada quien, comparado con lo de quien aloja. Se le dice a esa persona y a quien aloja.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ComoVa {
    /// Todavía no entra, o entró y no hay cómo comparar: su emulador dice que sí a todo y su disco no se pudo leer. No impide empezar.
    SinSaber,
    /// Ya entró, y su emulador está comparando.
    Comparando,
    Bien,
    /// Así no puede entrar.
    OtraVersion {
        suya: String,
        de_quien_aloja: String,
    },
    FaltaJuego,
    OtraRegion,
    OtraEdicion,
    OtroDisco,
    OtroArchivo,
}
impl ComoVa {
    pub fn sirve(&self) -> bool {
        matches!(self, ComoVa::Bien | ComoVa::SinSaber)
    }
}
impl Partida {
    /// Quiénes están en la sala, contando a quien aloja.
    pub fn dentro(&self) -> impl Iterator<Item = &EnPartida> {
        self.gente.iter().filter(|p| p.dentro)
    }
    /// Cuántos están bien y cuántos hay en la sala: «2 de 2 listos».
    pub fn listos(&self) -> (usize, usize) {
        let bien = self.dentro().filter(|p| p.como.sirve());
        (bien.count(), self.dentro().count())
    }
    /// Quien aloja ya puede tocar «Empezar», si [`Piloto::lejos`] no dice otra cosa: hay con quién jugar y a nadie en la sala le falta nada.
    pub fn se_puede_empezar(&self) -> bool {
        let (bien, hay) = self.listos();
        self.ronda != Ronda::Jugando && hay > 1 && bien == hay
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Escudo {
    /// Programas de esta PC a los que alguien de la sala podría llegar.
    pub puertas: Vec<Puerta>,
    /// Paquetes detenidos desde que entré.
    pub detenidos: u64,
    /// El Firewall de Windows tiene bloqueados estos programas; los demás no los van a ver.
    pub bloqueados_por_windows: Vec<PathBuf>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Puerta {
    pub puerto: u16,
    pub udp: bool,
    /// Nombre corto del programa que escucha ahí. No se repite: si dos programas distintos se llaman igual, llevan su carpeta
    /// («server (Uno)»).
    pub programa: String,
    pub abierta: bool,
    pub motivo: Motivo,
    /// Desde que entré, la sala quiso llegar a este puerto o este programa quiso avisarle a toda la sala, y el Escudo lo
    /// calló por ser [`Motivo::Antes`]. Una vez verdadero, así se queda mientras la puerta exista.
    pub tocada: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motivo {
    /// Es de mis juegos, o lo abrí estando en la burbuja: abierta.
    Programa,
    /// Es el juego o el servidor de la sala.
    Sala,
    /// Servicio del sistema: cerrado.
    Sistema,
    /// Herramienta de trabajo (bases de datos, servidores de desarrollo…): cerrada.
    Trabajo,
    /// Ya corría cuando entré y no es de mis juegos: cerrada. Cuenta el programa: abrirlo de nuevo no cambia nada.
    Antes,
    /// La persona lo decidió a mano.
    Mano,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Juego {
    pub id: String,
    pub nombre: String,
    pub origen: Origen,
    /// Imagen en el disco: la portada de la tienda o el icono del programa.
    pub imagen: Option<PathBuf>,
    pub capsula: Option<String>,
    pub usado: Option<Hora>,
    /// Las dos últimas carpetas de su programa, de afuera hacia adentro. La ruta entera no: puede llevar el nombre de la persona.
    pub carpetas: Vec<String>,
    /// Lo puso la persona y su archivo no aparece: se movió, se borró o falta su disco.
    pub falta: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origen {
    Mano,
    Steam,
    Epic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capsula {
    pub id: String,
    pub nombre: String,
    pub autor: String,
    pub version: String,
    pub resumen: String,
    pub clase: ClaseCapsula,
    pub permisos: Vec<Permiso>,
    /// A los invitados el juego se les abre con la dirección puesta. No dice que ya queden dentro: en algunos falta un toque.
    pub directa: bool,
    /// Dice cuál es su juego, por el nombre de su programa o por su número de Steam, y ninguno de los míos lo es.
    pub falta_juego: bool,
    /// Viene con Burbuja: no se puede quitar.
    pub incluida: bool,
    /// Solo en `Programa`: el archivo que la persona ya eligió y autorizó en esta PC.
    pub programa: Option<PathBuf>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClaseCapsula {
    /// Solo datos: puertos, pasos y cómo abrir el juego.
    Receta,
    /// Trae un servidor propio que corre encerrado en la PC del anfitrión.
    Servidor,
    /// Enciende un servidor que la persona ya tiene en su PC.
    Programa,
}
/// Lo que una cápsula podrá hacer. La pantalla lo dice con palabras antes de instalarla.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Permiso {
    /// Recibir a la sala en estos puertos de la PC del anfitrión.
    Escuchar { puertos: Vec<String> },
    /// Correr código de la cápsula, encerrado: sin disco, sin internet y sin otros programas.
    CodigoEncerrado,
    /// Abrir el juego con argumentos de más. Una línea para el anfitrión y otra para los invitados, si son distintas.
    Argumentos { lineas: Vec<String> },
    /// Abrir un programa que la persona elige, con todos los permisos de esa persona. `busca`: cómo se puede llamar el
    /// archivo. `linea`: los argumentos que va a recibir, como se escribirían en una terminal.
    AbrirPrograma {
        nombre: String,
        busca: Vec<String>,
        linea: Option<String>,
    },
    /// Abrir ese emulador y tocar por la persona los botones de su juego en red.
    Manejar(Emulador),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapsulaEnSala {
    pub id: String,
    pub nombre: String,
    /// Qué hacer en el juego, ya con los datos de quien aloja. En el idioma de la persona.
    pub pasos: Vec<Paso>,
    /// Cómo llego a la partida de otra persona. Quien aloja la crea, no entra a ninguna: para él es [`Entrada::PorPasos`] o, si no
    /// tiene la cápsula, [`Entrada::FaltaCapsula`].
    pub entrada: Entrada,
    /// Solo si trae servidor.
    pub servidor: Option<EstadoServidor>,
    /// Lo último que escribió el servidor, línea por línea. Solo en la PC del anfitrión.
    pub registro: Vec<String>,
    /// Quién más la tiene. Solo lo sabe quien la puede compartir: `None` si no la puse yo o si es de las que vienen con Burbuja.
    pub reparto: Option<Reparto>,
}
/// La cápsula de mi sala entre los demás. Quien no sale en ninguna lista no la tiene, o todavía no contesta.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reparto {
    /// Tienen exactamente esta, desde antes o porque la aceptaron.
    pub tienen: Vec<Id>,
    /// Ya toqué «Compartir con todos». También le llega a quien entre después.
    pub ofrecida: bool,
    /// Su Burbuja es de una versión que no la puede recibir.
    pub no_pueden: Vec<Id>,
}
/// Una cápsula que me comparten. Es solo su ficha: la cápsula llega con [`Orden::MirarOferta`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Oferta {
    pub de: Id,
    pub id: String,
    pub nombre: String,
    pub version: String,
    /// Tengo una con ese mismo id que no es igual: instalarla la reemplaza.
    pub tengo_otra: bool,
    /// Dije «Ahora no»: ya no se pregunta, pero sigue a la mano en «Cómo jugar».
    pub apartada: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Entrada {
    /// Siguiendo los pasos dentro del juego.
    #[default]
    PorPasos,
    /// Al abrir el juego ya está en la partida: la cápsula instalada en esta PC le dice la dirección.
    Directa,
    /// Sería directa, pero esa cápsula no está instalada en esta PC.
    FaltaCapsula,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paso {
    pub texto: String,
    /// Algo que conviene copiar, como la dirección del anfitrión.
    pub copiar: Option<String>,
    /// Es para cuando Burbuja no pudo hacerlo sola.
    pub a_mano: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EstadoServidor {
    Encendiendo,
    Listo,
    Cayo,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problema {
    pub codigo: Codigo,
    /// Un nombre o detalle corto para completar la frase. Nunca una IP.
    pub dato: Option<String>,
}
impl Problema {
    pub fn nuevo(codigo: Codigo) -> Self {
        Problema { codigo, dato: None }
    }
    pub fn con(codigo: Codigo, dato: impl Into<String>) -> Self {
        Problema {
            codigo,
            dato: Some(dato.into()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Codigo {
    SinInternet,
    NumeroMalEscrito,
    EnlaceNoSirve,
    EresTu,
    YaSonAmigos,
    AmigoDormido,
    SalaCerrada,
    SalaLlena,
    NoTeDejaronPasar,
    /// Dijo varias cosas muy seguidas.
    EsperaUnPoco,
    TeSacaron,
    VersionDistinta,
    /// Dijo que no al permiso del sistema.
    PermisoNegado,
    /// Dijo que no al permiso para quitar lo que dejó un corte.
    RestosSeQuedan,
    TarjetaFallo,
    /// La red de su casa usa los mismos números que la de la burbuja.
    RedChoca,
    NoHayCamino,
    NombreVacio,
    FotoNoSirve,
    JuegoNoEsta,
    JuegoNoAbrio,
    /// El juego pidió permiso al abrir y se le dijo que no.
    JuegoSinPermiso,
    /// Quise alojar la partida y alguien llegó antes: `dato` dice quién.
    YaAlojan,
    /// La alojaba, y mi juego no se ha visto abierto en un minuto: ya puede alojar otra persona.
    JuegoTarda,
    /// El archivo de mi juego no está, no se puede leer o no es de los que abre el emulador.
    ArchivoNoSirve,
    /// La partida no empezó: `dato` dice a quién le falta algo, o quién ya no está.
    NoEmpezo,
    /// Yo estaba en su partida, y quien la alojaba la cerró o se cayó: `dato` dice quién.
    CerroLaPartida,
    /// Yo estaba en su partida, y se cortó la conexión: `dato` dice con quién.
    SeCortoLaPartida,
    /// El archivo que elegí no es del juego que se va a jugar.
    OtroJuego,
    CapsulaNoSirve,
    /// No cabe en un mensaje: no se puede compartir.
    CapsulaPesada,
    CapsulaFallo,
    PuenteNoSirve,
    /// El disco no deja guardar (lleno, sin permiso). Se sigue intentando.
    NoSeGuarda,
    /// Algo que no debería pasar. `dato` lleva el detalle técnico.
    Interno,
}

/// Lo que ocurre en un instante. Solo para animar, sonar y avisar: todo lo que dura está en [`Estado`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Suceso {
    Desperto(Id),
    SolicitudDe(Id),
    AmigoNuevo(Id),
    InvitacionDe(Id),
    Toco(Id),
    /// Llegó estando yo dentro. Quienes ya estaban cuando entré no se anuncian.
    Entro(Id),
    /// Se fue y yo sigo dentro. Al terminar la sala solo hay un [`Suceso::Revento`].
    Salio(Id),
    /// Alguien dijo algo. No se guarda en ningún lado.
    Dijo {
        de: Id,
        texto: String,
    },
    /// La sala terminó.
    Revento {
        por: Option<Codigo>,
    },
    /// Empieza la partida.
    AJugar,
    /// Alguien empezó a alojar la partida; puedo ser yo. Va justo antes de su [`Suceso::AJugar`]. Si ya alojaba cuando entré, no
    /// se anuncia.
    Aloja(Id),
    /// Me comparten una cápsula: está en [`Sala::oferta`].
    Comparte(Id),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Orden {
    // --- Yo ---
    PonerNombre(String),
    PonerFigura(#[serde(with = "crate::foto::figura_texto")] Figura),
    /// Lee la imagen, la recorta cuadrada y la achica. No guarda la original.
    PonerFoto(PathBuf),
    Ajustar(Ajustes),
    OlvidarProblema,
    // --- Amigos ---
    /// Un número, un enlace de amistad o un enlace de sala, tal como lo pegó la persona.
    AbrirEnlace(String),
    ContestarSolicitud {
        de: Id,
        acepta: bool,
    },
    CancelarEnviada(String),
    QuitarAmigo(Id),
    // --- Sala ---
    AbrirSala,
    Invitar(Id),
    /// Entrar a la burbuja de un amigo. Si no me invitó, toca y espera.
    Entrar(Id),
    RechazarInvitacion(Id),
    ContestarToque {
        de: Id,
        pasa: bool,
    },
    /// El enlace anterior deja de servir.
    RenovarEnlace,
    Sacar(Id),
    Salir,
    /// Volver a pedir la tarjeta de red.
    ReintentarTarjeta,
    Listo(bool),
    Decir(String),
    // --- Juegos ---
    BuscarJuegos,
    /// Un acceso directo puede traer argumentos que escribió otra persona. La primera vez va sin `linea`: si los trae, no se
    /// guarda nada y se contesta `Argumentos`. Repetirla con esa misma `linea` es decir que sí.
    AgregarJuego {
        programa: PathBuf,
        nombre: Option<String>,
        linea: Option<String>,
    },
    /// El de mi lista con ese `id`, puesto a mano, ahora está en ese archivo, aunque se llame distinto. Contesta como `AgregarJuego`: su `id`
    /// es otro, y lo demás sigue igual.
    MoverJuego {
        id: String,
        programa: PathBuf,
        linea: Option<String>,
    },
    /// Mira si los puestos a mano siguen en su sitio. Contesta enseguida: lo que resulte sale en [`Juego::falta`], y si uno falta y hay otro
    /// igual que sí está, quedan en uno.
    RevisarJuegos,
    OlvidarJuego(String),
    /// Proponer un juego de mi lista a la sala (anfitrión), o decir cuál de los míos es el de la sala (invitado).
    ElegirJuego(String),
    QuitarJuego,
    /// Abre el mío, para entrar a la partida de quien aloja. Si nadie aloja y yo abrí la burbuja, es [`Orden::Alojar`].
    Jugar,
    /// Pide alojar la partida y, si me toca, abre el mío como anfitrión. Si alguien llegó antes no se abre nada:
    /// [`Codigo::YaAlojan`].
    Alojar,
    // --- Con el piloto ([`Sala::piloto`]) ---
    /// El archivo de mi juego para el emulador de la sala. Se recuerda, y no sale de esta PC. No abre nada: después va `Alojar` o `Jugar`.
    ElegirArchivo(PathBuf),
    /// Empieza el juego, o empieza otra vez. Solo quien aloja. `vistos`: el [`EnPartida::nombre`] de cada quien que la persona ve en la
    /// sala, contándose. Si alguno ya no está, no empieza: [`Codigo::NoEmpezo`].
    Empezar {
        vistos: Vec<String>,
    },
    /// Suelta lo que Burbuja esté haciendo en mi emulador, sin cerrarlo. Si estaba abriendo la sala, ya no alojo.
    Detener,
    // --- Escudo ---
    Puerta {
        puerto: u16,
        udp: bool,
        abierta: bool,
    },
    /// «Dejarlo pasar»: la sala alcanza ese programa, cerrado por [`Motivo::Antes`], en todos sus puertos, también en los que
    /// abra después. `programa` es el de [`Puerta::programa`]. Vale para esta sala.
    PasarPrograma {
        programa: String,
    },
    /// Manda un saludo a toda la red virtual y cuenta quién lo oyó.
    ProbarRed,
    /// Pide permiso al sistema y quita lo que dejó un corte. Solo sin sala.
    LimpiarRestos,
    // --- Cápsulas ---
    /// Lee el archivo sin instalarlo, para enseñar qué pide.
    MirarCapsula(PathBuf),
    /// Instala exactamente la que enseñó `MirarCapsula`, aunque el archivo haya cambiado mientras la persona leía.
    InstalarCapsula(PathBuf),
    QuitarCapsula(String),
    /// Arma la orden que correría con ese archivo, para enseñarla. No abre nada.
    MirarPrograma {
        id: String,
        programa: PathBuf,
    },
    /// Usarla en mi sala. `programa`: el archivo que la persona eligió, si la cápsula lo pide; mandarlo es decir que sí a la
    /// orden que enseñó `MirarPrograma`, y queda recordado. Sin él se usa el recordado.
    UsarCapsula {
        id: String,
        programa: Option<PathBuf>,
    },
    SoltarCapsula,
    /// Le ofrece a todos la de mi sala, y también a quien entre después. Nadie la recibe hasta que la quiera ver.
    CompartirCapsula,
    /// Trae la de [`Sala::oferta`] sin instalarla, para enseñar qué pide. Tarda lo que tarde en llegar.
    MirarOferta,
    /// Instala exactamente la que enseñó `MirarOferta`.
    InstalarOferta,
    /// «Ahora no»: en esta burbuja ya no se pregunta por ella.
    RechazarOferta,
}

/// Un juego mío en el que se usaría sola una cápsula que todavía no instalo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParaJuego {
    pub juego: String,
    /// El nombre de la que hoy se usa con él, si es otra: le quitaría el lugar.
    pub quita: Option<String>,
}

/// Lo que devuelve una orden que salió bien.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Respuesta {
    Hecho,
    /// De `MirarCapsula` y de `MirarOferta`.
    Capsula {
        capsula: Capsula,
        /// Es, archivo por archivo, la que ya está instalada.
        ya_la_tengo: bool,
        /// En cuáles de mis juegos se usaría sola si la instalo.
        juegos: Vec<ParaJuego>,
    },
    /// De `MirarPrograma`: la orden exacta, como se escribiría en una terminal.
    Programa {
        orden: String,
    },
    /// De `AgregarJuego` y de `MoverJuego`: cuál de mis juegos es, nuevo o que ya estaba.
    Agregado(String),
    /// De los mismos: el acceso directo trae estos argumentos y todavía no se guardó nada.
    Argumentos {
        linea: String,
    },
    /// De `ProbarRed`: quiénes oyeron el saludo.
    Oyeron(Vec<Id>),
}
pub type Resultado = Result<Respuesta, Problema>;

/// El motor de verdad, o el de mentira que se usa para dibujar, grabar videos y probar la pantalla.
pub trait Motor: Send + Sync {
    /// La última foto. No bloquea.
    fn estado(&self) -> Arc<Estado>;
    /// Encola una orden y vuelve enseguida. El resultado llega por el canal; si no interesa, se ignora.
    fn mandar(&self, orden: Orden) -> std::sync::mpsc::Receiver<Resultado>;
    /// Sucesos desde la última vez que se preguntó, en orden.
    fn sucesos(&self) -> Vec<Suceso>;
    /// Archivo de la imagen de una persona, si ya se tiene. `None` para las figuras y mientras se recibe.
    fn imagen(&self, foto: &Foto) -> Option<PathBuf>;
    /// Se llama desde cualquier hilo cada vez que cambia el estado o hay un suceso, para despertar a la pantalla.
    fn al_cambiar(&self, aviso: Arc<dyn Fn() + Send + Sync>);
    /// Sale de la sala, quita la tarjeta de red y cierra las conexiones. Espera a terminar, con un límite corto.
    fn apagar(&self);
}
