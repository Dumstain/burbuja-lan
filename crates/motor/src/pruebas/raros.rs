//! Lo que pasa pocas veces: otra versión, un puerto fijo, un puente que no contesta, la PC que durmió y dos personas que solo se
//! alcanzan por un puente.
use super::*;
use crate::{
    mensajes::{MsjPuerta, PROTOCOLO, Tarjeta},
    reparto::ip_en,
};
use comun::{
    api::{Ajustes, Camino, Codigo, Conexion, Idioma, PasoEnviada},
    enlace,
};
use red::{Llave, OpcionesPuerta, Puerta};

/// La puerta de una Burbuja que no es como esta.
fn otra_puerta() -> Arc<Puerta> {
    let mut o = OpcionesPuerta::nuevas(Llave::nueva(), MUNDO.1.clone(), HashSet::new());
    o.anunciar_numero = false;
    MUNDO.0.block_on(async {
        let p = Puerta::abrir(o).await.unwrap();
        let mut c = p.conexion();
        c.wait_for(|c| *c == Conexion::Lista).await.unwrap();
        Arc::new(p)
    })
}
fn hola(protocolo: u16) -> MsjPuerta {
    MsjPuerta::Hola {
        protocolo,
        tarjeta: Tarjeta {
            nombre: "Zoe\u{202e}".into(),
            foto: Default::default(),
            edicion: 1,
        },
    }
}

#[test]
fn otra_version() {
    let ana = Nodo::nuevo("Ana");
    // Entro a la burbuja de alguien con otra versión.
    let zoe = otra_puerta();
    let p = zoe.clone();
    MUNDO.0.spawn(async move {
        while let Some(h) = p.contestar().await {
            tokio::spawn(async move {
                h.mandar(&hola(PROTOCOLO + 1)).await.unwrap();
                while h.recibir::<MsjPuerta>().await.is_ok() {}
            });
        }
    });
    let suya = enlace::de_burbuja(&zoe.id(), &[7; 16], "Zoe", &Default::default(), Idioma::Es);
    let desde = Instant::now();
    let p = loop {
        ana.bien(Orden::AbrirEnlace(suya.clone()));
        let p = ana.hasta("un problema", |e| e.problema.clone());
        // Su dirección puede tardar un momento en estar en el directorio.
        if p.codigo != Codigo::SalaCerrada || desde.elapsed() > PACIENCIA {
            break p;
        }
    };
    assert_eq!(
        (p.codigo, p.dato.as_deref()),
        (Codigo::VersionDistinta, Some("Zoe"))
    );
    assert!(ana.estado().sala.is_none());

    // Alguien con otra versión toca la mía, con un pase bueno: se le dice cuál hablo, y nada más.
    let enlace::Enlace::Burbuja { de, pase } = enlace::Enlace::leer(&abrir(&ana)).unwrap() else {
        panic!()
    };
    let otra = otra_puerta();
    let oyo = MUNDO.0.block_on(async {
        let h = otra.llamar(de).await.unwrap();
        h.mandar(&hola(PROTOCOLO + 1)).await.unwrap();
        let quiero = MsjPuerta::QuieroEntrar {
            pase: Some(pase),
            vuelvo: None,
        };
        h.mandar(&quiero).await.unwrap();
        let mut oyo = vec![];
        while let Ok(Ok(m)) = tokio::time::timeout(Duration::from_secs(1), h.recibir()).await {
            oyo.push(m);
        }
        oyo
    });
    assert!(
        matches!(&oyo[..], [MsjPuerta::Hola { protocolo, .. }] if *protocolo == PROTOCOLO),
        "{} mensajes",
        oyo.len()
    );
    let s = ana.estado().sala.clone().unwrap();
    assert!(s.gente.is_empty() && s.tocando.is_empty());
}

#[test]
fn puerto_fijo() {
    let libre = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let puerto = libre.local_addr().unwrap().port();
    drop(libre);
    let (ana, beto) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"));
    for n in [&ana, &beto] {
        n.bien(Orden::Ajustar(Ajustes {
            puerto: Some(puerto),
            ..Ajustes::default()
        }));
    }
    abrir(&ana);
    assert_eq!(ana.puertos_del_cable(), [puerto]);
    // En esta misma PC ya está ocupado: se usa otro y la burbuja funciona igual.
    sala_de(&[&ana, &beto]);
    let suyo = beto.puertos_del_cable();
    assert!(suyo.len() == 1 && suyo[0] != puerto && suyo[0] != 0);
    assert_eq!(beto.estado().ajustes.puerto, Some(puerto));
}

/// Un puente bien escrito donde no contesta nadie. No sale de esta PC.
#[test]
fn puente_propio_que_no_contesta() {
    let ana = Nodo::con("Ana", |o| o.puentes = None);
    let con = |puerto: u16| {
        Orden::Ajustar(Ajustes {
            puente: Some(format!("https://127.0.0.1:{puerto}")),
            ..Ajustes::default()
        })
    };
    let se_queja = |que: &str| {
        ana.espera(que, |e| {
            e.red == Conexion::SinInternet
                && e.problema
                    .as_ref()
                    .is_some_and(|p| p.codigo == Codigo::PuenteNoSirve)
        });
    };
    ana.bien(con(9));
    se_queja("el puente no contesta");
    // Con otro se vuelve a intentar desde el principio, sin la queja del anterior.
    ana.bien(con(7));
    let e = ana.estado();
    assert!(e.problema.is_none() && e.red == Conexion::Buscando);
    se_queja("el otro tampoco");
}

#[test]
fn despertar_despues_de_dormir() {
    // Sin el salto del reloj no volvería a llamar en una hora.
    let paciente = |o: &mut Opciones| {
        o.tiempos.reintentos_amigo = vec![Duration::from_secs(3600)];
    };
    let ana = Nodo::con("Ana", paciente);
    let beto = Nodo::nuevo("Beto");
    let (carpeta, enlace) = (beto.carpeta.clone(), beto.estado().yo.enlace.clone());
    beto.apagar();
    ana.espera("con red", |e| e.red == Conexion::Lista);
    ana.bien(Orden::AbrirEnlace(enlace));
    // Lo que tarda en rendirse una llamada: si siguiera en curso cuando Beto vuelve, le llegaría sin haber dormido.
    thread::sleep(Duration::from_secs(16));
    let beto = Nodo::en(carpeta, |_| {});
    beto.espera("con red", |e| e.red == Conexion::Lista);
    thread::sleep(Duration::from_secs(2));
    assert_eq!(ana.estado().enviadas[0].paso, PasoEnviada::Esperando);
    ana.dormir(Duration::from_secs(600));
    beto.espera("la solicitud", |e| e.solicitudes.len() == 1);
    ana.espera("entregada", |e| {
        e.enviadas[0].paso == PasoEnviada::Entregada
    });
}

/// Beto y Caro solo se alcanzan por un puente lento, y los dos tienen camino directo con Ana.
#[test]
fn mejor_por_el_anfitrion_que_por_un_puente() {
    let todos = ["Ana", "Beto", "Caro"].map(Nodo::nuevo);
    let [ana, beto, caro] = &todos;
    sala_de(&[ana, beto, caro]);
    let ip = beto.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    let lugar = caro.estado().sala.as_ref().unwrap().mi_ip.unwrap().octets()[3];
    let manda = |que: &[u8]| {
        let p = pc::udp(ip, 9, ip_en(ip, lugar), PUERTO_JUEGO, que);
        beto.pc.programas().mandar(p);
        let (_, p) = caro
            .pc
            .recibir(Duration::from_secs(3))
            .expect("no le llegó a Caro");
        assert_eq!(pc::carga(&p), que);
    };
    manda(b"directo");
    assert_eq!(ana.reenviados(), 0);

    beto.solo_puente_con.lock().unwrap().insert(caro.id(), 200);
    beto.espera("por el anfitrión", |_| {
        beto.miembro(caro.id())
            .is_some_and(|m| m.camino == Camino::Anfitrion)
    });
    manda(b"por Ana");
    assert_eq!(ana.reenviados(), 1);
    assert_eq!(
        caro.miembro(beto.id()).unwrap().camino,
        Camino::Directo,
        "cada quien decide lo que manda"
    );

    // Aparece un camino directo: se deja de molestar a Ana.
    beto.solo_puente_con.lock().unwrap().clear();
    beto.espera("directo otra vez", |_| {
        beto.miembro(caro.id())
            .is_some_and(|m| m.camino == Camino::Directo)
    });
    manda(b"directo otra vez");
    assert_eq!(ana.reenviados(), 1);
}
