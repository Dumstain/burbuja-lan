//! El oficio del ayudante: comprobar a quien llamó, crear la tarjeta que pida y mover paquetes hasta que se corte la
//! tubería, muera la app o le digan que cierre. No sabe de Wintun: eso lo pone quien lo llama.
use super::{
    apagado,
    nucleo::{Codigo, Evento},
    quien,
    tubo::{Mano, Tubo, nombre_valido},
};
use crate::{
    Config, Fallo,
    mensaje::{Cortador, LOTE, Noticia, Orden},
};
use comun::paquete::Vista;
use std::{
    io,
    net::Ipv4Addr,
    os::windows::io::AsHandle,
    sync::{Mutex, PoisonError},
    thread,
};

/// Cuántas veces se repone la tarjeta en una sala. Si se va más, algo la está quitando: se le dice a la persona.
pub const REPUESTAS: u32 = 5;

/// Lo que mueve los paquetes de verdad. Al soltarlo limpia todo lo que cambió en el sistema.
pub trait Aparato: Sync {
    /// Espera a que salga algo de esta PC y lo agrega al lote ya en tramas, junto con lo demás que haya listo. No pasa
    /// de [`LOTE`]. Si se pone `fin`, vuelve enseguida.
    fn leer(&self, fin: &Evento, lote: &mut Vec<u8>) -> Result<(), Fallo>;
    /// Cuando falla [`Aparato::leer`]: Windows a veces quita la tarjeta para reinstalarla. Espera a que la devuelva y la deja como estaba.
    fn reponer(&self, fin: &Evento) -> Result<(), Fallo>;
    /// Le entrega un paquete a esta PC. Si no cabe, se pierde.
    fn escribir(&self, paquete: &[u8]);
    fn poner_grupos(&self, grupos: Vec<Ipv4Addr>);
    /// Las direcciones que la gente de la sala tiene en otras tarjetas. No espera: las atiende [`Aparato::cuidar_otras`].
    fn poner_otras(&self, otras: Vec<Ipv4Addr>);
    /// Si es una de esas, y se pudo llevar a la burbuja.
    fn es_de_otra(&self, ip: Ipv4Addr) -> bool;
    /// Corre en su propio hilo hasta `fin`: pone y quita sus rutas, y cuenta por qué se quedó alguna fuera.
    fn cuidar_otras(&self, fin: &Evento, nota: &mut dyn FnMut(String));
    /// Corre en su propio hilo hasta `fin`, y entrega en tramas los avisos que salieron por otras tarjetas.
    fn vigilar(&self, fin: &Evento, sale: &mut dyn FnMut(&[u8]));
    /// Lo que salió mal al prepararla sin impedir que sirva.
    fn notas(&mut self) -> Vec<String>;
}

/// Lo que se le permite entrar a esta PC. El escudo de la app decide lo fino; esto es lo mínimo que se exige aunque la
/// app esté tomada: que venga de otra persona de la burbuja y sea para mí o para todos. De sus otras direcciones, solo para mí.
fn puede_entrar(p: &[u8], yo: Ipv4Addr, de_otra: impl Fn(Ipv4Addr) -> bool) -> bool {
    let Some(v) = Vista::leer(p) else {
        return false;
    };
    let ([a, b, c, _], de) = (yo.octets(), v.de.octets());
    let para_todos =
        v.para.is_broadcast() || v.para.is_multicast() || v.para == Ipv4Addr::new(a, b, c, 255);
    if de[..3] != [a, b, c] {
        return v.para == yo && de_otra(v.de);
    }
    !matches!(de[3], 0 | 255) && v.de != yo && (v.para == yo || para_todos)
}

/// Todo lo que hace el proceso con permisos. Devuelve con qué número salir.
pub fn atender<A: Aparato>(
    tubo: &str,
    pid: &str,
    abrir: impl FnOnce(&Config) -> Result<A, Fallo>,
) -> i32 {
    let Some(pid) = nombre_valido(tubo).then(|| pid.parse().ok()).flatten() else {
        return Codigo::MalLlamado as i32;
    };
    let Ok(tubo) = Tubo::conectar(tubo) else {
        return Codigo::AppAjena as i32;
    };
    let Ok(padre) = quien::comprobar_padre(tubo.crudo(), pid) else {
        return Codigo::AppAjena as i32;
    };
    let Ok(fin) = Evento::fijo() else {
        return Codigo::Sistema as i32;
    };
    let cortes = [fin.asa(), padre.as_handle()];
    let (Ok(mut leer), Ok(escribir)) = (tubo.mano(&cortes), tubo.mano(&cortes)) else {
        return Codigo::Sistema as i32;
    };
    let salida = Salida(Mutex::new(escribir));

    let codigo = apagado::con_aviso(&fin, || {
        let (codigo, despedida) = match sesion(&mut leer, &salida, &fin, abrir) {
            Ok(()) => (Codigo::Bien, Noticia::Cerrada),
            Err(f) => (Codigo::de(&f), Noticia::Fallo(f)),
        };
        // `fin` ya está puesto y cortaría esta escritura: se usa otra mano, que solo atiende a la muerte de la app.
        if let Ok(m) = tubo.mano(&cortes[1..]) {
            Salida(Mutex::new(m)).decir(despedida);
        }
        codigo
    });
    codigo as i32
}

struct Salida<'a>(Mutex<Mano<'a>>);
impl Salida<'_> {
    fn mandar(&self, tramas: &[u8]) -> io::Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .escribir(tramas)
    }
    fn decir(&self, n: Noticia) {
        let mut b = vec![];
        n.poner_en(&mut b);
        let _ = self.mandar(&b); // si la app ya no está, da igual
    }
}

/// Desde la primera orden hasta que la tarjeta ya no existe. `Ok` también si la app se fue sin despedirse.
fn sesion<A: Aparato>(
    leer: &mut Mano,
    salida: &Salida,
    fin: &Evento,
    abrir: impl FnOnce(&Config) -> Result<A, Fallo>,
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
            None => match leer.leer(cortador.hueco()) {
                Ok(n) => cortador.llegaron(n),
                Err(_) => return Ok(()),
            },
        }
    };
    let mut aparato = abrir(&config)?;
    for n in aparato.notas() {
        salida.decir(Noticia::Nota(n));
    }
    salida.decir(Noticia::Lista);

    let aparato = &aparato;
    thread::scope(|s| {
        let sacar = s.spawn(move || {
            let _avisa = AlSoltar(fin);
            let (mut lote, mut quedan) = (Vec::with_capacity(LOTE), REPUESTAS);
            while !fin.puesto() {
                if let Err(f) = aparato.leer(fin, &mut lote) {
                    if quedan == 0 {
                        return Err(f);
                    }
                    quedan -= 1;
                    aparato.reponer(fin)?;
                    salida.decir(Noticia::Nota(format!(
                        "la tarjeta se volvió a encender: {f}"
                    )));
                }
                if !lote.is_empty() && salida.mandar(&lote).is_err() {
                    break;
                }
                lote.clear();
            }
            Ok(())
        });
        s.spawn(move || {
            aparato.vigilar(fin, &mut |t| _ = salida.mandar(t));
        });
        s.spawn(move || {
            aparato.cuidar_otras(fin, &mut |n| salida.decir(Noticia::Nota(n)));
        });
        let meter = {
            let _avisa = AlSoltar(fin);
            obedecer(leer, &mut cortador, aparato, config.ip)
        };
        let sacar = sacar
            .join()
            .unwrap_or_else(|_| Err(Fallo::Sistema("se cayó el hilo de la tarjeta".into())));
        sacar.and(meter)
    })
}

/// Pase lo que pase en un hilo, los demás se enteran.
struct AlSoltar<'a>(&'a Evento);
impl Drop for AlSoltar<'_> {
    fn drop(&mut self) {
        self.0.poner();
    }
}

fn obedecer(
    leer: &mut Mano,
    cortador: &mut Cortador,
    aparato: &impl Aparato,
    yo: Ipv4Addr,
) -> Result<(), Fallo> {
    loop {
        while let Some((t, c)) = cortador.trama()? {
            match Orden::leer(t, c)? {
                Orden::Paquete(p) if puede_entrar(p, yo, |ip| aparato.es_de_otra(ip)) => {
                    aparato.escribir(p)
                }
                Orden::Paquete(_) => {}
                Orden::Grupos(g) => aparato.poner_grupos(g),
                Orden::Otras(v) => aparato.poner_otras(v),
                Orden::Cerrar => return Ok(()),
                Orden::Configurar { .. } => {
                    return Err(Fallo::Sistema("la tarjeta ya estaba configurada".into()));
                }
            }
        }
        match leer.leer(cortador.hueco()) {
            Ok(n) => cortador.llegaron(n),
            Err(_) => return Ok(()), // la app se fue, o el otro hilo pidió terminar
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use comun::paquete::nuevo_udp;
    use std::net::SocketAddrV4;

    #[test]
    fn solo_entra_lo_de_la_burbuja() {
        let yo = Ipv4Addr::new(192, 168, 213, 2);
        let entra = |de: [u8; 4], para: [u8; 4]| {
            puede_entrar(
                &nuevo_udp(
                    SocketAddrV4::new(de.into(), 1),
                    SocketAddrV4::new(para.into(), 2),
                    b"x",
                ),
                yo,
                |ip| ip == Ipv4Addr::new(26, 1, 2, 3),
            )
        };
        let otro = [192, 168, 213, 3];
        for para in [yo.octets(), [192, 168, 213, 255], [255; 4], [224, 0, 2, 60]] {
            assert!(entra(otro, para), "{para:?}");
        }
        for (de, para) in [
            (otro, [192, 168, 213, 4]),
            (otro, [192, 168, 1, 1]),
            (otro, [192, 168, 213, 0]),
            (otro, [192, 168, 1, 255]),
            (yo.octets(), yo.octets()),
            ([192, 168, 1, 3], yo.octets()),
            ([192, 168, 213, 255], yo.octets()),
            ([192, 168, 213, 0], yo.octets()),
            ([127, 0, 0, 1], yo.octets()),
            ([8, 8, 8, 8], yo.octets()),
        ] {
            assert!(!entra(de, para), "{de:?} -> {para:?}");
        }
        let radmin = [26, 1, 2, 3];
        assert!(entra(radmin, yo.octets()) && !entra([26, 1, 2, 4], yo.octets()));
        assert!(!entra(radmin, [255; 4]) && !entra(radmin, [192, 168, 213, 255]));
        assert!(!puede_entrar(b"basura", yo, |_| true));
    }
}
