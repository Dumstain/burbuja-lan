//! El oficio del ayudante: comprobar a quien llamó, crear la tarjeta que pida y mover paquetes hasta que la app cuelgue,
//! muera o le diga que cierre, o hasta que el sistema se apague. Un solo hilo. No sabe de tarjetas: eso lo pone quien
//! lo llama.
use super::{SALUDO, puro::Codigo, quien};
use crate::{
    Config, Fallo,
    mensaje::{Cortador, LOTE, Noticia, Orden},
};
use std::{
    io::{self, Read, Write},
    net::Ipv4Addr,
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
        unix::net::UnixStream,
    },
};

/// Lo que mueve los paquetes de verdad; su descriptor se puede leer cuando sale algo de esta PC. Al soltarlo limpia todo
/// lo que cambió en el sistema.
pub trait Aparato: AsFd {
    /// Agrega al lote, ya en tramas, lo que haya listo. No espera y no pasa de [`LOTE`].
    fn leer(&mut self, lote: &mut Vec<u8>) -> Result<(), Fallo>;
    /// Le entrega un paquete a esta PC, si se permite que entre y si cabe.
    fn escribir(&mut self, paquete: &[u8]);
    /// Devuelve lo que salió mal sin impedir que sirva.
    fn poner_grupos(&mut self, grupos: Vec<Ipv4Addr>) -> Vec<String>;
    /// Las direcciones que la gente de la sala tiene en otras tarjetas. No espera: decidir cuáles se ponen tarda.
    fn poner_otras(&mut self, otras: Vec<Ipv4Addr>);
    /// Lo que pasó después con ellas.
    fn notas(&mut self) -> Vec<String>;
}

/// Todo lo que hace el proceso con permisos. `abrir` da también lo que salió mal sin impedir que sirva. Devuelve con qué
/// número salir.
pub fn atender<A: Aparato>(
    abrir: impl FnOnce(&Config) -> Result<(A, Vec<String>), Fallo>,
) -> Codigo {
    let Ok(app) = quien::canal() else {
        return Codigo::MalLlamado;
    };
    if let Err(c) = quien::comprobar_app(&app) {
        return c;
    }
    let Ok(canal) = Canal::nuevo(app) else {
        return Codigo::Sistema;
    };
    if canal.mandar(&[SALUDO]).is_none() {
        return Codigo::Bien; // la app se fue mientras se escribía la contraseña
    }
    match sesion(&canal, abrir) {
        Ok(()) => {
            canal.decir(Noticia::Cerrada);
            Codigo::Bien
        }
        Err(f) => {
            let c = Codigo::de(&f);
            canal.decir(Noticia::Fallo(f));
            c
        }
    }
}

/// El socket hacia la app, y las señales con que el sistema pide terminar.
struct Canal {
    app: UnixStream,
    apagan: OwnedFd,
}
impl Canal {
    fn nuevo(app: UnixStream) -> io::Result<Self> {
        app.set_nonblocking(true)?;
        // SAFETY: el conjunto se llena antes de usarse; el descriptor se comprueba antes de adueñarse de él.
        let apagan = unsafe {
            let mut cuales: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut cuales);
            for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
                libc::sigaddset(&mut cuales, s);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &cuales, std::ptr::null_mut());
            let fd = libc::signalfd(-1, &cuales, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        Ok(Canal { app, apagan })
    }

    /// Espera a que la app esté lista para `que`, o a que haya algo en `otro`. Dice cuáles. `None`: hay que terminar.
    fn esperar(&self, que: libc::c_short, otro: Option<BorrowedFd>) -> Option<(bool, bool)> {
        // Un descriptor negativo se ignora.
        let mira = |fd: i32, events| libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        let mut v = [
            mira(self.apagan.as_raw_fd(), libc::POLLIN),
            mira(self.app.as_raw_fd(), que),
            mira(otro.map_or(-1, |o| o.as_raw_fd()), libc::POLLIN),
        ];
        loop {
            // SAFETY: tres elementos propios, con descriptores abiertos durante la llamada.
            if unsafe { libc::poll(v.as_mut_ptr(), v.len() as libc::nfds_t, -1) } >= 0 {
                break;
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return None;
            }
        }
        let [apagan, app, otro] = v.map(|p| p.revents != 0);
        (!apagan).then_some((app, otro))
    }
    /// Cuántos bytes llegaron: nunca 0. `None`: la app se fue, o hay que terminar.
    fn leer(&self, en: &mut [u8]) -> Option<usize> {
        loop {
            match (&self.app).read(en) {
                Ok(0) => return None,
                Ok(n) => return Some(n),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    self.esperar(libc::POLLIN, None)?;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
    }
    fn mandar(&self, mut tramas: &[u8]) -> Option<()> {
        while !tramas.is_empty() {
            match (&self.app).write(tramas) {
                Ok(n) => tramas = tramas.get(n..).unwrap_or_default(),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    self.esperar(libc::POLLOUT, None)?;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        Some(())
    }
    fn decir(&self, n: Noticia) {
        let mut b = vec![];
        n.poner_en(&mut b);
        let _ = self.mandar(&b); // si la app ya no está, da igual
    }
    fn contar(&self, notas: Vec<String>) {
        notas.into_iter().for_each(|n| self.decir(Noticia::Nota(n)));
    }
}

/// Desde la primera orden hasta que la tarjeta ya no existe. `Ok` también si la app se fue sin despedirse.
fn sesion<A: Aparato>(
    canal: &Canal,
    abrir: impl FnOnce(&Config) -> Result<(A, Vec<String>), Fallo>,
) -> Result<(), Fallo> {
    let mut cortador = Cortador::default();
    let config = loop {
        match cortador.trama()? {
            Some((t, c)) => match Orden::leer(t, c)? {
                Orden::Configurar { ip, mtu } => {
                    break Config {
                        ip,
                        mtu,
                        grupos: vec![],
                    };
                }
                Orden::Cerrar => return Ok(()),
                _ => {
                    return Err(Fallo::Sistema(
                        "lo primero tiene que ser la configuración".into(),
                    ));
                }
            },
            None => match canal.leer(cortador.hueco()) {
                Some(n) => cortador.llegaron(n),
                None => return Ok(()),
            },
        }
    };
    let (mut aparato, notas) = abrir(&config)?;
    canal.contar(notas);
    // Los grupos llegan junto con la configuración: que ya valgan cuando la app sepa que está lista.
    if !obedecer(canal, &mut cortador, &mut aparato)? {
        return Ok(());
    }
    canal.decir(Noticia::Lista);

    let mut lote = Vec::with_capacity(LOTE);
    while let Some((de_app, de_esta_pc)) = canal.esperar(libc::POLLIN, Some(aparato.as_fd())) {
        if de_app {
            let Some(n) = canal.leer(cortador.hueco()) else {
                break;
            };
            cortador.llegaron(n);
            if !obedecer(canal, &mut cortador, &mut aparato)? {
                break;
            }
        }
        if de_esta_pc {
            aparato.leer(&mut lote)?;
            if canal.mandar(&lote).is_none() {
                break;
            }
            lote.clear();
        }
        canal.contar(aparato.notas());
    }
    Ok(())
}

/// Cumple las órdenes que ya llegaron enteras. `false` si la última fue cerrar.
fn obedecer(
    canal: &Canal,
    cortador: &mut Cortador,
    aparato: &mut impl Aparato,
) -> Result<bool, Fallo> {
    while let Some((t, c)) = cortador.trama()? {
        match Orden::leer(t, c)? {
            Orden::Paquete(p) => aparato.escribir(p),
            Orden::Grupos(g) => canal.contar(aparato.poner_grupos(g)),
            Orden::Otras(v) => aparato.poner_otras(v),
            Orden::Cerrar => return Ok(false),
            Orden::Configurar { .. } => {
                return Err(Fallo::Sistema("la tarjeta ya estaba configurada".into()));
            }
        }
    }
    Ok(true)
}
