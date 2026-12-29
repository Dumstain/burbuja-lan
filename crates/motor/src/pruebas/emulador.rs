//! La partida de GameCube y Wii de un toque, por el motor y con unos Dolphin de mentira.
use super::{
    alojar::{abrio, aloja, puedo, ven},
    directo::{argumentos, espera_entrada, ip},
    emulador_falso::{Falso, Mesa},
    *,
};
use ::piloto::Juego as Trae;
use comun::api::{
    Codigo, ComoVa, EnPartida, Entrada, Partida, PasoPiloto, Piloto, Ronda, Sala, Tropiezo,
};

/// Una persona con su Dolphin y con sus archivos.
struct Quien {
    nodo: Nodo,
    dolphin: Falso,
    cosas: Carpeta,
}
impl Deref for Quien {
    type Target = Nodo;
    fn deref(&self) -> &Nodo {
        &self.nodo
    }
}
impl Quien {
    fn nuevo(mesa: &Mesa, nombre: &str, version: &str) -> Quien {
        let (cosas, pc) = (Carpeta::nueva("dolphin"), Pc::default());
        let programa = cosas.ruta().join("Dolphin.exe");
        let mut dolphin = None;
        let carpeta = Arc::new(Carpeta::nueva(nombre));
        let mut nodo = Nodo::en_pc(pc.clone(), carpeta, |o| {
            let juegos = Juegos::default();
            let suyo = Falso::nuevo(mesa, &pc, &juegos, &programa);
            (o.ludoteca, o.piloto) = (Arc::new(juegos.clone()), Arc::new(suyo.clone()));
            dolphin = Some((suyo, juegos));
        });
        let (dolphin, juegos) = dolphin.unwrap();
        nodo.juegos = juegos;
        let q = Quien {
            nodo,
            dolphin,
            cosas,
        };
        q.bien(Orden::PonerNombre(nombre.into()));
        q.version(version);
        q.bien(Orden::AgregarJuego {
            programa,
            nombre: Some("Dolphin".into()),
            linea: None,
        });
        q.instalar(&Path::new(SALUDO).with_file_name("gamecube-dolphin"));
        q
    }
    /// La que lleva escrita su Dolphin.
    fn version(&self, version: &str) {
        let datos = format!("MZ Dolphin/{version}\0");
        std::fs::write(self.cosas.ruta().join("Dolphin.exe"), datos).unwrap();
    }
    /// Un disco de mentira: solo su cabeza.
    fn disco(&self, id: &str, revision: u8) -> PathBuf {
        let ruta = self.cosas.ruta().join(format!("{id}-{revision}.iso"));
        let mut v = vec![0; 0x200];
        v[..6].copy_from_slice(id.as_bytes());
        v[7] = revision;
        v[0x1c..0x20].copy_from_slice(&[0xc2, 0x33, 0x9f, 0x3d]);
        v[0x20..0x2d].copy_from_slice(b"Carrera feliz");
        std::fs::write(&ruta, v).unwrap();
        ruta
    }
    fn elegir(&self, id: &str, revision: u8) {
        self.bien(Orden::ElegirArchivo(self.disco(id, revision)));
    }
    fn piloto(&self) -> Option<Piloto> {
        let e = self.estado();
        let s = e.sala.as_ref()?;
        let p = s.piloto.clone()?;
        coherente(&p, s, e.yo.id);
        Some(p)
    }
    #[track_caller]
    fn paso(&self, paso: PasoPiloto) {
        self.espera(&format!("{paso:?}"), |_| {
            self.piloto().is_some_and(|p| p.paso == paso)
        });
    }
    #[track_caller]
    fn partida(&self, que: &str, mut mira: impl FnMut(&Partida) -> bool) {
        self.espera(que, |_| {
            let p = self.piloto().and_then(|p| p.partida);
            p.is_some_and(|p| mira(&p))
        });
    }
    /// Cómo ve a esa persona.
    #[track_caller]
    fn ve(&self, a: &Quien, como: ComoVa) {
        let id = a.id();
        self.partida(&format!("{como:?}"), |p| {
            suyo(p, id).is_some_and(|p| p.como == como)
        });
    }
    #[track_caller]
    fn no(&self, orden: Orden, codigo: Codigo) -> Option<String> {
        let no = self.pedir(orden).unwrap_err();
        assert_eq!(no.codigo, codigo, "{no:?}");
        no.dato
    }
    /// Quien aloja, con los que ve en su sala.
    fn empezar(&self) -> Resultado {
        let p = self.piloto().unwrap().partida.unwrap();
        let vistos = p.dentro().map(|p| p.nombre.clone()).collect();
        self.pedir(Orden::Empezar { vistos })
    }
    #[track_caller]
    fn entrar(&self) {
        self.bien(Orden::Jugar);
        self.paso(PasoPiloto::EnSala);
    }
    fn problema(&self) -> Option<(Codigo, Option<String>)> {
        let p = self.estado().problema.clone()?;
        Some((p.codigo, p.dato))
    }
}
/// Lo que da por hecho la pantalla.
fn coherente(p: &Piloto, s: &Sala, yo: Id) {
    let en_sala = matches!(p.paso, PasoPiloto::EnSala | PasoPiloto::Empezando);
    assert!(!en_sala || p.partida.is_some(), "{p:#?}");
    let Some(partida) = &p.partida else { return };
    let aloja = s.aloja.expect("una sala que no aloja nadie");
    for id in s.gente.iter().map(|m| m.id).chain([yo]) {
        let suyos = partida.gente.iter().filter(|p| p.quien == Some(id));
        assert_eq!(suyos.count(), 1, "cada quien sale una vez: {p:#?}");
    }
    assert_eq!(suyo(partida, yo).unwrap().dentro, en_sala, "{p:#?}");
    for q in &partida.gente {
        assert_eq!(q.dentro, !q.nombre.is_empty(), "{q:?}");
        assert!(!q.dentro || !matches!(q.como, ComoVa::OtraVersion { .. }));
    }
    let quien = suyo(partida, aloja.quien).unwrap();
    assert!(quien.dentro && quien.como == ComoVa::Bien, "{p:#?}");
}
fn suyo(p: &Partida, id: Id) -> Option<&EnPartida> {
    p.gente.iter().find(|p| p.quien == Some(id))
}

/// Todos dentro y con la cápsula puesta. Quien va primero abrió la burbuja.
#[track_caller]
fn listos(todos: &[&Quien]) -> String {
    let nodos: Vec<&Nodo> = todos.iter().map(|q| &q.nodo).collect();
    let enlace = sala_de(&nodos);
    let suyo = todos[0].estado().juegos[0].id.clone();
    todos[0].bien(Orden::ElegirJuego(suyo));
    for q in todos {
        q.espera("poder alojar", |_| puedo(q) && q.piloto().is_some());
    }
    enlace
}
#[track_caller]
fn llega(q: &Quien, enlace: &str) {
    q.bien(Orden::AbrirEnlace(enlace.into()));
    q.espera("la cápsula", |_| q.piloto().is_some());
}
/// Quien aloja, hasta que los demás puedan entrar.
#[track_caller]
fn alojar(q: &Quien, todos: &[&Quien]) {
    q.bien(Orden::Alojar);
    q.paso(PasoPiloto::EnSala);
    let nodos: Vec<&Nodo> = todos.iter().map(|q| &q.nodo).collect();
    ven(&nodos, Some((q, true)));
}

#[test]
fn se_aloja_se_entra_se_empieza_y_hay_revancha() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto, caro) = (nuevo("Ana"), nuevo("Beto"), nuevo("Caro"));
    let enlace = listos(&[&ana, &beto]);

    // La primera vez hay que decir cuál es el juego.
    assert!(ana.piloto().unwrap().falta_archivo);
    assert_eq!(ana.no(Orden::Alojar, Codigo::ArchivoNoSirve), None);
    ana.no(
        Orden::ElegirArchivo(ana.cosas.ruta().join("Dolphin.exe")),
        Codigo::ArchivoNoSirve,
    );
    ana.elegir("GCFE01", 0);
    let p = ana.piloto().unwrap();
    assert_eq!(
        (p.archivo.as_deref(), p.falta_archivo),
        (Some("GCFE01-0.iso"), false)
    );
    beto.no(Orden::Jugar, Codigo::Interno);
    alojar(&ana, &[&ana, &beto]);
    let con = argumentos(&ana);
    assert!(con.contains(&"Dolphin.NetPlay.Nickname=Ana".into()));
    assert!(con.contains(&"Dolphin.NetPlay.HostPort=2626".into()));
    beto.no(Orden::Alojar, Codigo::YaAlojan);

    // A quien entra se le dice qué se va a jugar, y no se le pregunta nada.
    beto.partida("el juego", |p| p.juego.as_deref() == Some("Carrera feliz"));
    beto.partida("quién aloja", |p| {
        let (a, b) = (suyo(p, ana.id()).unwrap(), suyo(p, beto.id()).unwrap());
        p.retraso_ms.is_some() && a.dentro && !b.dentro
    });
    assert!(!beto.piloto().unwrap().falta_archivo);
    beto.entrar();
    let con = argumentos(&beto);
    assert!(con.contains(&format!("Dolphin.NetPlay.Address={}", ip(&ana))));
    assert!(!con.iter().any(|a| a.contains("ISOPath")));
    for q in [&ana, &beto] {
        q.ve(&beto, ComoVa::Bien);
        q.partida("dos de dos", |p| {
            p.listos() == (2, 2) && p.se_puede_empezar()
        });
    }
    beto.bien(Orden::Jugar);
    assert_eq!((abrio(&ana), abrio(&beto)), (1, 1));

    beto.no(Orden::Empezar { vistos: vec![] }, Codigo::Interno);
    ana.empezar().unwrap();
    for q in [&ana, &beto] {
        q.partida("jugando", |p| p.ronda == Ronda::Jugando);
        q.paso(PasoPiloto::EnSala);
    }
    // Quien llega con la partida empezada espera.
    llega(&caro, &enlace);
    caro.partida("que ya juegan", |p| {
        p.ronda == Ronda::Jugando && p.dentro().count() == 2
    });
    caro.no(Orden::Jugar, Codigo::Interno);
    assert_eq!(ana.empezar().unwrap_err().codigo, Codigo::NoEmpezo);

    mesa.0.lock().unwrap().as_mut().unwrap().jugando = false;
    for q in [&ana, &beto, &caro] {
        q.partida("terminó", |p| p.ronda == Ronda::Termino);
    }
    caro.entrar();
    for q in [&ana, &beto, &caro] {
        q.partida("los tres", |p| p.listos() == (3, 3));
    }
    ana.empezar().unwrap();
    caro.partida("la revancha", |p| p.ronda == Ronda::Jugando);
}

#[test]
fn si_se_cierra_la_sala_se_dice_y_se_vuelve_sin_juntar_ventanas() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    // También la aloja quien no abrió la burbuja.
    beto.elegir("GCFE01", 0);
    alojar(&beto, &[&ana, &beto]);
    ana.entrar();
    beto.dolphin.cerrar_sala();
    let cerro = (Codigo::CerroLaPartida, Some("Beto".into()));
    ana.espera("quién la cerró", |_| {
        ana.problema() == Some(cerro.clone())
    });
    ana.paso(PasoPiloto::Quieto);
    ven(&[&ana, &beto], None);
    assert_eq!(beto.problema(), None);

    // Beto sigue en el mismo Dolphin. A Ana le quedó abierta la ventana de la que se acabó.
    alojar(&beto, &[&ana, &beto]);
    ana.bien(Orden::Jugar);
    ana.paso(PasoPiloto::Tropezo(Tropiezo::SalaDeAntes));
    assert_eq!(ana.problema(), None);
    ana.dolphin.cerrar_sala();
    ana.paso(PasoPiloto::EnSala);
    assert_eq!((abrio(&ana), abrio(&beto)), (1, 1));

    // Cerrar la propia no es noticia para nadie.
    ana.dolphin.cerrar_sala();
    ana.paso(PasoPiloto::Quieto);
    beto.partida("que se fue", |p| p.dentro().count() == 1);
    assert_eq!(ana.problema(), None);
    beto.dolphin.cerrar();
    ven(&[&ana, &beto], None);

    // Ahora aloja Ana: con ese Dolphin no se puede, y se espera a que lo cierre.
    ana.elegir("GCFE01", 0);
    ana.bien(Orden::Alojar);
    ana.paso(PasoPiloto::Tropezo(Tropiezo::SalaDeAntes));
    // Entre que se cierra uno y se abre el otro no hay ninguno, y sigue alojando.
    ana.dolphin.se_atora(true);
    ana.dolphin.cerrar();
    thread::sleep(Duration::from_millis(2500));
    ven(&[&ana, &beto], Some((&ana, false)));
    ana.dolphin.se_atora(false);
    ana.paso(PasoPiloto::EnSala);
    ven(&[&ana, &beto], Some((&ana, true)));
    beto.entrar();
    assert_eq!((abrio(&ana), abrio(&beto)), (2, 2));

    // Fuera de la burbuja no se toca el que quedó abierto, y al volver tampoco se abre otro.
    ana.bien(Orden::Salir);
    beto.espera("quedar fuera", |e| e.sala.is_none());
    assert!(mesa.0.lock().unwrap().is_some());
}

#[test]
fn el_puerto_que_dolphin_tarda_en_soltar_no_es_otra_sala() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    ana.dolphin.no_suelta(true);
    ana.dolphin.cerrar_sala();
    ana.paso(PasoPiloto::Quieto);
    ven(&[&ana, &beto], None);

    ana.dolphin.se_atora(true);
    ana.bien(Orden::Alojar);
    ana.paso(PasoPiloto::Abriendo);
    ven(&[&ana, &beto], Some((&ana, false)));
    ana.dolphin.no_suelta(false);
    ana.dolphin.se_atora(false);
    ana.paso(PasoPiloto::EnSala);
    ven(&[&ana, &beto], Some((&ana, true)));
}

#[test]
fn detener_detiene() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    ana.dolphin.se_atora(true);
    ana.bien(Orden::Alojar);
    ana.paso(PasoPiloto::Abriendo);
    ven(&[&ana, &beto], Some((&ana, false)));
    // Con el emulador abierto y atorado, no se rinde a los pocos segundos.
    thread::sleep(tiempos().arranque * 2);
    ana.paso(PasoPiloto::Abriendo);
    ana.bien(Orden::Detener);
    ana.paso(PasoPiloto::Quieto);
    ven(&[&ana, &beto], None);
    ana.dolphin.se_atora(false);
    thread::sleep(Duration::from_millis(500));
    assert!(mesa.0.lock().unwrap().is_none(), "siguió sin permiso");
    alojar(&ana, &[&ana, &beto]);
    assert_eq!(abrio(&ana), 1);

    // Antes de que salga su ventana también, y el que ya se abrió sirve para la siguiente.
    beto.dolphin.tarda(Duration::from_millis(800));
    beto.bien(Orden::Jugar);
    beto.bien(Orden::Detener);
    beto.paso(PasoPiloto::Quieto);
    beto.dolphin.se_atora(true);
    beto.bien(Orden::Jugar);
    beto.paso(PasoPiloto::Abriendo);
    beto.bien(Orden::Detener);
    beto.paso(PasoPiloto::Quieto);
    beto.dolphin.se_atora(false);
    beto.entrar();
    assert_eq!((abrio(&beto), aloja(&beto).unwrap().quien), (1, ana.id()));
}

#[test]
fn lo_que_pregunta_se_ensena_y_no_se_anota() {
    let mesa = Mesa::default();
    let ana = Quien::nuevo(&mesa, "Ana", "2612");
    listos(&[&ana]);
    ana.elegir("GCFE01", 0);
    let secreto = "¿Abrir C:/Casa de Ana/secreto.iso?";
    ana.dolphin.pregunta(Some(secreto));
    ana.bien(Orden::Alojar);
    ana.paso(PasoPiloto::Tropezo(Tropiezo::Pregunta(secreto.into())));
    // La contesta la persona. Se vuelve a pedir, y sigue en el mismo.
    ana.dolphin.pregunta(None);
    ana.paso(PasoPiloto::Quieto);
    alojar(&ana, &[&ana]);
    assert_eq!(abrio(&ana), 1);
    let registro = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
    for nunca in ["Casa de Ana", "GCFE01-0.iso"] {
        assert!(!registro.contains(nunca), "{nunca}");
    }
}

/// Si el piloto no pudo, la persona la abre con los pasos de la cápsula, y los demás entran igual.
#[test]
fn si_tropieza_se_puede_a_mano() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    ana.dolphin.raro(true);
    ana.bien(Orden::Alojar);
    ana.paso(PasoPiloto::Tropezo(Tropiezo::NoPudo));
    ven(&[&ana, &beto], Some((&ana, false)));
    ana.dolphin.a_mano();
    ven(&[&ana, &beto], Some((&ana, true)));
    beto.entrar();
    beto.partida("quien aloja, aunque se llame distinto", |p| {
        suyo(p, ana.id()).unwrap().nombre == "Ana a mano" && p.dentro().count() == 2
    });
    // En cuanto se deja, el motor vuelve a leer su sala.
    ana.dolphin.raro(false);
    ana.paso(PasoPiloto::EnSala);
    ana.partida("los dos", |p| p.listos() == (2, 2));
}

#[test]
fn con_otra_version_no_se_entra_hasta_actualizar() {
    let mesa = Mesa::default();
    let ana = Quien::nuevo(&mesa, "Ana", "2612");
    let beto = Quien::nuevo(&mesa, "Beto", "2609b");
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    let otra = ComoVa::OtraVersion {
        suya: "2609b".into(),
        de_quien_aloja: "2612".into(),
    };
    for q in [&ana, &beto] {
        q.ve(&beto, otra.clone());
    }
    beto.no(Orden::Jugar, Codigo::Interno);
    assert_eq!(abrio(&beto), 0);
    beto.version("2612");
    beto.ve(&beto, ComoVa::SinSaber);
    beto.entrar();
}

/// Hasta la 2603a, Dolphin dice que todos traen el juego.
#[test]
fn a_un_dolphin_viejo_se_le_comparan_los_discos() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2603a");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    let falta = |que, falta| {
        beto.espera(que, |_| {
            beto.piloto().is_some_and(|p| p.falta_archivo == falta)
        });
    };
    falta("preguntarle por el suyo", true);
    beto.no(Orden::Jugar, Codigo::ArchivoNoSirve);
    // Al elegirlo entra de una vez, y con el de otra región no se abre nada.
    for (id, revision) in [("GCFP01", 0), ("GCFJ01", 0), ("GCFE01", 1), ("GALE01", 0)] {
        beto.elegir(id, revision);
        beto.no(Orden::Jugar, Codigo::OtroJuego);
    }
    assert_eq!(abrio(&beto), 0);
    beto.elegir("GCFE01", 0);
    falta("con ese sí", false);
    beto.entrar();
    for q in [&ana, &beto] {
        q.ve(&beto, ComoVa::Bien);
    }
    ana.empezar().unwrap();
}

/// En los nuevos lo dice Dolphin: ahí se pregunta por el archivo solo si hace falta.
#[test]
fn a_quien_le_falta_el_juego_se_le_pregunta_y_no_se_empieza() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    beto.dolphin.trae(Trae::Falta);
    beto.entrar();
    ana.ve(&beto, ComoVa::FaltaJuego);
    beto.ve(&beto, ComoVa::FaltaJuego);
    assert!(beto.piloto().unwrap().falta_archivo);
    let no = ana.empezar().unwrap_err();
    assert_eq!(
        (no.codigo, no.dato.as_deref()),
        (Codigo::NoEmpezo, Some("Beto"))
    );
    // Con el de otra región seguiría igual: se le dice, y no se abre nada.
    beto.elegir("GCFP01", 0);
    beto.no(Orden::Jugar, Codigo::OtroJuego);
    // Con su archivo hace falta otro Dolphin: se espera a que cierre este.
    beto.elegir("GCFE01", 0);
    beto.bien(Orden::Jugar);
    beto.paso(PasoPiloto::Tropezo(Tropiezo::SalaDeAntes));
    beto.dolphin.cerrar();
    beto.dolphin.trae(Trae::Bien);
    beto.paso(PasoPiloto::EnSala);
    assert!(argumentos(&beto).iter().any(|a| a.contains("ISOPath0")));
    ana.partida("dos de dos", |p| p.listos() == (2, 2));
}

#[test]
fn si_windows_lo_bloquea_a_nadie_se_le_dice_que_entre() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    ana.pc
        .lo_bloquea_windows(&ana.cosas.ruta().join("Dolphin.exe"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    ana.bien(Orden::Alojar);
    ana.paso(PasoPiloto::EnSala);
    thread::sleep(Duration::from_millis(2500));
    ven(&[&ana, &beto], Some((&ana, false)));
    beto.no(Orden::Jugar, Codigo::Interno);
    beto.partida("por qué no se puede", |p| p.bloqueada);
}

fn lento(n: &Nodo, con: &Nodo, ms: u64) {
    let mut lento = n.lento_con.lock().unwrap();
    lento.insert(con.id(), Duration::from_millis(ms));
}

/// El retraso se calcula al alojar, y quien está lejos llega después.
#[test]
fn el_retraso_alcanza_para_quien_llega_despues() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    let enlace = listos(&[&ana]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana]);
    lento(&ana, &beto, 300);
    lento(&beto, &ana, 300);
    llega(&beto, &enlace);
    ven(&[&ana, &beto], Some((&ana, true)));
    // Todavía no entra: la sala se queda como está.
    assert_eq!(ana.dolphin.bufer(), None);
    ana.dolphin.terco(true);
    beto.entrar();
    ana.espera("que se diga quién está lejos", |_| {
        ana.piloto().is_some_and(|p| p.lejos == Some(beto.id()))
    });
    let no = ana.empezar().unwrap_err();
    assert_eq!(no.codigo, Codigo::Interno, "iría a tirones");

    // Se cierra y se vuelve a alojar, como dice la nota: ya se cuenta con Beto.
    ana.dolphin.cerrar();
    for q in [&ana, &beto] {
        q.paso(PasoPiloto::Quieto);
    }
    beto.dolphin.cerrar();
    ana.dolphin.terco(false);
    alojar(&ana, &[&ana, &beto]);
    beto.entrar();
    let hace_falta = ::piloto::dolphin::tarda(::piloto::dolphin::bufer(&[250]));
    ana.partida("que alcance", |p| {
        p.retraso_ms >= Some(hace_falta.as_millis() as u32) && p.listos() == (2, 2)
    });
    assert_eq!(ana.piloto().unwrap().lejos, None);
}

#[test]
fn burbuja_le_sube_el_retraso_a_la_sala_abierta() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    let enlace = listos(&[&ana]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana]);
    lento(&ana, &beto, 300);
    lento(&beto, &ana, 300);
    llega(&beto, &enlace);
    ven(&[&ana, &beto], Some((&ana, true)));
    beto.entrar();
    let hace_falta = ::piloto::dolphin::bufer(&[250]);
    ana.espera("subirlo", |_| ana.dolphin.bufer() >= Some(hace_falta));
    // Los dos leen el de ahora.
    let ms = ::piloto::dolphin::tarda(hace_falta).as_millis() as u32;
    for q in [&ana, &beto] {
        q.partida("el retraso", |p| p.retraso_ms >= Some(ms));
    }
    assert_eq!(ana.piloto().unwrap().lejos, None);
    ana.empezar().unwrap();
    beto.partida("jugando", |p| p.ronda == Ronda::Jugando);
}

/// Dolphin tardó, o se abrió como administrador: volver a intentar no junta ventanas.
#[test]
fn el_que_no_se_deja_no_se_abre_otra_vez() {
    let mesa = Mesa::default();
    let ana = Quien::nuevo(&mesa, "Ana", "2612");
    listos(&[&ana]);
    ana.elegir("GCFE01", 0);
    ana.dolphin.no_se_deja(true);
    for _ in 0..3 {
        ana.bien(Orden::Alojar);
        ana.paso(PasoPiloto::Tropezo(Tropiezo::SinPermiso));
    }
    ana.dolphin.no_se_deja(false);
    alojar(&ana, &[&ana]);
    assert_eq!(abrio(&ana), 1);
}

#[test]
fn si_se_corta_no_se_dice_que_la_cerraron() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    beto.entrar();
    beto.dolphin.se_corta();
    let corto = (Codigo::SeCortoLaPartida, Some("Ana".into()));
    beto.espera("el corte", |_| beto.problema() == Some(corto.clone()));
}

/// Con una lista de un solo juego se avisa; quien entró con la suya ve todos.
#[test]
fn se_sabe_si_solo_se_ve_ese_juego() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    beto.entrar();
    let solo = [&ana, &beto].map(|q| q.piloto().unwrap().solo_ese);
    assert_eq!(solo, [true, false]);
}

/// La 0.2.2 tiene el mismo id y no mete a nadie: se ofrece la nueva.
#[test]
fn con_la_capsula_de_antes_se_ofrece_la_nueva() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    let vieja = "../../pruebas/piloto/capsula-0.2.2";
    beto.instalar(&Path::new(env!("CARGO_MANIFEST_DIR")).join(vieja));
    sala_de(&[&ana, &beto]);
    let suyo = ana.estado().juegos[0].id.clone();
    ana.bien(Orden::ElegirJuego(suyo));
    espera_entrada(&beto, Entrada::FaltaCapsula);
    ana.bien(Orden::CompartirCapsula);
    beto.espera("la oferta", |e| {
        let oferta = e.sala.as_ref().and_then(|s| s.oferta.as_ref());
        oferta.is_some_and(|o| o.tengo_otra && !o.apartada)
    });
    beto.bien(Orden::MirarOferta);
    beto.bien(Orden::InstalarOferta);
    espera_entrada(&beto, Entrada::Directa);
    beto.espera("el piloto", |_| beto.piloto().is_some());
}

#[test]
fn si_alguien_se_va_no_se_empieza_sin_esa_persona() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, uno, otro) = (nuevo("Ana"), nuevo("Beto"), nuevo("Beto"));
    let todos = [&ana, &uno, &otro];
    listos(&todos);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &todos);
    uno.entrar();
    otro.entrar();
    ana.partida("a los tres", |p| p.listos() == (3, 3));
    // Aunque se llamen igual se sabe quién es quién.
    let p = ana.piloto().unwrap().partida.unwrap();
    let [a, b] = [&uno, &otro].map(|q| suyo(&p, q.id()).unwrap().nombre.clone());
    assert_ne!(a, b);
    let vistos: Vec<String> = p.dentro().map(|p| p.nombre.clone()).collect();
    otro.dolphin.cerrar();
    ana.partida("que se fue", |p| p.dentro().count() == 2);
    let falta = ana.no(Orden::Empezar { vistos }, Codigo::NoEmpezo);
    assert_eq!(falta, Some(b));
    ana.empezar().unwrap();
}

#[test]
fn mientras_empieza_se_puede_detener_y_se_nota_quien_se_va() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    beto.entrar();
    ana.partida("dos de dos", |p| p.listos() == (2, 2));
    ana.dolphin.se_atora(true);
    ana.empezar().unwrap();
    ana.paso(PasoPiloto::Empezando);
    ana.bien(Orden::Detener);
    ana.paso(PasoPiloto::EnSala);
    assert_eq!(ana.problema(), None);

    ana.empezar().unwrap();
    beto.dolphin.cerrar_sala();
    ana.dolphin.se_atora(false);
    let falto = (Codigo::NoEmpezo, Some("Beto".into()));
    ana.espera("quién faltó", |_| ana.problema() == Some(falto.clone()));
    ana.paso(PasoPiloto::EnSala);
    assert!(!mesa.0.lock().unwrap().as_ref().unwrap().jugando);
}

#[test]
fn sin_la_capsula_no_hay_piloto() {
    let mesa = Mesa::default();
    let ana = Quien::nuevo(&mesa, "Ana", "2612");
    let beto = Nodo::nuevo("Beto");
    beto.bien(Orden::AgregarJuego {
        programa: "C:/Dolphin/Dolphin.exe".into(),
        nombre: Some("Dolphin".into()),
        linea: None,
    });
    sala_de(&[&ana, &beto]);
    let suyo = ana.estado().juegos[0].id.clone();
    ana.bien(Orden::ElegirJuego(suyo));
    espera_entrada(&beto, Entrada::FaltaCapsula);
    assert!(beto.estado().sala.as_ref().unwrap().piloto.is_none());
    for orden in [
        Orden::ElegirArchivo("C:/a.iso".into()),
        Orden::Empezar { vistos: vec![] },
    ] {
        assert_eq!(beto.pedir(orden).unwrap_err().codigo, Codigo::Interno);
    }
    beto.instalar(&Path::new(SALUDO).with_file_name("gamecube-dolphin"));
    espera_entrada(&beto, Entrada::Directa);
    assert!(beto.estado().sala.as_ref().unwrap().piloto.is_some());
}

/// Lo que se recuerda del juego queda para otro día, y se quita con lo demás.
#[test]
fn el_archivo_se_recuerda_y_nunca_sale_de_esta_pc() {
    let mesa = Mesa::default();
    let nuevo = |nombre| Quien::nuevo(&mesa, nombre, "2612");
    let (ana, beto) = (nuevo("Ana"), nuevo("Beto"));
    listos(&[&ana, &beto]);
    ana.elegir("GCFE01", 0);
    alojar(&ana, &[&ana, &beto]);
    beto.entrar();
    let sabe = format!("{:?}", beto.estado());
    for nunca in ["GCFE01-0", "GCFE01"] {
        assert!(!sabe.contains(nunca), "{nunca}");
    }
    let recuerda = || {
        let datos = std::fs::read_to_string(ana.carpeta.ruta().join("juegos.json"));
        datos.is_ok_and(|d| d.contains("GCFE01-0.iso"))
    };
    ana.espera("recordarlo", |_| recuerda());
    let mio = crate::lo_mio(ana.carpeta.ruta());
    let dolphin = ana.carpeta.ruta().join(crate::carpeta::DOLPHIN);
    let (archivos, carpetas) = (&mio.archivos, &mio.carpetas);
    assert!(archivos.iter().any(|a| a.ends_with("juego.json")));
    assert_eq!(carpetas.last(), Some(&dolphin), "se quita al final");
}
