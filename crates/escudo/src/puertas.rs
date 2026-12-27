//! Qué puertos de esta PC están abiertos para la sala, y por qué.
use crate::{Escucha, Programa, programa::Clase};
use comun::api::{Motivo, Puerta};
pub use comun::paquete::siempre_cerrado;
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

/// NetBIOS, SSDP, mDNS, LLMNR, WSD y DHCP: van gritando el nombre de la PC y los aparatos de la casa.
pub fn es_ruido(puerto: u16) -> bool {
    matches!(puerto, 67 | 68 | 137 | 138 | 1900 | 3702 | 5353 | 5355)
}

/// Lo que el motor sabe que es de la sala: el juego que abrió o el servidor de la cápsula. Un proceso o un programa marcado se
/// abre aunque sea una herramienta de trabajo (un servidor de juego puede correr con `java`), pero nunca si es un servicio del sistema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Marca {
    /// Vale para el proceso que tenga ese número al marcarlo, no para otro que lo herede después.
    Proceso(u32),
    Programa(PathBuf),
    /// El que pide una cápsula. Abre a quien escuche ahí, sea o no un juego; de las herramientas de trabajo, solo a los intérpretes.
    Puerto {
        puerto: u16,
        udp: bool,
    },
    /// Un puerto UDP que es de Burbuja misma y sin el que no hay sala. No es algo de la persona: no se le enseña. Si ahí escucha
    /// otro proceso no vale nada, y ese se juzga y se enseña como cualquiera; el servidor de una cápsula es otro aunque use el mismo
    /// ejecutable.
    Propio(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Respuesta {
    Abierta,
    Cerrada(Motivo),
    /// Es de Burbuja misma.
    Nuestra,
    Nadie,
}

#[derive(Debug)]
struct Puesto {
    programa: String,
    /// Número y hora en que nació. `None`: lo abrió la persona sin que nadie escuche.
    proceso: Option<Proceso>,
    respuesta: Respuesta,
    motivo: Motivo,
    /// Es de una [`Marca::Propio`].
    propio: bool,
    /// Ver [`Puerta::tocada`]. Es lo único que cambia sin hacer otra tabla.
    tocada: AtomicBool,
}
pub type Proceso = (u32, Option<u64>);
const ANTES: Respuesta = Respuesta::Cerrada(Motivo::Antes);

/// Foto de los puertos con todo ya decidido, para que preguntar por uno sea buscarlo y nada más.
#[derive(Default)]
pub struct Tabla {
    puestos: HashMap<(u16, bool), Puesto>,
    /// Programas con algún puerto abierto o marcados por el motor, y a la vez bloqueados por el Firewall de Windows.
    pub bloqueados: Vec<PathBuf>,
}

/// Lo que se sabe y lo que se decidió, de donde sale una [`Tabla`].
#[derive(Default)]
pub struct Reglas {
    pub escuchas: Vec<Escucha>,
    pub a_mano: HashMap<(u16, bool), bool>,
    pub marcas: Vec<Marca>,
    /// Cuándo nació cada proceso marcado. `None`: ya terminó, y su marca no vale nada.
    pub nacidos: HashMap<u32, Option<u64>>,
    /// Con la forma de `programa::llave`.
    pub bloqueados: Vec<String>,
    /// Programas y carpetas de los juegos de la persona, en esa misma forma.
    pub mis_juegos: Vec<String>,
    /// Carpetas que rodean a un juego sin ser suyas del todo: ahí solo se reconocen los intérpretes.
    pub alrededor: Vec<String>,
    /// Cuándo se creó el escudo, en el reloj de los procesos. `None`: no se sabe, y nada cuenta como abierto después.
    pub inicio: Option<u64>,
    /// Los programas que ya corrían entonces: uno que se reinicia o abre otro proceso no cuenta como abierto después.
    pub corrian: Vec<Arc<Programa>>,
    /// Procesos que ya corrían entonces con una hora posterior. Pasa cuando el reloj de la PC se atrasa: con Windows y Linux en
    /// la misma máquina arranca horas adelantado, y se corrige al encontrar internet.
    pub adelantados: Vec<Proceso>,
    /// Los que la persona dejó pasar, con la hora del proceso que tenían entonces.
    pub pasan: Vec<(Arc<Programa>, Option<u64>)>,
}

impl Reglas {
    pub fn tabla(&self, mi_ip: Ipv4Addr) -> Tabla {
        let mut t = Tabla::default();
        let escuchas = self.escuchas.iter();
        let a_la_vista: Vec<&Escucha> = escuchas
            .filter(|e| e.puerto != 0 && alcanzable(e.ip, mi_ip))
            .collect();
        // También cuentan los que ya corrían sin escuchar: si no, el nombre de uno pasaría a otro cuando deja de escuchar.
        // Los del sistema no, porque nunca se pregunta por ellos.
        let corrian = self.corrian.iter().filter(|p| p.clase != Clase::Sistema);
        let programas: Vec<&Programa> = a_la_vista
            .iter()
            .map(|e| &e.programa)
            .chain(corrian)
            .map(|p| &**p)
            .collect();
        for e in a_la_vista {
            let nuevo = self.decidir(e, e.programa.nombre_entre(&programas));
            if nuevo.respuesta == Respuesta::Abierta
                && let Some(ruta) = &e.programa.ruta
                && self.bloqueados.contains(&e.programa.llave)
            {
                t.bloqueados.push(ruta.clone());
            }
            match t.puestos.get(&(e.puerto, e.udp)) {
                // Si dos programas comparten puerto, el paquete puede acabar en cualquiera: manda el más cerrado.
                Some(p) if p.cierra() >= nuevo.cierra() => {}
                _ => _ = t.puestos.insert((e.puerto, e.udp), nuevo),
            }
        }
        for (llave, abierta) in &self.a_mano {
            let (programa, proceso) = match t.puestos.get(llave) {
                Some(p) if p.respuesta == Respuesta::Nuestra => continue,
                p => p
                    .map(|p| (p.programa.clone(), p.proceso))
                    .unwrap_or_default(),
            };
            let respuesta = if *abierta {
                Respuesta::Abierta
            } else {
                Respuesta::Cerrada(Motivo::Mano)
            };
            t.puestos.insert(
                *llave,
                Puesto {
                    programa,
                    proceso,
                    respuesta,
                    motivo: Motivo::Mano,
                    propio: false,
                    tocada: AtomicBool::new(false),
                },
            );
        }
        for m in &self.marcas {
            if let Marca::Programa(ruta) = m
                && self.bloqueados.contains(&crate::programa::llave(ruta))
            {
                t.bloqueados.push(ruta.clone());
            }
        }
        t.bloqueados
            .sort_by_cached_key(|r| crate::programa::llave(r));
        t.bloqueados.dedup_by_key(|r| crate::programa::llave(r));
        t
    }

    fn decidir(&self, e: &Escucha, programa: String) -> Puesto {
        let p = &e.programa;
        let (mut puerto, mut proceso, mut ruta) = (false, false, false);
        let mut propio = false;
        for m in &self.marcas {
            match m {
                Marca::Puerto { puerto: n, udp } => puerto |= (*n, *udp) == (e.puerto, e.udp),
                Marca::Proceso(pid) => {
                    proceso |= *pid == p.pid && self.nacidos.get(pid).is_some_and(Option::is_some)
                }
                Marca::Programa(r) => ruta |= crate::programa::llave(r) == p.llave,
                Marca::Propio(n) => {
                    propio |= p.pid == std::process::id() && (*n, true) == (e.puerto, e.udp)
                }
            }
        }
        let (respuesta, motivo) = if siempre_cerrado(e.puerto) {
            (Respuesta::Cerrada(Motivo::Sistema), Motivo::Sistema)
        } else {
            let clase = if self.es_interprete_de_un_juego(p) {
                Clase::Persona
            } else {
                p.clase
            };
            match clase {
                Clase::Sistema => (Respuesta::Cerrada(Motivo::Sistema), Motivo::Sistema),
                // Una cápsula corre con el mismo ejecutable en otro proceso; la ruta sola no la distingue.
                Clase::Nosotros if puerto || proceso || propio => {
                    (Respuesta::Abierta, Motivo::Sala)
                }
                Clase::Nosotros => (Respuesta::Nuestra, Motivo::Sistema),
                _ if proceso || ruta => (Respuesta::Abierta, Motivo::Sala),
                // La cápsula pide un número sin saber quién escucha ahí: puede ser una base de datos de la persona. A un intérprete
                // sí le abre, porque con él corren juegos como Minecraft.
                _ if puerto && (clase != Clase::Trabajo || p.solo_interprete) => {
                    (Respuesta::Abierta, Motivo::Sala)
                }
                Clase::Trabajo => (Respuesta::Cerrada(Motivo::Trabajo), Motivo::Trabajo),
                Clase::Persona if self.es_mi_juego(p) || self.abierto_despues(e) => {
                    (Respuesta::Abierta, Motivo::Programa)
                }
                Clase::Persona if self.pasa(e) => (Respuesta::Abierta, Motivo::Mano),
                Clase::Persona => (ANTES, Motivo::Antes),
            }
        };
        Puesto {
            programa,
            proceso: Some(proceso_de(e)),
            respuesta,
            motivo,
            propio,
            tocada: AtomicBool::new(false),
        }
    }

    fn abierto_despues(&self, e: &Escucha) -> bool {
        self.inicio.is_some()
            && e.nacio > self.inicio
            && !self.adelantados.contains(&proceso_de(e))
            && !self.corrian.iter().any(|p| p.mismo(&e.programa))
    }

    fn pasa(&self, e: &Escucha) -> bool {
        // Del que no se sabe qué programa es, pasa al menos ese proceso.
        self.pasan
            .iter()
            .any(|(p, nacio)| p.mismo(&e.programa) || (p.pid, *nacio) == proceso_de(e))
    }

    /// Deja pasar a los programas que en `tabla` se enseñan con ese nombre y cerrados porque ya corrían.
    pub fn dejar_pasar(&mut self, programa: &str, tabla: &Tabla) -> bool {
        let suyos: Vec<Proceso> = tabla
            .puestos
            .values()
            .filter(|p| p.respuesta == ANTES && p.programa == programa)
            .filter_map(|p| p.proceso)
            .collect();
        for e in &self.escuchas {
            if suyos.contains(&proceso_de(e)) && !self.pasa(e) {
                self.pasan.push((e.programa.clone(), e.nacio));
            }
        }
        !suyos.is_empty()
    }

    fn es_mi_juego(&self, p: &Programa) -> bool {
        self.mis_juegos.iter().any(|j| p.esta_en(j))
    }

    fn es_interprete_de_un_juego(&self, p: &Programa) -> bool {
        let mut carpetas = self.mis_juegos.iter().chain(&self.alrededor);
        carpetas.any(|c| p.es_interprete_de(c))
    }
}

fn proceso_de(e: &Escucha) -> Proceso {
    (e.programa.pid, e.nacio)
}

impl Puesto {
    /// Cuánto cierra, para cuando dos programas comparten puerto.
    fn cierra(&self) -> u8 {
        match self.respuesta {
            Respuesta::Nuestra => 5,
            Respuesta::Cerrada(Motivo::Sistema) => 4,
            Respuesta::Cerrada(Motivo::Antes) => 2,
            // Por uno que ya corría se pregunta si es el juego: que no se pregunte si detrás hay una herramienta.
            Respuesta::Cerrada(_) => 3,
            // Lo que no se enseña no tapa a otro que también esté abierto.
            Respuesta::Abierta | Respuesta::Nadie => u8::from(!self.propio),
        }
    }
}

/// Si a un socket atado a `ip` le puede llegar algo de la burbuja. Uno en `::` también recibe IPv4 salvo que haya
/// pedido lo contrario, y eso la tabla no lo dice: se supone que sí.
fn alcanzable(ip: IpAddr, mi_ip: Ipv4Addr) -> bool {
    let v4 = match ip {
        IpAddr::V4(a) => a,
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(a) => a,
            None => return a.is_unspecified(),
        },
    };
    v4.is_unspecified() || v4 == mi_ip || es_aviso(v4, mi_ip)
}

/// Va para toda la sala: 255.255.255.255, el final de la red de la burbuja (no el de otra) o multidifusión.
pub fn es_aviso(a: Ipv4Addr, mi_ip: Ipv4Addr) -> bool {
    a.is_broadcast() || a.is_multicast() || (a.octets()[3] == 255 && en_la_red(a, mi_ip))
}

pub fn en_la_red(a: Ipv4Addr, mi_ip: Ipv4Addr) -> bool {
    a.octets()[..3] == mi_ip.octets()[..3]
}

impl Tabla {
    pub fn buscar(&self, puerto: u16, udp: bool) -> Respuesta {
        self.puestos
            .get(&(puerto, udp))
            .map_or(Respuesta::Nadie, |p| p.respuesta)
    }

    /// Alguien de la sala quiso llegar a ese puerto.
    pub fn tocar(&self, puerto: u16, udp: bool) {
        if let Some(p) = self.puestos.get(&(puerto, udp))
            && p.respuesta == ANTES
        {
            p.tocada.store(true, Relaxed);
        }
    }

    /// El programa que tiene ese puerto UDP quiso avisarle a toda la sala. Cuenta para todas sus puertas: muchos juegos
    /// avisan desde un puerto cualquiera y esperan a la gente en otro.
    pub fn quiso_avisar(&self, puerto: u16) {
        let Some(quien) = self.puestos.get(&(puerto, true)) else {
            return;
        };
        for p in self.puestos.values() {
            if p.respuesta == ANTES && p.proceso == quien.proceso {
                p.tocada.store(true, Relaxed);
            }
        }
    }

    /// Lo tocado en `vieja` lo sigue estando mientras la puerta sea del mismo proceso.
    pub fn heredar(&self, vieja: &Tabla) {
        for (llave, v) in &vieja.puestos {
            if v.tocada.load(Relaxed)
                && let Some(p) = self.puestos.get(llave)
                && p.proceso == v.proceso
            {
                p.tocada.store(true, Relaxed);
            }
        }
    }

    /// Puertos UDP que aquí estaban abiertos y en `nueva` ya no.
    pub fn udp_cerrados_en(&self, nueva: &Tabla) -> Vec<u16> {
        self.puestos
            .iter()
            .filter(|((puerto, udp), p)| {
                *udp && p.respuesta == Respuesta::Abierta
                    && nueva.buscar(*puerto, true) != Respuesta::Abierta
            })
            .map(|((puerto, _), _)| *puerto)
            .collect()
    }

    pub fn puertas(&self) -> Vec<Puerta> {
        let mut v: Vec<Puerta> = self
            .puestos
            .iter()
            .filter(|(_, p)| p.respuesta != Respuesta::Nuestra && !p.propio)
            .map(|((puerto, udp), p)| Puerta {
                puerto: *puerto,
                udp: *udp,
                programa: p.programa.clone(),
                abierta: p.respuesta == Respuesta::Abierta,
                motivo: p.motivo,
                tocada: p.tocada.load(Relaxed),
            })
            .collect();
        v.sort_unstable_by_key(|p| (p.puerto, p.udp));
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::Dueno;

    /// Un programa de Windows dentro de Proton: para Linux todos son el mismo ejecutable.
    fn en_wine(pid: u32, nacio: u64, puerto: u16, exe: &str) -> Escucha {
        let proton = "/opt/proton/files/bin/wine64-preloader";
        let nombre = exe.rsplit('\\').next().unwrap_or_default();
        let p = Programa::con_nombre(pid, Some(proton.into()), nombre, Dueno::Persona);
        Escucha {
            udp: true,
            ip: Ipv4Addr::UNSPECIFIED.into(),
            puerto,
            programa: Arc::new(p.en_wine(exe)),
            nacio: Some(nacio),
        }
    }

    #[test]
    fn varios_programas_en_el_mismo_wine() {
        let mi_ip = Ipv4Addr::new(192, 168, 213, 2);
        let uno = en_wine(1, 5, 1, r"\juegos\Uno\uno.exe");
        let sin_nombre = en_wine(2, 5, 2, "");
        let mut r = Reglas {
            inicio: Some(10),
            corrian: vec![uno.programa.clone(), sin_nombre.programa.clone()],
            escuchas: vec![
                uno,
                sin_nombre,
                en_wine(3, 20, 3, r"\juegos\Uno\uno.exe"),
                en_wine(4, 20, 4, r"\juegos\Dos\dos.exe"),
                // No se sabe cuál es: cuenta solo cuándo nació.
                en_wine(5, 20, 5, ""),
            ],
            ..Reglas::default()
        };
        let abiertas = |r: &Reglas| {
            let v = r.tabla(mi_ip).puertas();
            v.into_iter()
                .filter(|p| p.abierta)
                .map(|p| (p.puerto, p.motivo))
                .collect::<Vec<_>>()
        };
        assert_eq!(abiertas(&r), [(4, Motivo::Programa), (5, Motivo::Programa)]);
        assert!(r.dejar_pasar("uno", &r.tabla(mi_ip)));
        r.escuchas.push(en_wine(6, 30, 6, r"\juegos\Uno\uno.exe"));
        r.escuchas.push(en_wine(1, 5, 7, r"\juegos\Tres\tres.exe"));
        let mano = |p| (p, Motivo::Mano);
        assert_eq!(
            abiertas(&r)[..3],
            [mano(1), mano(3), (4, Motivo::Programa)],
            "y el puerto 2, que es otro del mismo Wine, no"
        );
        assert!(abiertas(&r).contains(&mano(6)));
    }
}
