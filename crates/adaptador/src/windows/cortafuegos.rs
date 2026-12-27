//! Las dos reglas del Firewall de Windows que duran lo que dura la sala: una deja entrar lo que viene de la burbuja por su
//! tarjeta; la otra deja que las demás computadoras lleguen al cable de Burbuja. Sin la segunda, Windows preguntaría por su
//! cuenta al abrir el cable, encima de la ventana y con palabras que asustan.
//!
//! La de la sala va atada a la tarjeta y no a direcciones, por dos razones. Los avisos de los juegos van a 255.255.255.255,
//! al final de la red o a un grupo, y con mi dirección como destino Windows los tira. Y quien esté en la misma red de la casa
//! o del café puede decir que viene de `192.168.X.x`, pero no puede entrar por esta tarjeta.
//!
//! Windows las guarda en el disco: si el ayudante muere de golpe se quedan puestas. [`quedan`] lo dice sin necesitar permisos.
use super::{
    politica::{Permiso, Politica},
    red,
};
use std::{io, net::Ipv4Addr};

/// Se llaman igual, así se quitan juntas.
pub fn nombre() -> String {
    format!("{}-sala", comun::NOMBRE)
}
/// Más de las que podrían juntarse. Si al quitarlas no se acaban, algo anda mal.
const TOPE: usize = 64;

/// Las reglas existen mientras exista esto.
pub struct Reglas;
impl Reglas {
    /// La tarjeta ya tiene que existir. Antes quita las que haya dejado una corrida que no terminó bien. Lo que Windows no
    /// acepte vuelve como aviso: sin la primera la tarjeta sirve a medias, y sin la segunda es Windows quien pregunta.
    pub fn poner(luid: u64, ip: Ipv4Addr) -> (Self, Vec<String>) {
        let p = match Politica::abrir() {
            Ok(p) => p,
            Err(e) => return (Reglas, vec![format!("no se pudo abrir el firewall: {e}")]),
        };
        let pasos = [
            ("quitar las reglas de antes", quitar_de(&p)),
            ("poner la regla de la sala", la_sala(&p, luid, ip)),
            ("poner la regla del cable", el_cable(&p)),
        ];
        let avisos = pasos
            .into_iter()
            .filter_map(|(que, r)| Some(format!("no se pudo {que}: {}", r.err()?)))
            .collect();
        (Reglas, avisos)
    }
}
impl Drop for Reglas {
    fn drop(&mut self) {
        let _ = quitar(); // si no se pudo, `quedan` lo dirá la próxima vez que abran la app
    }
}

fn la_sala(p: &Politica, luid: u64, ip: Ipv4Addr) -> io::Result<()> {
    let [a, b, c, _] = ip.octets();
    p.poner(
        &nombre(),
        &Permiso::Tarjeta {
            nombre: &red::nombre(luid)?,
            red: &format!("{a}.{b}.{c}.0/24"),
        },
    )
}
/// Este mismo ejecutable y solo por UDP, que es por donde habla el cable. El puerto no se conoce todavía.
fn el_cable(p: &Politica) -> io::Result<()> {
    p.poner(&nombre(), &Permiso::Programa(&std::env::current_exe()?))
}

/// Las quita todas y comprueba que no quede ninguna.
pub fn quitar() -> io::Result<()> {
    quitar_de(&Politica::abrir()?)
}
fn quitar_de(p: &Politica) -> io::Result<()> {
    let nombre = nombre();
    for _ in 0..TOPE {
        if !p.hay(&nombre)? {
            return Ok(());
        }
        p.quitar(&nombre)?;
    }
    Err(io::Error::other("no se acaban"))
}
pub fn quedan() -> bool {
    Politica::abrir().is_ok_and(|p| p.hay(&nombre()).unwrap_or(false))
}
