//! Lo que queda en la carpeta de datos es lo que [`crate::lo_mio`] dice, y nada más.
use super::*;
use comun::api::{Conexion, Respuesta};

fn archivos(carpeta: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    for x in std::fs::read_dir(carpeta).unwrap().flatten() {
        if x.path().is_dir() {
            v.extend(archivos(&x.path()));
        } else {
            v.push(x.path());
        }
    }
    v.sort();
    v
}
fn foto(color: u8) -> Carpeta {
    let c = Carpeta::nueva("foto");
    image::RgbImage::from_pixel(300, 300, image::Rgb([color, 40, 90]))
        .save(c.ruta().join("cara.png"))
        .unwrap();
    c
}

#[test]
fn lo_mio_nombra_todo_lo_que_escribe_un_motor_muy_usado() {
    let carpeta = Arc::new(Carpeta::nueva("Ana"));
    // Dos veces se encontró su lista de juegos estropeada.
    for _ in 0..2 {
        std::fs::write(carpeta.ruta().join("juegos.json"), "{ esto no").unwrap();
        Nodo::en(carpeta.clone(), |_| {}).apagar();
    }
    // El registro de estas pruebas es uno para todas: aquí van los nombres que usa el de verdad.
    for r in ["registro.txt", "registro.anterior.txt"] {
        std::fs::write(carpeta.ruta().join(r), "x").unwrap();
    }
    let ana = Nodo::en(carpeta.clone(), |_| {});
    let beto = Nodo::nuevo("Beto");
    ana.bien(Orden::PonerNombre("Ana".into()));
    let (mia, suya) = (foto(200), foto(90));
    ana.bien(Orden::PonerFoto(mia.ruta().join("cara.png")));
    beto.bien(Orden::PonerFoto(suya.ruta().join("cara.png")));
    amigos(&ana, &beto);
    ana.espera("la foto de Beto", |e| {
        e.amigos
            .first()
            .is_some_and(|a| ana.imagen(&a.foto).is_some())
    });
    // Una solicitud que nadie contesta, y otra a un número.
    let caro = Nodo::nuevo("Caro");
    caro.bien(Orden::AbrirEnlace(ana.estado().yo.enlace.clone()));
    ana.espera("la solicitud", |e| !e.solicitudes.is_empty());
    ana.espera("con red", |e| e.red == Conexion::Lista);
    ana.bien(Orden::AbrirEnlace("4242424242424242".into()));
    ana.espera("los números", |e| {
        e.amigos.iter().all(|a| !a.numero.is_empty())
    });
    *ana.juegos.0.con_iconos.lock().unwrap() = true;
    ana.juegos.poner("Blur", "Blur.exe", Some(42640));
    let r = ana.pedir(Orden::BuscarJuegos).unwrap();
    assert!(!matches!(r, Respuesta::Argumentos { .. }));
    ana.instalar(Path::new(SALUDO));
    ana.bien(Orden::Ajustar(comun::api::Ajustes {
        ocultar_ip: true,
        ..ana.estado().ajustes.clone()
    }));
    sala_de_una(&ana);
    ana.apagar();

    let hay = archivos(carpeta.ruta());
    let nombre = |r: &PathBuf| {
        r.strip_prefix(carpeta.ruta())
            .unwrap()
            .display()
            .to_string()
    };
    let nombres: Vec<String> = hay.iter().map(nombre).collect();
    for tema in [
        "perfil",
        "amigos",
        "pendientes",
        "numeros",
        "juegos",
        "ajustes",
    ] {
        assert!(
            nombres.contains(&format!("{tema}.json")),
            "{tema}: {nombres:?}"
        );
    }
    assert!(nombres.contains(&"llave".to_string()));
    let cuantos = |que: &str| nombres.iter().filter(|n| n.contains(que)).count();
    assert_eq!(cuantos("juegos.json.roto"), 2, "{nombres:?}");
    assert!(
        cuantos("imagenes") >= 2,
        "la suya y la de Beto: {nombres:?}"
    );
    assert_eq!(
        (cuantos("iconos"), cuantos("saludo")),
        (1, 1),
        "{nombres:?}"
    );

    let mio = crate::lo_mio(carpeta.ruta());
    let sin_nombrar: Vec<_> = hay.iter().filter(|r| !mio.archivos.contains(r)).collect();
    assert!(sin_nombrar.is_empty(), "{sin_nombrar:?}");
    for a in &mio.archivos {
        std::fs::remove_file(a).unwrap();
    }
    for c in &mio.carpetas {
        std::fs::remove_dir(c).unwrap();
    }
    assert_eq!(std::fs::read_dir(carpeta.ruta()).unwrap().count(), 0);
}

fn sala_de_una(n: &Nodo) {
    abrir(n);
    n.bien(Orden::Salir);
}

/// La 0.1.0 no guardaba si la persona leyó que oculta es más lenta: se conserva lo que eligió y se le puede preguntar. Lo que conteste
/// queda para otro día.
#[test]
fn un_perfil_de_la_0_1_0_no_sabe_si_leyo_el_costo_de_ir_oculto() {
    let carpeta = Arc::new(Carpeta::nueva("de-antes"));
    let de_antes = r#"{"version":1,"datos":{"sonido":false,"ocultar_ip":true}}"#;
    std::fs::write(carpeta.ruta().join("ajustes.json"), de_antes).unwrap();
    let ana = Nodo::en(carpeta.clone(), |_| {});
    let ajustes = ana.estado().ajustes.clone();
    assert!(ajustes.ocultar_ip && !ajustes.conoce_oculta && !ajustes.sonido);
    ana.bien(Orden::Ajustar(comun::api::Ajustes {
        conoce_oculta: true,
        ..ajustes
    }));
    ana.apagar();
    let ana = Nodo::en(carpeta, |_| {});
    let ajustes = ana.estado().ajustes.clone();
    assert!(ajustes.ocultar_ip && ajustes.conoce_oculta);
}
