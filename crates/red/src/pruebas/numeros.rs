//! El directorio de números: quien lo pisa, el cambio de semana y sus dos formas de contestar.
use super::*;
use crate::{directorio::semana, escenario::Local};
use iroh::address_lookup::{EndpointInfo, PkarrRelayClient, UserData};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test(flavor = "multi_thread")]
async fn un_registro_pisado_no_engana() {
    let e = Escenario::nuevo().await;
    let (la, lb, malo) = (Llave::nueva(), Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[])).await;
    let numero = b.mi_numero().await;
    assert_eq!(a.buscar_numero(numero).await, Err(ErrorNumero::NoExiste));
    b.publicar_numero().await.unwrap();
    assert_eq!(a.buscar_numero(numero).await, Ok(lb.id()));
    // Quien sabe el número tiene la llave del registro y puede escribir en él.
    a.directorio().publicar(numero, &malo.id()).await.unwrap();
    assert_eq!(a.buscar_numero(numero).await, Err(ErrorNumero::Pisado));
    let llave = numero.llave(semana()).await;
    publicar(&a, &llave, |i| {
        i.with_user_data("basura ../..".parse::<UserData>().ok())
    })
    .await;
    assert_eq!(a.buscar_numero(numero).await, Err(ErrorNumero::Pisado));
    b.publicar_numero().await.unwrap();
    assert_eq!(a.buscar_numero(numero).await, Ok(lb.id()));
}

/// Quien sabe el número escribe en su registro con una fecha que nadie puede superar: esa llave ya no tiene arreglo.
#[tokio::test(flavor = "multi_thread")]
async fn un_registro_pisado_del_futuro_no_es_para_siempre() {
    let e = Escenario::nuevo().await;
    let (la, lb, malo) = (Llave::nueva(), Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[])).await;
    let (numero, hoy) = (b.mi_numero().await, semana());
    let busca = async |s| a.directorio().el_de_n0().buscar_en(s, numero).await;
    b.publicar_numero().await.unwrap();
    pisar_para_siempre(&a, &numero.llave(hoy).await, malo.id()).await;
    // El registro de la semana que viene ya está puesto.
    b.publicar_numero().await.unwrap();
    assert_eq!(busca(hoy).await, Ok(lb.id()));

    // Si también pisa ese, estorba...
    pisar_para_siempre(&a, &numero.llave(hoy + 1).await, malo.id()).await;
    b.publicar_numero().await.unwrap();
    assert_eq!(busca(hoy).await, Err(ErrorNumero::Pisado));
    // ...pero solo hasta que cambian las llaves.
    let d = b.directorio().el_de_n0();
    d.publicar_en(hoy + 1, numero, &lb.id()).await.unwrap();
    assert_eq!(busca(hoy + 1).await, Ok(lb.id()));
}

/// Quien se apagó la semana pasada, o tiene el reloj algo adelantado o atrasado, se sigue encontrando.
#[tokio::test(flavor = "multi_thread")]
async fn el_numero_aguanta_el_cambio_de_semana() {
    let e = Escenario::nuevo().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[])).await;
    let b = abrir_puerta(opciones(&lb, &e, &[])).await;
    let numero = b.mi_numero().await;
    let d = b.directorio().el_de_n0();
    d.publicar_en(100, numero, &lb.id()).await.unwrap();
    for (s, r) in [
        (98, Err(ErrorNumero::NoExiste)),
        (99, Ok(lb.id())),
        (100, Ok(lb.id())),
        (101, Ok(lb.id())),
        (103, Err(ErrorNumero::NoExiste)),
    ] {
        let d = a.directorio().el_de_n0();
        assert_eq!(d.buscar_en(s, numero).await, r, "{s}");
    }
}

/// Un registro bien firmado, con otra llave dentro y la fecha más lejana que existe.
async fn pisar_para_siempre(p: &Puerta, llave: &iroh::SecretKey, otra: Id) {
    let info = EndpointInfo::new(llave.public()).with_user_data(otra.to_string().parse().ok());
    escribir(p.puentes_de_prueba().pkarr(), llave, info, u64::MAX).await;
}

/// Pone un registro bien firmado en ese directorio con la fecha que se le diga, en microsegundos.
pub(super) async fn escribir(donde: &str, llave: &iroh::SecretKey, info: EndpointInfo, fecha: u64) {
    let paquete = info.to_pkarr_signed_packet(llave, 30).unwrap();
    let dns = paquete.encoded_packet();
    let mut firmar = format!("3:seqi{fecha}e1:v{}:", dns.len()).into_bytes();
    firmar.extend_from_slice(dns);
    let mut cuerpo = llave.sign(&firmar).to_bytes().to_vec();
    cuerpo.extend_from_slice(&fecha.to_be_bytes());
    cuerpo.extend_from_slice(dns);

    let (lugar, ruta) = donde
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let mut s = tokio::net::TcpStream::connect(lugar).await.unwrap();
    let cabeza = format!(
        "PUT /{ruta}/{} HTTP/1.1\r\nhost: {lugar}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
        paquete.public_key().to_z32(),
        cuerpo.len()
    );
    s.write_all(cabeza.as_bytes()).await.unwrap();
    s.write_all(&cuerpo).await.unwrap();
    let mut r = String::new();
    s.read_to_string(&mut r).await.unwrap();
    assert!(r.starts_with("HTTP/1.1 204"), "{r}");
}

pub(super) async fn publicar(
    p: &Puerta,
    llave: &iroh::SecretKey,
    f: impl FnOnce(EndpointInfo) -> EndpointInfo,
) {
    let ep = p.extremo();
    let pkarr = p.puentes_de_prueba().pkarr().parse().unwrap();
    let c = PkarrRelayClient::new(
        pkarr,
        ep.tls_config().clone(),
        ep.dns_resolver().unwrap().clone(),
    );
    let paquete = f(EndpointInfo::new(llave.public()))
        .to_pkarr_signed_packet(llave, 30)
        .unwrap();
    c.publish(&paquete).await.unwrap();
}

/// El directorio de iroh para pruebas solo contesta por DNS; el público se consulta por HTTP. Este hace de ese.
pub(super) async fn directorio_http() -> String {
    directorio_que(Duration::ZERO, 0).await
}

/// Uno que tarda en contestar, o que a los primeros `topes` que quieren escribir les dice que son demasiados.
pub(super) async fn directorio_que(tarda: Duration, topes: usize) -> String {
    let oye = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dir = format!("http://{}/pkarr", oye.local_addr().unwrap());
    let guardado: Arc<Mutex<std::collections::HashMap<String, Vec<u8>>>> = Arc::default();
    let topes = Arc::new(Mutex::new(topes));
    tokio::spawn(async move {
        while let Ok((mut s, _)) = oye.accept().await {
            let (guardado, topes) = (guardado.clone(), topes.clone());
            tokio::spawn(async move {
                let (mut b, mut t) = (Vec::new(), [0u8; 4096]);
                loop {
                    let Some(fin) = b.windows(4).position(|v| v == b"\r\n\r\n") else {
                        let n = s.read(&mut t).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        b.extend_from_slice(&t[..n]);
                        continue;
                    };
                    let cabeza = String::from_utf8_lossy(&b[..fin]).to_lowercase();
                    let ruta = cabeza.split(' ').nth(1).unwrap().to_owned();
                    let largo: usize = cabeza
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .map_or(0, |n| n.trim().parse().unwrap());
                    while b.len() < fin + 4 + largo {
                        let n = s.read(&mut t).await.unwrap();
                        b.extend_from_slice(&t[..n]);
                    }
                    let cuerpo = b[fin + 4..fin + 4 + largo].to_vec();
                    b.drain(..fin + 4 + largo);
                    tokio::time::sleep(tarda).await;
                    let escribe = cabeza.starts_with("put");
                    let topa = escribe && {
                        let mut quedan = topes.lock().unwrap();
                        let topa = *quedan > 0;
                        *quedan = quedan.saturating_sub(1);
                        topa
                    };
                    let (estado, sale) = if topa {
                        ("429 Too Many Requests", vec![])
                    } else if escribe {
                        guardado.lock().unwrap().insert(ruta, cuerpo);
                        ("204 No Content", vec![])
                    } else {
                        match guardado.lock().unwrap().get(&ruta) {
                            Some(c) => ("200 OK", c.clone()),
                            None => ("404 Not Found", vec![]),
                        }
                    };
                    let mut r = format!("HTTP/1.1 {estado}\r\n").into_bytes();
                    if !estado.starts_with("204") {
                        r.extend(format!("content-length: {}\r\n", sale.len()).into_bytes());
                    }
                    r.extend(b"\r\n");
                    r.extend(sale);
                    s.write_all(&r).await.unwrap();
                    if cabeza.contains("connection: close") {
                        return;
                    }
                }
            });
        }
    });
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn el_directorio_tambien_por_http() {
    let e = Escenario::nuevo().await;
    let Puentes::Prueba(local) = e.puentes() else {
        unreachable!()
    };
    // Sin DNS que valga: todo tiene que salir por HTTP, como con el directorio público.
    let local = Local {
        pkarr: directorio_http().await,
        dominio: "no.existe.test".into(),
        ..local
    };
    let con = |l: &Llave| OpcionesPuerta {
        puentes: Puentes::Prueba(local.clone()),
        ..opciones(l, &e, &[])
    };
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let (a, b) = (abrir_puerta(con(&la)).await, abrir_puerta(con(&lb)).await);
    let numero = b.mi_numero().await;
    assert_eq!(a.buscar_numero(numero).await, Err(ErrorNumero::NoExiste));
    b.publicar_numero().await.unwrap();
    assert_eq!(a.buscar_numero(numero).await, Ok(lb.id()));
    hilo_entre(&a, &b).await;

    let sin_nadie = Local {
        pkarr: "http://127.0.0.1:9/pkarr".into(),
        dns: iroh::dns::DnsResolver::with_nameserver("127.0.0.1:9".parse().unwrap()),
        ..local.clone()
    };
    let o = OpcionesPuerta {
        puentes: Puentes::Prueba(sin_nadie),
        ..opciones(&la, &e, &[])
    };
    let c = Puerta::abrir(o).await.unwrap();
    assert_eq!(
        pronto(c.buscar_numero(numero)).await,
        Err(ErrorNumero::SinRed)
    );
    assert_eq!(pronto(c.publicar_numero()).await, Err(ErrorNumero::SinRed));
}
