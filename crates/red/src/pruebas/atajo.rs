//! El segundo cable: solo va por el puente donde espera la otra persona, y al primero no lo toca.
use super::{
    cable::{enlazar, hasta_ir_directos},
    nuestro::de_n0,
    retraso::{abrir, con_el_nuestro_lento},
    *,
};
use comun::api::Camino;

#[tokio::test(flavor = "multi_thread")]
async fn va_por_el_faro_y_el_primero_sigue_directo() {
    // De cada quien al puente: entre los dos, ida y vuelta, son cuatro.
    let tramo = Duration::from_millis(40);
    let (e, lento, _apagar) = con_el_nuestro_lento(move |_| tramo).await;
    let (a, b) = (abrir(&e, Some(&lento)).await, abrir(&e, Some(&lento)).await);
    let (ea, eb) = hasta_ir_directos(async || enlazar(&a, &b).await).await;
    let suyas = b.senas().await.unwrap();

    let a2 = Cable::por_su_puente(e.puentes(), &suyas).await.unwrap();
    a2.permitir(&suyas);
    let r = pronto(a2.llamar(&suyas)).await;
    assert_eq!(r.err(), Some(Error::NoPermitido), "todavía no lo anuncia");
    b.permitir_otra(a2.id());
    let (f, g) = pronto(async { tokio::join!(a2.llamar(&suyas), b.contestar()) }).await;
    let (f, g) = (f.unwrap(), g.unwrap());
    assert_eq!((f.id(), g.id()), (b.id(), a2.id()));

    // Por el primero ya no va nada durante el doble de lo que tarda en morir un camino callado, y sigue directo.
    for n in 0..100u8 {
        assert!(f.mandar_paquete(0, false, &[n]) && g.mandar_paquete(0, false, &[n]));
        for l in [&f, &g] {
            assert_eq!(pronto(l.recibir_paquete()).await.unwrap().datos[..], [n]);
        }
    }
    let caminos = [&ea, &eb, &f, &g].map(|e| e.vista().camino);
    let (directo, puente) = (Camino::Directo, Camino::Puente);
    assert_eq!(caminos, [directo, directo, puente, puente]);

    // Lo que se tarda por el faro se sabe desde el primero, antes de abrir el segundo. También del lado de quien contestó.
    let mias = a.senas().await.unwrap();
    for (primero, segundo, otras) in [(&ea, &f, &suyas), (&eb, &g, &mias)] {
        hasta("lo que se calcula se parece a lo que tarda", async || {
            segundo.latir();
            let [directo, faro] = [primero, segundo].map(|e| e.vista().ida_y_vuelta.unwrap());
            let calculado = primero.por_el_faro(&e.puentes(), otras, directo);
            calculado.is_some_and(|c| faro >= tramo * 4 && c.abs_diff(faro) < faro / 8)
        })
        .await;
    }
    // Con quien espera en uno prestado no se compara.
    let c = abrir(&e, Some(&de_n0(&e))).await;
    let (ec, _fc) = hasta_ir_directos(async || enlazar(&a, &c).await).await;
    let suyas = c.senas().await.unwrap();
    assert_eq!(ec.por_el_faro(&e.puentes(), &suyas, tramo), None);

    b.quitar(a2.id());
    pronto(f.terminado()).await;
    assert!(!g.mandar_paquete(0, false, &[1]), "se sabe en el acto");
    assert_eq!(ea.vista().camino, directo);
}

/// Beto le manda sin parar y Ana solo oye. Lo que mide Ana tiene que seguir al puente cuando mejora.
#[tokio::test(flavor = "multi_thread")]
async fn quien_solo_oye_no_se_queda_con_la_medida_vieja() {
    let tarda = |lleva: Duration| match lleva < Duration::from_secs(4) {
        true => Duration::from_millis(80),
        false => Duration::from_millis(5),
    };
    let (e, lento, _apagar) = con_el_nuestro_lento(tarda).await;
    let b = abrir(&e, Some(&lento)).await;
    let suyas = b.senas().await.unwrap();
    let a = Cable::por_su_puente(e.puentes(), &suyas).await.unwrap();
    a.permitir(&suyas);
    b.permitir_otra(a.id());
    let (f, g) = pronto(async { tokio::join!(a.llamar(&suyas), b.contestar()) }).await;
    let (f, g) = (f.unwrap(), g.unwrap());
    let mide = || f.vista().ida_y_vuelta.unwrap();
    assert!(mide() > Duration::from_millis(200));
    let manda = async {
        loop {
            g.mandar_paquete(0, false, b"hola");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let baja = hasta("nota que el puente mejoró", async || {
        f.latir();
        mide() < Duration::from_millis(100)
    });
    tokio::select! { () = manda => {}, () = baja => {} }
}

/// Los de n0 son prestados.
#[test]
fn solo_compiten_los_de_burbuja_y_el_propio() {
    let propio = Puentes::de_ajuste(Some("https://mio.org")).unwrap();
    for (u, publicos, con_propio) in [
        ("https://mx1.faros.burbujalan.com./", true, false),
        ("https://otro9.faros.burbujalan.com/", true, false),
        ("https://usw1-1.relay.n0.iroh.link./", false, false),
        ("https://mx1.faros.burbujalan.com.malo.org/", false, false),
        ("https://mio.org/", false, true),
    ] {
        let u = u.parse().unwrap();
        assert_eq!(Puentes::Publicos.compite(&u), publicos, "{u}");
        assert_eq!(propio.compite(&u), con_propio, "{u}");
    }
}
