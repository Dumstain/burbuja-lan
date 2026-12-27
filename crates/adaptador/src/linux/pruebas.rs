//! El socket de verdad entre procesos de verdad, sin permisos y con una tarjeta de mentira detrás; y la tarjeta de verdad
//! dentro de una red aparte, donde el núcleo deja crearla sin ser administrador. El ayudante es este mismo ejecutable de
//! pruebas, porque exige que quien lo llama sea el mismo programa.
use super::{ayudante::Aparato, puro::Codigo, red::Red, *};
use crate::mensaje::{Cortador, LOTE, MAX_PAQUETE, Noticia, Orden, poner_paquete};
use bytes::Bytes;
use comun::paquete::{Vista, cambiar, nuevo_udp};
use std::{
    fs,
    io::Write,
    net::{Ipv4Addr, SocketAddrV4, UdpSocket},
    os::{
        fd::{AsFd, BorrowedFd},
        unix::{fs::PermissionsExt, net::UnixDatagram},
    },
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};
use tokio::{
    sync::mpsc::{UnboundedReceiver, unbounded_channel},
    time::{sleep, timeout},
};

const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
const OTRO: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(192, 168, 213, 3), 6000);
const GRUPO: Ipv4Addr = Ipv4Addr::new(224, 0, 2, 60);
/// Archivo donde la tarjeta de mentira apunta que se encendió y que se limpió.
const DIARIO: &str = "BURBUJA_PRUEBA_DIARIO";
/// La red con la que la tarjeta de mentira se niega a encender.
const OCUPADA: Ipv4Addr = Ipv4Addr::new(192, 168, 66, 2);
const PACIENCIA: Duration = Duration::from_secs(10);

fn config() -> Config {
    Config {
        ip: YO,
        mtu: 1400,
        grupos: vec![GRUPO],
    }
}
fn para_mi(datos: &[u8]) -> Bytes {
    nuevo_udp(OTRO, SocketAddrV4::new(YO, 5000), datos).into()
}
fn datos(p: &[u8]) -> Vec<u8> {
    Vista::leer(p).unwrap().datos_udp().unwrap().to_vec()
}

/// Contesta cada paquete a quien lo mandó. Una pareja de sockets hace de tarjeta.
struct Eco {
    sale: UnixDatagram,
    entra: UnixDatagram,
    diario: Option<PathBuf>,
}
impl Eco {
    fn abrir(c: &Config) -> Result<(Self, Vec<String>), Fallo> {
        if c.ip == OCUPADA {
            return Err(Fallo::RedOcupada);
        }
        let diario = std::env::var_os(DIARIO).map(PathBuf::from);
        diario
            .iter()
            .for_each(|d| fs::write(d, "encendida").unwrap());
        let (sale, entra) = UnixDatagram::pair().unwrap();
        sale.set_nonblocking(true).unwrap();
        entra.set_nonblocking(true).unwrap();
        let eco = Eco {
            sale,
            entra,
            diario,
        };
        Ok((eco, vec!["soy de mentira".into()]))
    }
}
impl Drop for Eco {
    fn drop(&mut self) {
        self.diario
            .iter()
            .for_each(|d| fs::write(d, "limpia").unwrap());
    }
}
impl AsFd for Eco {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.sale.as_fd()
    }
}
impl Aparato for Eco {
    fn leer(&mut self, lote: &mut Vec<u8>) -> Result<(), Fallo> {
        let mut b = [0; MAX_PAQUETE];
        while lote.len() + MAX_PAQUETE + 3 <= LOTE
            && let Ok(n) = self.sale.recv(&mut b)
        {
            poner_paquete(lote, &b[..n]);
        }
        Ok(())
    }
    fn escribir(&mut self, p: &[u8]) {
        let de = Vista::leer(p).unwrap().de;
        let mut p = p.to_vec();
        cambiar(&mut p, YO, de);
        let _ = self.entra.send(&p);
    }
    fn poner_grupos(&mut self, g: Vec<Ipv4Addr>) -> Vec<String> {
        let p = nuevo_udp(SocketAddrV4::new(YO, 1), OTRO, format!("{g:?}").as_bytes());
        self.entra.send(&p).unwrap();
        vec![]
    }
    fn poner_otras(&mut self, v: Vec<Ipv4Addr>) {
        self.poner_grupos(v);
    }
    fn notas(&mut self) -> Vec<String> {
        vec![]
    }
}

/// No es una prueba: es lo que corre el proceso hijo.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_ayudante() {
    if std::env::var_os(quien::QUIEN_PIDIO).is_some() {
        std::process::exit(ayudante::atender(Eco::abrir) as i32);
    }
}

/// Una app que abre la tarjeta y se queda esperando a que la maten.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_app() {
    let Some(diario) = std::env::var_os(DIARIO) else {
        return;
    };
    let r = tokio::runtime::Runtime::new().unwrap();
    let abrir = abrir_con(
        config(),
        unbounded_channel().0,
        lanzador(Some(diario.into())),
    );
    let _t = r.block_on(abrir).unwrap();
    std::thread::sleep(Duration::from_secs(30));
}

fn yo() -> PathBuf {
    std::env::current_exe().unwrap()
}
fn mi_uid() -> u32 {
    // SAFETY: no recibe nada y no falla.
    unsafe { libc::getuid() }
}
fn orden(programa: impl AsRef<std::ffi::OsStr>, prueba: &str) -> Command {
    let mut c = Command::new(programa);
    c.args(["--ignored", "--exact"])
        .arg(format!("sistema::pruebas::{prueba}"))
        .env_remove(DIARIO)
        .env_remove(quien::QUIEN_PIDIO)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    c
}
/// Como el de verdad, sin `pkexec`: solo pone lo que `pkexec` habría puesto.
fn lanzador(diario: Option<PathBuf>) -> impl FnOnce(OwnedFd) -> Result<Child, Fallo> + Send {
    move |suyo| {
        let mut c = orden(yo(), "proceso_ayudante");
        c.stdin(suyo)
            .env(quien::QUIEN_PIDIO, mi_uid().to_string())
            .envs(diario.map(|d| (DIARIO, d)));
        Ok(c.spawn().unwrap())
    }
}
fn temporal(nombre: &str) -> PathBuf {
    std::env::temp_dir().join(format!("burbuja-adaptador-{nombre}-{}", std::process::id()))
}
async fn dice(d: &PathBuf, que: &str) -> bool {
    let limite = Instant::now() + PACIENCIA;
    while Instant::now() < limite {
        if fs::read_to_string(d).is_ok_and(|s| s == que) {
            return true;
        }
        sleep(Duration::from_millis(10)).await;
    }
    false
}
async fn abierta(d: Option<PathBuf>) -> (Arc<dyn Tarjeta>, UnboundedReceiver<Aviso>) {
    let (avisos, mut oye) = unbounded_channel();
    let t = abrir_con(config(), avisos, lanzador(d)).await.unwrap();
    assert_eq!(
        (oye.recv().await, oye.recv().await),
        (Some(Aviso::PidiendoPermiso), Some(Aviso::Preparando))
    );
    (t, oye)
}
async fn sale(t: &Arc<dyn Tarjeta>) -> Vec<u8> {
    timeout(PACIENCIA, t.siguiente())
        .await
        .expect("no salió nada")
        .expect("la tarjeta se cerró")
        .to_vec()
}

#[tokio::test(flavor = "multi_thread")]
async fn de_principio_a_fin() {
    let d = temporal("fin");
    let (t, mut oye) = abierta(Some(d.clone())).await;
    assert_eq!(t.ip(), YO);
    assert_eq!(datos(&sale(&t).await), b"[224.0.2.60]");
    for largo in [0, 1, 1000, MAX_PAQUETE - 28] {
        let ida = para_mi(&vec![b'z'; largo]);
        assert!(t.escribir(ida.clone()));
        let vuelta = sale(&t).await;
        let v = Vista::leer(&vuelta).unwrap();
        assert_eq!((v.de, v.para), (YO, *OTRO.ip()));
        assert_eq!(datos(&vuelta), datos(&ida));
    }
    t.poner_grupos(vec![Ipv4Addr::new(239, 1, 1, 1)]).unwrap();
    assert_eq!(datos(&sale(&t).await), b"[239.1.1.1]");
    t.poner_otras(vec![Ipv4Addr::new(26, 1, 2, 3)]).unwrap();
    assert_eq!(datos(&sale(&t).await), b"[26.1.2.3]");

    assert!(dice(&d, "encendida").await);
    t.cerrar().await;
    let quedo = fs::read_to_string(&d).unwrap();
    assert_eq!(quedo, "limpia", "cerrar espera a que se limpie");
    assert_eq!((t.siguiente().await, oye.recv().await), (None, None));
    fs::remove_file(d).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn cuenta_por_que_no_se_pudo() {
    let avisos = || unbounded_channel().0;
    let ocupada = Config {
        ip: OCUPADA,
        ..config()
    };
    assert_eq!(
        abrir_con(ocupada, avisos(), lanzador(None)).await.err(),
        Some(Fallo::RedOcupada)
    );
    // Lo que hace `pkexec` cuando la persona cierra la ventana, y cuando se equivoca de contraseña.
    let pkexec = |guion: &'static str| {
        move |suyo: OwnedFd| {
            let mut c = Command::new("sh");
            c.args(["-c", guion]).stdin(suyo).stderr(Stdio::piped());
            Ok(c.spawn().unwrap())
        }
    };
    for guion in [
        "exit 126",
        "echo 'Error executing command as another user: Not authorized' >&2; exit 127",
    ] {
        assert_eq!(
            abrir_con(config(), avisos(), pkexec(guion)).await.err(),
            Some(Fallo::PermisoNegado),
            "{guion}"
        );
    }
    let f = abrir_con(config(), avisos(), pkexec("exit 127"))
        .await
        .err();
    assert!(matches!(f, Some(Fallo::Sistema(_))));
    let f = abrir_con(config(), avisos(), pkexec("printf x >&0; sleep 5")).await;
    assert!(matches!(f.err(), Some(Fallo::Sistema(_))), "mal saludo");
    let sin_pkexec = |_| Err(Fallo::Sistema("falta pkexec".into()));
    assert_eq!(
        abrir_con(config(), avisos(), sin_pkexec).await.err(),
        Some(Fallo::Sistema("falta pkexec".into()))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn si_matan_la_app_el_ayudante_limpia() {
    let d = temporal("huerfano");
    let mut app = orden(yo(), "proceso_app").env(DIARIO, &d).spawn().unwrap();
    assert!(dice(&d, "encendida").await);
    app.kill().unwrap();
    app.wait().unwrap();
    assert!(dice(&d, "limpia").await, "se quedó con la tarjeta puesta");
    fs::remove_file(d).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn si_matan_al_ayudante_la_app_se_entera() {
    let (da, toma) = std::sync::mpsc::channel();
    let lanzar = move |suyo| {
        let hijo = lanzador(None)(suyo)?;
        da.send(hijo.id()).unwrap();
        Ok(hijo)
    };
    let (avisos, mut oye) = unbounded_channel();
    let t = abrir_con(config(), avisos, lanzar).await.unwrap();
    let pid = toma.recv().unwrap() as i32;
    // SAFETY: es el hijo que esta prueba acaba de crear y nadie lo ha recogido.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGKILL) }, 0);
    let murio = async { while !matches!(oye.recv().await.unwrap(), Aviso::Murio(_)) {} };
    timeout(PACIENCIA, murio).await.unwrap();
    let se_acaba = async { while t.siguiente().await.is_some() {} };
    timeout(PACIENCIA, se_acaba).await.unwrap();
}

/// Un archivo recién copiado puede seguir abierto para escribir en un hijo que otra prueba está creando: se insiste.
fn insistir(c: &mut Command) -> Child {
    loop {
        match c.spawn() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(5));
            }
            r => return r.unwrap(),
        }
    }
}

/// Con qué código sale un ayudante al que le hablan mal, y todo lo que alcanzó a contestar.
fn a_mano(mut c: Command, mandar: &[u8]) -> (Option<i32>, Vec<u8>) {
    let (mut mio, suyo) = UnixStream::pair().unwrap();
    mio.set_read_timeout(Some(PACIENCIA)).unwrap();
    let mut hijo = insistir(c.stdin(OwnedFd::from(suyo)));
    drop(c); // tiene la otra copia del socket
    let _ = mio.write_all(mandar);
    let mut todo = vec![];
    let _ = mio.read_to_end(&mut todo);
    (hijo.wait().unwrap().code(), todo)
}
fn el_nuestro() -> Command {
    let mut c = orden(yo(), "proceso_ayudante");
    c.env(quien::QUIEN_PIDIO, mi_uid().to_string());
    c
}
const AJENA: (Option<i32>, Vec<u8>) = (Some(Codigo::AppAjena as i32), vec![]);

#[test]
fn el_ayudante_no_atiende_a_cualquiera() {
    // Otra cuenta pidió el permiso.
    let mut c = el_nuestro();
    c.env(quien::QUIEN_PIDIO, (mi_uid() + 1).to_string());
    assert_eq!(a_mano(c, &[]), AJENA);

    // Quien lo lanzó no es quien tiene el otro extremo del socket.
    let mut c = Command::new("sh");
    c.args(["-c", "\"$0\" --ignored --exact \"$1\" >/dev/null; exit $?"])
        .arg(yo())
        .arg("sistema::pruebas::proceso_ayudante")
        .env(quien::QUIEN_PIDIO, mi_uid().to_string());
    assert_eq!(a_mano(c, &[]), AJENA);

    // El mismo programa en otra ruta: el ayudante copiado no reconoce a su app.
    let copia = temporal("copia");
    fs::copy(yo(), &copia).unwrap();
    let mut c = orden(&copia, "proceso_ayudante");
    c.env(quien::QUIEN_PIDIO, mi_uid().to_string());
    let r = a_mano(c, &[]);
    fs::remove_file(copia).unwrap();
    assert_eq!(r, AJENA);

    // Sin socket no hay nadie a quien atender.
    let mut c = el_nuestro();
    let r = c.stdin(Stdio::null()).status().unwrap();
    assert_eq!(r.code(), Some(Codigo::MalLlamado as i32));
}

#[test]
fn no_se_dan_permisos_a_un_archivo_que_otros_pueden_cambiar() {
    if mi_uid() == 0 {
        return; // al administrador no hay nada que darle, y aquí sí se abriría `pkexec`
    }
    let copia = temporal("abierta");
    fs::copy(yo(), &copia).unwrap();
    fs::set_permissions(&copia, fs::Permissions::from_mode(0o777)).unwrap();
    let r = insistir(&mut orden(&copia, "proceso_que_pide")).wait();
    fs::remove_file(copia).unwrap();
    assert_eq!(r.unwrap().code(), Some(SE_NEGO));
}
const SE_NEGO: i32 = 77;
/// Corre desde un archivo que todos pueden escribir: ni siquiera debe llegar a buscar `pkexec`.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_que_pide() {
    if yo().metadata().unwrap().permissions().mode() & 0o002 != 0 {
        let f = quien::lanzar_con_permisos(&[QUITAR], Stdio::null()).err();
        let Some(Fallo::Sistema(s)) = f else {
            panic!("{f:?}")
        };
        assert!(s.contains("no es seguro"), "{s}");
        std::process::exit(SE_NEGO);
    }
}

#[test]
fn ordenes_malas_cortan_y_limpian() {
    let o = |v: &[Orden]| {
        let mut b = vec![];
        v.iter().for_each(|o| o.poner_en(&mut b));
        b
    };
    let configurar = || Orden::Configurar { ip: YO, mtu: 1400 };
    let casos = [
        (o(&[Orden::Paquete(&para_mi(b"antes"))]), false),
        (o(&[configurar(), configurar()]), true),
        ([o(&[configurar()]), vec![200, 1, 1]].concat(), true),
        (vec![2, 6, 0, 10, 0, 0, 1, 0x78, 5], false),
        (vec![1, 0xff, 0xff], false),
    ];
    for (i, (mandar, enciende)) in casos.into_iter().enumerate() {
        let d = temporal(&format!("mala-{i}"));
        let mut c = el_nuestro();
        c.env(DIARIO, &d);
        let (codigo, todo) = a_mano(c, &mandar);
        assert_eq!(codigo, Some(Codigo::Sistema as i32), "caso {i}");
        assert_eq!(todo[0], SALUDO);
        let mut cortador = Cortador::default();
        cortador.hueco()[..todo.len() - 1].copy_from_slice(&todo[1..]);
        cortador.llegaron(todo.len() - 1);
        let mut fallos = 0;
        while let Some((t, c)) = cortador.trama().unwrap() {
            fallos += matches!(Noticia::leer(t, c).unwrap(), Noticia::Fallo(_)) as i32;
        }
        assert_eq!(fallos, 1, "caso {i}: dice por qué");
        let quedo = fs::read_to_string(&d).ok();
        assert_eq!(quedo.as_deref(), enciende.then_some("limpia"), "caso {i}");
        let _ = fs::remove_file(d);
    }
}

/// Mide el camino entero: app, ayudante y de vuelta. Los topes son flojos a propósito, porque la PC puede estar ocupada.
#[tokio::test(flavor = "multi_thread")]
async fn retraso_y_paquetes_por_segundo() {
    let (t, _oye) = abierta(None).await;
    sale(&t).await;
    let mut tiempos = vec![];
    for i in 0..3000u32 {
        let t0 = Instant::now();
        t.escribir(para_mi(&[i.to_be_bytes(); 25].concat()));
        sale(&t).await;
        tiempos.push(t0.elapsed());
    }
    tiempos.sort();
    let (mitad, casi, peor) = (tiempos[1500], tiempos[2970], tiempos[2999]);
    println!("ida y vuelta: mitad {mitad:?}, 99 % {casi:?}, peor {peor:?}");
    assert!(mitad < Duration::from_millis(2), "{mitad:?}");
    t.cerrar().await;
}

/// La tarjeta de verdad, sin ser administrador: `unshare` da una red vacía en la que sí se puede todo. No toca la de
/// esta PC ni su firewall. Con permisos y con firewall se prueba en `examples/prueba_real`.
#[test]
fn tarjeta_de_verdad_en_una_red_aparte() {
    let aparte = |guion: &str| {
        let mut c = Command::new("unshare");
        c.args(["--user", "--map-root-user", "--net", "sh", "-c", guion]);
        c
    };
    if !aparte("ip link set lo up")
        .status()
        .is_ok_and(|r| r.success())
    {
        eprintln!("SIN PROBAR: este sistema no deja crear una red aparte sin permisos");
        return;
    }
    let r = aparte("ip link set lo up && exec \"$0\" --ignored --exact --nocapture \"$1\"")
        .arg(yo())
        .arg("sistema::pruebas::proceso_con_tarjeta")
        .env(DIARIO, "si")
        .output()
        .unwrap();
    let texto = String::from_utf8_lossy(&r.stdout) + String::from_utf8_lossy(&r.stderr);
    assert!(
        r.status.success() && texto.contains("TARJETA BIEN"),
        "{texto}"
    );
}
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_con_tarjeta() {
    if std::env::var_os(DIARIO).is_none() {
        return;
    }
    let poco = Duration::from_millis(200);
    let (mut red, notas) = Red::nueva(red::crear(poco).unwrap(), YO, 1400).unwrap();
    assert_eq!(notas, [""; 0]);
    assert_eq!(red::crear(poco).err(), Some(Fallo::YaHayOtra));
    assert_eq!(red.poner_grupos(vec![GRUPO, GRUPO]), [""; 0]);

    let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    s.set_broadcast(true).unwrap();
    s.set_read_timeout(Some(PACIENCIA)).unwrap();
    let puerto = s.local_addr().unwrap().port();
    // Lo que salió hacia `para` con esos datos: con qué origen, y cuántas veces.
    let salio = |red: &mut Red, para: Ipv4Addr, que: &[u8]| {
        s.send_to(que, (para, 50001)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let (mut lote, mut c, mut v) = (vec![], Cortador::default(), vec![]);
        red.leer(&mut lote).unwrap();
        c.hueco()[..lote.len()].copy_from_slice(&lote);
        c.llegaron(lote.len());
        while let Some((_, p)) = c.trama().unwrap() {
            let p = Vista::leer(p).unwrap();
            if p.datos_udp() == Some(que) {
                v.push((p.de, p.para));
            }
        }
        v
    };
    let final_de_red = Ipv4Addr::new(192, 168, 213, 255);
    for para in [*OTRO.ip(), Ipv4Addr::BROADCAST, final_de_red, GRUPO] {
        assert_eq!(salio(&mut red, para, b"sale"), [(YO, para)], "{para}");
    }
    let mut b = [0; 100];
    // `s` no se unió al grupo: llega porque el ayudante sí.
    for para in [YO, Ipv4Addr::BROADCAST, final_de_red, GRUPO] {
        red.escribir(&nuevo_udp(OTRO, SocketAddrV4::new(para, puerto), b"entra"));
        let (n, de) = s.recv_from(&mut b).unwrap();
        assert_eq!((&b[..n], de), (&b"entra"[..], OTRO.into()), "{para}");
    }
    red.escribir(&nuevo_udp(
        "8.8.8.8:1".parse().unwrap(),
        SocketAddrV4::new(YO, puerto),
        b"ajeno",
    ));
    s.set_read_timeout(Some(poco)).unwrap();
    assert!(
        s.recv_from(&mut b).is_err(),
        "entró algo de fuera de la burbuja"
    );

    // Una dirección que alguien tiene en otra tarjeta: con su ruta sale por aquí, y lo que venga de ella entra.
    let radmin = Ipv4Addr::new(26, 1, 2, 3);
    let de_radmin = nuevo_udp(
        SocketAddrV4::new(radmin, 6000),
        SocketAddrV4::new(YO, puerto),
        b"de lejos",
    );
    red.otras.pedir(vec![radmin, Ipv4Addr::new(8, 8, 8, 8)]);
    let desde = Instant::now();
    while !red.otras.puestas.tiene(radmin) {
        let notas = red.otras.notas();
        assert!(desde.elapsed() < PACIENCIA, "nunca se puso: {notas:?}");
        std::thread::sleep(poco / 4);
    }
    assert_eq!(salio(&mut red, radmin, b"a otra"), [(YO, radmin)]);
    red.escribir(&de_radmin);
    let (n, de) = s.recv_from(&mut b).unwrap();
    assert_eq!((&b[..n], de.ip()), (&b"de lejos"[..], radmin.into()));
    assert!(s.send_to(b"x", ("8.8.8.8", 1)).is_err(), "esa no se pone");
    red.otras.pedir(vec![]);
    while red.otras.puestas.tiene(radmin) {
        assert!(desde.elapsed() < PACIENCIA, "nunca se quitó");
        std::thread::sleep(poco / 4);
    }
    std::thread::sleep(poco);
    assert!(s.send_to(b"x", (radmin, 1)).is_err(), "quedó su ruta");
    red.escribir(&de_radmin);
    assert!(s.recv_from(&mut b).is_err(), "ya no es de nadie");

    // Al quitar el grupo ya no hay por dónde mandarle: esta red no tiene más salidas.
    assert_eq!(red.poner_grupos(vec![]), [""; 0]);
    assert!(s.send_to(b"x", (GRUPO, 50001)).is_err());
    drop(red);
    assert!(s.send_to(b"x", OTRO).is_err(), "quedó una ruta");
    let otra = red::crear(poco).expect("al cerrarla se puede crear otra");
    drop(otra);
    println!("TARJETA BIEN");
}
