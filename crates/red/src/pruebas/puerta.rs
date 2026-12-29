use super::numeros::publicar;
use super::*;
use crate::cierre::Motivo;
use comun::api::Conexion;
use serde::{Deserialize, Serialize};
use std::time::Instant;

const PROTOCOLO: &[u8] = b"burbuja/puerta/1";

#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum M {
    Hola(String),
    Datos(Vec<u8>),
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum MNueva {
    Hola(String),
    Datos(Vec<u8>),
    Baile { pasos: u32 },
}

#[tokio::test(flavor = "multi_thread")]
async fn se_encuentran_por_numero_y_conversan() {
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[lb.id()])).await;
    // B se anuncia solo, como en la aplicación.
    let b = abrir_puerta(OpcionesPuerta {
        anunciar_numero: true,
        ..opciones(&lb, &e, &[la.id()])
    })
    .await;
    let numero: Numero = b.mi_numero().await.separado().parse().unwrap();
    hasta("el número aparece", async || {
        a.buscar_numero(numero).await == Ok(lb.id())
    })
    .await;

    let (ha, hb) = hilo_entre(&a, &b).await;
    assert_eq!((ha.id(), hb.id()), (lb.id(), la.id()));
    assert!(ha.llame_yo() && !hb.llame_yo());
    ha.mandar(&M::Hola("¿jugamos?".into())).await.unwrap();
    assert_eq!(
        pronto(hb.recibir::<M>()).await,
        Ok(M::Hola("¿jugamos?".into()))
    );
    // Una foto entera entre amigos.
    let foto = M::Datos(vec![7; 200 * 1024]);
    hb.mandar(&foto).await.unwrap();
    assert_eq!(pronto(ha.recibir::<M>()).await, Ok(foto));

    // La despedida deja leer lo último que se dijo.
    ha.mandar(&M::Hola("adiós".into())).await.unwrap();
    let (_, (ultimo, fin)) = pronto(async {
        tokio::join!(ha.cerrar(), async {
            (hb.recibir::<M>().await, hb.recibir::<M>().await)
        })
    })
    .await;
    assert_eq!(ultimo, Ok(M::Hola("adiós".into())));
    assert!(
        matches!(
            fin,
            Err(ErrorHilo::Cerrado(Cierre {
                motivo: Motivo::Adios,
                ..
            }))
        ),
        "{fin:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn en_la_puerta_nadie_ve_una_ip() {
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[lb.id()])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[la.id()])).await;
    let (ha, hb) = hilo_entre(&a, &b).await;
    ha.mandar(&M::Hola("x".into())).await.unwrap();
    pronto(hb.recibir::<M>()).await.unwrap();
    // Un curioso con su IP a la vista intenta que la puerta le enseñe la suya.
    let curioso = intruso(&e, PROTOCOLO, true).await;
    let conn = pronto(curioso.connect(solo_puente(a.extremo()), PROTOCOLO))
        .await
        .unwrap();
    // Tiempo de sobra para que iroh intente pasar a directo.
    tokio::time::sleep(Duration::from_secs(4)).await;

    for (p, h, otro) in [(&a, &ha, &b), (&b, &hb, &a)] {
        assert!(
            p.extremo().bound_sockets().is_empty(),
            "la puerta no abre sockets UDP"
        );
        // De esta lista sale lo que iroh le ofrece al otro dentro de la conexión: es la comprobación que vale. La de
        // `remote_info`, más abajo, solo ve los caminos que se llegaron a usar.
        assert_eq!(p.extremo().addr().ip_addrs().count(), 0);
        let c = h.conexion();
        assert!(!c.paths().is_empty() && c.paths().iter().all(|p| p.is_relay()));
        let info = p.extremo().remote_info(otro.extremo().id()).await.unwrap();
        assert!(
            info.addrs().all(|x| x.addr().is_relay()),
            "usó una IP del otro"
        );
    }
    assert!(conn.paths().iter().all(|p| p.is_relay()));
    let sabe = curioso.remote_info(a.extremo().id()).await.unwrap();
    assert!(
        sabe.addrs().all(|x| x.addr().is_relay()),
        "el curioso usó una IP"
    );
    drop(conn);
    curioso.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn no_se_deja_llevar_a_un_puente_ajeno() {
    let e = Escenario::nuevo().await;
    let (la, malo) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[malo.id()])).await;
    publicar(&a, malo.iroh(), |i| {
        i.with_relay_url("https://127.0.0.1:9/".parse().unwrap())
    })
    .await;
    assert_eq!(a.llamar(malo.id()).await.err(), Some(Error::PuenteAjeno));
    assert_eq!(
        a.llamar(Llave::nueva().id()).await.err(),
        Some(Error::NoEsta)
    );
    assert_eq!(a.llamar(la.id()).await.err(), Some(Error::LlaveMala));
}

/// Manda bytes a mano tras el saludo correcto y devuelve lo que ve quien recibe.
async fn mandar_crudo(
    b: &Puerta,
    malo: &Endpoint,
    bytes: &[u8],
    terminar: bool,
) -> Result<M, ErrorHilo> {
    let conn = pronto(malo.connect(solo_puente(b.extremo()), PROTOCOLO))
        .await
        .unwrap();
    let (mut va, _viene) = conn.open_bi().await.unwrap();
    va.write_all(b"BRB1").await.unwrap();
    let _ = va.write_all(bytes).await;
    if terminar {
        va.finish().unwrap();
    }
    let h = pronto(b.contestar()).await.unwrap();
    let r = pronto(h.recibir::<M>()).await;
    drop(h);
    pronto(conn.closed()).await;
    r
}

#[tokio::test(flavor = "multi_thread")]
async fn mensajes_gigantes_cortados_o_basura() {
    let e = Escenario::nuevo().await;
    let lb = Llave::nueva();
    let b = abrir_puerta(opciones(&lb, &e, &[])).await;
    let malo = intruso(&e, PROTOCOLO, false).await;
    let cerrado = |m| {
        Err(ErrorHilo::Cerrado(Cierre {
            motivo: m,
            de_este_lado: true,
        }))
    };
    // 4 GB anunciados, y uno solo por encima del tope de los desconocidos.
    for largo in [u32::MAX, 4097] {
        assert_eq!(
            mandar_crudo(&b, &malo, &largo.to_le_bytes(), false).await,
            cerrado(Motivo::Grande)
        );
    }
    // Se corta a la mitad de la cabeza y a la mitad del mensaje.
    for corto in [&[9u8, 0][..], &[9, 0, 0, 0, 1, 2][..]] {
        assert_eq!(
            mandar_crudo(&b, &malo, corto, true).await,
            cerrado(Motivo::NoSeEntiende)
        );
    }
    // Entero pero ilegible: variante que no existe, texto que dice medir más de lo que hay, vacío.
    for basura in [
        &[2u8, 0, 0, 0, 77, 1][..],
        &[3, 0, 0, 0, 0, 200, 1][..],
        &[0, 0, 0, 0][..],
    ] {
        assert_eq!(
            mandar_crudo(&b, &malo, basura, false).await,
            Err(ErrorHilo::NoSeEntiende)
        );
    }
    // Quien no saluda como Burbuja no llega ni a `contestar`.
    let conn = pronto(malo.connect(solo_puente(b.extremo()), PROTOCOLO))
        .await
        .unwrap();
    let (mut va, _viene) = conn.open_bi().await.unwrap();
    va.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
    let fin = Cierre::de(&pronto(conn.closed()).await, None);
    assert_eq!(
        fin,
        Cierre {
            motivo: Motivo::NoSeEntiende,
            de_este_lado: false
        }
    );
    // Tampoco se abren dos conversaciones por conexión.
    let conn = pronto(malo.connect(solo_puente(b.extremo()), PROTOCOLO))
        .await
        .unwrap();
    let _una = conn.open_bi().await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(500), conn.open_bi())
            .await
            .is_err()
    );
    drop(conn);

    // Y la puerta sigue atendiendo.
    let c = abrir_puerta(opciones(&Llave::nueva(), &e, &[])).await;
    let (hc, hb) = hilo_entre(&c, &b).await;
    assert_eq!(
        hc.mandar(&M::Datos(vec![0; 5000])).await,
        Err(ErrorHilo::Grande),
        "tampoco se manda de más"
    );
    hc.mandar(&M::Datos(vec![0; 4000])).await.unwrap();
    assert!(pronto(hb.recibir::<M>()).await.is_ok());
    malo.close().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn una_version_nueva_no_rompe_a_la_vieja() {
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[])).await;
    let (ha, hb) = hilo_entre(&a, &b).await;
    ha.mandar(&MNueva::Baile { pasos: 9 }).await.unwrap();
    ha.mandar(&MNueva::Hola("sigo aquí".into())).await.unwrap();
    assert_eq!(
        pronto(hb.recibir::<M>()).await,
        Err(ErrorHilo::NoSeEntiende)
    );
    assert_eq!(
        pronto(hb.recibir::<M>()).await,
        Ok(M::Hola("sigo aquí".into()))
    );
    // Pero a un desconocido no se le aguanta basura sin fin.
    for _ in 0..9 {
        ha.mandar(&MNueva::Baile { pasos: 9 }).await.unwrap();
    }
    for _ in 0..8 {
        assert_eq!(
            pronto(hb.recibir::<M>()).await,
            Err(ErrorHilo::NoSeEntiende)
        );
    }
    let fin = pronto(hb.recibir::<M>()).await;
    assert!(
        matches!(
            fin,
            Err(ErrorHilo::Cerrado(Cierre {
                motivo: Motivo::NoSeEntiende,
                ..
            }))
        ),
        "{fin:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelar_esperas_no_desincroniza() {
    const N: usize = 400;
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[lb.id()])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[la.id()])).await;
    let (ha, hb) = hilo_entre(&a, &b).await;
    let datos = |i: usize| vec![i as u8; 1 + (i * 97) % 30_000];
    // Los dos mandan y reciben a la vez; cada espera se cancela muchas veces antes de terminar.
    let lado = async |h: Arc<Hilo>| {
        let manda = async {
            for i in 0..N {
                let m = (i as u32, datos(i));
                // Si se cancela, el mensaje no llegó a la cola: se repite.
                while tokio::time::timeout(Duration::from_micros(50), h.mandar(&m))
                    .await
                    .is_err()
                {}
            }
        };
        let recibe = async {
            for i in 0..N {
                let (n, d) = loop {
                    tokio::select! {
                        biased;
                        r = h.recibir::<(u32, Vec<u8>)>() => break r.unwrap(),
                        _ = tokio::task::yield_now() => {}
                    }
                };
                assert!(n as usize == i && d == datos(i), "mensaje {i} cambiado");
            }
        };
        tokio::join!(manda, recibe);
    };
    let (ha, hb) = (Arc::new(ha), Arc::new(hb));
    pronto(async { tokio::join!(lado(ha.clone()), lado(hb.clone())) }).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn limites_a_desconocidos() {
    let e = Escenario::nuevo().await;
    let (lb, amigo) = (Llave::nueva(), Llave::nueva());
    let limites = Limites {
        desconocidos: 3,
        callado: Duration::from_secs(4),
        ..Limites::default()
    };
    let b = abrir_puerta(OpcionesPuerta {
        limites,
        ..opciones(&lb, &e, &[amigo.id()])
    })
    .await;
    let mut puertas = Vec::new();
    for _ in 0..4 {
        puertas.push(abrir_puerta(opciones(&Llave::nueva(), &e, &[])).await);
    }
    let mut hilos = Vec::new();
    for p in &puertas[..3] {
        hilos.push(hilo_entre(p, &b).await);
    }
    // Un amigo entra aunque esté lleno, sin sacar a nadie.
    let pa = abrir_puerta(opciones(&amigo, &e, &[lb.id()])).await;
    let (_ha, hb_amigo) = hilo_entre(&pa, &b).await;
    for (_, h) in &hilos {
        assert!(h.conexion().close_reason().is_none());
    }
    // Una llave desconocida solo tiene una conversación: la nueva reemplaza a la vieja.
    let de_nuevo = hilo_entre(&puertas[0], &b).await;
    let fin = pronto(hilos[0].0.terminado()).await;
    assert_eq!(
        fin,
        Cierre {
            motivo: Motivo::Reemplazado,
            de_este_lado: false
        }
    );

    // Al hacerse amigos, el mismo hilo ya acepta mensajes grandes y no se cierra por callado.
    b.poner_amigos(
        [amigo.id(), puertas[0].id()]
            .into_iter()
            .collect::<Conocidos>(),
    );
    puertas[0].poner_amigos([lb.id()].into_iter().collect::<Conocidos>());
    de_nuevo
        .0
        .mandar(&M::Datos(vec![1; 100_000]))
        .await
        .unwrap();
    assert!(pronto(de_nuevo.1.recibir::<M>()).await.is_ok());
    let fin = pronto(hilos[1].1.terminado()).await;
    assert_eq!(
        fin,
        Cierre {
            motivo: Motivo::Callado,
            de_este_lado: true
        }
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    for h in [&de_nuevo.1, &hb_amigo] {
        assert!(h.conexion().close_reason().is_none());
    }
    // Los sitios se liberaron.
    drop(hilos);
    hilo_entre(&puertas[3], &b).await;
}

/// Tres llaves inventadas ocupan los tres sitios y no paran de hablar.
#[tokio::test(flavor = "multi_thread")]
async fn los_que_no_callan_no_tapan_la_puerta() {
    let e = Escenario::nuevo().await;
    let lb = Llave::nueva();
    let limites = Limites {
        desconocidos: 3,
        callado: Duration::from_secs(2),
        vida: Duration::from_secs(5),
        ..Limites::default()
    };
    let b = abrir_puerta(OpcionesPuerta {
        limites,
        ..opciones(&lb, &e, &[])
    })
    .await;
    let habla = |h: Hilo| {
        let h = Arc::new(h);
        let h2 = h.clone();
        tokio::spawn(async move {
            while h2.mandar(&M::Hola("sigo".into())).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        });
        h
    };
    let escucha = |h: Hilo| {
        tokio::spawn(async move {
            while !matches!(h.recibir::<M>().await, Err(ErrorHilo::Cerrado(_))) {}
            (h.terminado().await, Instant::now())
        })
    };
    let (mut suyos, mut mios) = (vec![], vec![]);
    let inicio = Instant::now();
    for _ in 0..3 {
        let p = abrir_puerta(opciones(&Llave::nueva(), &e, &[])).await;
        let (suyo, mio) = hilo_entre(&p, &b).await;
        suyos.push((p, habla(suyo)));
        mios.push(escucha(mio));
    }
    // Quien llega con la puerta llena ocupa el sitio del más antiguo.
    let nuevo = abrir_puerta(opciones(&Llave::nueva(), &e, &[])).await;
    let (_hn, hb) = hilo_entre(&nuevo, &b).await;
    let echado = Cierre {
        motivo: Motivo::Callado,
        de_este_lado: true,
    };
    let mut mios = mios.into_iter();
    assert_eq!(pronto(mios.next().unwrap()).await.unwrap().0, echado);
    // Que le hable yo no cuenta como que él diga algo.
    let entro = Instant::now();
    while hb.mandar(&M::Hola("¿hola?".into())).await.is_ok() {
        assert!(entro.elapsed() < Duration::from_secs(4), "no se le acaba");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    // Y a los otros dos, por mucho que hablen, se les acaba el tiempo.
    for m in mios {
        let (fin, cuando) = pronto(m).await.unwrap();
        assert_eq!(fin, echado);
        assert!(cuando - inicio < Duration::from_secs(9));
    }
}

/// Con la puerta llena de saludos que no terminan, cada recién llegado echa a uno y ninguno se queda esperando.
#[tokio::test(flavor = "multi_thread")]
async fn los_saludos_a_medias_no_se_amontonan_en_la_puerta() {
    let e = Escenario::nuevo().await;
    let lb = Llave::nueva();
    let limites = Limites {
        desconocidos: 3,
        ..Limites::default()
    };
    let b = abrir_puerta(OpcionesPuerta {
        limites,
        ..opciones(&lb, &e, &[])
    })
    .await;
    let mut mudos = Vec::new();
    for _ in 0..8 {
        // Terminan el cifrado pero nunca dicen que son Burbuja.
        let ep = intruso(&e, PROTOCOLO, false).await;
        mudos.push((
            pronto(ep.connect(solo_puente(b.extremo()), PROTOCOLO)).await,
            ep,
        ));
    }
    let nuevo = abrir_puerta(opciones(&Llave::nueva(), &e, &[])).await;
    hilo_entre(&nuevo, &b).await;
    let vivos = || {
        let siguen = |c: &&Result<iroh::endpoint::Connection, _>| {
            c.as_ref().is_ok_and(|c| c.close_reason().is_none())
        };
        mudos.iter().map(|(c, _)| c).filter(siguen).count()
    };
    hasta("quedan como mucho los que caben", async || vivos() <= 3).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn avisa_si_no_hay_puente() {
    let e = Escenario::nuevo().await;
    let p = abrir_puerta(opciones(&Llave::nueva(), &e, &[])).await;
    let mut c = p.conexion();
    pronto(e.apagar()).await;
    pronto(c.wait_for(|c| *c == Conexion::Buscando))
        .await
        .unwrap();
    pronto(c.wait_for(|c| *c == Conexion::SinInternet))
        .await
        .unwrap();
    pronto(p.cerrar()).await;
    assert!(p.contestar().await.is_none());
    assert_eq!(
        p.llamar(Llave::nueva().id()).await.err(),
        Some(Error::Cerrada)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn quien_no_lee_no_frena_a_quien_reparte() {
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[lb.id()])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[la.id()])).await;
    let (ha, hb) = hilo_entre(&a, &b).await;
    let m = |i: u32| (i, vec![3u8; 20_000]);
    let mut n = 0;
    while ha.mandar_ya(&m(n)).is_ok() {
        n += 1;
        tokio::time::sleep(Duration::from_millis(2)).await;
        assert!(n < 200, "la cola no tiene fin");
    }
    assert_eq!(ha.mandar_ya(&m(n)), Err(ErrorHilo::Lleno));
    assert!(
        tokio::time::timeout(Duration::from_millis(200), ha.mandar(&m(n)))
            .await
            .is_err()
    );
    // Al ponerse a leer, está todo y en orden.
    for i in 0..n {
        assert_eq!(pronto(hb.recibir::<(u32, Vec<u8>)>()).await, Ok(m(i)));
    }
    // Soltar la puerta sin cerrarla también se despide: el otro no espera a que se agote el tiempo.
    drop(ha);
    let (ha, hb) = hilo_entre(&a, &b).await;
    drop((a, ha));
    let fin = tokio::time::timeout(Duration::from_secs(3), hb.terminado())
        .await
        .unwrap();
    assert_eq!(
        fin,
        Cierre {
            motivo: Motivo::Adios,
            de_este_lado: false
        }
    );
}

/// Colgar a media búsqueda es de todos los días; en Windows eso apagaba el directorio de estas pruebas para todos.
#[tokio::test(flavor = "multi_thread")]
async fn colgar_a_media_busqueda_no_deja_a_todos_sin_directorio() {
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[lb.id()])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[la.id()])).await;
    for i in 0..60 {
        let espera = Duration::from_micros(50 * i);
        let _ = tokio::time::timeout(espera, a.llamar(b.id())).await;
    }
    tokio::time::sleep(Duration::from_millis(300)).await;
    hilo_entre(&a, &b).await;
}

/// Ni cerrar Burbuja a media búsqueda: con ella se va también quien esperaba la respuesta.
#[test]
fn apagarse_a_media_busqueda_tampoco() {
    let corre = || tokio::runtime::Runtime::new().unwrap();
    let mundo = corre();
    let e = mundo.block_on(Escenario::nuevo());
    for i in 0..60 {
        let (suyo, dns) = (corre(), e.local.dns.clone());
        suyo.spawn(async move { dns.lookup_txt("nadie.test", PLAZO).await.map(drop) });
        std::thread::sleep(Duration::from_micros(50 * i));
        suyo.shutdown_background();
    }
    mundo.block_on(async {
        let (la, lb) = (Llave::nueva(), Llave::nueva());
        let a = abrir_puerta(opciones(&la, &e, &[lb.id()])).await;
        let b = abrir_puerta(opciones(&lb, &e, &[la.id()])).await;
        hilo_entre(&a, &b).await;
    });
}
