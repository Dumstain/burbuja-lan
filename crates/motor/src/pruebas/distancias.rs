//! En qué puente espera quien entra, según a cuánto les queda cada uno a las dos personas.
use super::*;
use comun::api::Ajustes;

/// Otro internet de mentira, con dos puentes: el de cerca, donde espera siempre quien no escoge, y el de lejos.
static DOS: LazyLock<(Puentes, [String; 2])> = LazyLock::new(|| {
    let (e, donde) = MUNDO.0.block_on(Escenario::con_uno_lejos());
    let puentes = e.puentes();
    std::mem::forget(e);
    (puentes, donde)
});

/// `ms`: lo que midió del de cerca y del de lejos; `None` es una Burbuja que no lo cuenta.
fn nodo(nombre: &str, ms: Option<[u16; 2]>) -> (Nodo, Arc<AtomicU32>) {
    let (puentes, donde) = &*DOS;
    let mut medidas = Arc::default();
    let n = Nodo::con(nombre, |o| {
        o.puentes = Some(puentes.clone());
        let v = ms.map(|ms| donde.iter().cloned().zip(ms).collect());
        o.distancias = Some(v.unwrap_or_default());
        medidas = o.medidas.clone();
    });
    (n, medidas)
}

/// Beto entra en la burbuja de Ana: ¿espera en el de lejos? `ocultas`: la conexión de Ana y la de Beto. `puerto`: el fijo de Beto. Lo demás, lo que midió
/// cada quien.
fn espera_lejos(
    ocultas: [bool; 2],
    puerto: Option<u16>,
    de_ana: Option<[u16; 2]>,
    de_beto: [u16; 2],
) -> bool {
    let nodo = |nombre, ocultar_ip, puerto, ms| {
        let (n, _) = nodo(nombre, ms);
        n.bien(Orden::Ajustar(Ajustes {
            ocultar_ip,
            puerto,
            ..n.estado().ajustes.clone()
        }));
        n
    };
    let ana = nodo("Ana", ocultas[0], None, de_ana);
    let beto = nodo("Beto", ocultas[1], puerto, Some(de_beto));
    beto.bien(Orden::AbrirEnlace(abrir(&ana)));
    esta_dentro(&beto);
    let (espera, donde) = (beto.donde_espera().expect("espera en alguno"), &DOS.1);
    assert!(donde.contains(&espera));
    espera == donde[1]
}

#[track_caller]
fn esta_dentro(n: &Nodo) {
    n.espera("estar dentro", |e| {
        e.sala.as_ref().is_some_and(|s| s.fase == Fase::Abierta)
    });
}

/// Lo mismo, donde nadie escoge. Se repite por si esta PC se distrajo justo cuando el cable de Beto medía.
fn espera_cerca(
    ocultas: [bool; 2],
    puerto: Option<u16>,
    de_ana: Option<[u16; 2]>,
    de_beto: [u16; 2],
) -> bool {
    (0..4).any(|_| !espera_lejos(ocultas, puerto, de_ana, de_beto))
}

/// El de lejos es el mejor de quien abrió, y después el de quien entra.
#[test]
fn quien_va_oculto_espera_donde_suman_menos() {
    for (ana, beto) in [([290, 40], [10, 60]), ([40, 100], [290, 10])] {
        let lejos = espera_lejos([false, true], None, Some(ana), beto);
        assert!(lejos, "{ana:?} y {beto:?}");
    }
}

#[test]
fn y_quien_entra_con_alguien_oculto() {
    assert!(espera_lejos([true, false], None, Some([290, 40]), [10, 60]));
}

/// Los primeros segundos, y si no logran ir directo, van por ahí.
#[test]
fn y_quien_va_en_rapida() {
    for (ana, beto) in [([290, 40], [10, 60]), ([40, 100], [290, 10])] {
        let lejos = espera_lejos([false, false], None, Some(ana), beto);
        assert!(lejos, "{ana:?} y {beto:?}");
    }
}

/// Para ofrecer el puerto que se abrió a mano hacen falta todos. Si alguien va en Oculta no se ofrece ninguno, y se escoge igual.
#[test]
fn con_puerto_fijo_solo_si_todo_va_por_ahi() {
    let (puerto, ana, beto) = (Some(41_641), Some([290, 40]), [290, 10]);
    assert!(espera_cerca([false, false], puerto, ana, beto));
    assert!(espera_lejos([true, false], puerto, ana, beto));
}

/// Ni con quien cuenta distancias imposibles.
#[test]
fn con_quien_no_lo_cuenta_es_como_siempre() {
    for de_ana in [None, Some([3000, 2000])] {
        for beto_oculta in [true, false] {
            let cerca = espera_cerca([false, beto_oculta], None, de_ana, [290, 10]);
            assert!(cerca, "{de_ana:?}, {beto_oculta}");
        }
    }
}

/// Mientras Ana decide si le abre, Beto ya midió: entrar no tarda más por escoger.
#[test]
fn se_mide_al_llamar_a_la_puerta() {
    let (ana, _) = nodo("Ana", Some([290, 40]));
    let (beto, medidas) = nodo("Beto", Some([290, 10]));
    amigos(&beto, &ana);
    ana.bien(Orden::AbrirSala);
    beto.espera("ver su burbuja", |e| {
        matches!(e.amigos[0].presencia, Presencia::Anfitrion { .. })
    });
    beto.bien(Orden::Entrar(ana.id()));
    ana.suceso("toc toc", |s| *s == Suceso::Toco(beto.id()));
    beto.espera("medir", |_| medidas.load(Ordering::Relaxed) > 0);
    assert_eq!(beto.fase(), Some(Fase::Tocando));
    ana.bien(Orden::ContestarToque {
        de: beto.id(),
        pasa: true,
    });
    esta_dentro(&beto);
    assert_eq!(beto.donde_espera().as_ref(), Some(&DOS.1[1]));
    assert_eq!(medidas.load(Ordering::Relaxed), 1, "una sola vez");
}
