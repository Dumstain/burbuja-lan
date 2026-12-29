//! El puente y el directorio de Burbuja junto a los de n0: apagados, mudos, encendidos, y cuando se caen unos u otros.
use super::numeros::{directorio_http, directorio_que, escribir};
use super::{
    cable::{directo, enlazar},
    *,
};
use crate::{
    escenario::{Apagar, Futuro, Local, puente},
    puentes::Nuestro,
};
use iroh::{
    RelayConfig, RelayUrl,
    address_lookup::EndpointInfo,
    dns::{BoxIter, DnsResolver, Resolver, TxtRecordData},
};
use std::{
    net::{Ipv4Addr, Ipv6Addr},
    time::Instant,
};

/// Un nombre que nadie conoce, y una dirección reservada donde nunca hay nadie que conteste.
const NO_EXISTE: &str = "https://no.existe.test./";
pub(super) const MUDO: &str = "https://192.0.2.1/";

fn en(donde: &str) -> Nuestro {
    Nuestro {
        puente: Arc::new(donde.parse::<RelayUrl>().unwrap().into()),
        pkarr: format!("{donde}pkarr"),
    }
}

/// Con lo nuestro encendido, y cómo apagar nuestro puente. Al de n0 no se le puede preguntar por UDP: por HTTPS se tarda más, y así un cable ve más cerca el
/// nuestro.
pub(super) async fn encendido() -> (Escenario, Apagar) {
    let mut e = Escenario::nuevo().await;
    e.local.mapa = RelayConfig::new(de_n0(&e), None).into();
    let (mapa, apagar) = puente().await;
    e.local.nuestro = Some(Nuestro {
        puente: mapa.relays::<Vec<_>>().remove(0),
        pkarr: directorio_http().await,
    });
    (e, apagar)
}

pub(super) fn nuestro(e: &Escenario) -> RelayUrl {
    e.local.nuestro.as_ref().unwrap().puente.url.clone()
}

pub(super) fn de_n0(e: &Escenario) -> RelayUrl {
    e.local.mapa.urls::<Vec<_>>().remove(0)
}

/// Acepta la conexión y no dice nada.
pub(super) async fn sordo() -> (tokio::net::TcpListener, RelayUrl) {
    let oye = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}/", oye.local_addr().unwrap());
    (oye, url.parse().unwrap())
}

pub(super) async fn abrir_cable(puentes: Puentes, ocultar_ip: bool) -> (Cable, Senas) {
    let o = OpcionesCable {
        puentes,
        ocultar_ip,
        ..OpcionesCable::default()
    };
    let c = Cable::abrir(o).await.unwrap();
    let s = pronto(c.senas()).await.unwrap();
    (c, s)
}

/// Casi siempre es el primero (ver [`encendido`]). Se repite por si esta PC se distrajo justo al medir.
async fn cable_en_el_nuestro(e: &Escenario) -> (Cable, Senas) {
    for _ in 0..40 {
        let (c, s) = abrir_cable(e.puentes(), false).await;
        if s.puente() == Some(nuestro(e)) {
            return (c, s);
        }
    }
    panic!("nunca se quedó con el nuestro");
}

/// Con un puente muerto en el mapa, iroh tarda tres segundos en decidirse. De tres intentos vale el mejor, para no medir lo ocupada que está esta PC.
#[tokio::test(flavor = "multi_thread")]
async fn apagado_o_mudo_no_hace_esperar() {
    for donde in [NO_EXISTE, MUDO] {
        let mut e = Escenario::nuevo().await;
        e.local.nuestro = Some(en(donde));
        let mut mejor = [Duration::MAX; 3];
        for _ in 0..3 {
            let desde = Instant::now();
            let p = Puerta::abrir(opciones(&Llave::nueva(), &e, &[])).await;
            lista(&p.unwrap()).await;
            let puerta = desde.elapsed();
            let desde = Instant::now();
            abrir_cable(e.puentes(), true).await;
            let oculta = desde.elapsed();
            let desde = Instant::now();
            abrir_cable(e.puentes(), false).await;
            let rapida = desde.elapsed();
            for (m, t) in mejor.iter_mut().zip([puerta, oculta, rapida]) {
                *m = (*m).min(t);
            }
        }
        println!("{donde}: puerta, cable oculto y cable rápido en {mejor:?}");
        assert!(mejor.iter().all(|m| *m < Duration::from_millis(2500)));
    }
}

/// Un DNS que contesta lo que diga esa función.
#[derive(Clone)]
pub(super) struct Nombres<F>(pub(super) F);
impl<F> std::fmt::Debug for Nombres<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Nombres")
    }
}
impl<F: Fn(&str) -> Vec<Ipv4Addr> + Clone + Send + Sync + 'static> Resolver for Nombres<F> {
    fn lookup_ipv4(&self, nombre: String) -> Futuro<Ipv4Addr> {
        let v = (self.0)(&nombre);
        Box::pin(async move { Ok(Box::new(v.into_iter()) as BoxIter<_>) })
    }
    fn lookup_ipv6(&self, _: String) -> Futuro<Ipv6Addr> {
        Box::pin(async { Ok(Box::new(std::iter::empty()) as BoxIter<_>) })
    }
    fn lookup_txt(&self, _: String) -> Futuro<TxtRecordData> {
        Box::pin(async { Ok(Box::new(std::iter::empty()) as BoxIter<_>) })
    }
    fn clear_cache(&self) {}
    fn reset(&self) -> Box<dyn Resolver> {
        Box::new(self.clone())
    }
}

/// Un nombre con dos direcciones, y en la primera no hay nadie: así se ve IPv6 desde muchas casas.
#[tokio::test(flavor = "multi_thread")]
async fn se_prueban_todas_sus_direcciones() {
    let oye = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut e = Escenario::nuevo().await;
    let puerto = oye.local_addr().unwrap().port();
    e.local.nuestro = Some(en(&format!("https://dos.test.:{puerto}/")));
    let las_dos = vec![Ipv4Addr::new(192, 0, 2, 1), Ipv4Addr::LOCALHOST];
    e.local.dns = DnsResolver::custom(Nombres(move |_: &str| las_dos.clone()));
    assert!(e.puentes().nuestro_puente().await.is_some());
}

/// La 0.1.1 y la 0.1.2 no conocen lo nuestro y solo se fían de los puentes de n0. Con el nuestro encendido siguen jugando con los demás.
#[tokio::test(flavor = "multi_thread")]
async fn a_las_versiones_de_antes_no_les_cambia_nada() {
    let (e, _apagar) = encendido().await;
    let de_antes = Puentes::Prueba(Local {
        nuestro: None,
        ..e.local.clone()
    });
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let vieja = abrir_puerta(OpcionesPuerta {
        puentes: de_antes.clone(),
        ..opciones(&la, &e, &[lb.id()])
    })
    .await;
    // Sin su sitio en n0, la mitad de las veces la puerta nueva esperaría en el nuestro.
    for _ in 0..5 {
        let nueva = abrir_puerta(opciones(&lb, &e, &[la.id()])).await;
        hilo_entre(&vieja, &nueva).await;
        hilo_entre(&nueva, &vieja).await;
    }

    let (nuevo, sn) = cable_en_el_nuestro(&e).await;
    let (viejo, sv) = abrir_cable(de_antes.clone(), false).await;
    nuevo.permitir(&sv);
    viejo.permitir(&sn);
    let (r, otro) = pronto(async { tokio::join!(viejo.llamar(&sn), nuevo.contestar()) }).await;
    assert!(r.is_ok() && otro.is_some());
    // Con la conexión en Oculta no se conecta al nuestro; se conectan los demás al suyo.
    let (viejo, sv) = abrir_cable(de_antes, true).await;
    nuevo.permitir(&sv);
    viejo.permitir(&sn);
    assert_eq!(viejo.llamar(&sn).await.err(), Some(Error::PuenteAjeno));
    let (r, otro) = pronto(async { tokio::join!(nuevo.llamar(&sv), viejo.contestar()) }).await;
    assert!(r.is_ok() && otro.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn se_anuncia_en_los_dos_directorios() {
    let (e, _apagar) = encendido().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let a = abrir_puerta(opciones(&la, &e, &[])).await;
    let b = Puerta::abrir(OpcionesPuerta {
        anunciar_numero: true,
        ..opciones(&lb, &e, &[])
    });
    let b = b.await.unwrap();
    let numero = b.mi_numero().await;
    for d in a.directorio().cada_uno() {
        hasta("están la llave y el número", async || {
            let hoy = crate::directorio::semana();
            d.leer(b.extremo().id()).await.is_ok() && d.buscar_en(hoy, numero).await == Ok(lb.id())
        })
        .await;
    }
}

/// Lo que pasa si n0 se cae entero, o si deja de querernos: puentes y directorio a la vez.
#[tokio::test(flavor = "multi_thread")]
async fn si_se_caen_los_de_n0_sigue_el_nuestro() {
    let (e, _apagar) = encendido().await;
    let (la, lb) = (Llave::nueva(), Llave::nueva());
    let abrir = async |l: &Llave| {
        let o = OpcionesPuerta {
            anunciar_numero: true,
            ..opciones(l, &e, &[la.id(), lb.id()])
        };
        abrir_puerta(o).await
    };
    let (a, b) = (abrir(&la).await, abrir(&lb).await);
    let numero = b.mi_numero().await;
    let (puentes, suyo) = (e.puentes(), nuestro(&e));
    let desde = Instant::now();
    e.apagar().await;
    for p in [&a, &b] {
        hasta("espera en el nuestro", async || {
            let d = p.directorio().puentes_de(p.extremo().id()).await;
            d.is_some_and(|v| v == [suyo.clone()])
        })
        .await;
        lista(p).await;
    }
    println!("localizables otra vez en {:?}", desde.elapsed());
    assert_eq!(pronto(a.buscar_numero(numero)).await, Ok(lb.id()));
    hilo_entre(&a, &b).await;
    // Y quien abre Burbuja o una sala a partir de ahora.
    let desde = Instant::now();
    let c = Puerta::abrir(OpcionesPuerta {
        anunciar_numero: false,
        ..OpcionesPuerta::nuevas(Llave::nueva(), puentes.clone(), HashSet::new())
    });
    lista(&c.await.unwrap()).await;
    println!("una puerta nueva, en {:?}", desde.elapsed());
    let (_c, s) = abrir_cable(puentes, true).await;
    assert_eq!(s.puente(), Some(suyo));
}

/// Los de n0 contestan y no dejan entrar. Primero se les insiste, que pudo ser un tropiezo; si no basta, la puerta espera en el nuestro.
#[tokio::test(flavor = "multi_thread")]
async fn a_los_de_n0_se_les_insiste_antes_de_irse() {
    let (mut e, _apagar) = encendido().await;
    let (_oye, url) = sordo().await;
    e.local.mapa = url.into();
    let p = Puerta::abrir(opciones(&Llave::nueva(), &e, &[])).await;
    let p = p.unwrap();
    tokio::time::sleep(Duration::from_secs(12)).await;
    assert_ne!(*p.conexion().borrow(), comun::api::Conexion::Lista);
    lista(&p).await;
}

/// El nuestro contesta y es el que mide mejor, pero no deja entrar. iroh elige por cercanía y no se movería de ahí.
#[tokio::test(flavor = "multi_thread")]
async fn si_el_nuestro_no_deja_entrar_quedan_los_de_n0() {
    let (mut e, _apagar) = encendido().await;
    let (_oye, url) = sordo().await;
    let n = e.local.nuestro.as_mut().unwrap();
    n.puente = Arc::new(RelayConfig::new(url, n.puente.quic.clone()));
    let (c, _) = abrir_cable(e.puentes(), false).await;
    pronto(c.extremo().online()).await;
    assert_eq!(c.senas().await.unwrap().puente(), Some(de_n0(&e)));
}

/// El internet de esta casa vuelve entre una pregunta y la otra, y los de n0 nunca fallaron. Si la puerta se fuera al nuestro ahí se quedaría, y la 0.1.1 y la
/// 0.1.2 no la podrían llamar.
#[tokio::test(flavor = "multi_thread")]
async fn por_un_corte_propio_la_puerta_no_se_muda() {
    let (mut e, _apagar) = encendido().await;
    let con_nombre = |nombre: &str, u: RelayUrl| -> RelayUrl {
        let puerto = u.port().unwrap();
        format!("https://{nombre}.test.:{puerto}/").parse().unwrap()
    };
    let el_nuestro = con_nombre("nuestro", nuestro(&e));
    e.local.mapa = con_nombre("n0", de_n0(&e)).into();
    e.local.nuestro.as_mut().unwrap().puente = Arc::new(el_nuestro.clone().into());
    let volvio = Arc::new(AtomicBool::new(false));
    e.local.dns = DnsResolver::custom(Nombres(move |nombre: &str| {
        let ya = nombre.starts_with("nuestro");
        let hay = volvio.fetch_or(ya, Relaxed) || ya;
        Vec::from_iter(hay.then_some(Ipv4Addr::LOCALHOST))
    }));
    let p = Puerta::abrir(opciones(&Llave::nueva(), &e, &[])).await;
    let p = p.unwrap();
    lista(&p).await;
    let entro = p.extremo().remove_relay(&el_nuestro).await;
    assert!(entro.is_none(), "el nuestro quedó entre los suyos");
}

/// Quien va directo no se entera, y a los dos se les vuelve a encontrar, ya en otro puente.
#[tokio::test(flavor = "multi_thread")]
async fn el_nuestro_se_apaga_a_medio_juego() {
    let (e, apagar) = encendido().await;
    let (a, sa) = cable_en_el_nuestro(&e).await;
    let (b, sb) = cable_en_el_nuestro(&e).await;
    let (ea, eb) = enlazar(&a, &b).await;
    directo(&ea).await;
    assert!(a.senas_si_cambio(&sa).is_none());

    let (para, mut ya) = tokio::sync::oneshot::channel::<()>();
    let juega = tokio::spawn(async move {
        // El rato más largo sin que llegue nada, de un paquete cada 20 ms.
        let (mut ultimo, mut hueco) = (Instant::now(), Duration::ZERO);
        let mut reloj = tokio::time::interval(Duration::from_millis(20));
        loop {
            tokio::select! {
                _ = &mut ya => return hueco.max(ultimo.elapsed()),
                _ = reloj.tick() => drop(ea.mandar_paquete(0, false, b"disparo")),
                r = eb.recibir_paquete() => {
                    r.expect("sigue el enlace");
                    (hueco, ultimo) = (hueco.max(ultimo.elapsed()), Instant::now());
                }
            }
        }
    });
    let desde = Instant::now();
    apagar().await;
    let otro = de_n0(&e);
    let mut nuevas = vec![];
    for (c, s) in [(&a, &sa), (&b, &sb)] {
        hasta("cambia de puente", async || c.senas_si_cambio(s).is_some()).await;
        let s = c.senas_si_cambio(s).unwrap();
        assert_eq!(s.puente(), Some(otro.clone()));
        nuevas.push(s);
    }
    let tardo = desde.elapsed();
    println!("ya en otro puente en {tardo:?}");
    // Sin nadie que lo cuide, iroh tarda hasta un minuto.
    assert!(tardo < Duration::from_secs(20), "{tardo:?}");
    // Alguien que llega y solo puede ir por puente.
    let (c, sc) = abrir_cable(e.puentes(), true).await;
    c.permitir(&nuevas[0]);
    a.permitir(&sc);
    let (ec, ea) = pronto(async { tokio::join!(c.llamar(&nuevas[0]), a.contestar()) }).await;
    assert!(ec.is_ok() && ea.is_some());
    drop(para);
    let hueco = juega.await.unwrap();
    println!("lo más que estuvieron sin oírse: {hueco:?}");
    assert!(hueco < Duration::from_secs(3), "{hueco:?}");
}

/// Una puerta que se anuncia y busca en estos dos directorios.
async fn con_directorios(n0: &str, nuestro: &str) -> (Escenario, Puerta) {
    let mut e = Escenario::nuevo().await;
    e.local = Local {
        pkarr: n0.into(),
        dominio: "no.existe.test".into(),
        nuestro: Some(Nuestro {
            pkarr: nuestro.into(),
            ..en(MUDO)
        }),
        ..e.local
    };
    let p = Puerta::abrir(opciones(&Llave::nueva(), &e, &[])).await;
    (e, p.unwrap())
}

fn puente_de(nombre: &str) -> RelayUrl {
    format!("https://{nombre}.ejemplo.org/").parse().unwrap()
}

/// Uno se quedó con lo de antes y contesta primero; el otro sabe lo de ahora y tarda un poco más. Da igual cuál de los dos sea.
#[tokio::test(flavor = "multi_thread")]
async fn vale_lo_ultimo_que_se_anuncio() {
    let pronto_y_viejo = directorio_http().await;
    let (antes, ahora) = (puente_de("antes"), puente_de("ahora"));
    // Con algo de hace un rato en la mano, al otro se le espera más: la persona pudo irse a otro puente.
    for (tarda, hace) in [(100, Duration::ZERO), (400, Duration::from_secs(3600))] {
        let al_dia = directorio_que(Duration::from_millis(tarda), 0).await;
        for (n0, nuestro) in [(&pronto_y_viejo, &al_dia), (&al_dia, &pronto_y_viejo)] {
            let (_e, p) = con_directorios(n0, nuestro).await;
            let quien = Llave::nueva();
            let anuncia = async |donde: &str, puente: &RelayUrl, hace| {
                let info = EndpointInfo::new(quien.iroh().public()).with_relay_url(puente.clone());
                escribir(donde, quien.iroh(), info, hace_micros(hace)).await;
            };
            anuncia(&pronto_y_viejo, &antes, hace + Duration::from_secs(1)).await;
            anuncia(&al_dia, &ahora, Duration::ZERO).await;
            hasta("gana lo último", async || {
                p.directorio().puentes_de(quien.iroh().public()).await == Some(vec![ahora.clone()])
            })
            .await;
        }
    }
}

fn hace_micros(hace: Duration) -> u64 {
    let desde = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap() - hace;
    desde.as_micros() as u64
}

/// Al que no contesta no se le espera para dar algo que ya se sabe, y su silencio no cambia un «no está».
#[tokio::test(flavor = "multi_thread")]
async fn el_directorio_mudo_no_estorba() {
    let [bueno, mudo] = [
        directorio_http().await,
        directorio_que(Duration::from_secs(3600), 0).await,
    ];
    for (n0, nuestro) in [(&bueno, &mudo), (&mudo, &bueno)] {
        let (_e, p) = con_directorios(n0, nuestro).await;
        let (quien, puente) = (Llave::nueva(), puente_de("ahora"));
        let numero = Numero::de(&quien.id()).await;
        assert_eq!(
            pronto(p.buscar_numero(numero)).await,
            Err(ErrorNumero::NoExiste)
        );
        let info = EndpointInfo::new(quien.iroh().public()).with_relay_url(puente.clone());
        escribir(&bueno, quien.iroh(), info, hace_micros(Duration::ZERO)).await;
        let llave = numero.llave(crate::directorio::semana()).await;
        let info = EndpointInfo::new(llave.public());
        let info = info.with_user_data(quien.id().to_string().parse().ok());
        escribir(&bueno, &llave, info, hace_micros(Duration::ZERO)).await;
        let mut mejor = [Duration::MAX; 2];
        for _ in 0..3 {
            let desde = Instant::now();
            let dice = p.directorio().puentes_de(quien.iroh().public()).await;
            assert_eq!(dice, Some(vec![puente.clone()]));
            mejor[0] = mejor[0].min(desde.elapsed());
            let desde = Instant::now();
            assert_eq!(p.buscar_numero(numero).await, Ok(quien.id()));
            mejor[1] = mejor[1].min(desde.elapsed());
        }
        println!("con uno mudo: su puente y su número en {mejor:?}");
        assert!(mejor.iter().all(|m| *m < Duration::from_millis(700)));
    }
}

/// Nuestro directorio pone un tope a quien escribe varias cosas seguidas. Si algo no entró, hay que saberlo para repetirlo.
#[tokio::test(flavor = "multi_thread")]
async fn si_no_le_cabe_se_sabe() {
    let lleno = directorio_que(Duration::ZERO, 1).await;
    let e = Escenario::nuevo().await;
    let ep = intruso(&e, b"nada", false).await;
    let d = crate::directorio::Directorio::nuevo(&ep, &lleno, None).unwrap();
    let quien = Llave::nueva().id();
    let numero = Numero::de(&quien).await;
    // Que algo no esté tampoco es que no conteste.
    let busca = d.buscar_en(crate::directorio::semana(), numero).await;
    assert_eq!(busca, Err(ErrorNumero::NoExiste));
    assert_eq!(d.publicar(numero, &quien).await, Err(ErrorNumero::SinRed));
    assert_eq!(d.publicar(numero, &quien).await, Ok(()));
}
