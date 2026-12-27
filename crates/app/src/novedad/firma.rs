//! La firma de `release.json`. Quien se robe la cuenta donde se publica no puede mandarle un programa a nadie: le falta la
//! llave privada, que vive solo en la PC de quien publica. Se crea y se usa con `examples/firmar.rs`.
use anyhow::{Context, ensure};
use ed25519_dalek::{Signature, VerifyingKey};

/// Las llaves públicas que valen, en hexadecimal: la de siempre y una de repuesto. Con las dos vacías no se le pregunta nada a
/// nadie.
const LLAVES: [&str; 2] = [
    "fec50a9f03cc38bfa26f348972077bc29299e4d99b411da480d07251802eccde",
    "",
];

/// Va delante de lo que se firma: así esta llave no sirve para otra cosa, ni otra firma suya sirve aquí.
const PREFIJO: &[u8] = b"Burbuja LAN, release.json, 1\n";

pub fn llaves() -> Vec<VerifyingKey> {
    LLAVES.iter().filter_map(|l| llave(l)).collect()
}

/// Lee una llave pública. Las débiles, con las que cualquiera puede firmar, no valen.
pub fn llave(hexa: &str) -> Option<VerifyingKey> {
    let l = VerifyingKey::from_bytes(&de_hexa(hexa)?).ok()?;
    (!l.is_weak()).then_some(l)
}

/// Lo que de verdad se firma.
pub fn mensaje(release: &[u8]) -> Vec<u8> {
    [PREFIJO, release].concat()
}

/// `firma`: lo que dice `release.json.firma`, 128 cifras hexadecimales.
pub fn revisar(release: &[u8], firma: &[u8], llaves: &[VerifyingKey]) -> anyhow::Result<()> {
    let firma = std::str::from_utf8(firma).ok().and_then(de_hexa);
    let firma = Signature::from_bytes(&firma.context("la firma está mal escrita")?);
    let m = mensaje(release);
    ensure!(
        llaves.iter().any(|l| l.verify_strict(&m, &firma).is_ok()),
        "la firma no es de quien publica Burbuja"
    );
    Ok(())
}

pub fn a_hexa(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Justo esas cifras, sin contar los espacios de las orillas.
pub fn de_hexa<const N: usize>(texto: &str) -> Option<[u8; N]> {
    let t = texto.trim().as_bytes();
    if t.len() != 2 * N {
        return None;
    }
    let mut v = [0; N];
    for (b, [alta, baja]) in v.iter_mut().zip(t.as_chunks().0) {
        let cifra = |c: &u8| char::from(*c).to_digit(16);
        *b = (cifra(alta)? * 16 + cifra(baja)?) as u8;
    }
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_llaves_del_programa_estan_vacias_o_bien_escritas() {
        for l in LLAVES {
            assert!(l.is_empty() || llave(l).is_some(), "{l}");
        }
    }

    #[test]
    fn el_hexadecimal_va_y_vuelve_y_lo_mal_escrito_no_pasa() {
        assert_eq!(de_hexa::<3>(&a_hexa(&[0, 171, 255])), Some([0, 171, 255]));
        assert_eq!(de_hexa::<2>(" 00Ff\r\n"), Some([0, 255]));
        for malo in ["", "00f", "00ff0", "0x00", "+f+f", "ñññ", "zzzz"] {
            assert_eq!(de_hexa::<2>(malo), None, "{malo}");
        }
    }

    #[test]
    fn una_llave_debil_no_vale() {
        assert!(llave(&a_hexa(&[0; 32])).is_none());
        assert!(llave(&format!("01{}", "00".repeat(31))).is_none());
    }
}
