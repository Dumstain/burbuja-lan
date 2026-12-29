//! Quién aloja la partida, y la cápsula que se comparte con todos: lo que toca una persona les cambia el botón a las demás, y cada
//! juego se abre con lo que le toca.
use super::{pc::PUERTO_PARTIDA, soltadas::tiene, *};
use comun::api::{Aloja, Entrada};
use std::path::{Path, PathBuf};

const JUEGO: &str = "Rally de Arena";
const RALLY: &str = "rally";

/// Con ella, quien aloja crea la partida, y a los demás el juego se les abre ya adentro.
fn capsula(carpeta: &Carpeta) -> PathBuf {
    let ruta = carpeta.ruta().join("rally.burbuja");
    std::fs::create_dir_all(&ruta).unwrap();
    let ficha = format!(
        "format = 1\nid = \"{RALLY}\"\nname = \"{JUEGO}\"\nauthor = \"Ana\"\nversion = \"1.0.0\"\nlicense = \"MIT\"\n\
         kind = \"recipe\"\n[summary]\nes = \"Entra directo.\"\nen = \"Straight in.\"\n[game]\nsteam = [7]\n\
         [network]\nports = [\"udp/{PUERTO_PARTIDA}\"]\n\
         [launch]\nhost = [\"+crea\", \"{{my_name}}\"]\nguest = [\"+entra\", \"{{host_ip}}\", \"+soy\", \"{{my_name}}\"]\n"
    );
    std::fs::write(ruta.join("capsule.toml"), ficha).unwrap();
    ruta
}

fn directa(m: &Mesa) -> bool {
    let e = m.estado();
    let capsula = e.sala.as_ref().and_then(|s| s.capsula.as_ref());
    capsula.is_some_and(|c| c.entrada == Entrada::Directa)
}
fn aloja(m: &Mesa) -> Option<Aloja> {
    m.estado().sala.as_ref()?.aloja
}

impl Mesas {
    /// La suelta en su ventana y la instala.
    #[track_caller]
    fn instalar(&mut self, i: usize, capsula: &Path) {
        let t = self[i].t();
        self[i].soltar(&[capsula.into()]);
        self.tocar(i, t.instalar);
        self.espera(i, "tenerla", |m| tiene(m, RALLY));
        self.dejar_la_instalada(i);
    }
    /// La hoja sale en la pestaña de las cápsulas, porque acaba de instalar una.
    #[track_caller]
    fn ana_elige_el_juego(&mut self) {
        let t = self[ANA].t();
        self.tocar(ANA, t.elegir_juego);
        self.tocar(ANA, t.tus_juegos);
        self.tocar(ANA, JUEGO);
        self.sin_hoja(ANA);
    }
    /// Acepta la que le comparten, después de verla.
    #[track_caller]
    fn aceptar_la_de_ana(&mut self, i: usize) {
        let t = self[i].t();
        self.tocar(i, t.ver);
        self.lee(i, &t.te_la_comparte("Ana"));
        assert!(!tiene(&self[i], RALLY), "verla no la instala");
        self.tocar(i, t.instalar);
        self.espera(i, "tenerla", |m| tiene(m, RALLY));
        self.sin_hoja(i);
        self.espera(i, "entrar directo", directa);
    }
    /// Entra a la partida de `de` con el botón del centro, y su juego se abre ahí.
    #[track_caller]
    fn entrar_con(&mut self, i: usize, de: usize, pcs: &[Pc]) {
        let (t, antes) = (self[i].t(), pcs[i].argumentos().len());
        let (yo, suyo) = (self[i].quien, self[de].quien);
        self.tocar(i, &t.entrar_con(suyo));
        self.lee(i, &t.jugando_a(JUEGO));
        let ip = self[de].estado().sala.as_ref().unwrap().mi_ip.unwrap();
        let abrio = &pcs[i].argumentos()[antes..];
        assert_eq!(abrio, [["+entra", &ip.to_string(), "+soy", yo]]);
    }
    /// Quien la alojaba cierra su juego y otra vez puede cualquiera. Con esta cápsula se es anfitrión desde que se abre: a los demás, que
    /// siguen en el suyo, se les dice que antes lo cierren.
    #[track_caller]
    fn cierra(&mut self, quien: usize, pcs: &[Pc]) {
        let t = self[quien].t();
        let demas = (0..pcs.len()).filter(|i| *i != quien);
        for i in std::iter::once(quien).chain(demas) {
            if i != quien {
                self.lee(i, t.cierra_para_alojar);
            }
            pcs[i].cerrar_juegos();
            self.espera(i, "poder alojar", |m| m.donde(t.alojar).is_some());
        }
    }
}

/// A dos les llega a la vez: uno la acepta y queda con la entrada directa, y a la que dijo «Ahora no» no se le insiste.
#[test]
fn la_capsula_de_la_burbuja_se_comparte_con_todos() {
    if lienzo::se_salta() {
        return;
    }
    const DANI: usize = 3;
    let pcs = [(); 4].map(|()| Pc::con_juegos(&[(JUEGO, 7)]));
    let gente = ["Ana", "Beto", "Caro", "Dani"].into_iter();
    let (_mundo, mut m) = Mundo::nuevo("comparte", gente.zip(pcs.clone()).collect());
    let (t, carpeta) = (m[ANA].t(), Carpeta::nueva("comparte-capsula"));
    m.instalar(ANA, &capsula(&carpeta));
    let enlace = m.ana_abre();
    for i in [BETO, CARO] {
        m.entrar(i, &enlace);
    }
    m.en_la_misma_red(3);
    m.ana_elige_el_juego();

    // Sin ella también se puede alojar. A Beto se le avisa que le falta, y se la pide.
    for i in [ANA, BETO, CARO] {
        m.lee(i, t.alojar);
    }
    m.lee(BETO, &t.te_falta_capsula(JUEGO));
    m.tocar(BETO, &t.pedirsela("Ana"));
    let pide = t.me_la_compartes(JUEGO);
    m.espera(ANA, "que Beto se la pida", |m| m.dijeron(&pide));
    m.lee(ANA, &t.te_la_piden("Beto", JUEGO));
    assert!(m[ANA].i.atencion());

    m.tocar(ANA, JUEGO);
    m.lee(ANA, t.nadie_la_tiene);
    for i in [BETO, CARO] {
        m[i].sonidos.clear();
    }
    m.tocar(ANA, t.compartir_con_todos);
    m.lee(ANA, &t.se_la_mande_a_varios("Beto, Caro"));
    let ofrece = t.comparte("Ana", JUEGO);
    for i in [BETO, CARO] {
        m.lee(i, &ofrece);
        assert!(m[i].sonidos.contains(&Sonido::Invitacion));
        assert!(!tiene(&m[i], RALLY) && !directa(&m[i]));
    }

    m.aceptar_la_de_ana(BETO);
    m.tocar(CARO, t.ahora_no);
    m.lee(ANA, &format!("Beto, {}", t.ya_la_tiene));
    m.lee(ANA, &t.se_la_mande("Caro"));
    m.pasar(Duration::from_millis(1500));
    assert!(!m[CARO].dice(&ofrece) && !tiene(&m[CARO], RALLY));

    // Dani entra después, y también le llega.
    m.entrar(DANI, &enlace);
    m.lee(DANI, &ofrece);
    m.lee(ANA, &t.se_la_mande_a_varios("Caro, Dani"));
    m.aceptar_la_de_ana(DANI);
    m.lee(ANA, &format!("Dani, {}", t.ya_la_tiene));
    m.lee(ANA, &t.se_la_mande("Caro"));

    // Caro cambia de idea: la oferta quedó a mano en «Cómo jugar».
    m.tocar(CARO, JUEGO);
    m.lee(CARO, &ofrece);
    m.aceptar_la_de_ana(CARO);
    m.lee(ANA, t.todos_la_tienen);
    m.cerrar_hoja(ANA);

    // La que les llegó sirve: con ella entran a la partida de Ana.
    m.tocar(ANA, t.alojar);
    m.lee(BETO, &t.creando("Ana"));
    pcs[ANA].crear_partida();
    for i in [BETO, CARO, DANI] {
        m.entrar_con(i, ANA, &pcs);
    }
    m.todo_en_calma("con la cápsula de Ana");
    for m in &m.0 {
        m.motor.apagar();
    }
}

/// Aloja un invitado, y con él entra también quien abrió la burbuja. Al terminar, puede cualquiera.
#[test]
fn aloja_el_primero_que_toca_y_los_demas_entran_con_esa_persona() {
    if lienzo::se_salta() {
        return;
    }
    let pcs = [(); 3].map(|()| Pc::con_juegos(&[(JUEGO, 7)]));
    let gente = ["Ana", "Beto", "Caro"].into_iter();
    let (_mundo, mut m) = Mundo::nuevo("aloja", gente.zip(pcs.clone()).collect());
    let (t, carpeta) = (m[ANA].t(), Carpeta::nueva("aloja-capsula"));
    let enlace = m.ana_abre();
    for i in [BETO, CARO] {
        m.entrar(i, &enlace);
    }
    m.en_la_misma_red(3);
    let rally = capsula(&carpeta);
    for i in [ANA, BETO, CARO] {
        m.instalar(i, &rally);
    }
    m.ana_elige_el_juego();

    m.tocar(BETO, t.alojar);
    m.lee(BETO, &t.jugando_a(JUEGO));
    assert_eq!(pcs[BETO].argumentos(), [["+crea", "Beto"]]);
    let (espera, entra) = (t.creando("Beto"), t.entrar_con("Beto"));
    for i in [ANA, CARO] {
        m.lee(i, &espera);
        m.lee(i, &format!("Beto, {}", t.aloja_la_partida));
    }
    // Mientras no crea la partida no hay a dónde entrar, ni se puede alojar otra.
    m.pasar(Duration::from_millis(500));
    for i in [ANA, CARO] {
        assert!(m[i].donde(&espera).is_none() && !m[i].dice(&entra));
        assert!(m[i].donde(t.alojar).is_none());
    }
    pcs[BETO].crear_partida();
    for i in [ANA, CARO] {
        m.entrar_con(i, BETO, &pcs);
    }
    m.cierra(BETO, &pcs);

    // Ana y Caro tocan a la vez: la aloja una sola, y a la otra no se le abre nada.
    let abiertos = || pcs.each_ref().map(|pc| pc.argumentos().len());
    let antes = abiertos();
    let gel = [ANA, CARO].map(|i| (i, m[i].donde(t.alojar).unwrap()));
    for (i, p) in gel {
        m[i].apretar(p, |_| true);
    }
    let quien = m.hasta(BETO, "que alguien aloje", aloja).quien;
    let (gana, pierde) = if quien == m[ANA].yo() {
        (ANA, CARO)
    } else {
        (CARO, ANA)
    };
    let gano = m[gana].quien;
    m.lee(pierde, &t.creando(gano));
    m.lee(gana, &t.jugando_a(JUEGO));
    let mut van = antes;
    van[gana] += 1;
    assert_eq!(abiertos(), van);
    assert_eq!(*pcs[gana].argumentos().last().unwrap(), ["+crea", gano]);
    pcs[gana].crear_partida();
    for i in [pierde, BETO] {
        m.entrar_con(i, gana, &pcs);
    }
    m.cierra(gana, &pcs);
    m.todo_en_calma("después de dos partidas");

    // Si quien la aloja se va de la burbuja, también queda libre.
    m.tocar(BETO, t.alojar);
    m.lee(ANA, &espera);
    m.tocar(BETO, t.salir);
    for i in [ANA, CARO] {
        m.espera(i, "poder alojar", |m| m.donde(t.alojar).is_some());
    }
    for m in &m.0 {
        m.motor.apagar();
    }
}
