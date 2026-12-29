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
    OlvidarJuego(String),
    /// Proponer un juego de mi lista a la sala (anfitrión), o decir cuál de los míos es el de la sala (invitado).
    ElegirJuego(String),
    QuitarJuego,
    /// Abre el mío, para entrar a la partida de quien aloja. Si nadie aloja y yo abrí la burbuja, es [`Orden::Alojar`].
    Jugar,
    /// Pide alojar la partida y, si me toca, abre el mío como anfitrión. Si alguien llegó antes no se abre nada:
    /// [`Codigo::YaAlojan`].
    Alojar,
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
    /// De `AgregarJuego`: cuál de mis juegos es, nuevo o que ya estaba.
    Agregado(String),
    /// De `AgregarJuego`: el acceso directo trae estos argumentos y todavía no se guardó nada.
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
