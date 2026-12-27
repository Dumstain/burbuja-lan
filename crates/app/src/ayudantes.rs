//! Los otros dos oficios del mismo ejecutable: el ayudante de la tarjeta de red y el encierro de las cápsulas. Viven en
//! sus propios crates; aquí solo se decide a quién llamar, antes de que exista ventana o gráfico alguno.

pub const ADAPTADOR: &str = "--adaptador";
pub const CAPSULA: &str = "--capsula";

/// Si el primer argumento pide uno de los dos oficios, lo cumple y devuelve con qué número salir.
pub fn atender(argumentos: &[String]) -> Option<i32> {
    let (oficio, resto) = argumentos.split_first()?;
    match oficio.as_str() {
        ADAPTADOR => Some(adaptador(resto)),
        CAPSULA => Some(capsula(resto)),
        _ => None,
    }
}

#[cfg(feature = "completa")]
fn adaptador(resto: &[String]) -> i32 {
    ::adaptador::ayudante(resto)
}
#[cfg(feature = "completa")]
fn capsula(resto: &[String]) -> i32 {
    ::capsulas::encerrado(resto)
}

#[cfg(not(feature = "completa"))]
fn adaptador(_: &[String]) -> i32 {
    2
}
#[cfg(not(feature = "completa"))]
fn capsula(_: &[String]) -> i32 {
    2
}

#[cfg(test)]
mod pruebas {
    use super::atender;

    #[test]
    fn solo_cuenta_el_primer_argumento() {
        let v = |s: &[&str]| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(atender(&v(&[])), None);
        // Un enlace que traiga la palabra no convierte a la app en ayudante.
        assert_eq!(atender(&v(&["burbuja://x", "--adaptador"])), None);
        assert_eq!(atender(&v(&["--datos", "--capsula"])), None);
    }
}
