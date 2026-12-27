//! Alguien deja de contestar sin despedirse: se nota pronto, y si vuelve no pasó nada.
use super::*;
use comun::api::Camino;

/// Lo que tarda en verse, de punta a punta, antes de que la red dé el enlace por muerto.
const SE_NOTA: Duration = Duration::from_secs(6);

fn camino(n: &Nodo, de: Id) -> Option<Camino> {
    n.miembro(de).map(|m| m.camino)
}

#[test]
fn si_el_anfitrion_se_cae_se_ve_antes_de_seis_segundos() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    sala_de(&[&ana, &beto, &caro]);
    let corte = Instant::now();
    ana.matar();
    for n in [&beto, &caro] {
        n.espera("reconectando, con Ana perdida", |_| {
            n.fase() == Some(Fase::Reconectando) && camino(n, ana.id()) == Some(Camino::Perdido)
        });
        assert!(corte.elapsed() < SE_NOTA, "{:?}", corte.elapsed());
    }
    assert_eq!(camino(&beto, caro.id()), Some(Camino::Directo));
    assert_eq!(camino(&caro, beto.id()), Some(Camino::Directo));
}

#[test]
fn si_un_invitado_se_cae_todos_lo_ven_perdido() {
    let (ana, beto, caro) = (Nodo::nuevo("Ana"), Nodo::nuevo("Beto"), Nodo::nuevo("Caro"));
    sala_de(&[&ana, &beto, &caro]);
    let corte = Instant::now();
    beto.matar();
    for n in [&ana, &caro] {
        n.espera("a Beto perdido", |_| {
            camino(n, beto.id()) == Some(Camino::Perdido)
        });
        assert!(corte.elapsed() < SE_NOTA, "{:?}", corte.elapsed());
        assert_eq!(n.fase(), Some(Fase::Abierta), "la sala sigue");
        assert_eq!(n.hubo(|s| *s == Suceso::Salio(beto.id())), 0);
    }
}

/// Beto está tan ocupado que atiende a Ana cuando el camino directo ya se abrió: de su lado no aparece solo, así que vuelve a llamar él.
#[test]
fn quien_no_vio_el_camino_directo_vuelve_a_llamar() {
    let ana = Nodo::nuevo("Ana");
    let beto = Nodo::con("Beto", |o| o.cable_atiende_tarde = Duration::from_secs(1));
    sala_de(&[&ana, &beto]);
    for n in [&ana, &beto] {
        let se_fue = n.hubo(|s| matches!(s, Suceso::Salio(_) | Suceso::Revento { .. }));
        assert_eq!(se_fue, 0);
    }
}

/// Un Wi-Fi que parpadea: se ve, y vuelve solo, sin que nadie salga ni entre. Y vuelve al camino directo, que se pierde a los 3 s: sin
/// volver a marcar, la partida seguiría hasta un minuto por el puente.
#[test]
fn si_vuelve_antes_del_corte_sigue_donde_estaba() {
    let sin_prisa = |o: &mut Opciones| o.tiempos.sin_anfitrion = Duration::from_secs(60);
    let ana = Nodo::nuevo("Ana");
    let beto = Nodo::con("Beto", sin_prisa);
    sala_de(&[&ana, &beto]);
    let enlaces = || {
        let texto = std::fs::read_to_string(carpeta_del_registro().join("registro.txt")).unwrap();
        let suyo = format!("se cortó el enlace con {}", ana.id().corta());
        texto.matches(&suyo).count()
    };
    // Recién enlazados, la red repasa los caminos por su cuenta: eso taparía que después ya no lo hace.
    thread::sleep(Duration::from_secs(6));
    ana.congelar(Duration::from_secs(7));
    beto.espera("reconectando", |e| {
        e.sala
            .as_ref()
            .is_some_and(|s| s.fase == Fase::Reconectando)
    });
    beto.espera("de vuelta", |_| {
        beto.fase() == Some(Fase::Abierta) && camino(&beto, ana.id()) == Some(Camino::Directo)
    });
    juntos(&[&ana, &beto]);
    thread::sleep(Duration::from_secs(1));
    assert_eq!(beto.fase(), Some(Fase::Abierta));
    assert_eq!(enlaces(), 0, "el enlace no se cortó");
    for n in [&ana, &beto] {
        assert_eq!(
            n.hubo(|s| matches!(s, Suceso::Salio(_) | Suceso::Revento { .. })),
            0
        );
    }
    let ip = |n: &Nodo| n.estado().sala.as_ref().unwrap().mi_ip.unwrap();
    beto.pc
        .programas()
        .mandar(pc::udp(ip(&beto), 9, ip(&ana), PUERTO_JUEGO, b"sigo"));
    let (_, p) = ana.pc.recibir(Duration::from_secs(3)).expect("se juega");
    assert_eq!(pc::carga(&p), b"sigo");
}

/// Quien manda su enlace en cuanto abre la burbuja todavía no está en el directorio.
#[test]
fn se_espera_a_quien_acaba_de_encender() {
    let otro_mundo = MUNDO.0.block_on(Escenario::nuevo());
    let carpeta = Arc::new(Carpeta::nueva("Ana"));
    let ana = Nodo::en(carpeta.clone(), |o| o.puentes = Some(otro_mundo.puentes()));
    ana.bien(Orden::PonerNombre("Ana".into()));
    let enlace = abrir(&ana);
    ana.apagar();

    let beto = Nodo::nuevo("Beto");
    beto.espera("con red", |e| e.red == comun::api::Conexion::Lista);
    beto.bien(Orden::AbrirEnlace(enlace));
    thread::sleep(Duration::from_millis(1500));
    let sala = beto.estado().sala.clone().expect("la sigue buscando");
    assert_eq!(
        sala.nombre_anfitrion, "",
        "todavía no se sabe cómo se llama"
    );
    let ana = Nodo::en(carpeta, |_| {});
    ana.bien(Orden::AbrirSala);
    // La encontró: esta sala ya es otra, y eso solo lo puede contestar ella.
    beto.espera("que Ana conteste", |e| e.problema.is_some());
    assert_eq!(
        beto.estado().problema.as_ref().unwrap().codigo,
        comun::api::Codigo::EnlaceNoSirve
    );
}
