//! `registro.txt`: lo que cuentan nuestras piezas. Nunca lleva una IP: las bibliotecas de red van apagadas y todo pasa por
//! [`tapar`] antes de escribirse.
use std::{
    fmt::{self, Write as _},
    fs::{self, File, OpenOptions},
    io::Write as _,
    net::{Ipv6Addr, SocketAddrV6},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};
use tracing::{
    Event, Level, Metadata, Subscriber,
    field::{Field, Visit},
    level_filters::LevelFilter,
    span,
};

const TOPE: u64 = 1 << 20;
const TOPE_RENGLON: usize = 2000;
/// Lo que no está aquí no se escribe: iroh, noq, netwatch, portmapper y compañía ponen direcciones en sus mensajes.
const NUESTRAS: [&str; 14] = [
    "adaptador",
    "app",
    "burbuja",
    "capsulas",
    "comun",
    "escena",
    "escudo",
    "juegos",
    "lienzo",
    "motor",
    "piloto",
    "red",
    "sonido",
    "textos",
];

/// Si otra parte del programa ya puso su propio registro, se queda ese.
pub(crate) fn poner(datos: &Path) {
    let detalle = std::env::var("BURBUJA_REGISTRO").is_ok_and(|v| v == "debug");
    let r = Registro {
        nivel: if detalle { Level::DEBUG } else { Level::INFO },
        archivo: Mutex::new(Archivo {
            ruta: datos.join("registro.txt"),
            abierto: None,
            largo: 0,
        }),
    };
    let _ = tracing::subscriber::set_global_default(r);
}

struct Registro {
    nivel: Level,
    archivo: Mutex<Archivo>,
}
struct Archivo {
    ruta: PathBuf,
    abierto: Option<File>,
    largo: u64,
}

impl Archivo {
    /// Un registro que no se puede escribir no debe estorbar a nadie.
    fn anotar(&mut self, renglon: &str) {
        if self.abierto.is_some() && self.largo + renglon.len() as u64 > TOPE {
            self.abierto = None;
            let _ = fs::rename(
                &self.ruta,
                self.ruta.with_file_name("registro.anterior.txt"),
            );
        }
        if self.abierto.is_none() {
            let mut o = OpenOptions::new();
            o.create(true).append(true);
            // Dice quién es mi gente y a qué horas juego: solo para la persona.
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            self.abierto = o.open(&self.ruta).ok();
            self.largo = self
                .abierto
                .as_ref()
                .and_then(|a| a.metadata().ok())
                .map_or(0, |m| m.len());
        }
        if let Some(a) = &mut self.abierto
            && a.write_all(renglon.as_bytes()).is_ok()
        {
            self.largo += renglon.len() as u64;
        }
    }
}

impl Subscriber for Registro {
    fn enabled(&self, m: &Metadata<'_>) -> bool {
        let pieza = m.target().split("::").next().unwrap_or_default();
        m.is_event() && *m.level() <= self.nivel && NUESTRAS.contains(&pieza)
    }
    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(self.nivel.into())
    }
    fn event(&self, e: &Event<'_>) {
        let mut texto = Texto::default();
        e.record(&mut texto);
        let segundos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let m = e.metadata();
        let dicho: String = tapar(&(texto.mensaje + &texto.campos))
            .chars()
            .take(TOPE_RENGLON)
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let renglon = format!(
            "{} {:5} {} {dicho}\n",
            fecha(segundos),
            m.level(),
            m.target()
        );
        self.archivo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .anotar(&renglon);
    }
    fn new_span(&self, _: &span::Attributes<'_>) -> span::Id {
        span::Id::from_u64(1)
    }
    fn record(&self, _: &span::Id, _: &span::Record<'_>) {}
    fn record_follows_from(&self, _: &span::Id, _: &span::Id) {}
    fn enter(&self, _: &span::Id) {}
    fn exit(&self, _: &span::Id) {}
}

#[derive(Default)]
struct Texto {
    mensaje: String,
    campos: String,
}
impl Visit for Texto {
    fn record_debug(&mut self, campo: &Field, v: &dyn fmt::Debug) {
        let _ = match campo.name() {
            "message" => write!(self.mensaje, "{v:?}"),
            n => write!(self.campos, " {n}={v:?}"),
        };
    }
}

/// `2026-12-26 07:40:05`, en hora universal.
fn fecha(segundos: u64) -> String {
    // Del número de día a la fecha: cuenta desde el 1 de marzo del año 0, así el día bisiesto queda al final.
    let dia = (segundos / 86400) as i64 + 719_468;
    let era = dia / 146_097;
    let d = dia % 146_097;
    let a = (d - d / 1460 + d / 36_524 - d / 146_096) / 365;
    let del_anio = d - (365 * a + a / 4 - a / 100);
    let m = (5 * del_anio + 2) / 153;
    let (mes, dia) = (
        if m < 10 { m + 3 } else { m - 9 },
        del_anio - (153 * m + 2) / 5 + 1,
    );
    let anio = a + era * 400 + i64::from(mes <= 2);
    let s = segundos % 86400;
    format!(
        "{anio:04}-{mes:02}-{dia:02} {:02}:{:02}:{:02}",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// Cambia cualquier dirección IP por `(ip)`.
pub(crate) fn tapar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    while !resto.is_empty() {
        let de_palabra = |c: char| c.is_alphanumeric() || matches!(c, ':' | '.' | '%' | '_');
        let fin = resto.find(|c| !de_palabra(c)).unwrap_or(resto.len());
        let (palabra, sigue) = resto.split_at(fin);
        if es_ip6(palabra) {
            salida.push_str("(ip)");
        } else {
            tapar_ip4(palabra, &mut salida);
        }
        let mut letras = sigue.chars();
        salida.extend(letras.next());
        resto = letras.as_str();
    }
    salida
}

fn es_ip6(palabra: &str) -> bool {
    if palabra.matches(':').count() < 2 {
        return false;
    }
    let sin_zona = palabra.split('%').next().unwrap_or_default();
    let sirve = |s: &str| {
        s.parse::<Ipv6Addr>().is_ok() || format!("[{s}]:1").parse::<SocketAddrV6>().is_ok()
    };
    // `:` al final es puntuación, y el último grupo puede ser en realidad un puerto pegado.
    let limpia = sin_zona
        .strip_suffix("::")
        .map_or(sin_zona.trim_end_matches([':', '.']), |_| sin_zona);
    let sin_puerto = limpia.rsplit_once(':').map_or("", |(ip, _)| ip);
    limpia != "::" && (sirve(limpia) || (sin_puerto.matches(':').count() >= 2 && sirve(sin_puerto)))
}

fn tapar_ip4(palabra: &str, salida: &mut String) {
    let b = palabra.as_bytes();
    let (mut i, mut copiado) = (0, 0);
    while i < b.len() {
        let empieza = b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_digit());
        match empieza.then(|| largo_ip4(&b[i..])).flatten() {
            Some(n) => {
                salida.push_str(&palabra[copiado..i]);
                salida.push_str("(ip)");
                i += n;
                copiado = i;
            }
            None => i += 1,
        }
    }
    salida.push_str(&palabra[copiado..]);
}

/// Cuatro grupos de una a tres cifras separados por puntos.
fn largo_ip4(b: &[u8]) -> Option<usize> {
    let mut i = 0;
    for grupo in 0..4 {
        if grupo > 0 {
            (b.get(i) == Some(&b'.')).then_some(())?;
            i += 1;
        }
        let cifras = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        (1..=3).contains(&cifras).then_some(())?;
        i += cifras;
    }
    Some(i)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tapa_toda_direccion() {
        for (antes, queda) in [
            (
                "de 203.0.113.7:4433 a [2001:db8::1]:9",
                "de (ip):4433 a [(ip)]:9",
            ),
            ("Ip(10.0.0.1)", "Ip((ip))"),
            ("addr=fe80::1%12, sigue", "addr=(ip), sigue"),
            ("x192.168.1.9y", "x(ip)y"),
            ("::ffff:1.2.3.4", "(ip)"),
            ("2001:db8:0:1:2:3:4:5:4433", "(ip)"),
            ("a 2001:db8::7: no contesta", "a (ip) no contesta"),
        ] {
            assert_eq!(tapar(antes), queda, "{antes}");
        }
        for igual in [
            "motor::cerebro::sala",
            "12:30:45",
            "versión 1.101.0",
            "sala abcd2345 lista: 3 personas",
            "ñ…::",
            "a:b",
        ] {
            assert_eq!(tapar(igual), igual);
        }
    }

    #[test]
    fn fechas_conocidas() {
        assert_eq!(fecha(0), "1970-01-01 00:00:00");
        assert_eq!(fecha(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(fecha(1_798_270_805), "2026-12-26 07:40:05");
    }

    #[test]
    fn da_vuelta_al_llegar_al_tope() {
        let c = crate::pruebas::Carpeta::nueva("registro");
        let mut a = Archivo {
            ruta: c.ruta().join("registro.txt"),
            abierto: None,
            largo: 0,
        };
        let renglon = "x".repeat(99_999) + "\n";
        for _ in 0..25 {
            a.anotar(&renglon);
        }
        let largo = |n: &str| fs::metadata(c.ruta().join(n)).unwrap().len();
        assert!(largo("registro.txt") <= TOPE && largo("registro.anterior.txt") <= TOPE);
        assert_eq!(
            fs::read_dir(c.ruta()).unwrap().count(),
            2,
            "solo una copia anterior"
        );
        #[cfg(unix)]
        for n in ["registro.txt", "registro.anterior.txt"] {
            use std::os::unix::fs::PermissionsExt;
            let permisos = fs::metadata(c.ruta().join(n)).unwrap().permissions();
            assert_eq!(permisos.mode() & 0o777, 0o600, "{n}");
        }
    }
}
