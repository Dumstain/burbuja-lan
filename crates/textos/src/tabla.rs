//! La tabla de frases: cada una con su español y su inglés juntos, para que no pueda faltar ninguno.
use crate::Lengua;

macro_rules! frases {
    (
        fijas { $($campo:ident: $es:literal, $en:literal;)* }
        con_huecos { $($metodo:ident($($hueco:ident: $tipo:ty),+): $con_es:literal, $con_en:literal;)* }
    ) => {
        /// Las frases de un idioma. Se consigue con [`crate::para`].
        pub struct Frases {
            pub lengua: Lengua,
            $(pub $campo: &'static str,)*
        }

        pub(crate) static ES: Frases = Frases { lengua: Lengua::Es, $($campo: $es,)* };
        pub(crate) static EN: Frases = Frases { lengua: Lengua::En, $($campo: $en,)* };

        impl Frases {
            $(
                pub fn $metodo(&self, $($hueco: $tipo),+) -> String {
                    match self.lengua {
                        Lengua::Es => format!($con_es),
                        Lengua::En => format!($con_en),
                    }
                }
            )*

            /// Todas las frases con su nombre; los huecos se llenan con los valores de muestra.
            #[cfg(test)]
            pub(crate) fn todas(&self) -> Vec<(&'static str, String)> {
                use crate::pruebas::Muestra;
                vec![
                    $((stringify!($campo), self.$campo.to_string()),)*
                    $((stringify!($metodo), self.$metodo($(<$tipo>::muestra(stringify!($hueco))),+)),)*
                ]
            }
        }
    };
}

frases! {
    fijas {
        // Nacer
        nacer_pregunta: "¿Cómo te llaman tus amigos?", "What do your friends call you?";
        nacer_nombre: "Tu nombre", "Your name";
        nacer_foto: "Usar una foto", "Use a photo";
        empezar: "Empezar", "Start";
        menu_inicio: "Dejar Burbuja en el menú Inicio", "Keep Burbuja in the Start menu";
        menu_inicio_explicado:
            "Se copia a tus programas y los enlaces de tus amigos la abren. Puedes borrar el archivo que descargaste.",
            "It’s copied to your programs, and your friends’ links will open it. You can delete the file you downloaded.";
        // Lo enseña Windows si se apaga con Burbuja abierta
        guardando_lo_ultimo: "Guardando lo último", "Saving your latest changes";
        // Orilla de la casa
        casa_tu: "Tú", "You";
        abrir_burbuja: "Abrir mi burbuja", "Open my bubble";
        juegos: "Juegos", "Games";
        // Frase del techo
        conectando: "Conectando…", "Connecting…";
        sin_internet: "No hay internet. Revisa tu conexión.", "No internet. Check your connection.";
        sin_amigos: "Agrega a un amigo o abre tu burbuja.", "Add a friend or open your bubble.";
        nadie_abierto: "Nadie más tiene Burbuja abierta.", "Nobody else has Burbuja open.";
        // Detalle bajo cada persona
        en_su_burbuja: "En su burbuja", "In their bubble";
        durmiendo: "Durmiendo", "Asleep";
        le_falta_red: "Le falta activar la red", "Network not on yet";
        // Quien no ha dicho su nombre, mientras no se sepa su número
        alguien: "Alguien", "Someone";
        // Tarjetas de visita
        aceptar: "Aceptar", "Accept";
        ahora_no: "Ahora no", "Not now";
        entrar: "Entrar", "Join";
        dejar_pasar: "Dejar pasar", "Let in";
        ver: "Ver", "View";
        // Agregar a un amigo
        agregar_titulo: "Agregar a un amigo", "Add a friend";
        tu_numero: "Tu número", "Your number";
        copiar_numero: "Copiar número", "Copy number";
        copiar_enlace: "Copiar enlace", "Copy link";
        su_numero_o_enlace: "Su número o su enlace", "Their number or link";
        agregar: "Agregar", "Add";
        buscando: "Buscando de quién es…", "Looking it up…";
        se_lo_diremos: "Se lo diremos cuando abra Burbuja.", "We’ll tell them when they open Burbuja.";
        ya_lo_tiene: "Ya lo tiene en su pantalla.", "It’s on their screen.";
        nadie_con_numero: "Nadie ha usado ese número hace poco. Pídele que abra Burbuja.", "Nobody has used that number lately. Ask them to open Burbuja.";
        numero_estorbado: "Alguien está estorbando ese número. Pídele su enlace.", "Someone is interfering with that number. Ask for their link.";
        nombre_repetido: "Ya tienes a otra persona con ese nombre.", "You already have someone with that name.";
        // Primera vez
        antes_de_empezar: "Antes de tu primera burbuja", "Before your first bubble";
        confianza_titulo: "Solo con gente de confianza.", "Only with people you trust.";
        confianza_texto:
            "Las computadoras se conectan directo: por eso es rápido. Tu dirección de internet (IP) no es pública y Burbuja no la enseña, pero quienes entran contigo podrían averiguarla. Lo delicado de tu PC queda cerrado.",
            "Computers connect directly: that’s why it’s fast. Your internet address (IP) isn’t public and Burbuja never shows it, but the people in your bubble could find it out. The sensitive parts of your PC stay closed.";
        permiso_windows_titulo: "Windows te va a pedir permiso.", "Windows will ask for permission.";
        permiso_windows_texto:
            "Es para crear la tarjeta de red de la sala y dejarla pasar por el firewall. Las dos cosas se van al salir. Di que Sí.",
            "It’s to create the room’s network adapter and let it through the firewall. Both go away when you leave. Choose Yes.";
        permiso_linux_titulo: "Te va a pedir tu contraseña.", "You’ll be asked for your password.";
        permiso_linux_texto:
            "Es para crear la tarjeta de red de la sala y dejarla pasar por el firewall. Las dos cosas se van al salir.",
            "It’s to create the room’s network adapter and let it through the firewall. Both go away when you leave.";
        entendido: "Entendido", "Got it";
        // Un enlace que llegó desde fuera: se pregunta antes de hacer nada
        enlace_burbuja_titulo: "¿Entrar a esta burbuja?", "Join this bubble?";
        enlace_burbuja_texto:
            "Quienes están adentro podrían averiguar tu dirección de internet. Entra solo si conoces a quien te mandó el enlace.",
            "The people inside could find out your internet address. Join only if you know who sent you the link.";
        saldras_de_la_burbuja: "Vas a salir de la burbuja en la que estás.", "You’ll leave the bubble you’re in.";
        se_cerrara_tu_burbuja: "Se va a cerrar tu burbuja.", "Your bubble will close.";
        no_es_de_tus_amigos: "No es de tus amigos.", "Not one of your friends.";
        enlace_amistad_titulo: "¿Agregar a esta persona?", "Add this person?";
        enlace_amistad_texto:
            "Le va a llegar tu nombre y podrá invitarte a su burbuja.",
            "They’ll get your name and can invite you to their bubble.";
        // Salir de la mía con gente adentro
        cerrar_mi_burbuja: "Cerrar mi burbuja", "Close my bubble";
        cerrar_burbuja_titulo: "¿Cerrar tu burbuja?", "Close your bubble?";
        quedarme: "Quedarme", "Stay";
        // Acerca de
        codigo_github: "Código en GitHub", "Code on GitHub";
        licencias: "Licencias", "Licenses";
        // Fases de la sala
        inflando: "Inflando tu burbuja…", "Inflating your bubble…";
        pidiendo_permiso_windows: "Windows te está pidiendo permiso. Di que Sí.", "Windows is asking for permission. Choose Yes.";
        pidiendo_permiso_linux: "Escribe tu contraseña para crear la red.", "Type your password to create the network.";
        sala_lista: "Tu burbuja está lista. Invita a alguien.", "Your bubble is ready. Invite someone.";
        misma_red: "Están en la misma red.", "You’re all on the same network.";
        misma_red_oculta:
            "Están en la misma red. Tu conexión está oculta y a veces va más lenta.",
            "You share a network. Your connection is hidden, so it’s sometimes slower.";
        // Solo cuando nadie se ve con nadie: si alguien sí, se dice quién falta
        no_se_ven: "Los juegos todavía no se ven entre sí.", "Games can’t see each other yet.";
        reconectando: "Se cortó la conexión. Volviendo…", "Connection lost. Getting back…";
        // Orilla de la sala
        salir: "Salir", "Leave";
        escudo: "Escudo", "Shield";
        elegir_juego: "Elegir juego", "Choose a game";
        esperando_juego: "Esperando el juego", "Waiting for the game";
        estoy_listo: "Estoy listo", "I’m ready";
        listo: "Listo", "Ready";
        alojar: "Alojar", "Host";
        // Van bajo «Alojar»
        alojar_explicado:
            "Quien aloja crea la partida y los demás entran.",
            "Whoever hosts creates the match; everyone else joins them.";
        // Va bajo `jugando_a`: con algunas cápsulas se es anfitrión desde que se abre el juego
        cierra_para_alojar: "Para alojar, cierra primero tu juego.", "To host, close your game first.";
        // Lo mismo sin el nombre del juego o de la persona, si no cabe
        creando_corto: "Creando la partida…", "Setting up the match…";
        abrir_corto: "Abrir", "Open";
        jugando_corto: "Jugando", "Playing";
        donde_esta_corto: "¿Dónde está?", "Where is it?";
        activar_red: "Activar la red", "Turn on the network";
        abriendo: "Abriendo…", "Opening…";
        entrar_a_la_partida: "Entrar a la partida", "Join the match";
        // La marca de quien aloja, para lectores de pantalla y en su hoja
        aloja_la_partida: "Aloja la partida", "Hosting the match";
        // Con el emulador que maneja Burbuja: el botón grande y su botón chico
        empezar_otra_vez: "Empezar otra vez", "Start again";
        empezando: "Empezando…", "Starting…";
        entrando_corto: "Entrando a la partida…", "Joining the match…";
        esperando_corto: "Ya estás dentro", "You’re in";
        elegir_mi_juego: "Elegir mi juego", "Choose my game";
        volver_a_intentar: "Volver a intentar", "Try again";
        detener: "Detener", "Stop";
        elegir_otro: "Elegir otro", "Choose another";
        pasos_a_mano: "Pasos a mano", "Steps by hand";
        // El título de la ventana para elegir el archivo
        cual_es_tu_juego: "¿Cuál es tu juego?", "Which one is your game?";
        primero_tu_juego:
            "Primero te va a preguntar cuál es tu juego.",
            "First it will ask which one is your game.";
        // Van bajo el botón grande
        falta_alguien: "Falta que entre alguien más.", "Someone else needs to join.";
        si_es_de_administrador:
            "Si lo abres como administrador, quítale esa opción.",
            "If you run it as administrator, turn that off.";
        ya_empezaron: "Ya empezaron. Puedes entrar cuando terminen.", "They’ve already started. You can join when they finish.";
        misma_version: "Para jugar tienen que traer la misma.", "You both need the same one to play.";
        comparando_el_tuyo: "Comparando tu juego…", "Comparing your game…";
        te_falta_el_juego: "Te falta el juego de esta partida.", "You don’t have the game for this match.";
        tu_otra_region: "Tu juego es de otra región.", "Your game is from another region.";
        tu_otra_edicion: "Tu juego es de otra edición.", "Your game is a different edition.";
        tu_otro_disco: "Tu juego es otro disco.", "Your game is a different disc.";
        tu_otro_archivo: "Tu archivo no es igual al de los demás.", "Your file doesn’t match everyone else’s.";
        // Lo mismo, bajo el nombre de cada quien
        falta_que_entre: "Falta que entre", "Not in yet";
        ya_entro: "Ya entró", "Already in";
        comparando: "Comparando…", "Comparing…";
        su_juego_no_se_sabe: "Juego: no se sabe", "Game: can’t tell";
        sin_el_juego: "Le falta el juego", "Missing the game";
        otra_region: "Juego de otra región", "Game from another region";
        otra_edicion: "Juego de otra edición", "Different edition";
        otro_disco: "Trae otro disco", "Different disc";
        archivo_distinto: "Su archivo es distinto", "Their file is different";
        // La hoja de la partida
        tu_juego: "Tu juego", "Your game";
        sin_elegir: "Todavía no lo eliges", "Not chosen yet";
        // Invitar
        invitar: "Invitar", "Invite";
        copiar_invitacion: "Copiar invitación", "Copy invite";
        enlace_explicado:
            "Quien tenga este enlace entra sin tocar, mientras tu burbuja siga abierta.",
            "Anyone with this link gets in without knocking while your bubble is open.";
        cambiar_enlace: "Cambiar enlace", "Change link";
        invitado: "Invitado", "Invited";
        // Hoja de una persona
        sin_conexion: "Sin conexión", "Not connected";
        // Van bajo `por_faro`
        faro_por_mi: "Porque en esta burbuja tu conexión está en Oculta.", "Because your connection is on Hidden in this bubble.";
        faro_por_su: "Porque su conexión está en Oculta.", "Because their connection is on Hidden.";
        faro_por_los_dos: "Porque tu conexión y la suya están en Oculta.", "Because your connection and theirs are on Hidden.";
        faro_por_modem: "No se pudo ir directo: suele ser por un módem.", "No direct path: it’s usually a router.";
        faro_por_rapido: "Por el faro llegan más rápido.", "The lighthouse is quicker for you two.";
        pidele_red: "Pídele que toque Activar la red.", "Ask them to choose Turn on the network.";
        su_direccion: "Su dirección aquí", "Their address here";
        su_numero: "Su número", "Their number";
        copiar: "Copiar", "Copy";
        agregar_como_amigo: "Agregar como amigo", "Add as friend";
        sacar: "Sacar de la burbuja", "Remove from bubble";
        invitar_a_mi_burbuja: "Invitar a mi burbuja", "Invite to my bubble";
        pedir_entrar: "Pedir entrar", "Ask to join";
        quitar_amigo: "Quitar amigo", "Remove friend";
        // Va bajo la pregunta de `quitar_amigo_titulo`
        quitar_amigo_texto:
            "No se le avisa. Para volver a ser amigos tendrás que agregar su número otra vez.",
            "They won’t be told. To be friends again, you’ll have to add their number again.";
        // Juegos
        tus_juegos: "Tus juegos", "Your games";
        capsulas: "Cápsulas", "Capsules";
        agregar_juego: "Agregar un juego", "Add a game";
        buscar: "Buscar", "Search";
        // De los juegos y de las cápsulas
        nada_con_ese_nombre: "No hay nada con ese nombre.", "Nothing with that name.";
        sin_juegos:
            "No encontré juegos instalados. Agrega uno y elige su programa.",
            "No installed games found. Add one by choosing its program.";
        no_lo_encuentro: "No lo encuentro", "Can’t find it";
        no_esta_donde_estaba:
            "No está donde estaba. Si lo moviste, dime dónde quedó.",
            "It’s not where it was. If you moved it, show me where it is.";
        buscarlo: "Buscarlo", "Find it";
        cambiar_de_lugar: "Cambiar de lugar", "Change location";
        es_este: "Es este", "It’s this one";
        quitar_de_la_lista: "Quitar de la lista", "Remove from the list";
        no_se_borra_nada: "No se borra nada de tu PC.", "Nothing gets deleted.";
        atajo_titulo: "Este acceso directo trae instrucciones", "This shortcut brings its own options";
        atajo_texto:
            "Abre el juego con esto de más. Agrégalo solo si sabes quién lo hizo.",
            "It opens the game with these extras. Add it only if you know who made it.";
        archivo_ajeno:
            "Ese archivo no es un juego, una cápsula ni una foto.",
            "That file isn’t a game, a capsule or a picture.";
        // Cápsulas
        instalar_capsula: "Instalar una cápsula", "Install a capsule";
        // Va bajo la pregunta de `quitar_capsula_titulo`
        quitar_capsula_texto:
            "Para volver a usarla necesitarás su archivo.",
            "You’ll need its file to use it again.";
        usar_capsula: "Usar en mi burbuja", "Use in my bubble";
        quitar: "Quitar", "Remove";
        // Lo que se lee bajo cada una
        en_tu_burbuja: "En tu burbuja", "In your bubble";
        en_esta_burbuja: "En esta burbuja", "In this bubble";
        falta_el_juego: "Falta el juego", "Needs the game";
        sin_escribir: "Sin escribir nada", "No typing";
        // Cuando no hay ninguna
        sin_capsulas_titulo: "Una cápsula le enseña un juego a Burbuja", "A capsule teaches Burbuja a game";
        sin_capsulas:
            "Adentro van los pasos, o cómo abrirlo para que tus amigos entren contigo sin escribir nada. Las hace la comunidad. Casi ningún juego con LAN la necesita.",
            "Inside go the steps, or how to open it so your friends join you without typing anything. The community makes them. Most LAN games don’t need one.";
        o_suelta_aqui: "o suelta aquí un archivo .burbuja", "or drop a .burbuja file here";
        // Una de cerca, y un juego también
        volver: "Volver", "Back";
        entran_sin_escribir: "Tus amigos entran sin escribir nada", "Friends join without typing";
        entras_sin_escribir: "Entras sin escribir nada", "You join without typing";
        paso_a_paso: "Te lleva paso a paso", "Walks you through it";
        no_encontre_el_juego:
            "No encontré este juego en tu PC. Si lo tienes, agrégalo.",
            "I couldn’t find this game on your PC. If you have it, add it.";
        agregar_el_juego: "Agregar el juego", "Add the game";
        usarla_igual: "Usarla de todos modos", "Use it anyway";
        abrir_con_ella: "Abrir mi burbuja con ella", "Open my bubble with it";
        ver_los_pasos: "Ver los pasos", "See the steps";
        quitar_de_esta_pc: "Quitar de esta PC", "Remove from PC";
        // Mientras alguien trae un archivo arrastrando
        sueltala: "Suéltala y la miramos por dentro", "Drop it and we’ll look inside";
        sueltalas: "Suéltalas y las miramos una por una", "Drop them and we’ll look at them one by one";
        todavia_nada: "Todavía no se instala nada.", "Nothing gets installed yet.";
        // Sigue a la anterior en el mismo renglón
        primero_ves:
            "Primero ves quién la hizo y qué podrá hacer en tu PC, y tú decides.",
            "First you see who made it and what it could do on your PC, and you decide.";
        // Instalar una cápsula
        solo_instrucciones: "Solo trae instrucciones. No corre nada.", "It only brings instructions. Nothing runs.";
        servidor_encerrado: "Enciende un servidor encerrado en tu PC", "Runs a sealed server on your PC";
        programa_con_permisos: "Abre un programa con tus permisos", "Opens a program with your permissions";
        // La que no corre nada, pero le dice algo a tu juego al abrirlo
        cambia_como_abre: "Cambia cómo se abre tu juego", "Changes how your game opens";
        // Lo que podrá hacer: una de estas dos y, seguido, lo demás
        puede: "Puede", "Can";
        no_puede: "No puede", "Can’t";
        leer_archivos: "leer tus archivos.", "read your files.";
        cambiar_archivos: "leer y cambiar tus archivos.", "read and change your files.";
        salir_a_internet: "salir a internet.", "reach the internet.";
        solo_mientras: "Solo corre mientras la uses.", "It only runs while you use it.";
        la_primera_vez: "La primera vez verás la orden exacta.", "The first time, you’ll see the exact command.";
        ver_lo_que_hara: "Ver todo lo que podrá hacer", "See everything it could do";
        de_confianza: "Solo acéptala de alguien de confianza.", "Only accept it from someone you trust.";
        // Lo que Burbuja pone sola en la orden con que se abre el juego
        hueco_ip_anfitrion: "IP de quien aloja", "the host’s IP";
        hueco_mi_ip: "tu IP", "your IP";
        hueco_mi_nombre: "tu nombre", "your name";
        hueco_anfitrion: "nombre de quien aloja", "the host’s name";
        hueco_red: "red de tu burbuja", "your bubble’s network";
        abre_asi: "Abre el juego así:", "Opens the game like this:";
        lo_abre_asi: "Lo abre así:", "It opens it like this:";
        instalar: "Instalar", "Install";
        ya_la_tienes: "Ya la tienes.", "You already have it.";
        // Compartir la cápsula de mi burbuja
        compartir_con_todos: "Compartir con todos", "Share with everyone";
        compartida:
            "Compartida. También le llega a quien entre después.",
            "Shared. Anyone who joins later gets it too.";
        todos_la_tienen: "Ya la tienen todos.", "Everyone already has it.";
        nadie_la_tiene: "Todavía no la tiene nadie.", "Nobody has it yet.";
        // Lo que dice de cada cara un lector de pantalla, después de su nombre
        ya_la_tiene: "ya la tiene", "already has it";
        no_la_tiene: "le falta", "doesn’t have it";
        falta_que_acepte: "falta que acepte", "waiting for them to accept";
        // Encender el programa de una cápsula
        se_va_a_correr: "Se va a correr exactamente esto:", "This is exactly what will run:";
        programa_permisos:
            "Va a tener los mismos permisos que tú. Se cierra al salir de la burbuja.",
            "It will have the same permissions as you. It closes when you leave the bubble.";
        encender: "Encender", "Start";
        otro_archivo: "Elegir otro archivo", "Choose another file";
        // Cómo jugar
        si_alojas_tu:
            "Todavía nadie aloja. Si alojas tú, se hace así:",
            "Nobody is hosting yet. If you host, do this:";
        servidor_encendiendo: "Servidor encendiendo…", "Server starting…";
        servidor_listo: "Servidor listo", "Server ready";
        servidor_cayo: "El servidor se cayó", "The server crashed";
        volver_a_encender: "Volver a encender", "Start again";
        dice_el_servidor: "Lo que dice el servidor", "What the server says";
        soltar_de_burbuja: "Quitar de la burbuja", "Take out of the bubble";
        cambiar_juego: "Cambiar de juego", "Change the game";
        no_es_programa: "No es este programa", "That’s not the right program";
        // Escudo
        solo_se_llega: "Desde esta burbuja solo se puede llegar a:", "From this bubble, people can only reach:";
        nada_a_la_vista: "Nada de tu PC está a la vista.", "Nothing on your PC is in sight.";
        siempre_cerrado:
            "Siempre cerrado: archivos compartidos, escritorio remoto y servicios del sistema.",
            "Always closed: shared files, remote desktop and system services.";
        cerrado_al_entrar:
            "Lo de arriba ya estaba abierto cuando entraste: sigue cerrado hasta que tú lo abras.",
            "What’s above was already open when you came in: it stays closed until you open it.";
        dejar_pasar_programa: "Dejarlo pasar", "Let it through";
        un_intento: "1 intento detenido", "1 attempt stopped";
        probar_red: "Probar la red", "Test the network";
        nadie_oyo:
            "Nadie te oyó. Revisa que los demás tengan la red activada.",
            "Nobody heard you. Check that the others turned on the network.";
        // Tú
        tu_nombre: "Tu nombre", "Your name";
        sonidos: "Sonidos", "Sounds";
        ambiente: "Mar de fondo", "Sea in the background";
        luz: "Luz", "Light";
        auto: "Auto", "Auto";
        dia: "Día", "Day";
        noche: "Noche", "Night";
        idioma: "Idioma", "Language";
        conexion: "Conexión", "Connection";
        rapida: "Rápida", "Fast";
        // El costo va en el nombre: se lee antes de elegirla
        oculta: "Oculta, a veces más lenta", "Hidden, sometimes slower";
        rapida_explicada:
            "Burbuja busca sola el camino que menos tarda: directo entre ustedes o por un faro. Tu dirección de internet (IP) no es pública: solo quienes estén en tu burbuja podrían averiguarla.",
            "Burbuja finds the quickest path on its own: direct between you or through a lighthouse. Your internet address (IP) isn’t public: only the people in your bubble could find it out.";
        oculta_explicada:
            "En tu burbuja nadie puede averiguar tu dirección (IP). Todo pasa por un faro, una computadora de internet, y Burbuja usa el que les quede mejor: a veces tarda casi lo mismo que Rápida y a veces más.",
            "Nobody in your bubble can find out your address (IP). Everything goes through a lighthouse, a computer on the internet, and Burbuja uses the one that suits you both best: sometimes it’s almost as quick as Fast, and sometimes slower.";
        ocultar_ip_despues:
            "Vale desde tu próxima burbuja: quienes están aquí ya pueden ver tu conexión.",
            "It applies from your next bubble: the people here can already see your connection.";
        avisar_versiones: "Avisarme de versiones nuevas", "Tell me about new versions";
        avisar_versiones_explicado:
            "Una vez al día, Burbuja le pregunta a GitHub si hay una.",
            "Once a day, Burbuja asks GitHub if there is one.";
        rapida_despues:
            "Vale desde tu próxima burbuja: en esta tu conexión sigue oculta.",
            "It applies from your next bubble: in this one your connection stays hidden.";
        mas_ajustes: "Más ajustes", "More settings";
        calidad: "Calidad de imagen", "Image quality";
        alta: "Alta", "High";
        media: "Media", "Medium";
        baja: "Baja", "Low";
        faro_propio: "Faro propio", "Your own lighthouse";
        puerto_fijo: "Puerto fijo", "Fixed port";
        copia_vieja: "Esta Burbuja es más nueva que la de tu menú Inicio.", "This Burbuja is newer than the one in your Start menu.";
        actualizar_copia: "Actualizarla", "Update it";
        // Se publicó una más nueva
        hay_version: "Hay una versión nueva de Burbuja.", "There’s a new version of Burbuja.";
        actualizar: "Actualizar", "Update";
        abriendo_la_nueva: "Abriendo la versión nueva…", "Opening the new version…";
        no_se_actualizo: "No se pudo actualizar.", "Couldn’t update.";
        abrir_la_pagina: "Abrir la página", "Open the website";
        ya_esta_lista: "La versión nueva ya está lista.", "The new version is ready.";
        // La que ya estaba abierta no contesta. Lo enseña el sistema, con su botón de siempre
        abierta_sin_contestar:
            "Burbuja ya está abierta, pero no contesta. Ciérrala y toca Aceptar para abrirla otra vez.",
            "Burbuja is already open, but it isn’t responding. Close it, then click OK to open it again.";
        // Con esta abierta, alguien abrió una más nueva
        version_nueva: "Abriste una versión más nueva.", "You opened a newer version.";
        pasar_a_ella: "¿Cerrar esta y pasar a ella?", "Close this one and switch to it?";
        cerrar_y_pasar: "Cerrar y pasar", "Close and switch";
        quitar_burbuja: "Quitar Burbuja de esta PC", "Remove Burbuja from this PC";
        quitar_explicado:
            "Se va de tus programas y del menú Inicio. Tu perfil y tus amigos se quedan guardados por si vuelves.",
            "It leaves your programs and the Start menu. Your profile and friends stay saved in case you come back.";
        quitar_con_perfil:
            "Se va de tus programas y del menú Inicio, junto con tu perfil y tus amigos.",
            "It leaves your programs and the Start menu, along with your profile and friends.";
        // Sin copia instalada, pero con algo que quedó
        quitar_lo_que_quedo:
            "Se quita lo que Burbuja dejó en esta PC. Tu perfil y tus amigos se quedan guardados por si vuelves.",
            "What Burbuja left on this PC goes away. Your profile and friends stay saved in case you come back.";
        quitar_todo:
            "Se quita lo que Burbuja dejó en esta PC, junto con tu perfil y tus amigos.",
            "What Burbuja left on this PC goes away, along with your profile and friends.";
        quitar_pide_permiso:
            "Windows te pedirá permiso para quitar también su tarjeta de red. Si dices que no, se queda sin usarse.",
            "Windows will ask for permission to remove its network adapter too. If you say no, it stays there, unused.";
        borrar_tambien: "Borrar también mi perfil y mis amigos", "Also delete my profile and friends";
        borrar_perfil_aviso:
            "No se puede deshacer: si vuelves, tendrás otro número.",
            "This can’t be undone: if you come back, you’ll have a different number.";
        // Borrar el perfil sin haber instalado
        borrar_perfil: "Borrar mi perfil y mis amigos", "Delete my profile and my friends";
        borrar_perfil_pregunta: "¿Borrar tu perfil y tus amigos?", "Delete your profile and your friends?";
        borrar_perfil_texto:
            "Se borran de esta PC y Burbuja se cierra.",
            "They’re deleted from this PC and Burbuja closes.";
        borrar: "Borrar", "Delete";
        // Lo que dejó un corte
        restos: "Burbuja se cerró de golpe y dejó su regla en el firewall.", "Burbuja closed unexpectedly and left its firewall rule behind.";
        quitar_restos: "Quitarla", "Remove it";
        // La 0.1.0 dejaba ir oculto sin decir que puede ser más lento
        vas_oculta:
            "Tu conexión está oculta. Si el juego se siente lento, prueba con Rápida.",
            "Your connection is hidden. If the game feels slow, try Fast.";
        pasar_a_rapida: "Pasar a rápida", "Switch to fast";
        // Decir y fin
        di_algo: "Di algo…", "Say something…";
        reventada: "La burbuja se reventó.", "The bubble popped.";
        // Campo de texto
        cortar: "Cortar", "Cut";
        pegar: "Pegar", "Paste";
        // Botones de la ventana, para lectores de pantalla, y nombres de cada idioma
        minimizar: "Minimizar", "Minimize";
        agrandar: "Agrandar", "Maximize";
        restaurar: "Restaurar", "Restore";
        cerrar: "Cerrar", "Close";
        nombre_es: "Español", "Español";
        nombre_en: "English", "English";
    }
    con_huecos {
        version(v: &str): "Versión {v}", "Version {v}";
        aqui_uno(nombre: &str): "{nombre} está aquí.", "{nombre} is here.";
        aqui_varios(n: u32): "{n} amigos están aquí.", "{n} friends are here.";
        burbuja_abierta(nombre: &str): "{nombre} tiene su burbuja abierta.", "{nombre}’s bubble is open.";
        jugando_a(juego: &str): "Jugando {juego}", "Playing {juego}";
        quiere_agregarte(nombre: &str): "{nombre} quiere agregarte", "{nombre} wants to add you";
        te_invita(nombre: &str): "{nombre} te invita a su burbuja", "{nombre} invites you to their bubble";
        quiere_entrar(nombre: &str): "{nombre} quiere entrar", "{nombre} wants to come in";
        tocaste(nombre: &str): "Tocaste la burbuja de {nombre}. Esperando…", "You knocked on {nombre}’s bubble. Waiting…";
        entrando(nombre: &str): "Entrando a la burbuja de {nombre}…", "Entering {nombre}’s bubble…";
        // Alguien se cayó y los demás siguen jugando
        se_perdio(nombre: &str): "Se perdió {nombre}. Volviendo…", "Lost {nombre}. Reconnecting…";
        se_perdieron(n: u32): "Se perdieron {n}. Volviendo…", "Lost {n} people. Reconnecting…";
        a_uno_le_falta_red(nombre: &str): "A {nombre} le falta activar la red.", "Waiting for {nombre} to turn on the network.";
        esperando_a(nombre: &str): "Esperando a {nombre}…", "Waiting for {nombre}…";
        donde_esta(juego: &str): "¿Dónde está {juego}?", "Where is {juego}?";
        abrir_juego(juego: &str): "Abrir {juego}", "Open {juego}";
        // Quien aloja ya está abriendo el suyo, y todavía no contesta
        creando(nombre: &str): "{nombre} está creando la partida…", "{nombre} is setting up the match…";
        entrar_con(nombre: &str): "Entrar a la partida de {nombre}", "Join {nombre}’s match";
        la_partida_es_de(nombre: &str): "La partida es de {nombre}.", "It’s {nombre}’s match.";
        cuando_la_cree(anfitrion: &str): "Cuando {anfitrion} ya la haya creado", "Once {anfitrion} has created it";
        // Con el emulador que maneja Burbuja
        abriendo_la_sala(programa: &str): "Abriendo la sala en {programa}…", "Opening the room in {programa}…";
        entrando_con(nombre: &str): "Entrando a la partida de {nombre}…", "Joining {nombre}’s match…";
        esperando_que_empiece(nombre: &str): "Esperando a que {nombre} empiece…", "Waiting for {nombre} to start…";
        tu_juego_es(archivo: &str): "Tu juego: {archivo}", "Your game: {archivo}";
        van_a_jugar(juego: &str): "Van a jugar {juego}.", "You’ll play {juego}.";
        estan_listos(a: u32, b: u32): "{a} de {b} listos.", "{a} of {b} ready.";
        tus_botones(n: u32):
            "Tus botones van a tardar unas {n} centésimas de segundo.",
            "Your buttons will lag about {n} hundredths of a second.";
        esta_mas_lejos(nombre: &str, programa: &str):
            "{nombre} está más lejos: cierra {programa} y vuelve a alojar.",
            "{nombre} is farther away: close {programa} and host again.";
        le_falta_el_juego(nombre: &str): "A {nombre} le falta el juego.", "{nombre} doesn’t have the game.";
        trae_otra_version(nombre: &str, programa: &str, suya: &str, tuya: &str):
            "{nombre} trae {programa} {suya} y tú {tuya}.",
            "{nombre} has {programa} {suya} and you have {tuya}.";
        traes_otra_version(programa: &str, tuya: &str, nombre: &str, suya: &str):
            "Traes {programa} {tuya} y {nombre} trae {suya}.",
            "You have {programa} {tuya} and {nombre} has {suya}.";
        su_otra_region(nombre: &str): "El juego de {nombre} es de otra región.", "{nombre}’s game is from another region.";
        su_otra_edicion(nombre: &str): "El juego de {nombre} es de otra edición.", "{nombre}’s game is a different edition.";
        su_otro_disco(nombre: &str): "El juego de {nombre} es otro disco.", "{nombre}’s game is a different disc.";
        su_otro_archivo(nombre: &str): "El archivo de {nombre} no es igual al tuyo.", "{nombre}’s file doesn’t match yours.";
        no_se_sabe_su_juego(nombre: &str): "No se sabe si {nombre} trae el mismo juego.", "Can’t tell if {nombre} has the same game.";
        comparando_el_de(nombre: &str): "Comparando el juego de {nombre}…", "Comparing {nombre}’s game…";
        tiene_la(programa: &str, v: &str): "Trae {programa} {v}", "Has {programa} {v}";
        // Lo que se le atravesó
        se_cerro_a_medias(programa: &str): "{programa} se cerró antes de terminar.", "{programa} closed before it was done.";
        te_pregunta_algo(programa: &str): "{programa} te pregunta algo. Contéstale en su ventana.", "{programa} is asking you something. Answer in its window.";
        no_reconoce_tu_juego(programa: &str): "{programa} no reconoce ese archivo.", "{programa} doesn’t recognize that file.";
        quedo_la_de_antes(programa: &str): "Cierra el {programa} que tienes abierto y Burbuja sigue sola.", "Close the {programa} you have open and Burbuja will take it from there.";
        no_se_dejo(programa: &str): "Burbuja no pudo manejar {programa}. Ciérralo y vuelve a intentar.", "Burbuja couldn’t control {programa}. Close it and try again.";
        no_pude_seguir(programa: &str): "Burbuja no pudo seguir en {programa}.", "Burbuja couldn’t continue in {programa}.";
        // El aviso con lo que pregunta el emulador
        pregunta_esto(programa: &str, pregunta: &str):
            "{programa} pregunta: “{pregunta}”",
            "{programa} asks: “{pregunta}”";
        // Una sola vez
        solo_ese_juego(programa: &str):
            "En este {programa} solo se ve el juego de la partida. No agregues ni quites carpetas ahí: tu lista de siempre vuelve al abrirlo por tu cuenta.",
            "This {programa} only shows the match’s game. Don’t add or remove folders in it: your usual list is back when you open it yourself.";
        lo_encontro(programa: &str):
            "{programa} encontró tu juego en tu lista.",
            "{programa} found your game in your list.";
        la_partida_en(programa: &str): "La partida en {programa}", "Your match in {programa}";
        para_cambiarlo(programa: &str):
            "Para jugar otro, cierra {programa} y vuelve a alojar.",
            "To play another one, close {programa} and host again.";
        // La cápsula que me haría entrar directo no está en esta PC
        te_falta_capsula(nombre: &str):
            "Te falta la cápsula {nombre}: el juego se abre sin conectarte.",
            "You don’t have the {nombre} capsule: the game opens without connecting you.";
        con_la_capsula(nombre: &str):
            "Con la cápsula {nombre} entrarías directo.",
            "With the {nombre} capsule you’d go straight in.";
        // Lo mismo, si soy yo quien aloja
        te_falta_para_alojar(nombre: &str):
            "Te falta la cápsula {nombre}: tienes que crear la partida a mano.",
            "You don’t have the {nombre} capsule: you’ll have to create the match by hand.";
        pedirsela(nombre: &str): "Pedírsela a {nombre}", "Ask {nombre} for it";
        // Lo que se le dice a la sala con ese botón
        me_la_compartes(capsula: &str): "¿Me compartes la cápsula {capsula}?", "Could you share the {capsula} capsule?";
        // Y lo que le sale a quien la puso
        te_la_piden(nombre: &str, capsula: &str): "{nombre} te pide la cápsula {capsula}.", "{nombre} is asking for the {capsula} capsule.";
        la_capsula(nombre: &str): "Cápsula {nombre}", "{nombre} capsule";
        comparte(nombre: &str, capsula: &str): "{nombre} comparte la cápsula {capsula}", "{nombre} is sharing the {capsula} capsule";
        ya_la_tienen(a: u32, b: u32): "{a} de {b} ya la tienen", "{a} of {b} already have it";
        // Siguen a la anterior y su punto
        le_falta(nombre: &str): "Le falta a {nombre}.", "{nombre} doesn’t.";
        les_falta(nombres: &str): "Les falta a {nombres}.", "{nombres} don’t.";
        se_la_mande(nombre: &str):
            "Se la mandé a {nombre}. Falta que acepte.",
            "Sent to {nombre}. Waiting for them to accept.";
        se_la_mande_a_varios(nombres: &str):
            "Se la mandé a {nombres}. Falta que acepten.",
            "Sent to {nombres}. Waiting for them to accept.";
        te_la_comparte(nombre: &str): "Te la comparte {nombre}.", "{nombre} is sharing it with you.";
        la_puso(nombre: &str): "La puso {nombre}", "{nombre} put it here";
        la_pone(nombre: &str):
            "En esta burbuja, la cápsula la pone {nombre}.",
            "In this bubble, {nombre} picks the capsule.";
        varias_capsulas(n: u32): "{n} cápsulas", "{n} capsules";
        necesita_actualizar(nombre: &str): "{nombre} necesita actualizar Burbuja", "{nombre} needs to update Burbuja";
        necesitan_actualizar(nombres: &str): "Necesitan actualizar Burbuja: {nombres}", "They need to update Burbuja: {nombres}";
        bajando(n: u32): "Bajando… {n} %", "Downloading… {n}%";
        listos(a: u32, b: u32): "{a} de {b} listos", "{a} of {b} ready";
        directo(ms: u32): "Directo, {ms} ms", "Direct, {ms} ms";
        por_faro(ms: u32): "Por un faro, {ms} ms", "Through a lighthouse, {ms} ms";
        a_traves(nombre: &str, ms: u32): "A través de {nombre}, {ms} ms", "Through {nombre}, {ms} ms";
        // Lo que se manda por mensaje
        ven_a_mi_burbuja(enlace: &str): "Entra a mi burbuja para jugar: {enlace}", "Join my bubble to play: {enlace}";
        agregame(enlace: &str): "Agrégame en Burbuja: {enlace}", "Add me on Burbuja: {enlace}";
        se_queda_sin_burbuja(nombre: &str): "{nombre} se va a quedar sin burbuja.", "{nombre} will be left without a bubble.";
        se_quedan_sin_burbuja(nombres: &str):
            "Se van a quedar sin burbuja: {nombres}.",
            "They will be left without a bubble: {nombres}.";
        instalar_titulo(nombre: &str): "¿Instalar {nombre}?", "Install {nombre}?";
        hecha_por(autor: &str, v: &str): "Hecha por {autor}, versión {v}", "Made by {autor}, version {v}";
        // Lo que puso como nombre no se alcanza a ver
        sin_autor(v: &str): "No dice quién la hizo. Versión {v}", "It doesn’t say who made it. Version {v}";
        // Firma como nosotros y no es nuestra
        firma_ajena(autor: &str, v: &str):
            "Dice que la hizo “{autor}”, pero no viene con Burbuja. Versión {v}",
            "It says “{autor}” made it, but it doesn’t come with Burbuja. Version {v}";
        viene_con(v: &str): "Viene con Burbuja, versión {v}", "Comes with Burbuja, version {v}";
        reemplaza_a(nombre: &str, v: &str, autor: &str):
            "Reemplaza a la que ya tienes: {nombre} {v}, de {autor}.",
            "Replaces the one you have: {nombre} {v}, by {autor}.";
        se_usara_con(juegos: &str): "Se va a usar con: {juegos}.", "It will be used with: {juegos}.";
        quita_a(juego: &str, capsula: &str):
            "En {juego} va a ocupar el lugar de la cápsula {capsula}.",
            "In {juego} it will take the place of the {capsula} capsule.";
        abrira(programa: &str):
            "Va a abrir {programa}, que tú eliges, con los mismos permisos que tú.",
            "It will open {programa}, which you choose, with the same permissions as you.";
        maneja(programa: &str):
            "Abre {programa} y toca sus botones por ti",
            "Opens {programa} and presses its buttons for you";
        // Sigue a `puede`
        puertos_a_la_vista(puertos: &str):
            "recibir a los de tu burbuja en estos puertos de tu PC: {puertos}.",
            "let your bubble in, on these ports of your PC: {puertos}.";
        quitar_amigo_titulo(nombre: &str): "¿Quitar a {nombre} de tus amigos?", "Remove {nombre} from your friends?";
        quitar_capsula_titulo(nombre: &str): "¿Quitar {nombre} de esta PC?", "Remove {nombre} from this PC?";
        // Los botones chicos de la repisa, para quien no ve de cuál son
        mas_de(juego: &str): "Más de {juego}", "More about {juego}";
        quitar_esa_capsula(nombre: &str): "Quitar {nombre} de esta PC", "Remove {nombre} from this PC";
        encender_titulo(programa: &str): "¿Encender {programa}?", "Start {programa}?";
        como_jugar(juego: &str): "Cómo jugar {juego}", "How to play {juego}";
        si_aloja(nombre: &str):
            "Todavía nadie aloja. Si aloja {nombre}, se hace así:",
            "Nobody is hosting yet. If {nombre} hosts, do this:";
        siguen_cerrados(programas: &str): "Siguen cerrados: {programas}", "Still closed: {programas}";
        la_sala_no_ve(programa: &str):
            "La sala no ve {programa}, que ya tenías abierto. ¿Es el juego?",
            "The room can’t see {programa}, which you already had open. Is it the game?";
        de_tu_amigo(nombre: &str): "De {nombre}, de tus amigos.", "From {nombre}, one of your friends.";
        de_un_desconocido(numero: &str): "No es de tus amigos. Su número: {numero}", "Not one of your friends. Their number: {numero}";
        intentos_detenidos(n: u64): "{n} intentos detenidos", "{n} attempts stopped";
        te_oyeron(nombres: &str): "Te oyeron: {nombres}", "They heard you: {nombres}";
        firewall_bloquea(programa: &str):
            "El Firewall de Windows bloquea {programa}: los demás no van a ver tu partida.",
            "Windows Firewall is blocking {programa}: the others won’t see your match.";
        firewall_se_arregla(programa: &str):
            "En Windows busca “Permitir una aplicación a través del Firewall” y marca {programa}.",
            "In Windows, search for “Allow an app through Windows Firewall” and check {programa}.";
        // Lo que leen los demás
        windows_no_deja_entrar(nombre: &str):
            "El Firewall de Windows no deja entrar a la partida de {nombre}.",
            "Windows Firewall isn’t letting anyone into {nombre}’s match.";
        // El rótulo de «+» cuando hay más gente que sitios
        y_mas(n: u32): "y {n} más", "and {n} more";
    }
}
