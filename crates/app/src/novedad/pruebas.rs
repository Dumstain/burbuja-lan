//! Contra un servidor de mentira en esta misma PC y con llaves inventadas. Primero lo que no debe pasar.
use super::*;
use ed25519_dalek::{Signer, SigningKey};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Instant,
};

const MIA: Version = [0, 9, 1];
const NUEVA: Version = [0, 10, 0];
/// Una hora cualquiera.
const HOY: u64 = 1_800_000_000;

/// De sobra, aunque la PC esté muy ocupada.
const CON_CALMA: Plazos = Plazos {
    silencio: Duration::from_secs(30),
    corto: Duration::from_secs(60),
    largo: Duration::from_secs(60),
};
/// Para lo que nunca termina.
const CON_PRISA: Plazos = Plazos {
    silencio: Duration::from_millis(400),
    corto: Duration::from_millis(900),
    largo: Duration::from_millis(900),
};
/// Lo que nunca termina se suelta mucho antes que esto.
const ATORADO: Duration = Duration::from_secs(20);

#[derive(Clone)]
enum Contesta {
    Esto(Vec<u8>),
    /// Dice que mide otra cosa, y cuelga.
    Dice(usize, Vec<u8>),
    /// Sin decir cuánto, y sin acabar.
    SinFin,
    /// Un byte de vez en cuando.
    Goteo,
    Salta(String),
    Codigo(u16),
    Mudo,
}

struct Servidor {
    raiz: String,
    /// Con otro nombre es otro servidor.
    otro: String,
    hay: Arc<Mutex<HashMap<String, Contesta>>>,
    /// Lo que se pidió, con todo y encabezados.
    pidieron: Arc<Mutex<Vec<String>>>,
}

impl Servidor {
    fn nuevo() -> Servidor {
        let oye = TcpListener::bind("127.0.0.1:0").unwrap();
        let puerto = oye.local_addr().unwrap().port();
        let s = Servidor {
            raiz: format!("http://127.0.0.1:{puerto}/releases"),
            otro: format!("http://localhost:{puerto}/releases"),
            hay: Arc::default(),
            pidieron: Arc::default(),
        };
        let (hay, pidieron) = (s.hay.clone(), s.pidieron.clone());
        std::thread::spawn(move || {
            for c in oye.incoming().flatten() {
                let (hay, pidieron) = (hay.clone(), pidieron.clone());
                std::thread::spawn(move || {
                    let mut pide = String::new();
                    let mut lee = BufReader::new(&c);
                    while lee.read_line(&mut pide).is_ok_and(|n| n > 2) {}
                    let ruta = pide.split(' ').nth(1).unwrap_or_default().to_owned();
                    pidieron.lock().unwrap().push(pide);
                    let r = hay.lock().unwrap().get(&ruta).cloned();
                    let _ = contestar(&c, r.unwrap_or(Contesta::Codigo(404)));
                });
            }
        });
        s
    }

    fn pone(&self, ruta: &str, c: Contesta) {
        self.hay
            .lock()
            .unwrap()
            .insert(format!("/releases/{ruta}"), c);
    }
    fn veces(&self) -> usize {
        self.pidieron.lock().unwrap().len()
    }
    fn url(&self, v: Version) -> String {
        format!("{}/download/v{}/Burbuja-LAN.exe", self.raiz, en_texto(v))
    }

    /// Publica `release.json` tal cual, firmado con esa llave.
    fn publica(&self, texto: &str, llave: &SigningKey) {
        let firma = llave.sign(&firma::mensaje(texto.as_bytes()));
        self.pone("latest/download/release.json", Contesta::Esto(texto.into()));
        self.firma(firma::a_hexa(&firma.to_bytes()));
    }
    fn firma(&self, texto: impl Into<Vec<u8>>) {
        let ruta = "latest/download/release.json.firma";
        self.pone(ruta, Contesta::Esto(texto.into()));
    }
    fn programa(&self, v: Version, c: Contesta) {
        let ruta = format!("download/v{}/Burbuja-LAN.exe", en_texto(v));
        self.pone(&ruta, c);
    }
}

fn contestar(mut c: &TcpStream, que: Contesta) -> std::io::Result<()> {
    let ok = "HTTP/1.1 200 OK\r\nConnection: close\r\n";
    match que {
        Contesta::Esto(v) => {
            write!(c, "{ok}Content-Length: {}\r\n\r\n", v.len())?;
            c.write_all(&v)
        }
        Contesta::Dice(n, v) => {
            write!(c, "{ok}Content-Length: {n}\r\n\r\n")?;
            c.write_all(&v)
        }
        Contesta::SinFin => {
            write!(c, "{ok}\r\n")?;
            loop {
                c.write_all(&[7; 4096])?;
            }
        }
        Contesta::Goteo => {
            write!(c, "{ok}\r\n")?;
            loop {
                c.write_all(b" ")?;
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Contesta::Salta(a) => write!(
            c,
            "HTTP/1.1 302 Found\r\nLocation: {a}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ),
        Contesta::Codigo(n) => write!(
            c,
            "HTTP/1.1 {n} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ),
        Contesta::Mudo => {
            std::thread::sleep(2 * ATORADO);
            Ok(())
        }
    }
}

fn aqui(u: &Url) -> bool {
    u.host_str() == Some("127.0.0.1")
}

fn llave(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

/// Un programa de muestra que no cabe en un solo paquete.
fn muestra() -> Vec<u8> {
    (0..300_000u32).map(|n| (n * 7 % 251) as u8).collect()
}

fn escrito(s: &Servidor, v: Version, programa: &[u8]) -> String {
    escrito_con(&s.url(v), v, programa)
}
fn escrito_con(url: &str, v: Version, programa: &[u8]) -> String {
    let (bytes, sha) = (programa.len(), firma::a_hexa(&Sha256::digest(programa)));
    serde_json::json!({ "version": en_texto(v), "fecha": "2027-01-01", "archivos": [
        { "sistema": "linux-deb", "nombre": "burbuja-lan.deb", "url": "https://x", "bytes": 3, "sha256": "aa" },
        { "sistema": "windows", "nombre": "Burbuja-LAN.exe", "url": url, "bytes": bytes, "sha256": sha },
    ]})
    .to_string()
}

struct Mesa {
    s: Servidor,
    n: Novedades,
}
impl Mesa {
    fn vacia(nombre: &str) -> Mesa {
        let s = Servidor::nuevo();
        let sitio = Sitio {
            raiz: s.raiz.clone(),
            pasa: aqui,
            llaves: vec![llave(1).verifying_key(), llave(2).verifying_key()],
            plazos: CON_CALMA,
        };
        let n = Novedades {
            sitio,
            datos: crate::sistema::carpeta_de_prueba(&format!("novedad-{nombre}")),
            mia: MIA,
        };
        Mesa { s, n }
    }
    /// Con una versión nueva bien publicada.
    fn nueva(nombre: &str) -> Mesa {
        let m = Mesa::vacia(nombre);
        m.s.publica(&escrito(&m.s, NUEVA, &muestra()), &llave(1));
        m.s.programa(NUEVA, Contesta::Esto(muestra()));
        m
    }
    fn busca(&self) -> Option<Version> {
        self.n.buscar(HOY).ok().flatten()
    }
    fn baja(&self) -> anyhow::Result<()> {
        self.n.bajar(&mut |_| true)
    }
    /// Los programas que hay en el disco, enteros o a medias.
    fn quedan(&self) -> usize {
        versiones(&self.n.datos.join(CARPETA))
            .into_iter()
            .map(|v| fs::read_dir(self.n.carpeta_de(v)).unwrap().count())
            .sum()
    }
}
impl Drop for Mesa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.n.datos);
    }
}

// --- Lo que no debe pasar ---

#[test]
fn sin_la_firma_de_quien_publica_no_hay_aviso() {
    let bueno = |m: &Mesa| escrito(&m.s, NUEVA, &muestra());
    type Pone = fn(&Mesa, String);
    let malos: [(&str, Pone); 8] = [
        ("otra-llave", |m, t| m.s.publica(&t, &llave(3))),
        ("un-byte", |m, t| {
            m.s.publica(&t, &llave(1));
            // Se sigue leyendo igual de bien: solo la firma lo nota.
            let otro = t.replace("2027-01-01", "2027-01-02");
            m.s.pone("latest/download/release.json", Contesta::Esto(otro.into()));
        }),
        ("sin-prefijo", |m, t| {
            m.s.publica(&t, &llave(1));
            let firma = llave(1).sign(t.as_bytes());
            m.s.firma(firma::a_hexa(&firma.to_bytes()));
        }),
        ("de-otra-version", |m, t| {
            m.s.publica(&escrito(&m.s, [0, 9, 9], &muestra()), &llave(1));
            m.s.pone("latest/download/release.json", Contesta::Esto(t.into()));
        }),
        ("basura", |m, t| {
            m.s.publica(&t, &llave(1));
            m.s.firma(vec![0xff; 64]);
        }),
        ("vacia", |m, t| {
            m.s.publica(&t, &llave(1));
            m.s.firma("");
        }),
        ("enorme", |m, t| {
            m.s.publica(&t, &llave(1));
            m.s.firma(vec![b' '; TOPE_FIRMA + 1]);
        }),
        ("no-esta", |m, t| {
            m.s.publica(&t, &llave(1));
            let ruta = "latest/download/release.json.firma";
            m.s.pone(ruta, Contesta::Codigo(404));
        }),
    ];
    for (nombre, pone) in malos {
        let m = Mesa::vacia(&format!("firma-{nombre}"));
        pone(&m, bueno(&m));
        assert!(m.n.buscar(HOY).is_err(), "{nombre}");
        assert!(!m.n.en(RELEASE).exists(), "{nombre}");
        assert!(m.baja().is_err() && m.n.orden().is_err() && m.quedan() == 0);
        // Ya contestó: no se insiste hasta mañana.
        let veces = m.s.veces();
        assert!(m.busca().is_none() && m.s.veces() == veces, "{nombre}");
    }
}

#[test]
fn la_misma_o_una_mas_vieja_no_se_avisa_ni_se_baja() {
    for v in [MIA, [0, 9, 0], [0, 8, 99], [0, 0, 1]] {
        let m = Mesa::vacia("vieja");
        m.s.publica(&escrito(&m.s, v, &muestra()), &llave(1));
        m.s.programa(v, Contesta::Esto(muestra()));
        assert_eq!(m.n.buscar(HOY).unwrap(), None, "{v:?}");
        assert!(m.baja().is_err() && m.n.orden().is_err(), "{v:?}");
    }
}

/// Aunque lo haya firmado quien publica.
#[test]
fn un_release_mal_hecho_no_vale() {
    let m = Mesa::vacia("mal-hecho");
    let bien = escrito(&m.s, NUEVA, &muestra());
    let url = m.s.url(NUEVA);
    let con = |de: &str, a: &str| {
        assert!(bien.contains(de), "{de}");
        bien.replace(de, a)
    };
    let cambia_url = |a: &str| con(&url, a);
    let (raiz, otro) = (&m.s.raiz, &m.s.otro);
    let mut malos = vec![
        String::new(),
        "hola".into(),
        "[]".into(),
        "{}".into(),
        "[".repeat(5000),
        con("0.10.0\"", "0.10\""),
        con("0.10.0\"", "0.10.0.1\""),
        con("0.10.0\"", "0.10.0-beta\""),
        con("0.10.0\"", "00.10.0\""),
        con("0.10.0\"", "+0.10.0\""),
        con("0.10.0\"", "0.10.99999\""),
        con("\"windows\"", "\"mac\""),
        con("300000", "0"),
        con("300000", "-5"),
        con("300000", "100000001"),
        con("300000", "\"300000\""),
        con("\"sha256\":\"", "\"sha256\":\"0"),
    ];
    malos.extend(
        [
            // Otro repositorio, otra versión, otro servidor.
            url.replace("/releases/", "/ajeno/releases/"),
            url.replace("v0.10.0", "v0.9.9"),
            format!("{otro}/download/v0.10.0/Burbuja-LAN.exe"),
            format!("{raiz}/download/v0.10.0/"),
            format!("{raiz}/download/v0.10.0/../v0.9.9/Burbuja-LAN.exe"),
            format!("{raiz}/download/v0.10.0/.."),
            format!("{raiz}/download/v0.10.0/%2e%2e"),
            format!("{raiz}/download/v0.10.0/a?b"),
            format!("{raiz}/download/v0.10.0/a\\\\b"),
            "C:/Windows/System32/calc.exe".into(),
        ]
        .map(|u| cambia_url(&u)),
    );
    for malo in malos {
        m.s.publica(&malo, &llave(1));
        let _ = fs::remove_dir_all(m.n.datos.join(CARPETA));
        assert!(m.n.buscar(HOY).is_err(), "{:.300}", malo);
        assert!(m.baja().is_err());
    }
    m.s.publica(&bien, &llave(1));
    let _ = fs::remove_dir_all(m.n.datos.join(CARPETA));
    assert_eq!(m.busca(), Some(NUEVA));
}

#[test]
fn un_programa_que_no_es_el_publicado_se_borra() {
    let bueno = muestra();
    let mut cambiado = bueno.clone();
    cambiado[123_456] ^= 1;
    let (n, corto) = (bueno.len(), bueno[..200_000].to_vec());
    let malos = [
        ("huella", Contesta::Esto(cambiado)),
        ("corto", Contesta::Esto(corto.clone())),
        ("cortado", Contesta::Dice(n, corto)),
        ("de-mas", Contesta::Esto([&bueno[..], b"x"].concat())),
        ("sin-fin", Contesta::SinFin),
        ("goteo", Contesta::Goteo),
        ("mudo", Contesta::Mudo),
        ("vacio", Contesta::Esto(vec![])),
        ("no-esta", Contesta::Codigo(404)),
        ("codigo", Contesta::Codigo(500)),
        ("otro", Contesta::Salta("OTRO".into())),
    ];
    for (nombre, c) in malos {
        let mut m = Mesa::nueva(&format!("programa-{nombre}"));
        assert_eq!(m.busca(), Some(NUEVA));
        let c = match c {
            Contesta::Salta(_) => {
                // Allá sí está el bueno, y ni así.
                Contesta::Salta(m.s.url(NUEVA).replace(&m.s.raiz, &m.s.otro))
            }
            c => c,
        };
        if matches!(c, Contesta::Goteo | Contesta::Mudo) {
            m.n.sitio.plazos = CON_PRISA;
        }
        m.s.programa(NUEVA, c);
        let desde = Instant::now();
        assert!(m.baja().is_err(), "{nombre}");
        assert!(desde.elapsed() < ATORADO, "{nombre}");
        m.n.sitio.plazos = CON_CALMA;
        assert_eq!(m.quedan(), 0, "{nombre}");
        assert!(m.n.orden().is_err(), "{nombre}");
        // Lo intenta otra vez y ahora sí llega bien.
        m.s.programa(NUEVA, Contesta::Esto(muestra()));
        m.baja().unwrap();
        assert!(m.n.orden().is_ok());
    }
}

#[test]
fn lo_que_cambia_en_el_disco_no_se_abre() {
    let m = Mesa::nueva("disco");
    m.busca().unwrap();
    m.baja().unwrap();
    let listo = PathBuf::from(m.n.orden().unwrap().get_program());
    let mut otro = muestra();
    otro[5] ^= 1;
    fs::write(&listo, &otro).unwrap();
    assert!(m.n.orden().is_err());
    // Bajar otra vez lo compone.
    m.baja().unwrap();
    assert!(m.n.orden().is_ok());
    // Un `release.json` cambiado a mano tampoco vale.
    let texto = escrito(&m.s, NUEVA, &otro);
    fs::write(m.n.en(RELEASE), texto).unwrap();
    fs::write(&listo, &otro).unwrap();
    assert!(m.n.orden().is_err() && m.busca().is_none() && m.baja().is_err());
}

#[test]
fn no_se_sigue_a_cualquier_parte() {
    let m = Mesa::nueva("saltos");
    let r = "latest/download/release.json";
    let bueno = m.s.hay.lock().unwrap()[&format!("/releases/{r}")].clone();
    // Hasta cinco saltos en el mismo servidor.
    for n in 0..6 {
        let sigue = format!("{}/salto{}", m.s.raiz, n + 1);
        m.s.pone(&format!("salto{n}"), Contesta::Salta(sigue));
    }
    m.s.pone("salto6", bueno);
    m.s.pone(r, Contesta::Salta(format!("{}/salto2", m.s.raiz)));
    assert_eq!(m.busca(), Some(NUEVA));
    for malo in [
        format!("{}/salto1", m.s.raiz),
        format!("{}/salto6", m.s.otro),
        format!("{}/{r}", m.s.raiz),
        "file:///C:/Windows/win.ini".into(),
    ] {
        let _ = fs::remove_dir_all(m.n.datos.join(CARPETA));
        m.s.pone(r, Contesta::Salta(malo.clone()));
        assert!(m.n.buscar(HOY).is_err(), "{malo}");
    }
}

#[test]
fn solo_se_va_a_github_y_con_https() {
    let va = |u: &str| red::es_de_github(&Url::parse(u).unwrap());
    let s = Sitio::de_verdad();
    assert!(va(&format!("{}/latest/download/{RELEASE}", s.raiz)));
    assert!(va("https://release-assets.githubusercontent.com/x?y=1"));
    for malo in [
        "http://github.com/x",
        "https://github.com:8443/x",
        "https://yo@github.com/x",
        "https://github.com.ejemplo.com/x",
        "https://ejemplo.com/github.com",
        "https://api.github.com/x",
        "https://migithub.com/x",
        "https://githubusercontent.com.ejemplo.com/x",
        "https://malgithubusercontent.com/x",
        "https://127.0.0.1/x",
        "file:///github.com/x",
    ] {
        assert!(!va(malo), "{malo}");
    }
}

#[test]
fn sin_llave_no_se_le_pregunta_nada_a_nadie() {
    let m = Mesa::nueva("sin-llave");
    let mut sitio = m.n.sitio.clone();
    sitio.llaves.clear();
    assert!(Novedades::nuevas(sitio, &m.n.datos).is_none());
    assert!(Novedades::nuevas(m.n.sitio.clone(), &m.n.datos).is_some());
    assert_eq!(m.s.veces(), 0);
    assert_eq!(fs::read_dir(&m.n.datos).unwrap().count(), 0);
}

#[test]
fn sin_internet_no_cuenta_como_pregunta_y_nada_se_atora() {
    let mut m = Mesa::nueva("sin-red");
    let bueno = m.n.sitio.raiz.clone();
    // Un puerto donde ya no hay nadie.
    let puerto = TcpListener::bind("127.0.0.1:0").unwrap().local_addr();
    m.n.sitio.raiz = format!("http://127.0.0.1:{}/releases", puerto.unwrap().port());
    assert!(m.n.buscar(HOY).is_err());
    m.n.sitio.raiz = bueno;
    for c in [Contesta::Mudo, Contesta::Goteo, Contesta::SinFin] {
        let mut m = Mesa::vacia("atorado");
        m.n.sitio.plazos = CON_PRISA;
        m.s.pone("latest/download/release.json", c);
        let desde = Instant::now();
        assert!(m.n.buscar(HOY).is_err());
        assert!(desde.elapsed() < ATORADO);
    }
    // En cuanto hay internet, se entera.
    assert_eq!(m.busca(), Some(NUEVA));
}

#[test]
fn con_el_disco_lleno_se_queda_como_estaba() {
    struct Lleno(usize);
    impl Write for Lleno {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0 = self.0.checked_sub(b.len()).ok_or(ErrorKind::StorageFull)?;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let m = Mesa::nueva("lleno");
    m.busca().unwrap();
    let r = m.n.publicada().unwrap();
    let e = red::esperar(async {
        let viene = red::pedir(&m.n.sitio, &r.url, CON_CALMA.largo).await?;
        red::a_un_archivo(viene, &r, &mut Lleno(100_000), &mut |_| true).await
    });
    let e = format!("{:#}", e.unwrap_err());
    assert!(e.starts_with("no se pudo guardar"), "{e}");
    // Y si ni la carpeta se puede hacer: un archivo le quita el lugar.
    fs::write(m.n.carpeta_de(NUEVA), "").unwrap();
    assert!(m.baja().is_err() && m.n.orden().is_err());
}

#[test]
fn si_la_persona_se_arrepiente_no_queda_nada() {
    let m = Mesa::nueva("arrepentida");
    m.busca().unwrap();
    let mut vistos = vec![];
    let r = m.n.bajar(&mut |n| {
        vistos.push(n);
        n < 30
    });
    assert!(r.is_err() && m.quedan() == 0);
    assert!(vistos.len() < 40 && *vistos.last().unwrap() >= 30);
}

// --- Lo que sí ---

#[test]
fn avisa_baja_y_dice_como_abrirla() {
    let m = Mesa::nueva("bien");
    assert_eq!(m.n.buscar(HOY).unwrap(), Some(NUEVA));
    let mut vistos = vec![];
    m.n.bajar(&mut |n| {
        vistos.push(n);
        true
    })
    .unwrap();
    assert!(vistos.is_sorted() && vistos.last() == Some(&100));
    let orden = m.n.orden().unwrap();
    assert_eq!(fs::read(orden.get_program()).unwrap(), muestra());
    let dice: Vec<_> = orden.get_args().collect();
    assert_eq!(dice, ["--datos".as_ref(), m.n.datos.as_os_str()]);
    // Ya está en el disco: no se baja dos veces.
    let veces = m.s.veces();
    m.baja().unwrap();
    assert_eq!(m.s.veces(), veces);
    // Lo que se manda es esto y nada más.
    for p in &*m.s.pidieron.lock().unwrap() {
        let mut que: Vec<_> = p.lines().skip(1).filter(|l| !l.is_empty()).collect();
        que.sort_unstable_by_key(|l| l.to_lowercase());
        assert_eq!(que.len(), 3, "{p}");
        assert_eq!(que[0].to_lowercase(), "accept: */*");
        assert!(que[1].to_lowercase().starts_with("host: "), "{p}");
        assert!(que[2].ends_with(": Burbuja-LAN"), "{p}");
    }
}

/// El que arma `herramientas/release.py`, como quedó publicado.
#[test]
fn el_release_de_verdad_se_entiende() {
    let texto = include_bytes!("../../../../pagina/src/datos/release.json");
    let r = Release::sin_firma(texto, &Sitio::de_verdad().raiz).unwrap();
    assert!(r.version >= [0, 1, 0] && r.bytes > 1_000_000);
}

#[test]
fn la_llave_de_repuesto_tambien_vale() {
    let m = Mesa::vacia("repuesto");
    m.s.publica(&escrito(&m.s, NUEVA, &muestra()), &llave(2));
    assert_eq!(m.busca(), Some(NUEVA));
}

#[test]
fn se_pregunta_una_vez_al_dia_aunque_se_abra_diez() {
    let m = Mesa::nueva("una-vez");
    for n in 0..10 {
        // El aviso sale cada vez que se abre, sin volver a preguntar.
        assert_eq!(m.n.buscar(HOY + n * 3600).unwrap(), Some(NUEVA));
        assert_eq!(m.s.veces(), 2);
    }
    m.n.buscar(HOY + DIA).unwrap();
    assert_eq!(m.s.veces(), 4);
    // El reloj se atrasó un año.
    m.n.buscar(HOY - 365 * DIA).unwrap();
    assert_eq!(m.s.veces(), 6);
    // Lo guardado se echó a perder: se pregunta otra vez, y ya.
    fs::write(m.n.en(VISTO), "{").unwrap();
    assert_eq!(m.busca(), Some(NUEVA));
    assert_eq!(m.s.veces(), 8);
}

#[test]
fn dejarla_para_despues_dura_un_dia_o_hasta_la_siguiente() {
    let m = Mesa::nueva("despues");
    m.busca().unwrap();
    m.n.dejar_para_despues(HOY + 60).unwrap();
    assert_eq!(m.n.buscar(HOY + 3600).unwrap(), None);
    // Al otro día se vuelve a preguntar, y sigue guardada hasta que se cumple el suyo.
    assert_eq!(m.n.buscar(HOY + DIA + 1).unwrap(), None);
    assert_eq!(m.n.buscar(HOY + DIA + 60).unwrap(), Some(NUEVA));
    m.n.dejar_para_despues(HOY + 2 * DIA).unwrap();
    // Salió otra: esa sí se dice.
    let otra = [0, 10, 1];
    m.s.publica(&escrito(&m.s, otra, &muestra()), &llave(1));
    assert_eq!(m.n.buscar(HOY + 2 * DIA + 2).unwrap(), Some(otra));
}

#[test]
fn si_la_retiran_se_deja_de_ofrecer() {
    let m = Mesa::nueva("retirada");
    assert_eq!(m.busca(), Some(NUEVA));
    m.s.publica(&escrito(&m.s, MIA, &muestra()), &llave(1));
    assert_eq!(m.n.buscar(HOY + DIA).unwrap(), None);
    assert!(m.baja().is_err());
}

#[test]
fn se_limpia_lo_que_sobro_menos_lo_que_corre_y_lo_ajeno() {
    let m = Mesa::nueva("limpia");
    m.busca().unwrap();
    m.baja().unwrap();
    let listo = PathBuf::from(m.n.orden().unwrap().get_program());
    let vieja = m.n.carpeta_de(MIA);
    fs::create_dir_all(&vieja).unwrap();
    fs::write(vieja.join(A_MEDIAS), "x").unwrap();
    let ajeno = m.n.en("apuntes");
    fs::create_dir_all(&ajeno).unwrap();
    fs::write(ajeno.join(programa()), "x").unwrap();
    m.n.limpiar(&listo);
    assert!(listo.exists() && !vieja.exists());
    // Al quitar Burbuja desde ella misma, su carpeta se borra cuando termine.
    let queda = quitar(&m.n.datos, &listo).unwrap();
    assert_eq!(queda.as_deref(), listo.parent());
    assert!(!m.n.en(RELEASE).exists() && !m.n.en(VISTO).exists());
    m.n.limpiar(Path::new("otra.exe"));
    assert!(!listo.exists() && ajeno.join(programa()).exists());
    fs::remove_dir_all(ajeno).unwrap();
    assert_eq!(quitar(&m.n.datos, &listo).unwrap(), None);
    assert!(!m.n.datos.join(CARPETA).exists());
}
