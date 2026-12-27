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
/// La del cable mientras se cambian las otras. Si alguna vez se queda puesta, se quita con ellas.
fn de_paso() -> String {
    format!("{}-cambio", comun::NOMBRE)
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
        // Al volver a activar la red el cable ya está abierto: si se queda un instante sin regla, Windows pregunta.
        let pasos = [
            (
                "dejar pasar el cable mientras tanto",
                el_cable(&p, &de_paso()),
            ),
            ("quitar las reglas de antes", quitar_de(&p, &nombre())),
            ("poner la regla de la sala", la_sala(&p, luid, ip)),
            ("poner la regla del cable", el_cable(&p, &nombre())),
            ("quitar la de mientras tanto", quitar_de(&p, &de_paso())),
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
fn el_cable(p: &Politica, nombre: &str) -> io::Result<()> {
    p.poner(nombre, &Permiso::Programa(&std::env::current_exe()?))
}

/// Las quita todas y comprueba que no quede ninguna.
pub fn quitar() -> io::Result<()> {
    let p = Politica::abrir()?;
    quitar_de(&p, &nombre()).and(quitar_de(&p, &de_paso()))
}
fn quitar_de(p: &Politica, nombre: &str) -> io::Result<()> {
    for _ in 0..TOPE {
        if !p.hay(nombre)? {
            return Ok(());
        }
        p.quitar(nombre)?;
    }
    Err(io::Error::other("no se acaban"))
}
pub fn quedan() -> bool {
    Politica::abrir().is_ok_and(|p| {
        [nombre(), de_paso()]
            .iter()
            .any(|n| p.hay(n).unwrap_or(false))
    })
}
