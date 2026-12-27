use super::*;
use comun::api::{Ajustes, Codigo};
use std::io::{BufReader, Read, Write};

#[test]
fn todo_se_conserva_al_volver_a_abrir() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    amigos(&ana, &beto);
    let ajustes = Ajustes {
        ocultar_ip: true,
        sonido: false,
        ..ana.estado().ajustes.clone()
    };
    ana.bien(Orden::Ajustar(ajustes.clone()));
    ana.juegos.poner("Cometa", "Cometa.exe", None);
    ana.bien(Orden::BuscarJuegos);
    let (antes, carpeta) = (ana.estado(), ana.carpeta.clone());
    ana.apagar();
    // Hacerlo dos veces, o pedir algo después, no truena.
    ana.apagar();
    assert!(ana.pedir(Orden::AbrirSala).is_err());
    // Ni aunque se acabe de golpe, sin que nadie alcance a leer lo que se pidió.
    beto.motor.matar();
    assert!(beto.pedir(Orden::AbrirSala).is_err());

    std::fs::write(carpeta.ruta().join("pendientes.json"), b"{ esto no es").unwrap();
    let ana = Nodo::en(carpeta.clone(), |_| {});
    let e = ana.estado();
    assert_eq!(
        (&e.yo.id, &e.yo.nombre, &e.ajustes),
        (&antes.yo.id, &antes.yo.nombre, &ajustes)
    );
    assert_eq!(e.amigos[0].nombre, "Beto");
    assert!(e.yo.nacido);
    let aparte = std::fs::read_dir(carpeta.ruta())
        .unwrap()
        .flatten()
        .any(|f| {
            f.file_name().to_string_lossy().contains("pendientes")
                && f.file_name().to_string_lossy().contains("roto")
        });
    assert!(aparte, "el archivo roto se aparta, no se borra");
}

/// Con el disco lleno de trabajo cada archivo tarda: cerrar espera a que entre lo último, y el segundo que lo pide espera con el primero.
#[test]
fn con_el_disco_ocupado_cerrar_no_pierde_lo_ultimo() {
    let ana = Nodo::con("Ana", |o| o.disco_tarda = Duration::from_secs(1));
    let beto = Nodo::nuevo("Beto");
    amigos(&ana, &beto);
    let ajustes = Ajustes {
        sonido: false,
        ..ana.estado().ajustes.clone()
    };
    ana.bien(Orden::Ajustar(ajustes.clone()));
    ana.juegos.poner("Cometa", "Cometa.exe", None);
    ana.bien(Orden::BuscarJuegos);
    let (nombre, carpeta) = (ana.estado().yo.nombre.clone(), ana.carpeta.clone());
    thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                ana.apagar();
                let guardado = std::fs::read_to_string(carpeta.ruta().join("ajustes.json"));
                assert!(guardado.unwrap().contains("\"sonido\": false"));
            });
        }
    });
    let ana = Nodo::en(carpeta, |_| {});
    let e = ana.estado();
    assert_eq!((&e.yo.nombre, &e.ajustes), (&nombre, &ajustes));
    assert_eq!(e.amigos.len(), 1);
    assert_eq!(e.amigos[0].nombre, "Beto");
    assert!(e.juegos.iter().any(|j| j.nombre == "Cometa"));
}

/// Un disco que no contesta no deja a nadie esperando: quien estaba en la sala se entera antes, y cerrar también tiene fin.
#[test]
fn con_el_disco_atorado_los_demas_se_enteran_antes() {
    let ana = Nodo::con("Ana", |o| o.disco_tarda = Duration::from_secs(60));
    let beto = Nodo::nuevo("Beto");
    amigos(&ana, &beto);
    sala_de(&[&ana, &beto]);
    let desde = Instant::now();
    let (cerro, se_entero) = thread::scope(|s| {
        let cierre = s.spawn(|| {
            ana.apagar();
            desde.elapsed()
        });
        beto.espera("sin sala", |e| e.sala.is_none());
        let se_entero = desde.elapsed();
        (cierre.join().unwrap(), se_entero)
    });
    eprintln!("se enteró a los {se_entero:?} y cerró a los {cerro:?}");
    assert!(cerro >= Duration::from_secs(10), "{cerro:?}");
    assert!(se_entero < cerro, "{se_entero:?} y {cerro:?}");
}

/// Pase lo que pase: ni un motor que no contesta ni un disco atorado alargan la despedida. Son menos de 3 s, que cuida `motor.rs` al compilar; aquí
/// sobra lugar para una PC llena.
#[test]
fn la_despedida_no_espera_a_nadie() {
    let ana = Nodo::con("Ana", |o| o.disco_tarda = Duration::from_secs(60));
    ana.congelar(Duration::from_secs(20));
    let desde = Instant::now();
    assert!(ana.despedirse());
    let tardo = desde.elapsed();
    assert!(tardo < Duration::from_secs(8), "{tardo:?}");
    assert!(!ana.despedirse(), "ya se había despedido");
}

#[test]
fn apagar_con_todo_encendido() {
    let _turno = TURNO_DE_SALUDO
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let todos = ["Ana", "Beto", "Caro"].map(Nodo::nuevo);
    let [ana, beto, caro] = &todos;
    amigos(ana, beto);
    sala_de(&[ana, beto, caro]);
    ana.instalar(SALUDO.as_ref());
    ana.bien(Orden::UsarCapsula {
        id: "saludo".into(),
        programa: None,
    });
    ana.espera("con servidor", |e| {
        e.sala.as_ref().unwrap().capsula.as_ref().unwrap().servidor
            == Some(comun::api::EstadoServidor::Listo)
    });
    for n in [ana, beto, caro] {
        // Cada parte con su plazo: menos de 3 s para despedirse, y hasta 10 para el disco si está ocupado.
        let desde = Instant::now();
        assert!(n.despedirse());
        let red = desde.elapsed();
        let desde = Instant::now();
        n.terminar_de_guardar();
        let disco = desde.elapsed();
        eprintln!("despedirse: {red:?}, guardar: {disco:?}");
        assert!(red < Duration::from_secs(3), "{red:?}");
        assert!(disco < Duration::from_secs(11), "{disco:?}");
    }
    // Le dio tiempo de despedirse: nadie se quedó esperándola.
    let por = |n: &Nodo| {
        n.hubo(|s| {
            *s == Suceso::Revento {
                por: Some(Codigo::SalaCerrada),
            }
        })
    };
    assert_eq!((por(beto), por(caro)), (1, 1));
    // Y el servidor ya no contesta.
    assert!(std::net::UdpSocket::bind("127.0.0.1:47800").is_ok());
}

#[test]
fn puente_que_no_sirve() {
    let ana = Nodo::nuevo("Ana");
    let con = |p: &str| Ajustes {
        puente: Some(p.into()),
        ..Ajustes::default()
    };
    assert_eq!(
        ana.pedir(Orden::Ajustar(con("esto no es")))
            .unwrap_err()
            .codigo,
        Codigo::PuenteNoSirve
    );
    assert_eq!(ana.estado().ajustes.puente, None);

    // Con uno bien escrito se abre otra puerta, y las conversaciones se rehacen solas.
    let beto = Nodo::nuevo("Beto");
    amigos(&ana, &beto);
    ana.suceso("verlo", |s| matches!(s, Suceso::AmigoNuevo(_)));
    ana.bien(Orden::Ajustar(con(
        "https://clave-secreta@puente.ejemplo.org",
    )));
    ana.bien(Orden::PonerNombre("Ana con puente".into()));
    beto.espera("oírla de nuevo", |e| {
        e.amigos[0].nombre == "Ana con puente" && e.amigos[0].presencia == Presencia::Despierto
    });
    let texto = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
    assert!(!texto.contains("clave-secreta"));
}

#[test]
fn el_registro_no_dice_ninguna_ip() {
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    amigos(&ana, &beto);
    sala_de(&[&ana, &beto]);
    beto.pc.programas().matar();
    beto.espera("sin tarjeta", |e| {
        e.sala.as_ref().unwrap().fase == Fase::SinTarjeta
    });
    ana.apagar();
    let texto = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
    assert!(
        texto.contains(&beto.id().corta()) && texto.contains("sala nueva"),
        "sí cuenta lo que pasa"
    );
    for renglon in texto.lines() {
        let ip4 = renglon
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .map(|p| p.trim_matches('.'));
        let ip6 = renglon.split(|c: char| !(c.is_ascii_alphanumeric() || c == ':'));
        let ip6 = ip6.flat_map(|p| {
            [
                p,
                p.trim_end_matches(':'),
                p.rsplit_once(':').map_or(p, |x| x.0),
            ]
        });
        for p in ip4.chain(ip6) {
            assert!(
                p.parse::<std::net::IpAddr>().is_err() || p == "::",
                "{renglon}"
            );
        }
    }
}

/// Un lado de la salida de la consola que se puede leer mientras corre.
#[derive(Clone, Default)]
struct Papel(Arc<Mutex<Vec<u8>>>);
impl Write for Papel {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
struct Teclado(std::sync::mpsc::Receiver<Vec<u8>>, Vec<u8>);
impl Read for Teclado {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        if self.1.is_empty() {
            match self.0.recv() {
                Ok(v) => self.1 = v,
                Err(_) => return Ok(0),
            }
        }
        let n = b.len().min(self.1.len());
        b[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}

#[test]
fn la_consola() {
    let ana = Nodo::nuevo("Ana");
    let (teclea, oye) = std::sync::mpsc::channel();
    let papel = Papel::default();
    let (motor, salida) = (ana.motor.clone(), papel.clone());
    let hilo = thread::spawn(move || {
        crate::consola::correr(motor, BufReader::new(Teclado(oye, vec![])), salida)
    });
    let lineas = [
        serde_json::to_string(&Orden::PonerNombre("Desde la consola".into())).unwrap(),
        "esto no es json".into(),
        serde_json::to_string(&Orden::PonerNombre("  ".into())).unwrap(),
        serde_json::to_string(&Orden::AbrirSala).unwrap(),
    ];
    for l in &lineas {
        teclea.send(format!("{l}\n").into_bytes()).unwrap();
    }
    ana.espera("la burbuja", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
    thread::sleep(Duration::from_millis(500));
    drop(teclea);
    hilo.join().unwrap().unwrap();

    let texto = String::from_utf8(papel.0.lock().unwrap().clone()).unwrap();
    let v: Vec<serde_json::Value> = texto
        .lines()
        .map(|l| serde_json::from_str(l).expect(l))
        .collect();
    let de = |c: &str| v.iter().filter_map(|x| x.get(c)).collect::<Vec<_>>();
    let respuestas = de("respuesta");
    assert_eq!(respuestas.len(), 3);
    assert!(respuestas[0].get("Ok").is_some() && respuestas[2].get("Ok").is_some());
    assert_eq!(respuestas[1]["Err"]["codigo"], "NombreVacio");
    assert_eq!(de("error"), ["esto no es json"]);
    assert!(
        de("estado")
            .iter()
            .any(|e| e["yo"]["nombre"] == "Desde la consola" && !e["sala"].is_null())
    );
    assert!(
        ana.pedir(Orden::AbrirSala).is_err(),
        "al cerrarse la entrada se apaga"
    );
}
