//! El servidor de una cápsula de verdad: un proceso encerrado que contesta por la red a través de Burbuja.
use crate::apoyo::{Carpeta, EJECUTABLE, PLAZO, Prueba, YO, escribir, libre};
use capsulas::{Motivo, Persona};
use comun::api::EstadoServidor;
use std::{net::Ipv4Addr, path::Path, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::timeout,
};

const OTRO: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

async fn pregunta(s: &UdpSocket, puerto: u16, que: &[u8]) -> Vec<u8> {
    s.send_to(que, (YO, puerto)).await.unwrap();
    let mut lugar = vec![0; 2000];
    let (n, de) = timeout(PLAZO, s.recv_from(&mut lugar))
        .await
        .expect("no contestó")
        .unwrap();
    assert_eq!(de.port(), puerto);
    lugar.truncate(n);
    lugar
}

#[tokio::test]
async fn contesta_por_udp_y_tcp() {
    let p = Prueba::encender(
        r#"
        udp.onMessage(UDP, (de, datos) => {
          if (!(datos instanceof Uint8Array)) throw new Error("no es Uint8Array");
          udp.send(UDP, de, text.toBytes(`${de.ip} dijo ${text.fromBytes(datos)}`));
        });
        tcp.onConnection(TCP, conn => {
          conn.send(text.toBytes("hola " + conn.from.ip + "\n"));
          conn.onData(datos => {
            conn.send(datos.map(b => b ^ 1));
            if (datos.includes(33)) conn.close();
          });
          conn.onClose(() => log("se fue"));
        });
        "#,
    )
    .await
    .listo()
    .await;
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    assert_eq!(
        pregunta(&s, p.udp, "ñandú".as_bytes()).await,
        "127.0.0.2 dijo ñandú".as_bytes()
    );

    let mut t = TcpStream::connect((YO, p.tcp)).await.unwrap();
    let mut saludo = [0; 15];
    timeout(PLAZO, t.read_exact(&mut saludo))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&saludo, b"hola 127.0.0.1\n");
    // Más de lo que cabe en una sola lectura: llega entero y en orden.
    let mandado: Vec<u8> = (0..100_000u32).map(|i| (i % 200) as u8 | 128).collect();
    let (mut lee, mut escribe) = t.split();
    let mut vuelto = vec![0; mandado.len()];
    let (a, b) = tokio::join!(
        escribe.write_all(&mandado),
        timeout(PLAZO, lee.read_exact(&mut vuelto))
    );
    a.unwrap();
    b.unwrap().unwrap();
    assert!(vuelto.iter().zip(&mandado).all(|(v, m)| *v == m ^ 1));
    // Contesta y cuelga: la despedida debe llegar antes que el cierre.
    t.write_all(b"!").await.unwrap();
    let mut resto = Vec::new();
    timeout(PLAZO, t.read_to_end(&mut resto))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resto, b" ");
    drop(TcpStream::connect((YO, p.tcp)).await.unwrap());
    p.dice("se fue").await;

    assert_eq!(p.marcha.motivo(), None);
    let (udp, tcp) = (p.udp, p.tcp);
    p.marcha.poner_gente(vec![]);
    let Prueba { marcha, .. } = p;
    marcha.apagar().await;
    // Al volver de `apagar` los puertos ya están libres.
    std::net::UdpSocket::bind((YO, udp)).unwrap();
    std::net::TcpListener::bind((YO, tcp)).unwrap();
}

#[tokio::test]
async fn relojes_y_sala() {
    let p = Prueba::encender(
        r#"
        let n = 0;
        // El segundo empieza cuando el primero para: cuánto tarda cada vuelta depende de lo ocupada que esté la PC.
        const parar = every(20, () => { n++; if (n === 5) { parar(); log("cinco"); after(300, () => log("van " + n)); } });
        const nunca = after(50, () => log("esto no debía salir"));
        nunca();
        log(room.people());
        room.onChange(gente => log("ahora", gente.map(g => g.name + (g.host ? "*" : "")).join(",")));
        udp.onMessage(UDP, async () => { await null; throw new Error("en una promesa"); });
        tcp.onConnection(TCP, () => { algo.que.no.existe(); });
        "#,
    )
    .await
    .listo()
    .await;
    p.dice(r#"[{"name":"Ana","ip":"127.0.0.1","host":true}]"#)
        .await;
    p.marcha.poner_gente(vec![
        Persona {
            nombre: "Ana".into(),
            ip: YO,
            anfitrion: true,
        },
        Persona {
            nombre: "Beto".into(),
            ip: OTRO,
            anfitrion: false,
        },
    ]);
    p.dice("ahora Ana*,Beto").await;
    p.dice("van 5").await;
    assert!(!p.marcha.registro().iter().any(|r| r.contains("no debía")));
    // Un error en una función se cuenta y no tumba al servidor.
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    s.send_to(b"x", (YO, p.udp)).await.unwrap();
    p.dice("en una promesa").await;
    let _t = TcpStream::connect((YO, p.tcp)).await.unwrap();
    p.dice("ReferenceError").await;
    // Con el renglón del guion, y no el de Burbuja que llamó a la función.
    let dicho = p.marcha.registro().concat();
    assert!(
        dicho.contains("(s.js:") && !dicho.contains("(burbuja:"),
        "{dicho}"
    );
    assert_eq!(p.marcha.estado(), EstadoServidor::Listo);
}

#[tokio::test]
async fn no_puede_salirse_de_la_burbuja() {
    let p = Prueba::encender(
        r#"
        const intenta = (que, f) => { try { f(); log("LOGRADO " + que); } catch (e) { log("no: " + que + ": " + e.message); } };
        for (const ip of ["8.8.8.8", "192.168.0.1", "127.0.1.1", "224.0.2.60", "::1", "localhost", ""]) {
          intenta("mandar a " + ip, () => udp.send(UDP, { ip, port: 53 }, text.toBytes("x")));
        }
        intenta("puerto ajeno", () => udp.send(53, { ip: "127.0.0.2", port: 53 }, text.toBytes("x")));
        intenta("escuchar en otro", () => udp.onMessage(1, () => {}));
        intenta("tcp en otro", () => tcp.onConnection(1, () => {}));
        intenta("datos que no son bytes", () => udp.send(UDP, { ip: "127.0.0.2", port: 53 }, "texto"));
        for (const n of ["fetch", "require", "process", "Deno", "XMLHttpRequest", "WebSocket", "setTimeout", "performance", "console", "Temporal", "Intl"]) {
          if (n in globalThis) log("LOGRADO " + n);
        }
        import("./capsule.toml").then(() => log("LOGRADO import"), e => log("sin módulos: " + e.message));
        log("zona " + new Date().getTimezoneOffset());
        // Hablarle sin que preguntara a un programa de esta misma PC: lo frena Burbuja, no el guion.
        udp.onMessage(UDP, (de, datos) => udp.send(UDP, { ip: "127.0.0.1", port: Number(text.fromBytes(datos)) }, text.toBytes("x")));
        "#,
    )
    .await
    .listo()
    .await;
    p.dice("sin módulos").await;
    p.dice("zona 0").await;
    let registro = p.marcha.registro();
    assert!(
        !registro.iter().any(|r| r.contains("LOGRADO")),
        "{registro:#?}"
    );
    assert_eq!(
        registro.iter().filter(|r| r.starts_with("no: ")).count(),
        11,
        "{registro:#?}"
    );

    let ajeno = UdpSocket::bind((YO, 0)).await.unwrap();
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    s.send_to(
        ajeno.local_addr().unwrap().port().to_string().as_bytes(),
        (YO, p.udp),
    )
    .await
    .unwrap();
    p.dice("it can't use").await;
    assert!(
        timeout(Duration::from_millis(300), ajeno.recv_from(&mut [0; 9]))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn un_guion_que_no_carga_se_rinde_a_la_primera() {
    for (guion, pista) in [
        ("udp.onMessage(UDP, () => {", "SyntaxError"),
        ("log('a');\nno.existe();", "ReferenceError"),
        ("throw 5", "5"),
        ("\nafter('ya', () => {});", "s.js:2"),
    ] {
        let mut p = Prueba::encender(guion).await;
        p.hasta(EstadoServidor::Cayo).await;
        assert_eq!(p.marcha.motivo(), Some(Motivo::Guion));
        p.dice(pista).await;
        // Dice dónde del guion; lo de adentro de Burbuja, que está en español, no.
        assert!(!p.marcha.registro().concat().contains("at reloj"));
    }
}

/// Quien no lee lo que dice, como una IA, se guía por el código de salida.
#[test]
fn check_capsule_termina_mal_si_el_guion_no_carga() {
    let carpeta = Carpeta::nueva();
    escribir(&carpeta.0, "no.existe();", libre(), libre(), 32);
    let r = std::process::Command::new(EJECUTABLE)
        .arg(&carpeta.0)
        .output()
        .unwrap();
    let dice = [r.stdout, r.stderr].map(|d| String::from_utf8_lossy(&d).into_owned());
    assert_eq!(r.status.code(), Some(1), "{dice:?}");
    assert!(dice[0].contains("ReferenceError"), "{dice:?}");
    assert_eq!(dice[1].trim(), "Stopped: its script has an error");
}

#[tokio::test]
async fn el_guion_puede_usar_los_nombres_de_la_api() {
    for (guion, dice) in [
        (
            "let text = 'mío'; const room = 1; function every() {} var after = 2; log(text, room, typeof every(), after);",
            "mío 1 undefined 2",
        ),
        // Con uno cambiado, los demás siguen sirviendo.
        (
            "var text = 'hola, '; after(10, () => log(text + room.people()[0].name));",
            "hola, Ana",
        ),
    ] {
        Prueba::encender(guion).await.dice(dice).await;
    }
}

#[tokio::test]
async fn un_bucle_infinito_se_apaga_a_las_tres() {
    let nacio = std::time::Instant::now();
    let mut p = Prueba::encender("log('vida'); while (true) {}").await;
    p.hasta(EstadoServidor::Cayo).await;
    assert_eq!(p.marcha.motivo(), Some(Motivo::Lento));
    assert_eq!(
        p.marcha.registro().iter().filter(|r| *r == "vida").count(),
        3
    );
    assert!(
        nacio.elapsed() > Duration::from_secs(6),
        "se le deben dar dos segundos cada vez: {:?}",
        nacio.elapsed()
    );
}

#[tokio::test]
async fn tras_una_caida_vuelve_solo() {
    let mut p = Prueba::encender(
        "udp.onMessage(UDP, (de, d) => { while (d[0] === 33) {} udp.send(UDP, de, d); });",
    )
    .await
    .listo()
    .await;
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    assert_eq!(pregunta(&s, p.udp, b"uno").await, b"uno");
    s.send_to(b"!", (YO, p.udp)).await.unwrap();
    p.hasta(EstadoServidor::Encendiendo).await;
    p.hasta(EstadoServidor::Listo).await;
    assert_eq!(p.marcha.motivo(), Some(Motivo::Lento));
    assert_eq!(pregunta(&s, p.udp, b"dos").await, b"dos");
}

#[tokio::test]
async fn el_que_se_come_la_memoria() {
    // De a poquito, el sistema dice que no y el proceso muere. En funciones cortas: de una sola vez, con la PC llena se le acabaría antes el
    // tiempo que la memoria.
    let mut p = Prueba::con_memoria(
        r#"
        log("vida");
        const v = [];
        every(10, () => {
          const t = Date.now();
          while (Date.now() - t < 200) for (let i = 0; i < 200; i++) v.push({ a: [1, 2, 3], s: "x" + v.length });
        });
        "#,
        16,
    )
    .await;
    // Vuelve dos veces, y a la tercera se rinde. Todas por lo mismo.
    for sigue in [
        EstadoServidor::Encendiendo,
        EstadoServidor::Encendiendo,
        EstadoServidor::Cayo,
    ] {
        p.hasta(EstadoServidor::Listo).await;
        p.hasta(sigue).await;
        let porque = p.marcha.motivo();
        assert_eq!(porque, Some(Motivo::Memoria), "{:?}", p.marcha.registro());
    }
    let vidas = p.marcha.registro().iter().filter(|r| *r == "vida").count();
    assert_eq!(vidas, 3);
    // En pedazos grandes, el motor se entera a tiempo y el guion recibe un error normal.
    let p = Prueba::con_memoria("const v = []; try { while (true) v.push(new Uint8Array(1 << 20)); } catch (e) { log(e.name, v.length); }", 16).await.listo().await;
    p.dice("RangeError").await;
    let mb: usize = p.marcha.registro()[0]
        .split_once(' ')
        .unwrap()
        .1
        .parse()
        .unwrap();
    assert!((16..44).contains(&mb), "pidió 16 MB y le dieron {mb}");
}

/// Lo que usa un guion normal, y mucha memoria que va y viene. En Linux dice si la lista de llamadas al núcleo que se le
/// permiten al encerrado le alcanza al motor: lo que falte sale aquí como un error o como un servidor que se cae.
#[tokio::test]
async fn el_encierro_no_le_estorba_al_motor() {
    let p = Prueba::encender(
        r#"
        const prueba = (que, f) => { try { log(`${f() === true ? "bien" : "MAL"} ${que}`); } catch (e) { log(`MAL ${que}: ${e}`); } };
        const antes = Date.now();
        prueba("reloj", () => antes > 1.7e12 && new Date(0).toISOString() === "1970-01-01T00:00:00.000Z");
        prueba("azar", () => new Set(Array.from({ length: 50 }, Math.random)).size === 50);
        prueba("expresiones", () => "Ñandú 12, oso 7".replace(/(\p{L}+) (\d+)/gu, "$2 $1") === "12 Ñandú, 7 oso");
        prueba("texto", () => "é".normalize("NFD").length === 2 && "ÁRBOL".toLowerCase() === "árbol");
        prueba("json", () => JSON.stringify(JSON.parse('{"a":[1,{"b":null}]}')) === '{"a":[1,{"b":null}]}');
        prueba("ordenar", () => Array.from({ length: 500 }, (_, i) => (i * 7919) % 500).sort((a, b) => a - b).every((v, i) => v === i));
        prueba("enteros grandes", () => 2n ** 200n % 1000007n === BigInt(2 ** 40) ** 5n % 1000007n);
        prueba("generadores", () => { function* g() { let i = 0; while (true) yield i++; } let s = 0; for (const i of g()) { if (i > 100) break; s += i; } return s === 5050; });
        prueba("memoria que va y viene", () => {
          let bien = 0;
          for (let i = 0; i < 40; i++) { const b = new Uint8Array(1 << 20); b[i] = 1; bien += b[i]; }
          for (let i = 0; i < 20; i++) { const v = []; for (let j = 0; j < 100; j++) v.push("x".repeat(j) + i); bien += v.length === 100; }
          return bien === 60;
        });
        (async () => { let n = 0; for (let i = 0; i < 100; i++) { await null; n++; } prueba("promesas", () => n === 100); })();
        after(30, () => prueba("esperas", () => Date.now() - antes >= 25));
        "#,
    )
    .await
    .listo()
    .await;
    p.dice("esperas").await;
    let registro = p.marcha.registro();
    let bien = registro.iter().filter(|r| r.starts_with("bien ")).count();
    assert_eq!((bien, registro.len()), (11, 11), "{registro:#?}");
    assert_eq!(p.marcha.motivo(), None);
}

/// Cosas que en un motor descuidado tumban el proceso. Aquí termina la función y el servidor sigue.
#[tokio::test]
async fn recursion_y_tamanos_absurdos() {
    let mut p = Prueba::encender(
        r#"
        const trucos = {
          recursion() { const f = () => f() + 1; f(); },
          map() { const f = () => [1].map(f); f(); },
          sort() { const f = () => [2, 1].sort(f); f(); },
          getter() { const o = { get a() { return `${this.a}`; } }; o.a; },
          bufer() { new ArrayBuffer(4e9); },
          arreglo() { new Uint8Array(2 ** 40); },
          json() { let o = {}; for (let i = 0; i < 50000; i++) o = { o }; JSON.stringify(o); },
        };
        udp.onMessage(UDP, (de, d) => {
          const cual = text.fromBytes(d);
          if (cual === "vivo") return udp.send(UDP, de, d);
          log("va " + cual);
          trucos[cual]();
        });
        "#,
    )
    .await
    .listo()
    .await;
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    for truco in ["recursion", "map", "sort", "getter", "bufer", "arreglo"] {
        s.send_to(truco.as_bytes(), (YO, p.udp)).await.unwrap();
        p.dice(&format!("va {truco}")).await;
        assert_eq!(
            pregunta(&s, p.udp, b"vivo").await,
            b"vivo",
            "{truco}: {:#?}",
            p.marcha.registro()
        );
        assert_eq!(p.marcha.motivo(), None, "{truco}");
    }
    // Anidar decenas de miles de objetos sí le acaba la pila al motor. Se lleva solo al encerrado, y vuelve.
    s.send_to(b"json", (YO, p.udp)).await.unwrap();
    p.hasta(EstadoServidor::Encendiendo).await;
    p.hasta(EstadoServidor::Listo).await;
    assert_eq!(p.marcha.motivo(), Some(Motivo::Cayo));
    assert_eq!(pregunta(&s, p.udp, b"vivo").await, b"vivo");
}

#[tokio::test]
async fn el_que_manda_demasiado() {
    // Con la sala llena, cada aviso pesa dos megas, y se permiten cuatro de golpe y dos por segundo: los veinte solo cabrían si tardaran más
    // de quince segundos en salir, y eso no pasa ni con la PC llena. Los topes exactos se prueban aparte, con el reloj detenido.
    let p = Prueba::encender(
        r#"
        const grande = new Uint8Array(8192);
        udp.onMessage(UDP, (de, d) => {
          if (d.length > 1) return udp.send(UDP, de, d);
          for (let i = 0; i < 20; i++) udp.send(UDP, { ip: "255.255.255.255", port: de.port }, grande);
          log("ya mandó");
        });
        "#,
    )
    .await
    .listo()
    .await;
    // Todos en la misma dirección, donde sí hay quien oiga.
    let alguien = |n: usize| Persona {
        nombre: format!("p{n}"),
        ip: OTRO,
        anfitrion: false,
    };
    p.marcha.poner_gente((0..253).map(alguien).collect());
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    s.send_to(b"1", (YO, p.udp)).await.unwrap();
    p.dice("ya mandó").await;
    p.dice("sends too much").await;
    // Lo de después sí sale. Lo que se manda por UDP se puede perder, así que se vuelve a preguntar.
    let (mut avisos, mut lugar) = (0, vec![0; 9000]);
    let contesta = async {
        loop {
            s.send_to(b"sigue vivo", (YO, p.udp)).await.unwrap();
            while let Ok(r) = timeout(Duration::from_millis(500), s.recv_from(&mut lugar)).await {
                match r.unwrap().0 {
                    8192 => avisos += 1,
                    n => return assert_eq!(&lugar[..n], b"sigue vivo"),
                }
            }
        }
    };
    timeout(PLAZO, contesta).await.expect("ya no contesta");
    println!("llegaron {avisos} de {}", 20 * 253);
    assert!(avisos > 0 && avisos < 18 * 253, "{avisos}");
    assert_eq!(p.marcha.motivo(), None);
}

#[tokio::test]
async fn el_encierro_aguanta() {
    let logros = capsulas::comprobar_encierro(Path::new(EJECUTABLE))
        .await
        .unwrap();
    assert!(logros.is_empty(), "desde el encierro se pudo: {logros:#?}");
}

#[tokio::test]
async fn el_ejemplo_que_se_reparte_funciona() {
    let p = capsulas::leer(&Path::new(env!("CARGO_MANIFEST_DIR")).join("ejemplos/hello")).unwrap();
    // El ejemplo trae puertos fijos; si algo los ocupa en esta PC, la prueba no puede decir nada.
    let mut marcha = match capsulas::encender(
        &p,
        Path::new(EJECUTABLE),
        YO,
        vec![Persona {
            nombre: "Ana".into(),
            ip: YO,
            anfitrion: true,
        }],
    )
    .await
    {
        Ok(m) => m,
        Err(e) => return println!("sin probar: {e}"),
    };
    while marcha.estado() != EstadoServidor::Listo {
        assert_ne!(
            marcha.cambio().await,
            EstadoServidor::Cayo,
            "{:?}",
            marcha.registro()
        );
    }
    let s = UdpSocket::bind((OTRO, 0)).await.unwrap();
    assert_eq!(pregunta(&s, 47800, b"who").await, b"Ana");
    let mut t = TcpStream::connect((YO, 47800)).await.unwrap();
    t.write_all(b"hola\n").await.unwrap();
    let mut lugar = [0; 64];
    let n = timeout(PLAZO, t.read(&mut lugar)).await.unwrap().unwrap();
    assert!(n > 0);
}
