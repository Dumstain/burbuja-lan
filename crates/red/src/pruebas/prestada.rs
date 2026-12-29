use super::*;
use crate::{Cable, Escenario, Limites, OpcionesCable};
use comun::Id;
use iroh::{TransportAddr, endpoint::PathEvent};
use n0_future::StreamExt;
use std::collections::HashSet;

const UNA_HORA: Duration = Duration::from_secs(3600);

#[test]
fn las_cuentas() {
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    for (m, r) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        (
            "12345678901234567890123456789012345678901234567890123456789012345678901234567890",
            "57edf4a22be3c955ac49da2e2107b67a",
        ),
    ] {
        assert_eq!(hex(&md5(m.as_bytes())), r);
    }
    // El ejemplo de la norma (RFC 5769, 2.4).
    let numero = [
        0x78, 0xad, 0x34, 0x33, 0xc6, 0xad, 0x72, 0xc0, 0x29, 0xda, 0x41, 0x2e,
    ];
    let mut m = mensaje(1, &numero);
    poner(&mut m, USUARIO, "マトリックス".as_bytes());
    poner(&mut m, SELLO, b"f//499k954d6OL34oL9FSTvy64sA");
    poner(&mut m, DOMINIO, b"example.org");
    let llave = md5("マトリックス:example.org:TheMatrIX".as_bytes());
    assert_eq!(
        hex(&firma(&mut m, &llave)),
        "f67024656dd64a3e02b8e0712e85c9a28ca89666"
    );
}

#[test]
fn los_pases() {
    let p = Pase::leer("turn.ejemplo.org:3478\nana\n una/clave+rara= \n21600\n").unwrap();
    assert_eq!((p.nombre.as_str(), p.puerto), ("turn.ejemplo.org", 3478));
    assert_eq!(
        (p.usuario.as_str(), p.clave.as_str()),
        ("ana", "una/clave+rara=")
    );
    assert_eq!(p.dura, Duration::from_secs(21600));
    assert_eq!(format!("{p:?}"), "Pase");
    for malo in [
        "",
        "a\nb\nc\n1",
        ":1\nb\nc\n1",
        "a:0\nb\nc\n1",
        "a:1\nb\nc",
        "a:1\nb\n\n1",
    ] {
        assert!(Pase::leer(malo).is_none(), "{malo:?}");
    }
}

#[test]
fn a_quien_llama_no_se_le_dice_que_es_directo() {
    for (ip, si) in [
        ("104.30.148.7", true),
        ("141.101.90.1", true),
        ("172.71.1.1", true),
        ("104.32.0.1", false),
        ("189.203.1.1", false),
        ("127.0.0.1", false),
        ("2606:4700::1", false),
    ] {
        assert_eq!(de_cloudflare(ip.parse().unwrap()), si, "{ip}");
    }
    // Con WARP también se sale por Cloudflare: esa IP viene en las señas, y ahí sí es ir directo.
    let (registro, id) = (sala(), Llave::nueva().id());
    let warp: SocketAddr = "104.28.1.1:9000".parse().unwrap();
    assert!(registro.es_prestada(warp));
    registro.agregar(id);
    registro.recordar_ip(&id, warp.ip());
    assert!(!registro.es_prestada(warp));
    registro.prestar(warp);
    assert!(registro.es_prestada(warp) && registro.es_puerta(warp));
}

fn sala() -> Arc<Registro> {
    Registro::nuevo(false, Limites::default(), HashSet::new())
}

#[test]
fn el_faro_es_solo_para_quien_no_va_directo() {
    let registro = sala();
    let [lejos, oculta, con_faro, directa] = [(); 4].map(|_| Llave::nueva().id());
    for (id, ip) in [
        (lejos, "189.203.1.1"),
        (con_faro, "189.203.1.2"),
        (directa, "189.203.1.3"),
        (lejos, "192.168.1.5"),
    ] {
        registro.agregar(id);
        registro.recordar_ip(&id, ip.parse().unwrap());
    }
    registro.agregar(oculta);
    registro.trae_faro(&con_faro, true);
    let en = |s| registro.ips_lejos(Instant::now() + Duration::from_secs(s), false);
    registro.lejos(&oculta, true);
    registro.lejos(&con_faro, true);
    assert!(en(0).is_empty(), "por ellos no se pide nada");
    registro.lejos(&lejos, true);
    assert_eq!(en(0), [Ipv4Addr::new(189, 203, 1, 1)]);
    assert!(en(61).is_empty(), "sin más avisos ya no hace falta");
    registro.quitar(&lejos);
    assert!(en(0).is_empty(), "se fue");
}

/// Quien va en Oculta, y el segundo cable de cualquiera: por ellos no se despierta a nadie.
#[tokio::test]
async fn sin_saber_su_ip_no_se_avisa() {
    let (registro, id) = (sala(), Llave::nueva().id());
    registro.agregar(id);
    let aviso = || timeout(Duration::from_millis(50), registro.falta_faro.notified());
    registro.lejos(&id, true);
    assert!(aviso().await.is_err());
    registro.recordar_ip(&id, "189.203.1.1".parse().unwrap());
    registro.lejos(&id, true);
    assert!(aviso().await.is_ok());
}

#[test]
fn tras_un_corte_se_vuelve_a_pedir_pronto() {
    let mut espera = 60;
    // Nunca la hubo; la hubo y se fue el internet, que tarda en volver.
    for (vivio, toca) in [(false, 60), (true, 1), (false, 4), (false, 16), (false, 60)] {
        espera = otra_espera(espera, vivio);
        assert_eq!(espera, toca);
    }
}

/// Un faro de mentiras en esta PC, y estricto: sin firma buena o sin permiso no hace nada, y la dirección se acaba con el pase que la renovó.
/// El primer pase vive lo que se le diga y hay otro, `otra` con clave `nueva`, que no se acaba. El sello le dura tres preguntas.
/// Los números: cuántos entraron, cuántos salieron, y si ya olvidó la dirección.
async fn faro(vida: Duration) -> (Pase, SocketAddr, Arc<[AtomicU64; 3]>) {
    let (cruzan, cuenta) = {
        let c = Arc::new([0; 3].map(AtomicU64::new));
        (c.clone(), c)
    };
    let puerta = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let fuera = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (aqui, presta) = (puerta.local_addr().unwrap(), fuera.local_addr().unwrap());
    let SocketAddr::V4(presta4) = presta else {
        unreachable!()
    };
    tokio::spawn(async move {
        let nacio = Instant::now();
        let pases = [
            (
                &b"gente"[..],
                md5(b"gente:faro.prueba:secreta"),
                nacio + vida,
            ),
            (
                &b"otra"[..],
                md5(b"otra:faro.prueba:nueva"),
                nacio + UNA_HORA,
            ),
        ];
        let mut acaba = nacio;
        let (mut cliente, mut permisos, mut preguntas) = (None, HashSet::new(), 0);
        let mut canales = HashMap::<u16, SocketAddrV4>::new();
        let (mut b, mut c) = (vec![0; PAQUETE], vec![0; PAQUETE]);
        loop {
            tokio::select! {
                r = puerta.recv_from(&mut b) => {
                    let Ok((n, de)) = r else { continue };
                    let m = &b[..n];
                    let vive = Instant::now() < acaba;
                    if m[0] >> 6 == 1 {
                        let n = usize::from(u16::from_be_bytes([m[2], m[3]]));
                        if let Some(a) = canales.get(&tipo(m)).filter(|_| vive) {
                            cuenta[1].fetch_add(1, Relaxed);
                            let _ = fuera.send_to(&m[4..4 + n], a).await;
                        }
                        continue;
                    }
                    let quien = leer(m, QUIEN).and_then(direccion);
                    if tipo(m) == MANDAR {
                        if let Some(a) = quien.filter(|a| vive && permisos.contains(a.ip())) {
                            cuenta[1].fetch_add(1, Relaxed);
                            let _ = fuera.send_to(leer(m, DATOS).unwrap(), a).await;
                        }
                        continue;
                    }
                    let numero: [u8; 12] = m[8..20].try_into().unwrap();
                    let sello = format!("sello-{}", preguntas / 3);
                    let pase = pases.iter().find(|(quien, llave, hasta)| {
                        leer(m, USUARIO) == Some(*quien)
                            && Instant::now() < *hasta
                            && leer(m, SELLO) == Some(sello.as_bytes())
                            && leer(m, FIRMA) == Some(&firma(&mut m[..n - 24].to_vec(), llave)[..])
                    });
                    let olvido = cuenta[2].load(Relaxed) > 0 && tipo(m) != PEDIR;
                    let r = if pase.is_some() && olvido {
                        let mut r = mensaje(tipo(m) | MAL, &numero);
                        poner(&mut r, ERROR, &[0, 0, 4, 37]);
                        r
                    } else if let Some((_, _, hasta)) = pase {
                        preguntas += 1;
                        if matches!(tipo(m), PEDIR | RENOVAR) {
                            acaba = *hasta;
                        }
                        let mut r = mensaje(tipo(m) | BIEN, &numero);
                        match tipo(m) {
                            PEDIR => {
                                cliente = Some(de);
                                poner(&mut r, PRESTADA, &tapada(presta4));
                            }
                            PERMITIR => drop(permisos.insert(*quien.unwrap().ip())),
                            ABRIR_CANAL => {
                                let n = leer(m, CANAL).unwrap();
                                canales.insert(u16::from_be_bytes([n[0], n[1]]), quien.unwrap());
                            }
                            _ => {}
                        }
                        poner(&mut r, VIDA, &600u32.to_be_bytes());
                        r
                    } else {
                        let mut r = mensaje(tipo(m) | MAL, &numero);
                        let vencido = leer(m, SELLO).is_some();
                        poner(&mut r, ERROR, &[0, 0, 4, if vencido { 38 } else { 1 }]);
                        poner(&mut r, DOMINIO, b"faro.prueba");
                        poner(&mut r, SELLO, sello.as_bytes());
                        r
                    };
                    let _ = puerta.send_to(&r, de).await;
                }
                r = fuera.recv_from(&mut c) => {
                    let (Ok((n, SocketAddr::V4(de))), Some(cliente)) = (r, cliente) else { continue };
                    if !permisos.contains(de.ip()) || Instant::now() >= acaba {
                        continue;
                    }
                    let r = match canales.iter().find(|(_, a)| **a == de) {
                        Some((canal, _)) => [&canal.to_be_bytes()[..], &(n as u16).to_be_bytes(), &c[..n]].concat(),
                        None => {
                            let mut r = mensaje(LLEGA, &[7; 12]);
                            poner(&mut r, QUIEN, &tapada(de));
                            poner(&mut r, DATOS, &c[..n]);
                            r
                        }
                    };
                    cuenta[0].fetch_add(1, Relaxed);
                    let _ = puerta.send_to(&r, cliente).await;
                }
            }
        }
    });
    let dura = vida.as_secs();
    let pase = Pase::leer(&format!("{aqui}\ngente\nsecreta\n{dura}\n")).unwrap();
    (pase, presta, cruzan)
}

/// Alguien de la sala, en su propia casa, que escribe a la dirección prestada.
async fn amigo(registro: &Registro, casa: u8, presta: SocketAddr) -> (Id, UdpSocket) {
    let (id, ip) = (Llave::nueva().id(), Ipv4Addr::new(127, 0, 0, casa));
    registro.agregar(id);
    registro.recordar_ip(&id, ip.into());
    let s = UdpSocket::bind((ip, 0)).await.unwrap();
    s.connect(presta).await.unwrap();
    (id, s)
}

/// Por qué puerta de esta PC acaba entrando a iroh, si entra.
async fn entra(amigo: &UdpSocket, iroh: &UdpSocket, dice: &[u8]) -> Option<SocketAddr> {
    let insiste = async {
        let mut b = vec![0; PAQUETE];
        loop {
            amigo.send(dice).await.unwrap();
            let r = timeout(Duration::from_millis(100), iroh.recv_from(&mut b)).await;
            if let Ok(Ok((n, de))) = r
                && b[..n] == *dice
            {
                return de;
            }
        }
    };
    timeout(Duration::from_secs(5), insiste).await.ok()
}

fn sin_pases() -> Pases {
    Pases::de(|| std::future::ready(None))
}

#[tokio::test]
async fn lo_prestado_va_y_viene() {
    let (pase, presta, _) = faro(UNA_HORA).await;
    let registro = sala();
    let iroh = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let a_iroh = iroh.local_addr().unwrap();
    let (id, amigo_) = amigo(&registro, 1, presta).await;
    let (otro, _) = amigo(&registro, 2, presta).await;
    registro.lejos(&otro, true);
    let mut p = Prestada::pedir(&pase, a_iroh, registro.clone(), true)
        .await
        .unwrap();
    assert_eq!(SocketAddr::from(p.direccion), presta);
    tokio::spawn(async move { p.vivir(&sin_pases(), pase.dura).await });
    let mut b = vec![0; PAQUETE];

    amigo_.send(b"nada").await.unwrap();
    let r = timeout(Duration::from_millis(600), iroh.recv_from(&mut b)).await;
    assert!(r.is_err(), "se pidió por otra persona: esta va directo");

    registro.lejos(&id, true);
    let de = entra(&amigo_, &iroh, b"hola").await.unwrap();
    assert!(registro.es_prestada(de) && de != amigo_.local_addr().unwrap());

    // Los primeros van sueltos y los demás por el canal: ninguno se pierde ni cambia.
    for i in 0..300u16 {
        let sale = vec![i as u8; 1000 + usize::from(i)];
        amigo_.send(&sale).await.unwrap();
        let ida = async {
            loop {
                let (n, d) = iroh.recv_from(&mut b).await.unwrap();
                if n > 4 {
                    return (n, d);
                }
            }
        };
        let (n, d) = timeout(Duration::from_secs(2), ida).await.unwrap();
        assert!(d == de && b[..n] == sale[..], "ida {i}");
        iroh.send_to(&sale, de).await.unwrap();
        let n = timeout(Duration::from_secs(2), amigo_.recv(&mut b))
            .await
            .unwrap();
        assert!(b[..n.unwrap()] == sale[..], "vuelta {i}");
    }
}

#[tokio::test]
async fn con_otro_pase_sigue_la_misma_direccion() {
    let (pase, presta, _) = faro(Duration::from_secs(2)).await;
    let registro = sala();
    let iroh = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (id, amigo) = amigo(&registro, 1, presta).await;
    registro.lejos(&id, true);
    let mut p = Prestada::pedir(&pase, iroh.local_addr().unwrap(), registro, true)
        .await
        .unwrap();
    let pedidos = Arc::new(AtomicU64::new(0));
    let (cuenta, otro) = (
        pedidos.clone(),
        Pase {
            usuario: "otra".into(),
            clave: "nueva".into(),
            dura: UNA_HORA,
            ..pase.clone()
        },
    );
    let pases = Pases::de(move || {
        cuenta.fetch_add(1, Relaxed);
        std::future::ready(Some(otro.clone()))
    });
    tokio::spawn(async move { p.vivir(&pases, pase.dura).await });
    let puerta = entra(&amigo, &iroh, b"hola").await;
    sleep(Duration::from_secs(3)).await;
    let vencido = entra(&amigo, &iroh, b"sigo").await;
    assert!(puerta.is_some() && vencido == puerta, "{vencido:?}");
    assert_eq!(pedidos.load(Relaxed), 1);
}

#[tokio::test]
async fn si_el_faro_la_olvida_se_nota_enseguida() {
    let (pase, presta, faro) = faro(UNA_HORA).await;
    let registro = sala();
    let iroh = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let (id, amigo) = amigo(&registro, 1, presta).await;
    registro.lejos(&id, false);
    let mut p = Prestada::pedir(&pase, iroh.local_addr().unwrap(), registro.clone(), true)
        .await
        .unwrap();
    p.revisada -= REVISAR_CADA;
    let vive = tokio::spawn(async move { p.vivir(&sin_pases(), pase.dura).await });
    assert!(entra(&amigo, &iroh, b"hola").await.is_some());
    faro[2].store(1, Relaxed);
    sleep(Duration::from_millis(600)).await;
    assert!(!vive.is_finished(), "nadie se ha quejado");
    registro.lejos(&id, true);
    let fin = timeout(Duration::from_secs(3), vive).await;
    assert!(fin.is_ok(), "sigue con una dirección muerta");
}

/// Con tanta gente el sello vence a media tanda de permisos, y además la primera casa toca desde cien puertos.
#[tokio::test]
async fn caben_todos_aunque_alguien_estorbe() {
    let (pase, presta, _) = faro(UNA_HORA).await;
    let registro = sala();
    let iroh = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut gente = vec![];
    for casa in 1..=12 {
        let (id, s) = amigo(&registro, casa, presta).await;
        registro.lejos(&id, true);
        gente.push(s);
    }
    let mut p = Prestada::pedir(&pase, iroh.local_addr().unwrap(), registro.clone(), true)
        .await
        .unwrap();
    tokio::spawn(async move { p.vivir(&sin_pases(), pase.dura).await });
    assert!(entra(&gente[0], &iroh, b"hola").await.is_some());
    let mut estorban = vec![];
    for _ in 0..100 {
        let s = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        s.send_to(b"quita", presta).await.unwrap();
        estorban.push(s);
    }
    for (casa, s) in gente.iter().enumerate() {
        let entro = entra(s, &iroh, &[casa as u8]).await;
        assert!(entro.is_some(), "la casa {casa} se quedó fuera");
    }
}

/// De verdad con iroh: contesta uno, pide la dirección, y el que llamó abre solo el camino.
#[tokio::test(flavor = "multi_thread")]
async fn quien_llamo_abre_el_camino_prestado() {
    let (mundo, (pase, presta, cruzan)) = (Escenario::nuevo().await, faro(UNA_HORA).await);
    let pases = Pases::de(move || std::future::ready(Some(pase.clone())));
    let abrir = async || {
        let o = OpcionesCable {
            puentes: mundo.puentes(),
            ..OpcionesCable::default()
        };
        let mut c = Cable::abrir(o).await.unwrap();
        c.usar_faro(pases.clone());
        c
    };
    let (a, b) = (abrir().await, abrir().await);
    let (llama, contesta) = if a.me_toca_llamar(b.id()) {
        (a, b)
    } else {
        (b, a)
    };
    let (sl, sc) = (
        llama.senas().await.unwrap(),
        contesta.senas().await.unwrap(),
    );
    llama.permitir(&sc);
    contesta.permitir(&sl);
    let (el, ec) = tokio::join!(llama.llamar(&sc), contesta.contestar());
    let (el, _ec) = (el.unwrap(), ec.unwrap());
    // Dentro de una PC el camino directo siempre gana y iroh cierra el otro en cuanto lo ve: por eso se miran sus avisos y lo que cruza.
    let mut avisos = Box::pin(el.control().conexion().path_events());
    contesta.pide_faro(llama.id());
    let abre = async {
        while let Some(a) = avisos.next().await {
            if let PathEvent::Opened { remote_addr, .. } = a
                && remote_addr == TransportAddr::Ip(presta)
            {
                return;
            }
        }
    };
    let abrio = timeout(Duration::from_secs(20), abre).await.is_ok();
    let [entra, sale] = [&cruzan[0], &cruzan[1]].map(|c| c.load(Relaxed));
    assert!(
        abrio && entra > 0 && sale > 0,
        "abrió: {abrio}; entraron {entra}, salieron {sale}"
    );
    let prestada = TransportAddr::Ip(presta);
    assert!(contesta.extremo().addr().addrs.contains(&prestada));
    let senas = contesta.senas().await.unwrap();
    assert!(
        senas.directas(true).all(|a| a != presta),
        "no va en las señas"
    );
}

/// Pide pases de verdad y cambia de uno a otro: `cargo test -p red --lib con_cloudflare -- --ignored --nocapture`
#[tokio::test]
#[ignore = "usa internet y dos pases de verdad"]
async fn con_cloudflare() {
    let pedir = || {
        let pide = [
            "-sS",
            "-m",
            "15",
            "-X",
            "POST",
            "https://faro.burbujalan.com/pase",
        ];
        let dio = std::process::Command::new("curl")
            .args(pide)
            .output()
            .unwrap()
            .stdout;
        let pase = Pase::leer(std::str::from_utf8(&dio).unwrap()).expect("no dio un pase");
        println!("pase de {} s", pase.dura.as_secs());
        pase
    };
    let (pase, registro) = (pedir(), sala());
    let id = Llave::nueva().id();
    registro.agregar(id);
    let eco = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let a_iroh = eco.local_addr().unwrap();
    tokio::spawn(async move {
        let mut b = vec![0; PAQUETE];
        while let Ok((n, de)) = eco.recv_from(&mut b).await {
            let _ = eco.send_to(&b[..n], de).await;
        }
    });
    let empezo = Instant::now();
    let mut p = Prestada::pedir(&pase, a_iroh, registro.clone(), false)
        .await
        .expect("no prestó");
    let (presta, [x, y, ..]) = (p.direccion, p.direccion.ip().octets());
    println!("prestada en {:?}, en {x}.{y}.x.x", empezo.elapsed());
    assert!(
        de_cloudflare((*presta.ip()).into()),
        "la red {x}.{y} no está en la lista"
    );

    // El amigo de mentiras es otro puerto de esta PC, así que cada vuelta cruza cuatro veces a Cloudflare y de regreso.
    let amigo = UdpSocket::bind("0.0.0.0:0").await.unwrap();
    let faro = lookup_host((pase.nombre.as_str(), pase.puerto))
        .await
        .unwrap();
    let mut b = vec![0; PAQUETE];
    amigo
        .send_to(
            &mensaje(1, &[3; 12]),
            faro.into_iter().find(SocketAddr::is_ipv4).unwrap(),
        )
        .await
        .unwrap();
    let (n, _) = timeout(Duration::from_secs(3), amigo.recv_from(&mut b))
        .await
        .unwrap()
        .unwrap();
    let yo = leer(&b[..n], 0x020)
        .and_then(direccion)
        .expect("no dijo mi dirección");
    registro.recordar_ip(&id, (*yo.ip()).into());
    registro.lejos(&id, true);
    // Como si el primero durara 40 s: a los 20 toca cambiarlo, y a los 38 se acabaría.
    let pases = Pases::de(move || std::future::ready(Some(pedir())));
    let vive = tokio::spawn(async move { p.vivir(&pases, Duration::from_secs(40)).await });
    sleep(Duration::from_secs(1)).await;
    for (largo, espera) in [(100, 0), (1200, 0), (1400, 0), (1200, 45)] {
        sleep(Duration::from_secs(espera).saturating_sub(empezo.elapsed())).await;
        registro.lejos(&id, false);
        let mut tardan = vec![];
        for i in 0..100u8 {
            let (sale, t) = (vec![i; largo], Instant::now());
            amigo.send_to(&sale, presta).await.unwrap();
            while let Ok(Ok((n, _))) =
                timeout(Duration::from_millis(500), amigo.recv_from(&mut b)).await
            {
                if b[..n] == sale[..] {
                    tardan.push(t.elapsed());
                    break;
                }
            }
        }
        tardan.sort_unstable();
        let normal = tardan.get(tardan.len() / 2);
        println!(
            "a los {} s, {largo} bytes: volvieron {} de 100, normal {normal:?}, peor {:?}",
            empezo.elapsed().as_secs(),
            tardan.len(),
            tardan.last()
        );
        assert!(tardan.len() > 90);
    }
    assert!(!vive.is_finished());
}
