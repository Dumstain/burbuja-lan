//! El motor sin ventana: una orden en JSON por renglón de la entrada, y lo que pasa, en JSON, por la salida.
use comun::api::{Estado, Motor, Orden, Resultado};
use serde::Serialize;
use std::{
    io::{BufRead, Read, Write},
    sync::{
        Arc, Condvar, Mutex, PoisonError,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

const ENTRE_FOTOS: Duration = Duration::from_millis(200);
const TOPE_RENGLON: u64 = 64 << 10;
/// Lo que se espera a las órdenes sin contestar cuando se cierra la entrada.
const ULTIMAS: Duration = Duration::from_secs(10);

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Renglon<'a> {
    Estado(&'a Estado),
    Suceso(comun::api::Suceso),
    Respuesta(Resultado),
    Error(&'a str),
}

type Salida<S> = Arc<Mutex<S>>;
fn decir<S: Write>(salida: &Salida<S>, r: &Renglon) {
    let mut s = salida.lock().unwrap_or_else(PoisonError::into_inner);
    // Si ya nadie lee, no hay a quién contárselo.
    if serde_json::to_writer(&mut *s, r).is_ok() {
        let _ = s.write_all(b"\n").and_then(|()| s.flush());
    }
}

/// La clave del puente propio no sale por aquí: esta salida suele acabar en un archivo.
fn sin_clave(e: &Estado) -> Estado {
    let mut e = e.clone();
    if let Some(p) = &mut e.ajustes.puente
        && let Some((_, lugar)) = p.split_once('@')
    {
        *p = format!("https://***@{lugar}");
    }
    e
}

/// Un renglón que no se entendió se repite, menos si puede llevar esa misma clave: a medio escribir no se sabe dónde acaba.
fn para_repetir(renglon: &str) -> &str {
    let suena = |que| renglon.to_lowercase().contains(que);
    if renglon.contains('@') || suena("puente") || suena("\\u") {
        "(no se repite: puede llevar la clave de un puente)"
    } else {
        renglon
    }
}

#[derive(Default)]
struct Timbre {
    /// Hay algo nuevo, y ya se acabó.
    estado: Mutex<(bool, bool)>,
    suena: Condvar,
}
impl Timbre {
    fn tocar(&self, fin: bool) {
        let mut e = self.estado.lock().unwrap_or_else(PoisonError::into_inner);
        *e = (true, e.1 || fin);
        self.suena.notify_all();
    }
    /// Espera a que haya algo. Falso si ya se acabó.
    fn esperar(&self) -> bool {
        let e = self.estado.lock().unwrap_or_else(PoisonError::into_inner);
        let mut e = self
            .suena
            .wait_while(e, |e| !e.0)
            .unwrap_or_else(PoisonError::into_inner);
        e.0 = false;
        !e.1
    }
}

pub(crate) fn correr<S: Write + Send + 'static>(
    motor: Arc<dyn Motor>,
    entrada: impl BufRead,
    salida: S,
) -> anyhow::Result<()> {
    let salida = Arc::new(Mutex::new(salida));
    let timbre = Arc::<Timbre>::default();
    let t = timbre.clone();
    motor.al_cambiar(Arc::new(move || t.tocar(false)));
    timbre.tocar(false);

    let (m, s, t) = (motor.clone(), salida.clone(), timbre.clone());
    let narra = thread::Builder::new()
        .name("consola-narra".into())
        .spawn(move || {
            let mut vista = 0;
            loop {
                let sigue = t.esperar();
                for x in m.sucesos() {
                    decir(&s, &Renglon::Suceso(x));
                }
                let e = m.estado();
                if e.version != vista {
                    vista = e.version;
                    decir(&s, &Renglon::Estado(&sin_clave(&e)));
                }
                if !sigue {
                    return;
                }
                thread::sleep(ENTRE_FOTOS);
            }
        })?;

    // Se contestan en el orden en que se pidieron, aunque unas tarden más que otras.
    let (anotar, pendientes) = mpsc::channel::<Receiver<Resultado>>();
    let (avisa, terminado) = mpsc::channel::<()>();
    let s = salida.clone();
    thread::Builder::new()
        .name("consola-responde".into())
        .spawn(move || {
            for p in pendientes {
                if let Ok(r) = p.recv() {
                    decir(&s, &Renglon::Respuesta(r));
                }
            }
            drop(avisa);
        })?;

    leer(entrada, |renglon| {
        match serde_json::from_str::<Orden>(renglon) {
            Ok(o) => _ = anotar.send(motor.mandar(o)),
            Err(_) => decir(&salida, &Renglon::Error(para_repetir(renglon))),
        }
    });
    drop(anotar);
    let _ = terminado.recv_timeout(ULTIMAS);
    motor.apagar();
    timbre.tocar(true);
    let desde = Instant::now();
    while !narra.is_finished() && desde.elapsed() < Duration::from_secs(1) {
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

/// Renglón por renglón, con tope: uno sin fin no debe llenar la memoria.
fn leer(mut entrada: impl BufRead, mut cada: impl FnMut(&str)) {
    let mut v = vec![];
    let mut sobra = false;
    loop {
        v.clear();
        match entrada
            .by_ref()
            .take(TOPE_RENGLON)
            .read_until(b'\n', &mut v)
        {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let completo = v.ends_with(b"\n") || (v.len() as u64) < TOPE_RENGLON;
        let texto = String::from_utf8_lossy(&v);
        let texto = texto.trim();
        if !sobra && !completo {
            cada("(renglón demasiado largo)");
        } else if !sobra && !texto.is_empty() {
            cada(texto);
        }
        sobra = !completo;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn renglones_con_tope() {
        let largo = "x".repeat(200_000);
        let texto = format!("uno\n\n  dos \n{largo}\ntres");
        let mut v = vec![];
        leer(texto.as_bytes(), |r| v.push(r.to_string()));
        assert_eq!(v, ["uno", "dos", "(renglón demasiado largo)", "tres"]);
    }

    #[test]
    fn la_clave_del_puente_no_sale() {
        let mut e = Estado::default();
        e.ajustes.puente = Some("https://secreta@puente.org:444".into());
        assert_eq!(
            sin_clave(&e).ajustes.puente.as_deref(),
            Some("https://***@puente.org:444")
        );
        // Tampoco en una orden mal escrita.
        for malo in [
            r#"{"Ajustar":{"puente":"https://secreta@puente.org"}"#,
            r#"{"Ajustar":{"Puente":"https://secreta"#,
            r#"{"x":"https:\/\/secreta\u0040puente.org""#,
        ] {
            assert!(!para_repetir(malo).contains("secreta"), "{malo}");
        }
        assert_eq!(para_repetir("\"AbrirSal"), "\"AbrirSal");
    }
}
