//! La tarjeta de verdad: junta la TUN con el permiso del firewall. Solo aquí hacen falta permisos.
use super::{
    ayudante::Aparato,
    cortafuegos::{self, Reglas},
    puro::Codigo,
    red::{self, Red},
};
use crate::{Config, Fallo};
use std::{
    net::Ipv4Addr,
    os::fd::{AsFd, BorrowedFd},
    time::Duration,
};

/// Lo que se espera a que un ayudante anterior termine de limpiar, por si se sale de una sala y se entra a otra.
const RELEVO: Duration = Duration::from_secs(8);

/// Lo primero que hace el proceso con permisos.
pub fn al_empezar() {
    // SAFETY: ajustes de este proceso, sin punteros. Si alguno falla, se sigue sin él.
    unsafe {
        // Fuera de la terminal desde donde se abrió Burbuja: un Ctrl+Z ahí no debe congelar la tarjeta.
        libc::setsid();
        libc::umask(0o077);
        // Con un juego al frente, que mover paquetes no espere su turno.
        libc::setpriority(libc::PRIO_PROCESS, 0, -10);
    }
}

/// El orden de los campos es el orden en que se deshace.
pub struct Real {
    _reglas: Reglas,
    red: Red,
}
impl Real {
    pub fn abrir(c: &Config) -> Result<(Self, Vec<String>), Fallo> {
        let (red, mut notas) = Red::nueva(red::crear(RELEVO)?, c.ip, c.mtu)?;
        let (_reglas, avisos) = Reglas::poner();
        notas.extend(avisos);
        Ok((Real { _reglas, red }, notas))
    }
}
impl AsFd for Real {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.red.as_fd()
    }
}
impl Aparato for Real {
    fn leer(&mut self, lote: &mut Vec<u8>) -> Result<(), Fallo> {
        self.red.leer(lote)
    }
    fn escribir(&mut self, paquete: &[u8]) {
        self.red.escribir(paquete);
    }
    fn poner_grupos(&mut self, grupos: Vec<Ipv4Addr>) -> Vec<String> {
        self.red.poner_grupos(grupos)
    }
    fn poner_otras(&mut self, otras: Vec<Ipv4Addr>) {
        self.red.otras.pedir(otras);
    }
    fn notas(&mut self) -> Vec<String> {
        self.red.otras.notas()
    }
}

/// «Quitar de esta PC»: de la tarjeta no queda nada nunca, y del firewall solo si un ayudante murió de golpe.
pub fn quitar() -> Codigo {
    al_empezar();
    let _cerrojo = match red::crear(RELEVO) {
        Err(Fallo::YaHayOtra) => return Codigo::YaHayOtra,
        otro => otro,
    };
    cortafuegos::quitar();
    Codigo::Bien
}
