//! Por el faro cuando por ahí llegan antes, sin soltar el camino de siempre.
use super::{pc::udp, *};
use comun::api::Camino;

/// Ana abre la burbuja y Beto espera en el faro de Burbuja, que les queda mejor a los dos. Van directo.
struct Par {
    e: Escenario,
    ana: Nodo,
    beto: Nodo,
}

/// `de_antes`: la Burbuja de Beto no sabe de atajos.
fn par(de_antes: bool) -> Par {
    let (e, donde) = MUNDO.0.block_on(Escenario::con_uno_lejos());
    let [ana, beto] = [("Ana", false), ("Beto", de_antes)].map(|(nombre, de_antes)| {
        Nodo::con(nombre, |o| {
            o.puentes = Some(e.puentes());
            o.distancias = Some(donde.iter().cloned().zip([50, 10]).collect());
            o.sin_atajos = de_antes;
        })
    });
    sala_de(&[&ana, &beto]);
    assert_eq!(beto.donde_espera().as_ref(), Some(&donde[1]));
    Par { e, ana, beto }
}

impl Par {
    /// Cada uno, y con quién va.
    fn los_dos(&self) -> [(&Nodo, &Nodo); 2] {
        [(&self.ana, &self.beto), (&self.beto, &self.ana)]
    }
    /// A los dos les parece que por el camino de siempre tardan eso.
    fn tardan(&self, ms: u64) {
        for (n, con) in self.los_dos() {
            tarda(n, con, ms);
        }
    }
    #[track_caller]
    fn van(&self, por: Por) {
        for (n, con) in self.los_dos() {
            va(n, con, por);
        }
    }
    /// Las veces que alguno se quedó sin camino directo.
    fn sin_directo(&self) -> usize {
        let veces = self.los_dos().map(|(_, con)| {
            let id = con.id().corta();
            en_el_registro(&format!("{id}: a buscar otra vez"))
                + en_el_registro(&format!("se cortó el enlace con {id}"))
        });
        veces.iter().sum()
    }
    /// Los dos se mandan cien paquetes por segundo mientras pasa eso, y el camino directo está vivo todo el rato. Lo que dura todo lo que no le llegó a cada uno.
    #[track_caller]
    fn platicando(&self, que: impl FnOnce()) -> [Duration; 2] {
        let antes = self.sin_directo();
        let lados = self.los_dos().map(|(de, para)| {
            let ip = |n: &Nodo| n.estado().sala.as_ref().unwrap().mi_ip.unwrap();
            (de.pc.programas(), ip(de), ip(para))
        });
        let (cuantos, desde) = (Arc::new(AtomicU32::new(0)), Instant::now());
        let cuenta = cuantos.clone();
        let manda = MUNDO.0.spawn(async move {
            loop {
                let n = cuenta.fetch_add(1, Ordering::Relaxed).to_be_bytes();
                for (de, su_ip, para) in &lados {
                    de.mandar(udp(*su_ip, 9, *para, PUERTO_JUEGO, &n));
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        que();
        manda.abort();
        assert_eq!(self.sin_directo(), antes, "se perdió el camino directo");
        let (duro, cuantos) = (desde.elapsed(), cuantos.load(Ordering::Relaxed));
        self.los_dos().map(|(n, _)| {
            let llegaron = n.pc.todo(Duration::from_secs(1)).len() as u32;
            duro / cuantos * (cuantos - llegaron)
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Por {
    ElFaro,
    DondeSiempre,
}

fn tarda(n: &Nodo, con: &Nodo, ms: u64) {
    let mut lento = n.lento_con.lock().unwrap();
    lento.insert(con.id(), Duration::from_millis(ms));
}

/// Espera a que lo que manda vaya por ahí.
#[track_caller]
fn va(n: &Nodo, con: &Nodo, por: Por) {
    n.espera(&format!("{por:?}"), |_| {
        let Some(m) = n.miembro(con.id()) else {
            return false;
        };
        match por {
            Por::ElFaro => m.camino == Camino::Puente && m.puente_mas_rapido,
            Por::DondeSiempre => m.camino == Camino::Directo && !m.puente_mas_rapido,
        }
    });
}

/// Cuántas veces dice eso el registro.
fn en_el_registro(que: &str) -> usize {
    let texto = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
    texto.matches(que).count()
}

#[test]
fn si_por_el_faro_llegan_antes_van_por_ahi_y_nadie_lo_nota() {
    let p = par(false);
    let perdido = p.platicando(|| {
        p.tardan(300);
        p.van(Por::ElFaro);
        // Con la lista nueva, a quien la recibe solo le pueden llamar los que dice: también por el segundo cable.
        p.ana.bien(Orden::PonerNombre("Anita".into()));
        p.beto.espera("la lista nueva", |_| {
            p.beto.miembro(p.ana.id()).unwrap().nombre == "Anita"
        });
        thread::sleep(Duration::from_secs(2));
        p.van(Por::ElFaro);
        for (n, con) in p.los_dos() {
            n.espera("ver que juegan", |_| {
                n.miembro(con.id()).unwrap().trafico > 0.0
            });
        }
        p.tardan(0);
        p.van(Por::DondeSiempre);
    });
    assert_eq!(perdido, [Duration::ZERO; 2]);
}

/// Uno por el faro y el otro directo pueden tardar más que los dos por cualquiera de los lados. Lo abrió Ana, y a Beto nunca le parece que convenga.
#[test]
fn quien_lo_abrio_decide_por_los_dos() {
    let p = par(false);
    let perdido = p.platicando(|| {
        tarda(&p.ana, &p.beto, 300);
        p.van(Por::ElFaro);
        thread::sleep(Duration::from_secs(9));
        p.van(Por::ElFaro);
        tarda(&p.beto, &p.ana, 300);
        tarda(&p.ana, &p.beto, 0);
        p.van(Por::DondeSiempre);
    });
    assert_eq!(perdido, [Duration::ZERO; 2]);
}

/// Un camino directo que muere también tarda unos tres segundos en notarse.
#[test]
fn si_el_faro_se_apaga_vuelven_solos() {
    let p = par(false);
    p.tardan(300);
    p.van(Por::ElFaro);
    let callado = p.platicando(|| {
        MUNDO.0.block_on(p.e.apagar_el_de_lejos());
        p.van(Por::DondeSiempre);
    });
    println!("sin llegar nada: {callado:?}");
    for d in callado {
        let iban_por_ahi = d > Duration::from_millis(200);
        assert!(iban_por_ahi && d < Duration::from_secs(4), "{callado:?}");
    }
}

#[test]
fn con_una_burbuja_de_antes_es_como_siempre() {
    let p = par(true);
    let perdido = p.platicando(|| {
        p.tardan(300);
        thread::sleep(Duration::from_secs(12));
        p.van(Por::DondeSiempre);
    });
    assert_eq!(perdido, [Duration::ZERO; 2]);
    let intentos = format!("{}: quizá se llegue antes", p.beto.id().corta());
    assert_eq!(en_el_registro(&intentos), 1, "no se insiste");
}

/// Cada pareja por su cuenta, y quien se va y vuelve enseguida empieza de nuevo sin estorbarles a los demás.
#[test]
fn entre_tres_y_quien_se_va_vuelve_a_ir_por_ahi() {
    let (e, donde) = MUNDO.0.block_on(Escenario::con_uno_lejos());
    let [ana, beto, caro] = ["Ana", "Beto", "Caro"].map(|nombre| {
        Nodo::con(nombre, |o| {
            o.puentes = Some(e.puentes());
            o.distancias = Some(donde.iter().cloned().zip([50, 10]).collect());
        })
    });
    let todos = [&ana, &beto, &caro];
    let enlace = sala_de(&todos);
    let por_el_faro = |quienes: &[&Nodo]| {
        let parejas = (quienes.iter()).flat_map(|a| quienes.iter().map(move |b| (*a, *b)));
        for (a, b) in parejas.filter(|(a, b)| a.id() != b.id()) {
            tarda(a, b, 300);
            va(a, b, Por::ElFaro);
        }
    };
    por_el_faro(&todos);
    for se_va in [&caro, &beto] {
        se_va.bien(Orden::Salir);
        ana.espera("ver que se fue", |_| ana.miembro(se_va.id()).is_none());
        let quedan = todos.into_iter().filter(|n| n.id() != se_va.id());
        por_el_faro(&quedan.collect::<Vec<_>>());
        se_va.bien(Orden::AbrirEnlace(enlace.clone()));
        por_el_faro(&todos);
    }
}
