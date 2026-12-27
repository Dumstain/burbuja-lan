//! Estados listos por nombre: ya puestos, sin esperar a que pase nada.
use crate::{
    agenda::Accion,
    datos::{
        self, BRUNO, DIEGO, INES, MARISOL, MATEO, MAXIMILIANO, OTRA_MARISOL, OTRO_DIEGO, VALENTINA,
    },
    mundo::Mundo,
};
use comun::api::{
    Camino, Codigo, Conexion, Entrada, Enviada, Escudo, EstadoServidor, Fase, Invitacion, Motivo,
    Origen, PasoEnviada, Presencia, Problema, Puerta, Suceso,
};

pub const ESCENAS: [&str; 26] = [
    "nacer",
    "casa-sola",
    "casa",
    "solicitud",
    "invitacion",
    "llaman",
    "tocayos",
    "sin-nombre",
    "estorbado",
    "restos",
    "preparando",
    "permiso",
    "sala-sola",
    "sala",
    "sala-llena",
    "tocan",
    "juego",
    "jugando",
    "sin-tarjeta",
    "reconectando",
    "perdido",
    "sala-sin-nombre",
    "entrar-directo",
    "falta-capsula",
    "escudo",
    "escudo-pregunta",
];

/// Ya elegí nombre y tengo juegos, pero todavía no tengo amigos.
fn casa_sola() -> Mundo {
    let mut m = Mundo::default();
    m.estado.yo = datos::yo();
    m.estado.ajustes.leyo_confianza = true;
    m.estado.red = Conexion::Lista;
    m.estado.juegos = datos::juegos();
    m.estado.capsulas = datos::capsulas(false);
    m
}

pub(crate) fn casa() -> Mundo {
    let mut m = casa_sola();
    m.estado.amigos = datos::amigos();
    m
}

fn nacer() -> Mundo {
    let mut m = casa_sola();
    m.estado.yo.nombre = String::new();
    m.estado.yo.nacido = false;
    m.estado.ajustes.leyo_confianza = false;
    m.estado.red = Conexion::Buscando;
    m.estado.juegos = Vec::new();
    m.estado.capsulas.retain(|c| c.incluida);
    m.dentro_de(1_200, Accion::RedLista);
    m
}

fn mi_sala(fase: Fase) -> Mundo {
    let mut m = casa();
    m.estado.sala = Some(m.sala_nueva(None, fase));
    m
}

/// Mi burbuja abierta, sin nadie más.
fn sala_sola() -> Mundo {
    let mut m = mi_sala(Fase::Preparando);
    m.abierta();
    m
}

/// Cuatro personas: tres conmigo, una de ellas por puente.
fn sala() -> Mundo {
    let mut m = sala_sola();
    for p in [MARISOL, DIEGO, BRUNO] {
        m.sentar(p);
    }
    m
}

fn juego() -> Mundo {
    let mut m = sala();
    m.estado
        .juegos
        .insert(0, datos::juego("Cometa", Origen::Steam));
    m.juego_de_sala("Cometa");
    for p in [MARISOL, DIEGO] {
        if let Some(x) = m.miembro(p.id()) {
            x.listo = true;
        }
    }
    m
}

/// Las dieciséis personas que caben, con el juego elegido y unas sí y otras no listas.
fn sala_llena() -> Mundo {
    let mut m = juego();
    for (i, p) in datos::GENTE.into_iter().enumerate() {
        m.sentar(p);
        if let Some(x) = m.miembro(p.id()) {
            x.listo = i % 2 == 0;
        }
    }
    m
}

/// En la burbuja de Valentina, con su juego ya elegido.
fn con_valentina() -> Mundo {
    let mut m = casa();
    m.estado.sala = Some(m.sala_nueva(Some(VALENTINA), Fase::Entrando));
    m.abierta();
    m.agenda.olvidar(Accion::de_sala);
    m.juego_de_sala(datos::JUEGO_DE_VALENTINA);
    m
}

/// Valentina ya dijo «a jugar», y su cápsula mete directo a quien la tenga.
fn entrar_directo() -> Mundo {
    let mut m = con_valentina();
    let capsula = m.capsula_de_sala(&datos::clave(datos::JUEGO_DE_VALENTINA));
    if let Some(sala) = &mut m.estado.sala {
        sala.listo = true;
        sala.gente
            .iter_mut()
            .for_each(|x| (x.listo, x.jugando) = (true, x.anfitrion));
        sala.capsula = capsula;
        if let Some(c) = &mut sala.capsula {
            c.servidor = c.servidor.map(|_| EstadoServidor::Listo);
        }
        if let Some(j) = &mut sala.juego {
            j.en_marcha = true;
        }
    }
    m
}

fn falta_capsula() -> Mundo {
    let mut m = entrar_directo();
    if let Some(c) = m.estado.sala.as_mut().and_then(|s| s.capsula.as_mut()) {
        c.entrada = Entrada::FaltaCapsula;
        m.estado.capsulas.retain(|x| x.id != c.id);
    }
    m
}

/// Se distinguen dos por su número; del tercero ni eso se sabe todavía. Y llama otro más.
fn sin_nombre() -> Mundo {
    let mut m = casa();
    m.pide_amistad(MATEO);
    for a in &mut m.estado.amigos {
        if [MARISOL, DIEGO, BRUNO].iter().any(|p| p.id() == a.id) {
            a.nombre.clear();
        }
        if a.id == BRUNO.id() {
            a.numero.clear();
        }
    }
    m.estado
        .solicitudes
        .iter_mut()
        .for_each(|s| s.nombre.clear());
    m
}

/// Con quien abrió la burbuja, y otra persona más, sin nombre.
fn sala_sin_nombre() -> Mundo {
    let mut m = entrar_directo();
    m.estado
        .amigos
        .iter_mut()
        .filter(|a| a.id == VALENTINA.id())
        .for_each(|a| a.nombre.clear());
    if let Some(sala) = &mut m.estado.sala {
        sala.nombre_anfitrion.clear();
        sala.gente.iter_mut().for_each(|x| x.nombre.clear());
    }
    m
}

fn me_invita_valentina(m: &mut Mundo) {
    let cuando = m.hora();
    m.estado.invitaciones.push(Invitacion {
        de: VALENTINA.id(),
        nombre: VALENTINA.nombre.into(),
        foto: VALENTINA.foto(),
        juego: Some(datos::JUEGO_DE_VALENTINA.into()),
        gente: 2,
        cuando,
    });
    m.suceder(Suceso::InvitacionDe(VALENTINA.id()));
}

fn jugando() -> Mundo {
    let mut m = juego();
    if let Some(sala) = &mut m.estado.sala {
        for x in &mut sala.gente {
            (x.listo, x.jugando) = (true, true);
        }
        if let Some(j) = &mut sala.juego {
            j.en_marcha = true;
        }
    }
    m.abrir_juego();
    m
}

fn puerta(puerto: u16, udp: bool, programa: &str, abierta: bool, motivo: Motivo) -> Puerta {
    Puerta {
        puerto,
        udp,
        programa: programa.into(),
        abierta,
        motivo,
        tocada: false,
    }
}

fn escudo() -> Mundo {
    let mut m = sala();
    if let Some(sala) = &mut m.estado.sala {
        sala.escudo = Escudo {
            puertas: vec![
                puerta(50001, true, "Carrera Lunar", true, Motivo::Programa),
                puerta(28900, false, "Isla de Cubos", true, Motivo::Sala),
                puerta(27015, true, "Fortaleza Polar", true, Motivo::Mano),
                puerta(445, false, "Carpetas compartidas", false, Motivo::Sistema),
                puerta(3389, false, "Escritorio remoto", false, Motivo::Sistema),
                puerta(631, false, "Impresora de la casa", false, Motivo::Trabajo),
                puerta(1900, true, "Música en la red", false, Motivo::Trabajo),
                puerta(34197, true, "Fábrica de Nubes", false, Motivo::Antes),
            ],
            detenidos: 2,
            bloqueados_por_windows: vec!["C:/Juegos/Carrera Lunar/CarreraLunar.exe".into()],
        };
    }
    m
}

/// Dos programas que ya corrían quisieron hablar con la sala, uno de ellos por dos puertos.
fn escudo_pregunta() -> Mundo {
    let mut m = sala();
    if let Some(sala) = &mut m.estado.sala {
        let tocada = |puerto, programa| Puerta {
            tocada: true,
            ..puerta(puerto, true, programa, false, Motivo::Antes)
        };
        sala.escudo.puertas = vec![
            tocada(34197, "Fábrica de Nubes"),
            tocada(34198, "Fábrica de Nubes"),
            tocada(27960, "Hangar 9"),
            puerta(631, false, "Impresora de la casa", false, Motivo::Trabajo),
        ];
        sala.escudo.detenidos = 1;
    }
    m
}

pub(crate) fn montar(nombre: &str) -> Option<Mundo> {
    let m = match nombre {
        "nacer" => nacer(),
        "casa-sola" => casa_sola(),
        "casa" => casa(),
        "solicitud" => {
            let mut m = casa();
            m.pide_amistad(MATEO);
            m
        }
        "invitacion" => {
            let mut m = casa();
            me_invita_valentina(&mut m);
            m
        }
        // Tres a la vez, una con el nombre más largo que hay.
        "llaman" => {
            let mut m = casa();
            m.pide_amistad(MATEO);
            me_invita_valentina(&mut m);
            m.pide_amistad(MAXIMILIANO);
            m
        }
        // Dos amigas que se llaman igual, y un extraño con el nombre de un amigo.
        "tocayos" => {
            let mut m = casa();
            let otra = OTRA_MARISOL.como_amigo(Presencia::Despierto);
            m.estado.amigos.push(otra);
            m.pide_amistad(OTRO_DIEGO);
            m
        }
        // Una solicitud mandada a un número que alguien más contesta por él.
        "estorbado" => {
            let mut m = casa();
            m.estado.enviadas.push(Enviada {
                clave: MAXIMILIANO.numero(),
                paso: PasoEnviada::Estorbada,
            });
            m
        }
        // Un corte dejó puesta la regla del firewall.
        "restos" => {
            let mut m = casa();
            m.estado.restos = true;
            m
        }
        "preparando" => mi_sala(Fase::Preparando),
        "permiso" => mi_sala(Fase::Permiso),
        "sala-sola" => sala_sola(),
        "sala" => sala(),
        "sala-llena" => sala_llena(),
        "tocan" => {
            let mut m = sala();
            m.presencia(INES.id(), Presencia::Despierto);
            m.toca(INES);
            m
        }
        "juego" => juego(),
        "jugando" => jugando(),
        "sin-tarjeta" => {
            let mut m = sala();
            if let Some(sala) = &mut m.estado.sala {
                sala.fase = Fase::SinTarjeta;
                sala.mi_ip = None;
            }
            m.estado.problema = Some(Problema::nuevo(Codigo::PermisoNegado));
            m
        }
        "reconectando" => {
            // Se cayó quien abrió la burbuja: con los demás se sigue conectado.
            let mut m = con_valentina();
            if let Some(sala) = &mut m.estado.sala {
                sala.fase = Fase::Reconectando;
            }
            if let Some(x) = m.miembro(VALENTINA.id()) {
                x.camino = Camino::Perdido;
            }
            m
        }
        // En mi burbuja se cayó una persona.
        "perdido" => {
            let mut m = sala();
            if let Some(x) = m.miembro(DIEGO.id()) {
                x.camino = Camino::Perdido;
            }
            m
        }
        "sin-nombre" => sin_nombre(),
        "sala-sin-nombre" => sala_sin_nombre(),
        "entrar-directo" => entrar_directo(),
        "falta-capsula" => falta_capsula(),
        "escudo" => escudo(),
        "escudo-pregunta" => escudo_pregunta(),
        _ => return None,
    };
    Some(m)
}
