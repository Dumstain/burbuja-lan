//! Hace de jugadores delante de un faro: los mismos extremos de iroh que abre Burbuja, sin Burbuja. Lo usa pruebas/faro.py;
//! para mirar uno a mano:
//!
//!     cargo run --release -p red --example faro -- habla mx1.faros.burbujalan.com
//!
//! FARO_CA es el certificado (DER) en el que confiar, si no lo firma alguien conocido. FARO_FICHA, la ficha, si la pide.
use bytes::Bytes;
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMap, RelayMode, RelayUrl, SecretKey, Watcher,
    address_lookup::{AddrFilter, EndpointInfo, PkarrPublisher, PkarrRelayClient, UserData},
    dns::DnsResolver,
    endpoint::{Builder, Connection, PortmapperConfig, presets},
    tls::CaTlsConfig,
};
use std::{
    collections::BTreeSet,
    env, fs,
    net::IpAddr,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::{
    task::JoinSet,
    time::{interval, sleep, timeout},
};

const PROTOCOLO: &[u8] = b"burbuja/prueba-de-faro/1";
const PACIENCIA: Duration = Duration::from_secs(30);
/// Paquetes por segundo de un juego.
const RITMO: u64 = 60;
/// Cinco amigos desconectados: Burbuja busca a cada uno cada 5 minutos.
const ENTRE_BUSQUEDAS: Duration = Duration::from_secs(60);
static INICIO: LazyLock<Instant> = LazyLock::new(Instant::now);

struct Faro {
    puente: RelayUrl,
    pkarr: String,
    ca: CaTlsConfig,
    ficha: Option<String>,
    dns: DnsResolver,
}

impl Faro {
    fn nuevo(nombre: &str) -> Faro {
        // Con el punto final, como lo marca Burbuja.
        Faro {
            puente: format!("https://{nombre}.").parse().expect("un nombre"),
            pkarr: format!("https://{nombre}.:8443/pkarr"),
            ca: match env::var("FARO_CA") {
                Ok(a) => CaTlsConfig::custom_roots([fs::read(a).expect("FARO_CA").into()]),
                Err(_) => CaTlsConfig::default(),
            },
            ficha: env::var("FARO_FICHA").ok(),
            dns: DnsResolver::new(),
        }
    }

    fn constructor(&self) -> Builder {
        let mapa = RelayMap::from(self.puente.clone());
        let mapa = match &self.ficha {
            Some(f) => mapa.with_auth_token(f.clone()),
            None => mapa,
        };
        Endpoint::builder(presets::Minimal)
            .alpns(vec![PROTOCOLO.to_vec()])
            .relay_mode(RelayMode::Custom(mapa))
            .ca_tls_config(self.ca.clone())
            .dns_resolver(self.dns.clone())
            .portmapper_config(PortmapperConfig::Disabled)
    }

    /// Como el cable de Burbuja cuando no hay camino directo: solo por el puente.
    async fn jugador(&self) -> Endpoint {
        let b = self.constructor().clear_ip_transports();
        b.bind().await.expect("abrir un extremo")
    }

    /// Como la puerta: solo por el puente y anunciada en el directorio.
    async fn puerta(&self) -> Endpoint {
        self.constructor()
            .clear_ip_transports()
            .addr_filter(AddrFilter::relay_only())
            .address_lookup(PkarrPublisher::builder(self.pkarr.parse().expect("URL")))
            .bind()
            .await
            .expect("abrir una puerta")
    }

    fn directorio(&self, e: &Endpoint) -> PkarrRelayClient {
        let url = self.pkarr.parse().expect("URL");
        PkarrRelayClient::new(url, e.tls_config().clone(), self.dns.clone())
    }

    /// Pregunta al directorio hasta que diga que `quien` espera en este puente.
    async fn encuentra(&self, e: &Endpoint, quien: EndpointId) -> bool {
        let d = self.directorio(e);
        let busca = async {
            loop {
                if let Ok(p) = d.resolve(quien).await
                    && let Ok(i) = EndpointInfo::from_pkarr_signed_packet(&p)
                    && i.relay_urls().any(|u| *u == self.puente)
                {
                    return;
                }
                sleep(Duration::from_millis(300)).await;
            }
        };
        timeout(PACIENCIA, busca).await.is_ok()
    }

    /// Anuncia dos registros más, como los números de esta semana y la siguiente. Da cuántos entraron.
    async fn anuncia_numeros(&self, e: &Endpoint) -> u64 {
        let d = self.directorio(e);
        let mut entraron = 0;
        for _ in 0..2 {
            let llave = SecretKey::generate();
            let dato: UserData = e.id().to_string().parse().expect("cabe");
            let p = EndpointInfo::new(llave.public())
                .with_user_data(Some(dato))
                .to_pkarr_signed_packet(&llave, 30)
                .expect("cabe");
            entraron += u64::from(matches!(
                timeout(PACIENCIA, d.publish(&p)).await,
                Ok(Ok(()))
            ));
        }
        entraron
    }

    /// Lo que hace Burbuja abierta sin que nadie la toque, además de seguir en el puente y anunciarse.
    async fn busca_amigos(self: Arc<Self>, e: Endpoint, primera: Duration) {
        let d = self.directorio(&e);
        sleep(primera).await;
        loop {
            let _ = timeout(PACIENCIA, d.resolve(e.id())).await;
            sleep(ENTRE_BUSQUEDAS).await;
        }
    }

    fn senas(&self, e: &Endpoint) -> EndpointAddr {
        EndpointAddr::new(e.id()).with_relay_url(self.puente.clone())
    }

    /// Dos jugadores unidos por el puente.
    async fn pareja(&self) -> Option<(Endpoint, Endpoint, Connection, Connection)> {
        let (a, b) = tokio::join!(self.jugador(), self.jugador());
        let junta = async {
            let (de_a, de_b) = tokio::join!(
                async { a.accept().await?.await.ok() },
                b.connect(self.senas(&a), PROTOCOLO)
            );
            Some((de_a?, de_b.ok()?))
        };
        let (de_a, de_b) = timeout(PACIENCIA, junta).await.ok()??;
        Some((a, b, de_a, de_b))
    }
}

fn conectada(e: &Endpoint) -> bool {
    let estados = e.home_relay_status().get();
    estados.into_iter().any(|s| s.is_connected())
}

fn ips(e: &Endpoint) -> BTreeSet<IpAddr> {
    e.addr().ip_addrs().map(|a| a.ip()).collect()
}

fn percentil(ordenados: &[u32], p: usize) -> f64 {
    let i = (ordenados.len() * p / 100).min(ordenados.len().saturating_sub(1));
    ordenados.get(i).map_or(0.0, |us| f64::from(*us) / 1000.0)
}

/// Dos desconocidos se encuentran por el directorio y se hablan por el puente.
async fn habla(f: &Faro, con_directorio: bool) {
    let t = Instant::now();
    let (a, b) = tokio::join!(f.puerta(), f.puerta());
    let listas = async { tokio::join!(a.online(), b.online()) };
    if timeout(PACIENCIA, listas).await.is_err() {
        println!(r#"{{"conecta":false}}"#);
        std::process::exit(1);
    }
    let conecta = t.elapsed().as_millis();
    let t = Instant::now();
    let encuentra = con_directorio && f.encuentra(&b, a.id()).await;
    let tarda = t.elapsed().as_millis();

    let llega = Arc::new(AtomicU64::new(0));
    let (cuenta, oye) = (llega.clone(), a.clone());
    tokio::spawn(async move {
        let c = oye.accept().await?.await.ok()?;
        let eco = c.clone();
        tokio::spawn(async move {
            while let Ok(d) = eco.read_datagram().await {
                let _ = eco.send_datagram(d);
            }
        });
        let mut r = c.accept_uni().await.ok()?;
        while let Ok(Some(trozo)) = r.read_chunk(65536).await {
            cuenta.fetch_add(trozo.len() as u64, Relaxed);
        }
        Some(())
    });
    let llama = b.connect(f.senas(&a), PROTOCOLO);
    let c = timeout(PACIENCIA, llama)
        .await
        .expect("contesta a tiempo")
        .expect("llamar por el puente");

    let mut vueltas = vec![];
    for i in 0..50u8 {
        let t = Instant::now();
        let _ = c.send_datagram(Bytes::copy_from_slice(&[i]));
        if let Ok(Ok(_)) = timeout(Duration::from_secs(2), c.read_datagram()).await {
            vueltas.push(t.elapsed().as_micros() as u32);
        }
        sleep(Duration::from_millis(20)).await;
    }
    vueltas.sort_unstable();

    // Todo lo que el tope deje pasar, 8 segundos.
    let mut s = c.open_uni().await.expect("abrir un chorro");
    let chorro = async { while s.write_all(&[7; 16384]).await.is_ok() {} };
    let _ = timeout(Duration::from_secs(8), chorro).await;
    let a_fondo = llega.load(Relaxed) / 8 / 1000;

    // Por UDP, el puente le dice a cada quien cómo se ve desde fuera: una IP que esta máquina no tiene puesta.
    let sin_puente = f.constructor().relay_mode(RelayMode::Disabled).bind();
    let con_puente = f.constructor().bind();
    let (sin, con) = tokio::join!(sin_puente, con_puente);
    let (sin, con) = (sin.expect("extremo"), con.expect("extremo"));
    let mut lo_ve = false;
    for _ in 0..40 {
        sleep(Duration::from_millis(250)).await;
        lo_ve = !ips(&con).is_subset(&ips(&sin));
        if lo_ve {
            break;
        }
    }
    println!(
        r#"{{"conecta":true,"conecta_ms":{conecta},"encuentra":{encuentra},"encuentra_ms":{tarda},"vueltas":{},"vuelta_ms":{:.1},"a_fondo_kb_s":{a_fondo},"lo_ve_por_udp":{lo_ve},"llaves":{:?}}}"#,
        vueltas.len(),
        percentil(&vueltas, 50),
        // Para buscarlas en los registros de la máquina, que las escribiría de una de estas dos formas.
        [&a, &b].map(|e| [e.id().to_string(), e.id().to_z32()].join(" ")),
    );
}

/// Abren su puerta `cuantas` personas más. Da cuántos números se anunciaron y a cuántas no se les encontró.
async fn llegan(f: &Arc<Faro>, puertas: &mut Vec<Endpoint>, cuantas: usize) -> (u64, u32) {
    let mut abren = JoinSet::new();
    for i in 0..cuantas {
        // Unas 100 personas por segundo: nadie abre todas a la vez.
        sleep(Duration::from_millis(10)).await;
        let f = f.clone();
        abren.spawn(async move {
            let e = f.puerta().await;
            let entro = timeout(PACIENCIA, e.online()).await.is_ok();
            let numeros = if entro {
                f.anuncia_numeros(&e).await
            } else {
                0
            };
            let primera = ENTRE_BUSQUEDAS.mul_f64((i % 100) as f64 / 100.0);
            tokio::spawn(f.clone().busca_amigos(e.clone(), primera));
            // A una de cada veinte se le busca, como hace un amigo.
            let hallada = i % 20 != 0 || (entro && f.encuentra(&e, e.id()).await);
            (e, numeros, hallada)
        });
    }
    let (mut anunciados, mut perdidas) = (0, 0);
    for (e, numeros, hallada) in abren.join_all().await {
        anunciados += numeros;
        perdidas += u32::from(!hallada);
        puertas.push(e);
    }
    (anunciados, perdidas)
}

fn dentro(puertas: &[Endpoint]) -> usize {
    puertas.iter().filter(|e| conectada(e)).count()
}

/// Espera, como mucho `plazo`, a que haya dentro las personas que `ya` acepte.
async fn hasta(puertas: &[Endpoint], plazo: Duration, ya: impl Fn(usize) -> bool) {
    let espera = async {
        while !ya(dentro(puertas)) {
            sleep(Duration::from_millis(250)).await;
        }
    };
    let _ = timeout(plazo, espera).await;
}

/// Partidas de dos por el puente, cada una de `kb_s` por persona, con las demás `puertas` quietas.
async fn juegan(f: &Arc<Faro>, puertas: &[Endpoint], partidas: &[usize], kb_s: u64) {
    for &n in partidas {
        let mut abren = JoinSet::new();
        for _ in 0..n {
            let f = f.clone();
            abren.spawn(async move { f.pareja().await });
            sleep(Duration::from_millis(20)).await;
        }
        let juegan: Vec<_> = abren.join_all().await.into_iter().flatten().collect();
        println!(
            r#"{{"etapa":"se_juntan","partidas":{n},"juntas":{}}}"#,
            juegan.len()
        );
        let (tardan, mandados) = (Arc::new(Mutex::new(vec![])), Arc::new(AtomicU64::new(0)));
        let mut manos = JoinSet::new();
        let largo = (kb_s * 1000 / RITMO) as usize;
        for (_, _, a, b) in &juegan {
            for (de, para) in [(a, b), (b, a)] {
                manos.spawn(manda(de.clone(), largo, mandados.clone()));
                tokio::spawn(recibe(para.clone(), tardan.clone()));
            }
        }
        manos.join_all().await;
        sleep(Duration::from_secs(2)).await;
        let mut t = std::mem::take(&mut *tardan.lock().expect("nadie entra en pánico"));
        t.sort_unstable();
        let mandados = mandados.load(Relaxed).max(1);
        println!(
            r#"{{"etapa":"juegan","partidas":{n},"gente":{},"dentro":{},"llega_pct":{:.2},"tarda_ms":{:.1},"p95_ms":{:.1},"p99_ms":{:.1}}}"#,
            puertas.len(),
            dentro(puertas),
            t.len() as f64 * 100.0 / mandados as f64,
            percentil(&t, 50),
            percentil(&t, 95),
            percentil(&t, 99),
        );
    }
}

/// Cada vez más gente quieta, con la puerta abierta y anunciada. Antes de la última tanda, y sin que nadie se vaya, partidas por el
/// puente. Al final llegan `de_mas`, que no caben, y se muere el puente con todos adentro (lo mata pruebas/faro.py al leer «llenan»).
async fn carga(
    f: Arc<Faro>,
    quietos: &[usize],
    reposo: u64,
    partidas: &[usize],
    kb_s: u64,
    de_mas: usize,
) {
    let mut puertas: Vec<Endpoint> = vec![];
    for (i, &n) in quietos.iter().enumerate() {
        let t = Instant::now();
        let faltan = n - puertas.len();
        let (anunciados, perdidas) = llegan(&f, &mut puertas, faltan).await;
        println!(
            r#"{{"etapa":"entran","gente":{n},"dentro":{},"numeros":{anunciados},"no_halladas":{perdidas},"segundos":{:.0}}}"#,
            dentro(&puertas),
            t.elapsed().as_secs_f32()
        );
        sleep(Duration::from_secs(reposo)).await;
        println!(
            r#"{{"etapa":"quietos","gente":{n},"dentro":{}}}"#,
            dentro(&puertas)
        );
        if i + 2 == quietos.len().max(2) {
            juegan(&f, &puertas, partidas, kb_s).await;
        }
    }

    llegan(&f, &mut puertas, de_mas).await;
    sleep(Duration::from_secs(120)).await;
    let (gente, caben) = (puertas.len(), dentro(&puertas));
    println!(r#"{{"etapa":"llenan","gente":{gente},"dentro":{caben}}}"#);
    hasta(&puertas, PACIENCIA, |n| n < caben / 2).await;
    let t = Instant::now();
    hasta(&puertas, 10 * PACIENCIA, |n| n >= caben * 99 / 100).await;
    println!(
        r#"{{"etapa":"vuelven","gente":{gente},"dentro":{},"segundos":{:.0}}}"#,
        dentro(&puertas),
        t.elapsed().as_secs_f32()
    );
    std::process::exit(0);
}

/// Un minuto de paquetes con la hora a la que salieron.
async fn manda(c: Connection, largo: usize, mandados: Arc<AtomicU64>) {
    let mut reloj = interval(Duration::from_micros(1_000_000 / RITMO));
    for _ in 0..60 * RITMO {
        reloj.tick().await;
        let mut d = vec![0; largo];
        d[..8].copy_from_slice(&(INICIO.elapsed().as_micros() as u64).to_be_bytes());
        if c.send_datagram(d.into()).is_err() {
            return;
        }
        mandados.fetch_add(1, Relaxed);
    }
}

async fn recibe(c: Connection, tardan: Arc<Mutex<Vec<u32>>>) {
    while let Ok(d) = c.read_datagram().await {
        let salio = u64::from_be_bytes(d[..8].try_into().expect("ocho bytes"));
        let us = INICIO.elapsed().as_micros() as u64 - salio;
        tardan
            .lock()
            .expect("nadie entra en pánico")
            .push(us as u32);
    }
}

fn numeros(s: &str) -> Vec<usize> {
    s.split(',').filter_map(|n| n.parse().ok()).collect()
}

#[tokio::main]
async fn main() {
    LazyLock::force(&INICIO);
    let a: Vec<String> = env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["habla", nombre] => habla(&Faro::nuevo(nombre), true).await,
        ["habla", nombre, "sin-directorio"] => habla(&Faro::nuevo(nombre), false).await,
        ["carga", nombre, quietos, reposo, partidas, kb_s, de_mas] => {
            let f = Arc::new(Faro::nuevo(nombre));
            let (reposo, kb_s) = (reposo.parse().expect("s"), kb_s.parse().expect("KB/s"));
            let de_mas = de_mas.parse().expect("personas");
            carga(
                f,
                &numeros(quietos),
                reposo,
                &numeros(partidas),
                kb_s,
                de_mas,
            )
            .await
        }
        _ => {
            eprintln!(
                "faro habla <nombre> [sin-directorio]\nfaro carga <nombre> <quietos,…> <segundos quietos> <partidas,…> <KB/s de cada quien> <gente de más>"
            );
            std::process::exit(2);
        }
    }
}
