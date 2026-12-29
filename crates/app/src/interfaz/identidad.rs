//! Quién es quién. Los nombres se repiten y se imitan; el número de 16 cifras no.
use super::palabras;
use comun::{Id, api::Estado};
use textos::Frases;

/// Todos los que se nombran en el estado, yo incluido. Alguien puede salir más de una vez: como amigo y en la sala.
fn todos(e: &Estado) -> impl Iterator<Item = (Id, &str, &str)> {
    let sala = e.sala.as_ref();
    let amigos = e.amigos.iter().map(|a| (a.id, &a.nombre, &a.numero));
    let piden = e.solicitudes.iter();
    let tocan = sala.into_iter().flat_map(|s| &s.tocando);
    let gente = sala.into_iter().flat_map(|s| &s.gente);
    static SIN_NUMERO: String = String::new();
    let invitan = e.invitaciones.iter();
    let recibe = sala.map(|s| (s.anfitrion, &s.nombre_anfitrion, &SIN_NUMERO));
    std::iter::once((e.yo.id, &e.yo.nombre, &e.yo.numero))
        .chain(amigos)
        .chain(gente.map(|m| (m.id, &m.nombre, &m.numero)))
        .chain(piden.chain(tocan).map(|s| (s.de, &s.nombre, &s.numero)))
        .chain(invitan.map(|i| (i.de, &i.nombre, &SIN_NUMERO)))
        .chain(recibe)
        .map(|(id, nombre, numero)| (id, nombre.as_str(), numero.as_str()))
}

/// El nombre que dijo esa persona, esté donde esté.
pub fn nombre(e: &Estado, id: Id) -> Option<&str> {
    let suyos = todos(e).filter(|a| a.0 == id).map(|a| a.1);
    suyos.into_iter().find(|n| !n.trim().is_empty())
}

/// Si sale en alguna parte del estado, con nombre o sin él.
pub fn se_conoce(e: &Estado, id: Id) -> bool {
    todos(e).any(|a| a.0 == id)
}

/// Cómo decirle en un rótulo o al empezar una frase: su nombre; si no lo ha dicho, su número; y mientras no se sepa,
/// «Alguien». Entre dos renglones, el número solo se parte por la mitad.
pub fn llamar(e: &Estado, id: Id, t: &Frases) -> String {
    let suyo = nombre(e, id).map(str::to_owned);
    let en_dos = |n: String| match *n.split(' ').collect::<Vec<_>>() {
        [a, b, c, d] => format!("{a}\u{a0}{b} {c}\u{a0}{d}"),
        _ => n,
    };
    suyo.or_else(|| numero(e, id).map(en_dos))
        .unwrap_or_else(|| t.alguien.to_owned())
}

/// Lo mismo, a media frase. El punto con que termina «Ana R.» no se dice: parecería que ahí acaba, o saldrían dos seguidos.
pub fn en_medio(e: &Estado, id: Id, t: &Frases) -> String {
    let dice = llamar(e, id, t);
    if dice == t.alguien && nombre(e, id).is_none() {
        return dice.to_lowercase();
    }
    match dice.trim_end_matches('.') {
        "" => dice,
        sin_punto => sin_punto.to_owned(),
    }
}

/// Lo mismo, con su número si se confunde con otra persona.
pub fn sin_confundir(e: &Estado, id: Id, t: &Frases) -> String {
    let dice = en_medio(e, id, t);
    match si_se_confunde(e, id) {
        Some(numero) => format!("{dice} ({numero})"),
        None => dice,
    }
}

/// El número de esa persona, de cuatro en cuatro. Nada mientras se calcula.
pub fn numero(e: &Estado, id: Id) -> Option<String> {
    let suyos = todos(e).filter(|a| a.0 == id);
    suyos.map(|a| a.2).find_map(palabras::numero)
}

/// Su número, solo si alguien más se llama igual o si su nombre parece el número de otro. Se mira a todos los del estado y no solo a los que caben en la pantalla:
/// un extraño con el nombre de un amigo que duerme confunde igual.
pub fn si_se_confunde(e: &Estado, id: Id) -> Option<String> {
    let otro = |suyo: &str| todos(e).any(|a| a.0 != id && igual(a.1, suyo));
    let mut suyos = todos(e).filter(|a| a.0 == id);
    suyos
        .any(|a| otro(a.1) || palabras::numero(&llano(a.1)).is_some())
        .then(|| numero(e, id))
        .flatten()
}

/// Si alguno de mis amigos, que no es esa persona, se llama igual.
pub fn como_un_amigo(e: &Estado, id: Id) -> bool {
    let otro = |suyo: &str| {
        e.amigos
            .iter()
            .any(|a| a.id != id && igual(&a.nombre, suyo))
    };
    todos(e).any(|a| a.0 == id && otro(a.1))
}

/// Dos nombres que a simple vista son el mismo. No haber dicho ninguno no es llamarse igual.
fn igual(a: &str, b: &str) -> bool {
    let a = llano(a);
    !a.is_empty() && a == llano(b)
}

fn llano(nombre: &str) -> String {
    let letras = nombre.chars().filter(|c| !c.is_whitespace());
    letras.flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::api::Motor;

    fn estado(escena: &str) -> Estado {
        (*mentira::Mentira::escena(escena).unwrap().estado()).clone()
    }

    #[test]
    fn solo_llevan_numero_los_que_se_llaman_igual() {
        let e = estado("tocayos");
        let con: Vec<&str> = todos(&e)
            .filter(|a| si_se_confunde(&e, a.0).is_some())
            .map(|a| a.1)
            .collect();
        assert_eq!(con, ["Marisol", "Diego", "Marisol", "Diego"]);
        let casa = estado("casa");
        assert!(todos(&casa).all(|a| si_se_confunde(&casa, a.0).is_none()));
        // La misma persona, como amiga y en la sala, no se confunde consigo misma.
        let sala = estado("sala");
        assert!(todos(&sala).all(|a| si_se_confunde(&sala, a.0).is_none()));
    }

    #[test]
    fn imitar_el_mio_tambien_se_nota_y_sin_numero_no_se_inventa() {
        let mut e = estado("casa");
        e.amigos[0].nombre = " camila".into();
        let (yo, otra) = (e.yo.id, e.amigos[0].id);
        assert!(si_se_confunde(&e, yo).is_some() && si_se_confunde(&e, otra).is_some());
        e.amigos[0].numero.clear();
        assert!(si_se_confunde(&e, yo).is_some() && si_se_confunde(&e, otra).is_none());
    }

    #[test]
    fn sin_nombre_es_su_numero_y_dos_sin_nombre_se_distinguen() {
        let t = textos::para(comun::api::Idioma::Es);
        let mut e = estado("casa");
        let (a, b) = (e.amigos[0].id, e.amigos[1].id);
        e.amigos[0].nombre.clear();
        e.amigos[1].nombre = "  ".into();
        let suyo = numero(&e, a).unwrap();
        assert_eq!(llamar(&e, a, t).replace('\u{a0}', " "), suyo);
        assert_eq!(llamar(&e, a, t).split(' ').count(), 2);
        assert_eq!(en_medio(&e, a, t), llamar(&e, a, t));
        assert_ne!(llamar(&e, a, t), llamar(&e, b, t));
        // Ni son tocayos ni hace falta repetir debajo el número que ya es su nombre.
        assert!(si_se_confunde(&e, a).is_none() && !como_un_amigo(&e, a));
        e.amigos[0].numero.clear();
        assert_eq!(llamar(&e, a, t), "Alguien");
        assert_eq!(en_medio(&e, a, t), "alguien");
        let en = textos::para(comun::api::Idioma::En);
        assert_eq!(en_medio(&e, a, en), "someone");
        // Quien de verdad se llama así conserva su mayúscula.
        e.amigos[0].nombre = "Alguien".into();
        assert_eq!(en_medio(&e, a, t), "Alguien");
        for (nombre, a_media_frase) in [("Ana R.", "Ana R"), ("...", "...")] {
            e.amigos[0].nombre = nombre.into();
            assert_eq!(en_medio(&e, a, t), a_media_frase);
        }
    }

    #[test]
    fn llamarse_como_el_numero_de_otro_no_engana() {
        let mut e = estado("casa");
        let (falso, sin_nombre) = (e.amigos[0].id, e.amigos[1].id);
        e.amigos[1].nombre.clear();
        e.amigos[0].nombre = numero(&e, sin_nombre).unwrap();
        assert_eq!(si_se_confunde(&e, falso), numero(&e, falso));
        assert!(si_se_confunde(&e, sin_nombre).is_none());
    }

    #[test]
    fn quien_abrio_la_burbuja_se_llama_igual_en_todas_partes() {
        let t = textos::para(comun::api::Idioma::Es);
        let mut e = estado("reconectando");
        let s = e.sala.as_mut().unwrap();
        let anfitrion = s.anfitrion;
        s.nombre_anfitrion.clear();
        assert_eq!(en_medio(&e, anfitrion, t), "Valentina");
        // Un desconocido del que solo se sabe quién es por la sala.
        let s = e.sala.as_mut().unwrap();
        (s.anfitrion, s.nombre_anfitrion) = (Id([200; 32]), "Sol".into());
        assert_eq!(en_medio(&e, Id([200; 32]), t), "Sol");
        assert!(se_conoce(&e, Id([200; 32])) && !se_conoce(&e, Id([201; 32])));
    }
}
