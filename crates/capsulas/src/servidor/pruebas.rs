//! Cómo se cuida al encerrado, con uno fingido y el reloj detenido: nada de esto depende de qué tan ocupada esté la PC.
use super::*;

async fn obra() -> (Obra, Marcha) {
    let ip = Ipv4Addr::LOCALHOST;
    let (avisa, estado) = watch::channel(EstadoServidor::Encendiendo);
    let diario = Arc::new(Diario::default());
    let obra = Obra {
        ejecutable: PathBuf::new(),
        archivo: String::new(),
        guion: String::new(),
        memoria: 0,
        puertos: Vec::new(),
        ip,
        gente: Vec::new(),
        red: Red::abrir(ip, &[], &[]).await.unwrap(),
        diario: diario.clone(),
        estado: avisa,
    };
    let marcha = Marcha {
        estado,
        diario,
        gente: None,
        tarea: None,
    };
    (obra, marcha)
}

/// Un encerrado que usa siempre la misma parte de un núcleo y no se muere solo.
struct Fingido {
    parte: f64,
    nacio: Instant,
    fin: oneshot::Receiver<Fin>,
    _vive: oneshot::Sender<Fin>,
    /// Lo que se sabe de él al matarlo.
    sin_memoria: bool,
}
impl Fingido {
    fn nuevo(parte: f64) -> Self {
        let (_vive, fin) = oneshot::channel();
        Fingido {
            parte,
            nacio: Instant::now(),
            fin,
            _vive,
            sin_memoria: false,
        }
    }
}
impl Encerrado for Fingido {
    fn procesador(&self) -> Option<Duration> {
        Some(self.nacio.elapsed().mul_f64(self.parte))
    }
    fn fin(&mut self) -> &mut oneshot::Receiver<Fin> {
        &mut self.fin
    }
    async fn terminar(self) -> Option<Fin> {
        Some(Fin {
            codigo: Some(1),
            sin_memoria: self.sin_memoria,
        })
    }
}

/// Cierra su tubería y, con la PC llena, no acaba de morir.
#[tokio::test(start_paused = true)]
async fn al_que_tarda_en_morir_se_le_sigue_notando_la_memoria() {
    for (sin_memoria, motivo) in [(true, Motivo::Memoria), (false, Motivo::Cayo)] {
        let (mut obra, marcha) = obra().await;
        let (al_hijo, _oye) = mpsc::unbounded_channel();
        let (_, del_hijo) = mpsc::channel(1);
        let (_gente, mut cambios) = mpsc::unbounded_channel();
        let tarda = Fingido {
            sin_memoria,
            ..Fingido::nuevo(0.)
        };
        let fin = obra.acompanar(tarda, al_hijo, del_hijo, &mut cambios).await;
        assert_eq!(fin, Some(motivo));
        assert_eq!(marcha.registro(), Vec::<String>::new());
    }
}

/// Lo que uno de verdad depende de la PC: con todos los núcleos ocupados ni siquiera alcanza a pasarse.
#[tokio::test(start_paused = true)]
async fn al_que_no_suelta_el_procesador_se_le_apaga_por_lento() {
    const HORA: Duration = Duration::from_secs(3600);
    for (parte, cae) in [(1., true), (0.29, false)] {
        let (mut obra, marcha) = obra().await;
        let (al_hijo, _oye) = mpsc::unbounded_channel();
        let (llego, del_hijo) = mpsc::channel(256);
        let (_gente, mut cambios) = mpsc::unbounded_channel();
        // Contesta todo a tiempo: ninguna función suya usa dos segundos.
        llego.send(AlPadre::Encerrado).await.unwrap();
        llego.send(AlPadre::Hecho).await.unwrap();
        let nacio = Instant::now();
        let vive = obra.acompanar(Fingido::nuevo(parte), al_hijo, del_hijo, &mut cambios);
        let motivo = timeout(HORA, vive).await;
        assert_eq!(marcha.estado(), EstadoServidor::Listo);
        if cae {
            assert_eq!(motivo, Ok(Some(Motivo::Lento)));
            assert_eq!(nacio.elapsed().as_secs(), 7);
            assert_eq!(marcha.registro(), ["usa demasiado procesador"]);
        } else {
            assert!(motivo.is_err(), "usaba lo permitido: {motivo:?}");
        }
    }
}

/// Una función sola, de un servidor que usa esa parte de un núcleo y la contesta a esa hora: por qué se le apagó, si se le apagó,
/// y a los cuántos segundos de entregársela.
async fn una_funcion(parte: f64, contesta: Duration) -> (Option<Motivo>, f64) {
    let (mut obra, marcha) = obra().await;
    let (al_hijo, mut oye) = mpsc::unbounded_channel();
    let (llego, del_hijo) = mpsc::channel(8);
    let (gente, mut cambios) = mpsc::unbounded_channel();
    llego.send(AlPadre::Encerrado).await.unwrap();
    llego.send(AlPadre::Hecho).await.unwrap();
    let vive = obra.acompanar(Fingido::nuevo(parte), al_hijo, del_hijo, &mut cambios);
    let burbuja = async {
        assert!(matches!(oye.recv().await, Some(AlHijo::Inicio { .. })));
        gente.send(vec![]).unwrap();
        assert!(matches!(oye.recv().await, Some(AlHijo::Gente(_))));
        sleep(contesta).await;
        // Si ya se le apagó, nadie la recibe.
        let _ = llego.send(AlPadre::Hecho).await;
        sleep(Duration::from_secs(60)).await;
    };
    let nacio = Instant::now();
    let motivo = tokio::select! {
        m = vive => m,
        () = burbuja => None,
    };
    assert_eq!(marcha.estado(), EstadoServidor::Listo);
    (motivo, nacio.elapsed().as_secs_f64())
}

/// Lo que se le cobra es lo que usó, no los ratos en que le tocó algo: con un juego pesado abierto le tocan pedacitos.
#[tokio::test(start_paused = true)]
async fn a_una_funcion_se_le_cobra_el_procesador_y_no_los_ratos() {
    const NUNCA: Duration = Duration::from_secs(3600);
    let tres_de_cada_cien = una_funcion(0.03, Duration::from_secs(6)).await;
    assert_eq!(tres_de_cada_cien.0, None, "{tres_de_cada_cien:?}");
    for (parte, segundos, que) in [
        (1., 2., "no suelta el procesador"),
        (0.03, 30., "no contesta y casi no gasta"),
        (0., 15., "no le toca nada"),
    ] {
        let (motivo, a_los) = una_funcion(parte, NUNCA).await;
        assert_eq!(motivo, Some(Motivo::Lento), "{que}");
        assert!((a_los - segundos).abs() < 0.2, "{que}: a los {a_los}");
    }
}

/// Una PC que se duerme a media función no es culpa del servidor.
#[tokio::test(start_paused = true)]
async fn el_rato_que_la_pc_duerme_no_se_le_cobra() {
    let duerme = async {
        sleep(Duration::from_secs(10)).await;
        tokio::time::advance(Duration::from_secs(3600)).await;
        std::future::pending::<()>().await
    };
    let despierta = Duration::from_secs(3612);
    let (motivo, _) = tokio::select! {
        r = una_funcion(0., despierta) => r,
        () = duerme => unreachable!(),
    };
    assert_eq!(motivo, None);
}

/// Su canal nunca se vacía: si lo de Burbuja esperara a que se calle, no llegaría hasta el final.
#[tokio::test(start_paused = true)]
async fn aunque_no_se_calle_se_atiende_a_burbuja() {
    const DICE: usize = 100_000;
    let (mut obra, _marcha) = obra().await;
    let (al_hijo, mut oye) = mpsc::unbounded_channel();
    let (llego, del_hijo) = mpsc::channel(256);
    let (gente, mut cambios) = mpsc::unbounded_channel();
    let habla = tokio::spawn(async move {
        llego.send(AlPadre::Encerrado).await.unwrap();
        let mut dichos = 0;
        let otro = || AlPadre::Registro("sigo hablando".into());
        while dichos < DICE && llego.send(otro()).await.is_ok() {
            dichos += 1;
        }
        dichos
    });
    let burbuja = async {
        assert!(matches!(oye.recv().await, Some(AlHijo::Inicio { .. })));
        gente.send(vec![]).unwrap();
        let se_entero = matches!(oye.recv().await, Some(AlHijo::Gente(_)));
        drop(gente); // Así se pide que se apague.
        se_entero
    };
    let vive = obra.acompanar(Fingido::nuevo(0.), al_hijo, del_hijo, &mut cambios);
    let (motivo, se_entero) = tokio::join!(vive, burbuja);
    assert!(se_entero, "no se enteró de que cambió la sala");
    assert_eq!(motivo, None, "no se apagó porque se lo pidieran");
    let dichos = habla.await.unwrap();
    assert!(dichos < 5000, "esperó a que dijera {dichos} cosas");
}

/// Con el reloj detenido: qué tan rápido habla el encerrado depende de la PC, y dónde se le corta no.
#[tokio::test(start_paused = true)]
async fn al_que_habla_demasiado_se_le_descarta_lo_que_sobra() {
    let (mut obra, marcha) = obra().await;
    let (al_hijo, _oye) = mpsc::unbounded_channel();
    let mut vida = Vida::nueva(al_hijo);
    let mut visto = 0;
    let mut renglones = |marcha: &Marcha| {
        let antes = visto;
        marcha.registro_desde(&mut visto);
        visto - antes
    };
    let reloj = AlPadre::Reloj {
        reloj: 1,
        ms: 10,
        repite: true,
    };
    obra.atender(&mut vida, reloj);
    let mut habla = |vida: &mut Vida| {
        for _ in 0..12_000 {
            obra.atender(vida, AlPadre::Registro("hola".into()));
        }
        // Parar un reloj siempre se atiende: si no, no podría dejar de gastar.
        obra.atender(vida, AlPadre::Parar { reloj: 1 });
    };
    habla(&mut vida);
    // El reloj, y un renglón más con el aviso de que se pasó.
    assert_eq!(renglones(&marcha), 4999 + 1);
    assert!(vida.relojes.is_empty());
    assert_eq!(marcha.registro().last().unwrap(), DEMASIADO);
    tokio::time::advance(Duration::from_millis(200)).await;
    habla(&mut vida);
    assert_eq!(renglones(&marcha), 1000, "el aviso no se repite");
}

#[test]
fn solo_la_burbuja() {
    let mia = Ipv4Addr::new(192, 168, 213, 1);
    for buena in [
        "192.168.213.1",
        "192.168.213.200",
        "192.168.213.255",
        "255.255.255.255",
    ] {
        assert!(de_la_burbuja(mia, buena.parse().unwrap()), "{buena}");
    }
    for mala in [
        "192.168.212.1",
        "192.168.213.0",
        "8.8.8.8",
        "127.0.0.1",
        "0.0.0.0",
        "224.0.2.60",
        "10.0.0.1",
        "169.254.169.254",
    ] {
        assert!(!de_la_burbuja(mia, mala.parse().unwrap()), "{mala}");
    }
}
