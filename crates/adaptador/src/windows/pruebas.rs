//! La tubería de verdad entre procesos de verdad, sin permisos y con una tarjeta de mentira detrás. El ayudante es este
//! mismo ejecutable de pruebas, porque los dos lados exigen que el otro sea el mismo programa.
mod ataques;

use super::{
    ayudante::{Aparato, REPUESTAS, atender},
    nucleo::{Codigo, Evento, esperar},
    quien, tubo, *,
};
use crate::mensaje::{Cortador, LOTE, MAX_PAQUETE, Noticia, Orden, poner_paquete};
use bytes::Bytes;
use comun::paquete::{Vista, cambiar, nuevo_udp};
use std::{
    collections::VecDeque,
    fs,
    net::Ipv4Addr,
    os::windows::io::AsRawHandle,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::mpsc::{UnboundedReceiver, unbounded_channel},
    time::timeout,
};

const YO: Ipv4Addr = Ipv4Addr::new(192, 168, 213, 2);
const OTRO: &str = "192.168.213.3:6000";
/// Lo que el proceso hijo tiene que hacer: los argumentos del ayudante.
const ARGUMENTOS: &str = "BURBUJA_PRUEBA_ARGUMENTOS";
/// Archivo donde la tarjeta de mentira apunta que se encendió y que se limpió.
const DIARIO: &str = "BURBUJA_PRUEBA_DIARIO";
/// La red con la que la tarjeta de mentira se niega a encender.
const OCUPADA: Ipv4Addr = Ipv4Addr::new(192, 168, 66, 2);

fn config() -> Config {
    Config {
        ip: YO,
        mtu: 1400,
        grupos: vec![Ipv4Addr::new(224, 0, 2, 60)],
    }
}
fn para_mi(datos: &[u8]) -> Bytes {
    nuevo_udp(
        OTRO.parse().unwrap(),
        "192.168.213.2:5000".parse().unwrap(),
        datos,
    )
    .into()
}
fn se_la_llevaron() -> Fallo {
    Fallo::Sistema("se la llevaron".into())
}
fn datos(p: &[u8]) -> Vec<u8> {
    Vista::leer(p).unwrap().datos_udp().unwrap().to_vec()
}

/// Contesta cada paquete a quien lo mandó. Los que dicen «aviso» salen por el hilo de la captura, y con uno que diga «muere» deja de servir
/// hasta que la repongan.
struct Eco {
    cola: Mutex<VecDeque<Vec<u8>>>,
    avisos: Mutex<VecDeque<Vec<u8>>>,
    otras: Mutex<Vec<Ipv4Addr>>,
    hay_cola: Evento,
    hay_aviso: Evento,
    muerta: AtomicBool,
    diario: Option<PathBuf>,
}
impl Eco {
    fn abrir(c: &Config) -> Result<Self, Fallo> {
        if c.ip == OCUPADA {
            return Err(Fallo::RedOcupada);
        }
        let diario = std::env::var_os(DIARIO).map(PathBuf::from);
        diario
            .iter()
            .for_each(|d| fs::write(d, "encendida").unwrap());
        let e = || Evento::suelto().unwrap();
        Ok(Eco {
            cola: Default::default(),
            avisos: Default::default(),
            otras: Default::default(),
            hay_cola: e(),
            hay_aviso: e(),
            muerta: AtomicBool::new(false),
            diario,
        })
    }
}
impl Drop for Eco {
    fn drop(&mut self) {
        self.diario
            .iter()
            .for_each(|d| fs::write(d, "limpia").unwrap());
    }
}
impl Aparato for Eco {
    fn leer(&self, fin: &Evento, lote: &mut Vec<u8>) -> Result<(), Fallo> {
        loop {
            if self.muerta.load(Relaxed) {
                return Err(se_la_llevaron());
            }
            let mut cola = self.cola.lock().unwrap();
            while lote.len() + MAX_PAQUETE + 3 <= LOTE
                && let Some(p) = cola.pop_front()
            {
                poner_paquete(lote, &p);
            }
            drop(cola);
            if !lote.is_empty() || esperar(&[fin.asa(), self.hay_cola.asa()], None) == Some(0) {
                return Ok(());
            }
        }
    }
    fn reponer(&self, _: &Evento) -> Result<(), Fallo> {
        self.muerta.store(false, Relaxed);
        Ok(())
    }
    fn escribir(&self, p: &[u8]) {
        let v = Vista::leer(p).unwrap();
        if v.datos_udp() == Some(b"muere") {
            self.muerta.store(true, Relaxed);
            return self.hay_cola.poner();
        }
        let (de, aviso) = (v.de, v.datos_udp() == Some(b"aviso"));
        let mut p = p.to_vec();
        cambiar(&mut p, YO, de);
        let (cola, hay) = if aviso {
            (&self.avisos, &self.hay_aviso)
        } else {
            (&self.cola, &self.hay_cola)
        };
        let mut cola = cola.lock().unwrap();
        if cola.len() < 4096 {
            cola.push_back(p);
            hay.poner();
        }
    }
    fn poner_grupos(&self, g: Vec<Ipv4Addr>) {
        let p = nuevo_udp(
            "192.168.213.2:1".parse().unwrap(),
            OTRO.parse().unwrap(),
            format!("{g:?}").as_bytes(),
        );
        self.cola.lock().unwrap().push_back(p);
        self.hay_cola.poner();
    }
    /// Las acepta todas, y lo cuenta igual que los grupos.
    fn poner_otras(&self, v: Vec<Ipv4Addr>) {
        *self.otras.lock().unwrap() = v.clone();
        self.poner_grupos(v);
    }
    fn es_de_otra(&self, ip: Ipv4Addr) -> bool {
        self.otras.lock().unwrap().contains(&ip)
    }
    fn cuidar_otras(&self, _: &Evento, _: &mut dyn FnMut(String)) {}
    fn vigilar(&self, fin: &Evento, sale: &mut dyn FnMut(&[u8])) {
        while esperar(&[fin.asa(), self.hay_aviso.asa()], None) == Some(1) {
            while let Some(p) = self.avisos.lock().unwrap().pop_front() {
                let mut t = vec![];
                poner_paquete(&mut t, &p);
                sale(&t);
            }
        }
    }
    fn notas(&mut self) -> Vec<String> {
        vec!["soy de mentira".into()]
    }
}

/// No es una prueba: es lo que corre el proceso hijo.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_ayudante() {
    let Ok(a) = std::env::var(ARGUMENTOS) else {
        return;
    };
    let (tubo, pid) = a.split_once(' ').unwrap();
    std::process::exit(atender(tubo, pid, Eco::abrir));
}

/// Una app que abre la tarjeta y se queda esperando a que la maten.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_app() {
    let Some(diario) = std::env::var_os(DIARIO) else {
        return;
    };
    let r = tokio::runtime::Runtime::new().unwrap();
    let _t = r
        .block_on(abrir_con(
            config(),
            unbounded_channel().0,
            lanzador(Some(diario.into())),
        ))
        .unwrap();
    std::thread::sleep(Duration::from_secs(30));
}

/// Nadie le habla: existe para que lo miren.
#[test]
#[ignore = "lo lanzan las otras pruebas"]
fn proceso_dormido() {
    if std::env::var_os(ARGUMENTOS).is_some() {
        std::thread::sleep(Duration::from_secs(30));
    }
}

fn hijo(
    programa: PathBuf,
    prueba: &str,
    args: &str,
    diario: Option<PathBuf>,
) -> std::process::Child {
    let mut c = Command::new(programa);
    c.args([
        "--ignored",
        "--exact",
        &format!("sistema::pruebas::{prueba}"),
    ])
    .env(ARGUMENTOS, args)
    .stdout(Stdio::null());
    c.env_remove(DIARIO).envs(diario.map(|d| (DIARIO, d)));
    c.spawn().unwrap()
}
fn lanzador(
    diario: Option<PathBuf>,
) -> impl FnOnce(&[&str]) -> Result<OwnedHandle, Fallo> + Send + 'static {
    move |args| {
        Ok(hijo(
            std::env::current_exe().unwrap(),
            "proceso_ayudante",
            &args.join(" "),
            diario,
        )
        .into())
    }
}
fn diario(nombre: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "burbuja-adaptador-{nombre}-{}.txt",
        std::process::id()
    ))
}
async fn dice(d: &PathBuf, que: &str) -> bool {
    let limite = Instant::now() + Duration::from_secs(10);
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
    timeout(Duration::from_secs(5), t.siguiente())
        .await
        .expect("no salió nada")
        .expect("la tarjeta se cerró")
        .to_vec()
}

#[tokio::test(flavor = "multi_thread")]
async fn de_principio_a_fin() {
    let d = diario("fin");
    let (t, mut oye) = abierta(Some(d.clone())).await;
    assert_eq!(t.ip(), YO);
    assert_eq!(
        datos(&sale(&t).await),
        b"[224.0.2.60]",
        "los grupos de la configuración llegan"
    );
    for largo in [0, 1, 1000, MAX_PAQUETE - 28] {
        let ida = para_mi(&vec![b'z'; largo]);
        assert!(t.escribir(ida.clone()));
        let vuelta = sale(&t).await;
        let v = Vista::leer(&vuelta).unwrap();
        assert_eq!(
            (v.de, v.para, v.datos_udp()),
            (
                YO,
                Ipv4Addr::new(192, 168, 213, 3),
                Vista::leer(&ida).unwrap().datos_udp()
            )
        );
    }
    assert!(t.escribir(para_mi(b"aviso")));
    assert_eq!(
        datos(&sale(&t).await),
        b"aviso",
        "lo que oye la captura también llega"
    );
    t.poner_grupos(vec![Ipv4Addr::new(239, 1, 1, 1)]).unwrap();
    assert_eq!(datos(&sale(&t).await), b"[239.1.1.1]");
    // Una dirección que alguien tiene en otra tarjeta: lo que venga de ella entra mientras esté pedida.
    let radmin = Ipv4Addr::new(26, 1, 2, 3);
    let suyo = nuevo_udp(
        "26.1.2.3:6000".parse().unwrap(),
        "192.168.213.2:5000".parse().unwrap(),
        b"de lejos",
    );
    assert!(t.poner_otras(vec![Ipv4Addr::new(8, 8, 8, 8)]).is_err());
    t.poner_otras(vec![radmin]).unwrap();
    assert_eq!(datos(&sale(&t).await), b"[26.1.2.3]");
    assert!(t.escribir(suyo.clone().into()));
    let vuelta = sale(&t).await;
    assert_eq!(Vista::leer(&vuelta).unwrap().para, radmin);
    t.poner_otras(vec![]).unwrap();
    assert_eq!(datos(&sale(&t).await), b"[]");
    assert!(t.escribir(suyo.into()));
    // Lo que no es de la burbuja no llega a la tarjeta: solo contesta el último.
    let ajeno = nuevo_udp(
        "8.8.8.8:53".parse().unwrap(),
        "192.168.213.2:5000".parse().unwrap(),
        b"ajeno",
    );
    let para_otro = nuevo_udp(
        OTRO.parse().unwrap(),
        "192.168.1.1:80".parse().unwrap(),
        b"al router",
    );
    assert!(
        t.escribir(ajeno.into()) && t.escribir(para_otro.into()) && t.escribir(para_mi(b"bueno"))
    );
    assert_eq!(datos(&sale(&t).await), b"bueno");

    assert!(dice(&d, "encendida").await);
    t.cerrar().await;
    assert_eq!(
        fs::read_to_string(&d).unwrap(),
        "limpia",
        "cerrar espera a que se limpie"
    );
    assert_eq!((t.siguiente().await, oye.recv().await), (None, None));
    fs::remove_file(d).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn cuenta_por_que_no_se_pudo() {
    let c = Config {
        ip: OCUPADA,
        ..config()
    };
    assert_eq!(
        abrir_con(c, unbounded_channel().0, lanzador(None))
            .await
            .err(),
        Some(Fallo::RedOcupada)
    );
    let negado = |_: &[&str]| Err(Fallo::PermisoNegado);
    assert_eq!(
        abrir_con(config(), unbounded_channel().0, negado)
            .await
            .err(),
        Some(Fallo::PermisoNegado)
    );
    // Un proceso que se muere antes de presentarse.
    let muere = |_: &[&str]| {
        Ok(hijo(
            std::env::current_exe().unwrap(),
            "proceso_ayudante",
            "x y",
            None,
        )
        .into())
    };
    assert_eq!(
        abrir_con(config(), unbounded_channel().0, muere)
            .await
            .err(),
        Some(Codigo::a_fallo(Codigo::MalLlamado as u32))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn si_matan_la_app_el_ayudante_limpia() {
    let d = diario("huerfano");
    let mut app = hijo(
        std::env::current_exe().unwrap(),
        "proceso_app",
        "",
        Some(d.clone()),
    );
    assert!(dice(&d, "encendida").await);
    app.kill().unwrap();
    app.wait().unwrap();
    assert!(
        dice(&d, "limpia").await,
        "el ayudante se quedó con la tarjeta puesta"
    );
    fs::remove_file(d).unwrap();
}

/// Le manda al ayudante lo mismo que Windows al apagarse.
#[tokio::test(flavor = "multi_thread")]
async fn al_apagar_la_pc_se_limpia() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, SMTO_NORMAL, SendMessageTimeoutW, WM_ENDSESSION,
        WM_QUERYENDSESSION,
    };
    let d = diario("apagado");
    let (da, toma) = std::sync::mpsc::channel();
    let suyo = d.clone();
    let lanzar = move |args: &[&str]| {
        let programa = std::env::current_exe().unwrap();
        let h = hijo(programa, "proceso_ayudante", &args.join(" "), Some(suyo));
        da.send(h.id()).unwrap();
        Ok(h.into())
    };
    let (avisos, _oye) = unbounded_channel();
    let t = abrir_con(config(), avisos, lanzar).await.unwrap();
    let pid = toma.recv().unwrap();
    let clase = nucleo::ancho(apagado::clase());
    let nadie = std::ptr::null_mut();
    let (mut ventana, mut de) = (nadie, 0);
    // SAFETY: solo se buscan ventanas y se les manda un mensaje sin memoria de por medio.
    let mandar = |v: isize, cual, w| unsafe {
        let mut dijo = 0;
        let r = SendMessageTimeoutW(v as _, cual, w, 0, SMTO_NORMAL, 10_000, &mut dijo);
        assert_ne!(r, 0, "no contestó");
        dijo
    };
    while de != pid {
        // SAFETY: igual que arriba.
        unsafe {
            ventana = FindWindowExW(nadie, ventana, clase.as_ptr(), std::ptr::null());
            assert!(!ventana.is_null(), "el ayudante no tiene ventana");
            GetWindowThreadProcessId(ventana, &mut de);
        }
    }
    let ventana = ventana as isize;
    // Preguntar no es apagar, y otro programa puede decir que no.
    assert_eq!(mandar(ventana, WM_QUERYENDSESSION, 0), 1);
    mandar(ventana, WM_ENDSESSION, 0);
    sale(&t).await; // los grupos de la configuración
    assert!(t.escribir(para_mi(b"sigue")));
    assert_eq!(datos(&sale(&t).await), b"sigue");
    assert_eq!(fs::read_to_string(&d).unwrap(), "encendida");
    // Ahora sí. Windows puede matarlo en cuanto conteste, así que para entonces ya debe estar limpio.
    mandar(ventana, WM_QUERYENDSESSION, 0);
    mandar(ventana, WM_ENDSESSION, 1);
    assert_eq!(fs::read_to_string(&d).unwrap(), "limpia");
    fs::remove_file(d).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn si_matan_al_ayudante_la_app_se_entera() {
    let (da, toma) = std::sync::mpsc::channel();
    let lanzar = move |args: &[&str]| {
        let h = hijo(
            std::env::current_exe().unwrap(),
            "proceso_ayudante",
            &args.join(" "),
            None,
        );
        da.send(h.id()).unwrap();
        Ok(h.into())
    };
    let (avisos, mut oye) = unbounded_channel();
    let t = abrir_con(config(), avisos, lanzar).await.unwrap();
    let pid = toma.recv().unwrap().to_string();
    assert!(
        Command::new("taskkill")
            .args(["/F", "/PID", &pid])
            .stdout(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let murio = async { while !matches!(oye.recv().await.unwrap(), Aviso::Murio(_)) {} };
    timeout(Duration::from_secs(5), murio).await.unwrap();
    while timeout(Duration::from_secs(1), t.siguiente())
        .await
        .unwrap()
        .is_some()
    {}
}

/// Windows a veces quita la tarjeta para reinstalarla. La persona ya dio permiso: ni se le pregunta otra vez ni se entera.
#[tokio::test(flavor = "multi_thread")]
async fn si_se_llevan_la_tarjeta_se_vuelve_a_encender() {
    let (t, mut oye) = abierta(None).await;
    sale(&t).await; // los grupos de la configuración
    for _ in 0..REPUESTAS {
        assert!(t.escribir(para_mi(b"muere")) && t.escribir(para_mi(b"sigue")));
        assert_eq!(datos(&sale(&t).await), b"sigue");
        assert!(oye.try_recv().is_err());
    }
    // Si se la siguen llevando, sí se dice.
    assert!(t.escribir(para_mi(b"muere")));
    let aviso = timeout(Duration::from_secs(5), oye.recv()).await;
    assert_eq!(aviso.unwrap(), Some(Aviso::Murio(se_la_llevaron())));
}

/// Mide la tubería entera: app, ayudante y de vuelta. Los topes son flojos a propósito, porque la PC puede estar ocupada.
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

    for largo in [100, 1200] {
        const CUANTOS: usize = 60_000;
        let (p, t2) = (para_mi(&vec![7; largo]), t.clone());
        let t0 = Instant::now();
        let mete = tokio::spawn(async move {
            let mut entraron = 0;
            while entraron < CUANTOS {
                match t2.escribir(p.clone()) {
                    true => entraron += 1,
                    false => tokio::task::yield_now().await,
                }
            }
        });
        let (mut llegaron, mut ultimo) = (0, t0);
        while llegaron < CUANTOS
            && let Ok(Some(_)) = timeout(Duration::from_millis(500), t.siguiente()).await
        {
            (llegaron, ultimo) = (llegaron + 1, Instant::now());
        }
        mete.await.unwrap();
        let s = (ultimo - t0).as_secs_f64();
        println!(
            "{largo} bytes: {:.0} paquetes/s de ida y vuelta, {} de {CUANTOS} llegaron",
            llegaron as f64 / s,
            llegaron
        );
        assert!(llegaron as f64 / s > 5000.0);
    }
    assert!(mitad < Duration::from_millis(2), "{mitad:?}");
    t.cerrar().await;
}
