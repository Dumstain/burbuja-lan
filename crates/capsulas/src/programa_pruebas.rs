use super::*;
use crate::tienda::ayuda::Temporal;
use std::fs;

fn paquete(seccion: &str) -> Paquete {
    let toml = format!(
        "formato = 1\nid = \"uno\"\nnombre = \"Uno\"\nautor = \"A\"\nversion = \"1\"\nlicencia = \"MIT\"\nclase = \"programa\"\n[resumen]\nes = \"x\"\n[programa]\nnombre = {{ es = \"S\" }}\n{seccion}"
    );
    Paquete::nuevo([("capsula.toml".to_string(), toml.into_bytes())].into()).unwrap()
}
fn sala() -> DatosSala {
    DatosSala {
        soy_anfitrion: true,
        anfitrion: "--malo \"x\"".into(),
        ip_anfitrion: [192, 168, 213, 1].into(),
        mi_nombre: "Ana".into(),
        mi_ip: [192, 168, 213, 1].into(),
    }
}

#[test]
fn la_orden_exacta() {
    let t = Temporal::nueva("orden");
    let elegido = t.0.join("mi servidor.exe");
    fs::write(&elegido, "").unwrap();
    let p = paquete(
        "busca = [\"mi servidor.exe\"]\nargumentos = [\"--host\", \"{mi_ip}\", \"--titulo\", \"Sala de {anfitrion}\"]",
    );
    let o = preparar(&p, &elegido, &sala()).unwrap();
    assert_eq!(
        (&o.programa, o.carpeta.as_path()),
        (&elegido, t.0.as_path())
    );
    assert_eq!(
        o.argumentos,
        ["--host", "192.168.213.1", "--titulo", "Sala de malo x"]
    );
    assert_eq!(
        o.to_string(),
        format!(
            "\"{}\" --host 192.168.213.1 --titulo \"Sala de malo x\"",
            elegido.display()
        )
    );

    fs::write(t.0.join("otro.exe"), "").unwrap();
    assert!(
        preparar(&p, &t.0.join("otro.exe"), &sala())
            .unwrap_err()
            .es
            .contains("mi servidor.exe")
    );
    assert!(
        preparar(&p, Path::new("mi servidor.exe"), &sala()).is_err(),
        "sin ruta completa no"
    );
    fs::remove_file(&elegido).unwrap();
    assert!(
        preparar(&p, &elegido, &sala())
            .unwrap_err()
            .es
            .contains("no existe")
    );
}

/// Aunque el nombre pase, nada de lo que trae Windows es «el servidor que la persona ya tiene».
#[cfg(windows)]
#[test]
fn lo_de_windows_no_es_un_servidor() {
    let sistema = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    let p = paquete("busca = [\"where.exe\"]\nargumentos = [\"/?\"]");
    for elegido in [
        sistema.join("where.exe"),
        sistema.join(r"..\SYSTEM32\where.exe"),
    ] {
        assert!(elegido.is_file());
        assert_eq!(
            preparar(&p, &elegido, &sala()).unwrap_err().campo,
            "programa"
        );
    }
    let t = Temporal::nueva("where");
    fs::write(t.0.join("where.exe"), "").unwrap();
    assert!(preparar(&p, &t.0.join("where.exe"), &sala()).is_ok());
}

#[test]
fn listo_partido_en_dos() {
    let d = Diario::default();
    let mut o = Oido {
        busca: Some(b"Listening on".to_vec()),
        cola: Vec::new(),
        renglon: Vec::new(),
    };
    assert!(!o.oir(b"arrancando\r\nList", &d));
    assert!(!o.oir(b"ening o", &d));
    assert!(o.oir(b"n 0.0.0.0", &d));
    assert!(
        !o.oir(b"\nListening on otra vez\n", &d),
        "solo avisa una vez"
    );
    // Mucho texto sin un solo salto de línea no se guarda entero.
    for _ in 0..100 {
        o.oir(&[b'x'; 4096], &d);
    }
    assert!(o.renglon.len() <= 8192 && o.cola.is_empty());
}
