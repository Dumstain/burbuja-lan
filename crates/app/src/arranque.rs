//! Lo que se le puede decir a Burbuja al abrirla.
use crate::unica::parece_enlace;
use std::{path::PathBuf, time::Instant};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pedido {
    pub datos: Option<PathBuf>,
    pub enlace: Option<String>,
    pub version: bool,
    /// Sin ventana: órdenes por la entrada y estado por la salida.
    pub consola: bool,
    /// La pregunta para quitar Burbuja, ya abierta. Quitar no quita nada solo.
    pub quitar: bool,
    /// Una escena del motor de mentira. Vacía si no dijo cuál.
    pub mentira: Option<String>,
}

/// Con esto llama el sistema cuando alguien toca un enlace. Lo que sigue lo escribió un desconocido, así que solo se mira
/// el enlace: un `burbuja://x" --datos "…` no puede colar otras opciones.
pub const ABRIR: &str = "--abrir";

/// Con esto llama Windows desde Aplicaciones instaladas.
pub const QUITAR: &str = "--quitar";

/// Lee los argumentos. Lo que no conoce se ignora: el sistema puede agregar los suyos y eso no debe impedir abrir.
pub fn leer(argumentos: impl IntoIterator<Item = String>) -> Pedido {
    let mut p = Pedido::default();
    let mut a = argumentos.into_iter().peekable();
    if a.next_if(|x| x == ABRIR).is_some() {
        p.enlace = a.next().filter(|x| parece_enlace(x));
        return p;
    }
    while let Some(x) = a.next() {
        match x.as_str() {
            "--version" | "-V" => p.version = true,
            "--consola" => p.consola = true,
            QUITAR => p.quitar = true,
            "--mentira" => {
                p.mentira = Some(a.next_if(|e| !e.starts_with('-')).unwrap_or_default());
            }
            "--datos" => p.datos = a.next().filter(|c| !c.is_empty()).map(PathBuf::from),
            _ if p.enlace.is_none() && parece_enlace(&x) => p.enlace = Some(x),
            _ => {}
        }
    }
    p
}

/// Cuánto tarda cada parte en abrir. Va al registro detallado (`BURBUJA_REGISTRO=debug`).
pub struct Etapas {
    inicio: Instant,
    antes: Instant,
}
impl Etapas {
    pub fn desde(inicio: Instant) -> Self {
        Etapas {
            inicio,
            antes: inicio,
        }
    }
    pub fn inicio(&self) -> Instant {
        self.inicio
    }
    pub fn lista(&mut self, parte: &str) {
        let ahora = Instant::now();
        let ms = |desde: Instant| (ahora - desde).as_secs_f32() * 1000.;
        tracing::debug!(
            "al abrir, {parte}: {:.1} ms; van {:.0}",
            ms(self.antes),
            ms(self.inicio)
        );
        self.antes = ahora;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_lee_lo_conocido_y_se_ignora_lo_demas() {
        let l = |s: &[&str]| leer(s.iter().map(|s| s.to_string()));
        assert_eq!(l(&[]), Pedido::default());
        assert!(l(&["--version"]).version);
        assert_eq!(
            l(&["--datos", "D:/x", "burbuja://sala/a"]),
            Pedido {
                datos: Some("D:/x".into()),
                enlace: Some("burbuja://sala/a".into()),
                ..Pedido::default()
            }
        );
        assert_eq!(l(&["--datos"]), Pedido::default());
        assert!(l(&["--consola"]).consola);
        assert_eq!(l(&["--mentira", "casa"]).mentira.as_deref(), Some("casa"));
        // Quien pidió la de mentira nunca acaba con la de verdad por no decir cuál.
        let sin_escena = l(&["--mentira", "--consola"]);
        assert_eq!(sin_escena.mentira.as_deref(), Some(""));
        assert!(sin_escena.consola);
        assert_eq!(
            l(&["-psn_0", "C:/algo.txt", "http://x", "burbuja://a b"]),
            Pedido::default()
        );
        assert_eq!(
            l(&[
                "--abrir",
                "burbuja://uno",
                "--datos",
                "//malo/x",
                "--consola",
                "--version"
            ]),
            Pedido {
                enlace: Some("burbuja://uno".into()),
                ..Pedido::default()
            }
        );
        assert_eq!(
            l(&["--abrir", "--datos", "burbuja://uno"]),
            Pedido::default()
        );
        assert!(l(&["--quitar"]).quitar);
        // Un enlace no puede pedir que se quite, ni con comillas adentro.
        for enlace in [
            &["--abrir", "burbuja://uno", "--quitar"][..],
            &["--abrir", "--quitar"],
            &["burbuja://--quitar"],
        ] {
            assert!(!l(enlace).quitar, "{enlace:?}");
        }
        assert_eq!(
            l(&["burbuja://uno", "burbuja://dos"]).enlace.as_deref(),
            Some("burbuja://uno")
        );
    }
}
