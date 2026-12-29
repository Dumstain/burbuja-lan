//! La aplicación entera sin ventana: varias personas, cada una con la interfaz real sobre el motor real, unidas dentro de
//! esta PC. Todo se hace tocando, como lo haría una mano; el estado del motor solo se mira.
mod mesa;
mod partida;
mod pc;
mod soltadas;

use super::*;
use comun::api::{Fase, Presencia};
use eframe::egui::{Key, Pos2};
use mesa::{Carpeta, Mesa};
use pc::Pc;
use std::{
    ops::{Index, IndexMut},
    time::{Duration, Instant},
};

/// Larga: las cuentas de los números hacen fila en todo el proceso, y aquí hay muchas personas a la vez.
const PACIENCIA: Duration = Duration::from_secs(45);

const ANA: usize = 0;
const BETO: usize = 1;
const CARO: usize = 2;

/// Todas las ventanas siguen vivas mientras se espera a una.
struct Mesas(Vec<Mesa>);
impl Index<usize> for Mesas {
    type Output = Mesa;
    fn index(&self, i: usize) -> &Mesa {
        &self.0[i]
    }
}
impl IndexMut<usize> for Mesas {
    fn index_mut(&mut self, i: usize) -> &mut Mesa {
        &mut self.0[i]
    }
}

impl Mesas {
    fn vuelta(&mut self) {
        for m in &mut self.0 {
            m.cuadro(vec![]);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    fn pasar(&mut self, rato: Duration) {
        let desde = Instant::now();
        while desde.elapsed() < rato {
            self.vuelta();
        }
    }
    #[track_caller]
    fn hasta<T>(&mut self, i: usize, que: &str, mira: impl Fn(&Mesa) -> Option<T>) -> T {
        let desde = Instant::now();
        loop {
            if let Some(t) = mira(&self[i]) {
                return t;
            }
            let m = &self[i];
            assert!(
                desde.elapsed() < PACIENCIA,
                "{}: nunca pasó «{que}». Hoja {:?}, se lee {:?}\n{:#?}",
                m.quien,
                m.hoja(),
                m.nombres(),
                m.estado()
            );
            self.vuelta();
        }
    }
    #[track_caller]
    fn espera(&mut self, i: usize, que: &str, mira: impl Fn(&Mesa) -> bool) {
        self.hasta(i, que, |m| mira(m).then_some(()));
    }
    /// Espera a que se pueda tocar, a que deje de moverse, y lo toca.
    #[track_caller]
    fn tocar_en(&mut self, i: usize, que: &str, donde: impl Fn(&Mesa) -> Option<Pos2>) {
        let desde = Instant::now();
        let mut conto = false;
        while !conto {
            let (mut antes, mut quieto) = (None, 0);
            while quieto < 3 {
                assert!(desde.elapsed() < PACIENCIA, "«{que}» no se está quieto");
                let p = self.hasta(i, &format!("poder tocar «{que}»"), &donde);
                quieto = if antes == Some(p) { quieto + 1 } else { 0 };
                antes = Some(p);
                self.vuelta();
            }
            // Si la tarjeta creció justo entonces porque ya se supo el número, hay que volver a leerla y tocar otra vez.
            conto = antes.is_some_and(|p| self[i].apretar(p, |m| donde(m).is_some()));
        }
        self.pasar(Duration::from_millis(60));
    }
    #[track_caller]
    fn tocar(&mut self, i: usize, nombre: &str) {
        self.tocar_en(i, nombre, |m| m.donde(nombre));
    }
    /// Llega un enlace de fuera. Recién salida, la pregunta no acepta toques: pudieron ir a otra cosa.
    #[track_caller]
    fn llega_enlace(&mut self, i: usize, enlace: String) {
        self[i].i.enlace_de_fuera(enlace);
        self.espera(i, "la pregunta", |m| m.hoja() == Some(Hoja::EnlaceDeFuera));
        self.pasar(Duration::from_millis(700));
    }
    /// Ana abre su primera burbuja. Devuelve el enlace para entrar.
    #[track_caller]
    fn ana_abre(&mut self) -> String {
        let t = self[ANA].t();
        self.tocar(ANA, t.abrir_burbuja);
        self.tocar(ANA, t.entendido);
        self.lee(ANA, t.sala_lista);
        self.tocar(ANA, t.invitar);
        let enlace = self.copiar(ANA, t.copiar_invitacion);
        self.cerrar_hoja(ANA);
        enlace
    }
    /// Entra con ese enlace a su primera burbuja.
    #[track_caller]
    fn entrar(&mut self, i: usize, enlace: &str) {
        let t = self[i].t();
        self.llega_enlace(i, enlace.into());
        self.tocar(i, t.entrar);
        self.tocar(i, t.entendido);
    }
    /// Toca un botón que copia y devuelve lo copiado.
    #[track_caller]
    fn copiar(&mut self, i: usize, nombre: &str) -> String {
        self[i].copiado.clear();
        self.tocar(i, nombre);
        assert!(!self[i].copiado.is_empty(), "«{nombre}» no copió nada");
        self[i].copiado.clone()
    }
    #[track_caller]
    fn lee(&mut self, i: usize, texto: &str) {
        self.espera(i, &format!("leer «{texto}»"), |m| m.dice(texto));
    }
    #[track_caller]
    fn sin_hoja(&mut self, i: usize) {
        self.espera(i, "que se cierre la hoja", |m| m.hoja().is_none());
    }
    #[track_caller]
    fn cerrar_hoja(&mut self, i: usize) {
        self[i].tecla(Key::Escape);
        self.sin_hoja(i);
    }
    #[track_caller]
    fn en_la_misma_red(&mut self, cuantos: usize) {
        for i in 0..cuantos {
            self.espera(i, "estar con todos en la misma red", |m| {
                m.estado().sala.as_ref().is_some_and(|s| {
                    s.fase == Fase::Abierta
                        && s.gente.len() == cuantos - 1
                        && s.gente.iter().all(|m| m.con_tarjeta)
                })
            });
            let dice = self[i].t().misma_red;
            self.lee(i, dice);
        }
    }
    /// En todo este rato nadie vio un error ni se le quedó una hoja encima.
    #[track_caller]
    fn todo_en_calma(&mut self, cuando: &str) {
        self.pasar(Duration::from_millis(150));
        for m in &self.0 {
            assert_eq!(m.hoja(), None, "{} {cuando}", m.quien);
            assert!(m.estado().problema.is_none(), "{} {cuando}", m.quien);
            assert!(
                !m.sonidos.contains(&Sonido::Error),
                "{} {cuando}: {:?}",
                m.quien,
                m.nombres()
            );
        }
    }
}

/// Con la partida que empieza alguien llegan dos sucesos, y suena uno.
fn empieza(s: &Sonido) -> bool {
    matches!(s, Sonido::Jugar | Sonido::Invitacion)
}

/// Un internet de esta PC y una carpeta para cada quien.
struct Mundo {
    _correo: tokio::runtime::Runtime,
    _internet: red::Escenario,
    puentes: red::Puentes,
    lienzo: lienzo::Lienzo,
    gente: Vec<(&'static str, Carpeta, Pc)>,
}
impl Mundo {
    fn nuevo(prueba: &str, gente: Vec<(&'static str, Pc)>) -> (Mundo, Mesas) {
        let correo = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let internet = correo.block_on(red::Escenario::nuevo());
        let con_carpeta = |(quien, pc)| (quien, Carpeta::nueva(&format!("{prueba}-{quien}")), pc);
        let mundo = Mundo {
            puentes: internet.puentes(),
            _internet: internet,
            _correo: correo,
            lienzo: lienzo::Lienzo::nuevo(8, 8).unwrap(),
            gente: gente.into_iter().map(con_carpeta).collect(),
        };
        let mut m = Mesas((0..mundo.gente.len()).map(|i| mundo.sentar(i)).collect());
        for i in 0..mundo.gente.len() {
            let nombre = mundo.gente[i].0;
            m[i].llenar("nacer-nombre", nombre);
            let casa = m[i].t().abrir_burbuja;
            m.lee(i, casa);
            assert_eq!(m[i].estado().yo.nombre, nombre);
        }
        (mundo, m)
    }
    fn sentar(&self, i: usize) -> Mesa {
        let (quien, carpeta, pc) = &self.gente[i];
        Mesa::sentar(quien, carpeta, pc, &self.puentes, self.lienzo.gl())
    }
}

#[test]
fn tres_personas_de_principio_a_fin() {
    if lienzo::se_salta() {
        return;
    }
    // Caro tiene el juego de Ana; Beto lo tiene con otro nombre y sin nada que lo delate.
    let pcs = [
        Pc::con_juegos(&[("Rally de Arena", 7), ("Isla Perdida", 8)]),
        Pc::con_juegos(&[("RA2 Portable", 99)]),
        Pc::con_juegos(&[("Rally de Arena", 7)]),
    ];
    let [a, b, c] = pcs.clone();
    let (mundo, mut m) = Mundo::nuevo("bien", vec![("Ana", a), ("Beto", b), ("Caro", c)]);
    let t = m[ANA].t();

    let [ana, beto, caro] = [ANA, BETO, CARO].map(|i| m[i].yo());

    // Ana agrega a Beto con el número que él copió.
    m.tocar(BETO, t.agregar);
    m.espera(BETO, "tener su número", |m| {
        !m.estado().yo.numero.is_empty()
    });
    let numero = m.copiar(BETO, t.copiar_numero);
    assert_eq!(numero.len(), 16, "{numero}");
    m.cerrar_hoja(BETO);
    m.tocar(ANA, t.agregar);
    m[ANA].llenar("agregar-campo", &numero);
    m.espera(ANA, "que quede enviada", |m| m.estado().enviadas.len() == 1);
    m.lee(BETO, &t.quiere_agregarte("Ana"));
    m.tocar(BETO, t.aceptar);
    m.espera(ANA, "ser amigos", |m| m.estado().amigos.len() == 1);
    assert!(m[ANA].estado().enviadas.is_empty());

    // Caro abre en el sistema el enlace de Ana.
    let enlace = m.copiar(ANA, t.copiar_enlace);
    m.cerrar_hoja(ANA);
    m.llega_enlace(CARO, enlace);
    m.tocar(CARO, t.agregar);
    m.lee(ANA, &t.quiere_agregarte("Caro"));
    m.tocar(ANA, t.aceptar);
    for i in [ANA, BETO, CARO] {
        m.espera(i, "ver despiertos a sus amigos", |m| {
            let e = m.estado();
            !e.amigos.is_empty()
                && e.amigos
                    .iter()
                    .all(|a| a.presencia == Presencia::Despierto && a.numero.len() == 16)
        });
    }
    assert_eq!(m[ANA].estado().amigos.len(), 2);
    assert!(m[ANA].sonidos.contains(&Sonido::Invitacion));
    m.todo_en_calma("al hacerse amigos");

    // La primera burbuja espera a que lea el aviso.
    m.tocar(ANA, t.abrir_burbuja);
    assert_eq!(m[ANA].hoja(), Some(Hoja::AntesDeEmpezar));
    m.tocar(ANA, t.entendido);
    m.lee(ANA, t.sala_lista);
    m.sin_hoja(ANA);

    // Invita a Beto, que entra desde la tarjeta.
    m.tocar(ANA, t.invitar);
    m.tocar_en(ANA, "invitar a Beto", |m| m.donde_junto("Beto", t.invitar));
    m.espera(ANA, "invitado", |m| {
        m.estado().sala.as_ref().unwrap().invitados == [beto]
    });
    // Se queda abierta, para invitar a más.
    assert_eq!(m[ANA].hoja(), Some(Hoja::Invitar));
    m.cerrar_hoja(ANA);
    m.lee(BETO, &t.te_invita("Ana"));
    m.tocar(BETO, t.entrar);
    m.tocar(BETO, t.entendido);
    m.en_la_misma_red(2);

    // Caro toca y Ana le abre.
    m.espera(CARO, "ver la burbuja abierta", |m| {
        matches!(m.estado().amigos[0].presencia, Presencia::Anfitrion { .. })
    });
    m.lee(CARO, &t.burbuja_abierta("Ana"));
    m.tocar(CARO, "Ana");
    m.tocar(CARO, t.pedir_entrar);
    m.tocar(CARO, t.entendido);
    m.lee(CARO, &t.tocaste("Ana"));
    m.lee(ANA, &t.quiere_entrar("Caro"));
    assert!(m[ANA].i.atencion());
    m.tocar(ANA, t.dejar_pasar);
    m.en_la_misma_red(3);
    m.todo_en_calma("con los tres dentro");

    // Caro se sale, y vuelve con el enlace de la burbuja.
    m.tocar(CARO, t.salir);
    m.lee(CARO, t.abrir_burbuja);
    m.espera(ANA, "que Caro se vaya", |m| {
        m.estado().sala.as_ref().unwrap().gente.len() == 1
    });
    m.tocar(ANA, t.invitar);
    let enlace = m.copiar(ANA, t.copiar_invitacion);
    m.cerrar_hoja(ANA);
    m.llega_enlace(CARO, enlace);
    m.tocar(CARO, t.entrar);
    m.en_la_misma_red(3);
    m.todo_en_calma("al volver con el enlace");
    assert!(!m[CARO].dice(t.reventada), "salir yo no es noticia");

    // El juego: Caro lo tiene, Beto dice cuál es el suyo.
    m.tocar(ANA, t.elegir_juego);
    m.tocar(ANA, "Rally de Arena");
    m.lee(ANA, t.alojar);
    m.lee(CARO, t.estoy_listo);
    m.tocar(BETO, &t.donde_esta("Rally de Arena"));
    m.tocar(BETO, "RA2 Portable");
    m.sin_hoja(BETO);
    for i in [BETO, CARO] {
        m.tocar(i, t.estoy_listo);
        m.espera(i, "quedar listo", |m| {
            m.estado().sala.as_ref().unwrap().listo
        });
    }
    for quien in ["Beto", "Caro"] {
        m.lee(ANA, &format!("{quien}, {}", t.listo));
    }
    m[BETO].sonidos.clear();
    m[CARO].sonidos.clear();
    m.tocar(ANA, t.alojar);
    for i in [BETO, CARO] {
        m.espera(i, "que avise", |m| m.sonidos.iter().any(empieza));
        m.tocar(i, &t.abrir_juego("Rally de Arena"));
    }
    for (i, pc) in pcs.iter().enumerate() {
        m.espera(i, "ver abierto su juego", |m| m.i.jugando());
        assert_eq!(pc.abiertos(), 1);
    }
    m.espera(ANA, "ver jugar a todos", |m| {
        let e = m.estado();
        e.sala.as_ref().unwrap().gente.iter().all(|m| m.jugando)
    });
    for pc in &pcs {
        pc.cerrar_juegos();
    }
    m.espera(ANA, "que se cierre", |m| !m.i.jugando());

    // Decir algo.
    m[CARO].tecla(Key::Enter);
    m[CARO].escribir("  hola a todos ");
    m[CARO].tecla(Key::Enter);
    for i in [ANA, BETO, CARO] {
        m.espera(i, "oírla", |m| m.dijeron("hola a todos"));
    }

    // El Escudo: se ve a qué se llega, se cierra con un toque, y el saludo llega a todos.
    m.tocar(ANA, t.escudo);
    let puerta = "Rally, 27015 (UDP)";
    let abierta = |m: &Mesa| {
        let e = m.estado();
        let puertas = &e.sala.as_ref().unwrap().escudo.puertas;
        puertas
            .iter()
            .find(|p| p.puerto == 27015)
            .map(|p| p.abierta)
    };
    m.espera(ANA, "la puerta del juego", |m| abierta(m) == Some(true));
    m.tocar(ANA, puerta);
    m.espera(ANA, "cerrarla", |m| abierta(m) == Some(false));
    m.tocar(ANA, t.probar_red);
    let oyeron = ["Beto, Caro", "Caro, Beto"].map(|n| t.te_oyeron(n));
    m.espera(ANA, "que la oigan", |m| oyeron.iter().any(|o| m.dice(o)));
    m.cerrar_hoja(ANA);
    m.todo_en_calma("después de jugar");

    // Sacar a Caro: a ella se le dice, y no se le cierra nada más.
    m.tocar(ANA, "Caro");
    assert_eq!(m[ANA].hoja(), Some(Hoja::Persona(caro)));
    m.tocar(ANA, t.sacar);
    m.sin_hoja(ANA);
    let dice = t.problema(&Problema::con(Codigo::TeSacaron, "Ana"));
    m.lee(CARO, &dice);
    m.lee(CARO, t.abrir_burbuja);
    assert!(m[CARO].estado().sala.is_none());
    m.en_la_misma_red(2);

    // Beto se va con una hoja abierta; Ana cierra la suya.
    m.tocar(BETO, t.escudo);
    m.cerrar_hoja(BETO);
    m.tocar(BETO, t.salir);
    m.lee(ANA, t.sala_lista);
    m.tocar(ANA, t.salir);
    m.lee(ANA, t.abrir_burbuja);
    m.espera(ANA, "quitar la tarjeta", |_| {
        pcs.iter().all(|pc| !pc.con_tarjeta())
    });

    // Ana cierra Burbuja y la vuelve a abrir: ahí está todo, y se puede entrar otra vez.
    m[ANA].motor.apagar();
    m.espera(BETO, "que Ana duerma", |m| {
        m.estado().amigos[0].presencia == Presencia::Dormido
    });
    m.0[ANA] = mundo.sentar(ANA);
    assert_eq!(m[ANA].yo(), ana);
    let e = m[ANA].estado();
    assert!(e.yo.nacido && e.amigos.len() == 2 && e.ajustes.leyo_confianza);
    assert!(e.amigos.iter().all(|a| a.numero.len() == 16));
    m.lee(ANA, t.abrir_burbuja);
    m.espera(ANA, "ver a sus amigos", |m| {
        let e = m.estado();
        e.amigos.iter().all(|a| a.presencia != Presencia::Dormido)
    });
    m.tocar(ANA, t.abrir_burbuja);
    m.lee(BETO, &t.burbuja_abierta("Ana"));
    m.tocar(BETO, "Ana");
    m.tocar(BETO, t.pedir_entrar);
    m.lee(ANA, &t.quiere_entrar("Beto"));
    m.tocar(ANA, t.dejar_pasar);
    m.en_la_misma_red(2);

    // Ana cierra Burbuja sin salir antes: a Beto se le dice.
    m[ANA].motor.apagar();
    let dice = t.problema(&Problema::con(Codigo::SalaCerrada, "Ana"));
    m.lee(BETO, &dice);
    m.lee(BETO, t.abrir_burbuja);
    for m in &m.0 {
        m.motor.apagar();
    }
}

/// Los dos abren el juego desde Steam, como siempre, y Burbuja lo nota sin que toquen nada.
#[test]
fn el_juego_se_abre_por_fuera() {
    if lienzo::se_salta() {
        return;
    }
    const JUEGO: &str = "Rally de Arena";
    let pcs = [(); 2].map(|()| Pc::con_juegos(&[(JUEGO, 7)]));
    let [a, b] = pcs.clone();
    let (_mundo, mut m) = Mundo::nuevo("fuera", vec![("Ana", a), ("Beto", b)]);
    let t = m[ANA].t();
    let enlace = m.ana_abre();
    m.entrar(BETO, &enlace);
    m.en_la_misma_red(2);
    m.tocar(ANA, t.elegir_juego);
    m.tocar(ANA, JUEGO);
    m.lee(BETO, t.estoy_listo);
    let beto_listo = format!("Beto, {}", t.listo);

    // Beto se adelanta: para Ana ya está listo, y él todavía puede alojar.
    pcs[BETO].abrir_por_fuera(7);
    m.espera(BETO, "poder alojar con su juego abierto", |m| {
        m.i.jugando() && m.donde(t.alojar).is_some() && !m.dice(t.estoy_listo)
    });
    m.lee(ANA, t.alojar);
    m.lee(ANA, &beto_listo);
    pcs[BETO].cerrar_juegos();
    m.lee(BETO, t.estoy_listo);
    m.espera(ANA, "que Beto ya no esté listo", |m| !m.dice(&beto_listo));

    // Ana lo abre: a Beto le avisa como siempre.
    m[BETO].sonidos.clear();
    pcs[ANA].abrir_por_fuera(7);
    m.lee(ANA, &t.jugando_a(JUEGO));
    m.lee(BETO, &t.abrir_juego(JUEGO));
    assert!(m[BETO].sonidos.iter().any(empieza));
    pcs[BETO].abrir_por_fuera(7);
    m.lee(BETO, &t.jugando_a(JUEGO));
    m.todo_en_calma("con el juego abierto por fuera");
    m.lee(BETO, &t.la_partida_es_de("Ana"));
    pcs[ANA].cerrar_juegos();
    m.lee(ANA, t.alojar);
    m.lee(ANA, &beto_listo);
    // La siguiente la aloja Beto, que sigue en el suyo: no se le abre otro.
    m.tocar(BETO, t.alojar);
    m.lee(BETO, &t.jugando_a(JUEGO));
    m.lee(ANA, &t.abrir_juego(JUEGO));
    assert!(pcs[BETO].argumentos().is_empty());
    for m in &m.0 {
        m.motor.apagar();
    }
}

/// Cuando alguien dice que no, se arrepiente o le falla algo.
#[test]
fn cuando_algo_sale_mal() {
    if lienzo::se_salta() {
        return;
    }
    let pcs = [Pc::default(), Pc::default()];
    let [a, b] = pcs.clone();
    let (_mundo, mut m) = Mundo::nuevo("mal", vec![("Ana", a), ("Beto", b)]);
    let t = m[ANA].t();
    let nadie = |m: &Mesa| m.estado().sala.as_ref().is_some_and(|s| s.gente.is_empty());

    // Un enlace de amistad que se rechaza deja a Beto esperando, y a Ana sin nada pendiente.
    let enlace = m[ANA].estado().yo.enlace.clone();
    m.tocar(BETO, t.agregar);
    m[BETO].llenar("agregar-campo", &enlace);
    m.tocar(ANA, t.ahora_no);
    m.espera(ANA, "olvidarla", |m| m.estado().solicitudes.is_empty());
    m.espera(BETO, "que siga enviada", |m| m.estado().enviadas.len() == 1);
    // Si Ana lo agrega a él, ya son amigos: él lo había pedido.
    let enlace = m[BETO].estado().yo.enlace.clone();
    m.llega_enlace(ANA, enlace);
    m.tocar(ANA, t.agregar);
    for i in [ANA, BETO] {
        m.espera(i, "ser amigos", |m| {
            let e = m.estado();
            e.amigos.len() == 1 && e.amigos[0].presencia == Presencia::Despierto
        });
    }
    m.cerrar_hoja(BETO);

    // La persona dice que no a la ventana de permiso: sala sin tarjeta, y un botón para volver a intentar.
    pcs[ANA].negar_permiso();
    m.tocar(ANA, t.abrir_burbuja);
    m.tocar(ANA, t.entendido);
    m.lee(ANA, t.activar_red);
    m.lee(ANA, t.no_se_ven);
    m.tocar(ANA, t.activar_red);
    m.lee(ANA, t.sala_lista);

    // Beto toca y Ana no lo deja; toca otra vez y se arrepiente.
    m.lee(BETO, &t.burbuja_abierta("Ana"));
    m.tocar(BETO, "Ana");
    m.tocar(BETO, t.pedir_entrar);
    m.tocar(BETO, t.entendido);
    m.lee(ANA, &t.quiere_entrar("Beto"));
    m.tocar(ANA, t.ahora_no);
    let dice = t.problema(&Problema::con(Codigo::NoTeDejaronPasar, "Ana"));
    m.lee(BETO, &dice);
    m.lee(BETO, t.abrir_burbuja);
    m.tocar(BETO, "Ana");
    m.tocar(BETO, t.pedir_entrar);
    m.lee(ANA, &t.quiere_entrar("Beto"));
    m.tocar(BETO, t.salir);
    m.espera(ANA, "que deje de tocar", |m| {
        m.estado().sala.as_ref().unwrap().tocando.is_empty() && !m.dice(&t.quiere_entrar("Beto"))
    });
    assert!(nadie(&m[ANA]));

    // Beto está en su propia burbuja cuando lo invitan: al aceptar deja la suya.
    m.tocar(BETO, t.abrir_burbuja);
    m.lee(BETO, t.sala_lista);
    m.tocar(ANA, "Beto");
    m.tocar(ANA, t.invitar_a_mi_burbuja);
    m.lee(BETO, &t.te_invita("Ana"));
    m.tocar(BETO, t.entrar);
    m.lee(BETO, t.se_cerrara_tu_burbuja);
    assert!(m[BETO].estado().sala.as_ref().unwrap().soy_anfitrion);
    m.tocar(BETO, t.entrar);
    m.en_la_misma_red(2);

    // Ana cierra la burbuja mientras Beto mira el Escudo: su hoja se cierra y se le dice por qué.
    m.tocar(BETO, t.escudo);
    assert_eq!(m[BETO].hoja(), Some(Hoja::Escudo));
    m.tocar(ANA, t.salir);
    m.lee(ANA, &t.se_queda_sin_burbuja("Beto"));
    m.pasar(Duration::from_millis(700));
    m.tocar(ANA, t.cerrar_mi_burbuja);
    m.sin_hoja(BETO);
    let dice = t.problema(&Problema::con(Codigo::SalaCerrada, "Ana"));
    m.lee(BETO, &dice);
    // Un problema se dice una vez y se olvida solo.
    let veces = m[BETO].sonidos.iter().filter(|s| **s == Sonido::Error);
    assert!(veces.count() <= 2, "{:?}", m[BETO].sonidos);
    m.espera(BETO, "que se olvide", |m| m.estado().problema.is_none());

    // Con el enlace de una burbuja que ya se cerró no se entra a ningún lado.
    let ana = m[ANA].yo();
    let viejo = comun::enlace::de_burbuja(
        &ana,
        &[7; 16],
        "Ana",
        &Default::default(),
        comun::api::Idioma::Es,
    );
    m.llega_enlace(BETO, viejo);
    m.tocar(BETO, t.entrar);
    m.lee(BETO, &dice);
    m.lee(BETO, t.abrir_burbuja);

    // Quitar a un amigo se pregunta, y del otro lado se ve dormido.
    m.tocar(ANA, "Beto");
    m.tocar(ANA, t.quitar_amigo);
    assert_eq!(m[ANA].estado().amigos.len(), 1);
    m.pasar(Duration::from_millis(700));
    m.tocar(ANA, t.quitar);
    m.sin_hoja(ANA);
    m.espera(ANA, "quitarlo", |m| m.estado().amigos.is_empty());
    m.espera(BETO, "ver dormida a Ana", |m| {
        m.estado().amigos[0].presencia == Presencia::Dormido
    });
    for m in &m.0 {
        m.motor.apagar();
    }
}
