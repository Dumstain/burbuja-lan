use super::*;

/// Insiste, como cualquier copia: la primera pone su canal en otro hilo.
fn pronto<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let hasta = Instant::now() + PLAZO;
    while Instant::now() < hasta {
        if let Some(r) = f() {
            return Some(r);
        }
        thread::sleep(Duration::from_millis(5));
    }
    None
}
fn espera(p: &Primera) -> Option<Recado> {
    pronto(|| p.recado())
}

const ENLACE: &str = "burbuja://sala/x";
fn su_enlace() -> Option<Recado> {
    Some(Recado::Enlace(ENLACE.into()))
}

/// Le tocó el lugar, y todavía no abre.
fn primera(c: Copia) -> Primera {
    match c {
        Copia::Primera(p) => p,
        Copia::Entregado => panic!("debía ser la primera"),
    }
}
/// La primera, ya abierta.
fn abierta(datos: &Path, version: Version) -> Primera {
    let p = primera(abrir_como(datos, None, version).unwrap());
    p.abierta();
    p
}

#[test]
fn solo_pasan_enlaces() {
    for bueno in ["burbuja://sala/abc", "BURBUJA://amigo/x?y=1"] {
        assert!(parece_enlace(bueno), "{bueno}");
    }
    let largo = format!("burbuja://{}", "a".repeat(MAX_ENLACE));
    for malo in [
        "",
        "burbuja://",
        "burbuja:/a",
        "http://burbuja://x",
        "burbuja://a b",
        "burbuja://a\n",
        "burbuja://ñ",
        "bürbuja://a",
        "--adaptador",
        &largo,
    ] {
        assert!(!parece_enlace(malo), "{malo}");
    }
}

#[test]
fn un_recado_mal_hecho_se_tira() {
    let leer = |v: Vec<u8>| {
        let mut v = std::collections::VecDeque::from(v);
        desempacar(move |b| {
            for x in b {
                *x = v.pop_front().ok_or(std::io::ErrorKind::UnexpectedEof)?;
            }
            Ok(())
        })
    };
    let v = [1, 2, 300];
    assert_eq!(
        leer(empacar(v, Some("burbuja://a"))),
        Some((v, Recado::Enlace("burbuja://a".into())))
    );
    let asomate = Some((v, Recado::Asomate));
    assert_eq!(leer(empacar(v, None)), asomate);
    // Un enlace no puede pedir otra cosa que abrirse.
    for raro in ["calc.exe", "--quitar", "\u{ffff}"] {
        assert_eq!(leer(empacar(v, Some(raro))), asomate);
    }
    assert_eq!(leer(empacar_quitar(v)), Some((v, Recado::Quitar)));
    assert_eq!(leer(vec![]), None);
    assert_eq!(leer(vec![5]), None);
    assert_eq!(leer(vec![0xff; 5000]), None);
    let con = |resto: &[u8]| leer([&[0; 6], resto].concat());
    assert_eq!(con(&[0, 0]), Some(([0; 3], Recado::Asomate)));
    assert_eq!(con(&[0]), None);
    assert_eq!(con(&[5, 0, b'a']), None);
    assert_eq!(con(b"\x0b\0burbuja//:a"), None);
    assert_eq!(con(&[&[11, 0][..], &[0xff; 11]].concat()), None);
}

#[test]
fn la_segunda_copia_entrega_y_la_primera_recibe() {
    let datos = crate::sistema::carpeta_de_prueba("unica");
    let p = abierta(&datos, mi_version());
    let (manda, avisos) = mpsc::channel();
    p.al_llegar(move || manda.send(()).unwrap_or_default());
    for enlace in [
        Some("burbuja://sala/uno"),
        None,
        Some("burbuja://amigo/dos"),
    ] {
        assert!(matches!(abrir(&datos, enlace).unwrap(), Copia::Entregado));
        let recado = enlace.map_or(Recado::Asomate, |e| Recado::Enlace(e.into()));
        assert_eq!(espera(&p), Some(recado));
        avisos
            .recv_timeout(Duration::from_secs(2))
            .expect("no despertó a la ventana");
    }
    assert!(matches!(
        abrir_para_quitar(&datos).unwrap(),
        Copia::Entregado
    ));
    assert_eq!(espera(&p), Some(Recado::Quitar));
    // Otra carpeta es otra Burbuja.
    let otra = crate::sistema::carpeta_de_prueba("unica-otra");
    assert!(matches!(abrir(&otra, None).unwrap(), Copia::Primera(_)));
    // Al cerrarse la primera, la siguiente toma su lugar.
    drop(p);
    assert!(matches!(abrir(&datos, None).unwrap(), Copia::Primera(_)));
}

#[test]
fn quien_se_conecta_y_calla_no_traba_a_los_demas() {
    let datos = crate::sistema::carpeta_de_prueba("unica-callado");
    let p = abierta(&datos, mi_version());
    let sitio = canal::sitio(&datos);
    let callado = pronto(|| canal::conectar(&sitio).ok()).unwrap();
    assert!(matches!(
        abrir(&datos, Some(ENLACE)).unwrap(),
        Copia::Entregado
    ));
    assert_eq!(espera(&p), su_enlace());
    drop(callado);
    // Y la basura no llega a la app ni tira el hilo.
    let no_la_acepta = || {
        let e = canal::entregar(&sitio, &[0xff; 600]).err()?;
        e.to_string().contains("no aceptó").then_some(())
    };
    assert!(pronto(no_la_acepta).is_some());
    assert!(matches!(abrir(&datos, None).unwrap(), Copia::Entregado));
    assert_eq!(espera(&p), Some(Recado::Asomate));
}

/// Cerrar tarda hasta unos segundos: quien toque un enlace en ese rato no puede quedarse sin nada.
#[test]
fn quien_llega_mientras_se_cierra_espera_y_toma_el_lugar() {
    let datos = crate::sistema::carpeta_de_prueba("unica-cierra");
    let p = abierta(&datos, mi_version());
    p.cerrar();
    let segunda = abre(&datos, mi_version(), Some(ENLACE));
    thread::sleep(VUELTA);
    assert!(!segunda.is_finished(), "no esperó a que terminara");
    // Lo que nadie va a leer no se da por entregado.
    assert_eq!(p.recado(), None);
    drop(p);
    // De la misma versión: no hay copia que cambiar.
    assert!(!primera(segunda.join().unwrap()).relevo);
}

/// La ventana o el motor todavía pueden fallar: si a quien llega se le dijera que ya se recibió, se perdería lo que trae, o la
/// vieja que abrió a esta la daría por buena.
#[test]
fn mientras_la_primera_no_abre_quien_llega_espera() {
    let datos = crate::sistema::carpeta_de_prueba("unica-abriendo");
    let suya = [9, 0, 0];
    for abre_bien in [true, false] {
        let p = primera(abrir_como(&datos, None, suya).unwrap());
        let otra = abre(&datos, suya, Some(ENLACE));
        thread::sleep(2 * VUELTA);
        assert!(!otra.is_finished() && !contesta(&datos));
        assert_eq!(p.recado(), None);
        // A quien le dio dos veces, y no trae nada, no le hace falta otra igual.
        let igual = abrir_como(&datos, None, suya).unwrap();
        assert!(matches!(igual, Copia::Entregado));
        assert_eq!(espera(&p), Some(Recado::Asomate));
        if abre_bien {
            p.abierta();
            assert!(matches!(otra.join().unwrap(), Copia::Entregado));
            // Si justo entonces iba a pedirle que se asome, eso llega antes.
            let llega = espera(&p).filter(|r| *r != Recado::Asomate);
            assert_eq!(llega.or_else(|| espera(&p)), su_enlace());
            assert!(pronto(|| contesta(&datos).then_some(())).is_some());
            assert_eq!(espera(&p), Some(Recado::Asomate));
        } else {
            drop(p);
            primera(otra.join().unwrap());
        }
    }
}

/// Abre una copia de esa versión en otro hilo, como si fuera otro programa.
fn abre(datos: &Path, version: Version, enlace: Option<&'static str>) -> JoinHandle<Copia> {
    let datos = datos.to_owned();
    thread::spawn(move || abrir_como(&datos, enlace, version).unwrap())
}
/// Lo mismo, y más nueva que la que está abierta: se pregunta, y la ventana de la pregunta se asoma.
fn abre_mas_nueva(p: &Primera, datos: &Path, enlace: Option<&'static str>) -> JoinHandle<Copia> {
    let nueva = abre(datos, [0, 10, 0], enlace);
    assert_eq!(espera(p), Some(Recado::MasNueva));
    assert_eq!(espera(p), Some(Recado::Asomate));
    nueva
}

#[test]
fn una_mas_nueva_espera_a_que_le_dejen_el_lugar_y_sigue_sola() {
    let datos = crate::sistema::carpeta_de_prueba("unica-nueva");
    let p = abierta(&datos, [0, 9, 0]);
    // Una más vieja solo se asoma.
    assert!(matches!(
        abrir_como(&datos, None, [0, 8, 7]).unwrap(),
        Copia::Entregado
    ));
    assert_eq!(espera(&p), Some(Recado::Asomate));
    let nueva = abre_mas_nueva(&p, &datos, Some(ENLACE));
    thread::sleep(3 * VUELTA);
    // Aunque insista, se pregunta una vez, y su enlace lo abre ella si se queda.
    assert!(!nueva.is_finished() && p.recado().is_none());
    p.cerrar();
    thread::sleep(2 * VUELTA);
    assert!(!nueva.is_finished(), "la vieja todavía está guardando");
    drop(p);
    assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
}

/// Sin una burbuja abierta, la vieja se cierra completa entre una pregunta y otra: la nueva no alcanza a oír que se está cerrando.
#[test]
fn a_la_nueva_le_dejan_el_lugar_aunque_la_vieja_se_cierre_de_golpe() {
    let datos = crate::sistema::carpeta_de_prueba("unica-golpe");
    let p = abierta(&datos, [0, 9, 0]);
    let nueva = abre(&datos, [0, 10, 0], None);
    assert_eq!(espera(&p), Some(Recado::MasNueva));
    p.cerrar();
    drop(p);
    assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
}

#[test]
fn si_se_queda_la_vieja_las_nuevas_terminan_y_su_enlace_no_se_pierde() {
    let datos = crate::sistema::carpeta_de_prueba("unica-se-queda");
    let p = abierta(&datos, [0, 9, 0]);
    let dos = [None, Some(ENLACE)].map(|e| abre(&datos, [1, 0, 0], e));
    assert_eq!(espera(&p), Some(Recado::MasNueva));
    // Cada una hace que se asome la pregunta. Ya decidida, la que no trae nada no la vuelve a asomar.
    for _ in 0..2 {
        assert_eq!(espera(&p), Some(Recado::Asomate));
    }
    p.quedarse();
    for nueva in dos {
        assert!(matches!(nueva.join().unwrap(), Copia::Entregado));
    }
    assert_eq!(espera(&p), su_enlace());
    assert_eq!(p.recado(), None);
    // Más tarde se vuelve a preguntar.
    *p.puesto.modo() = Modo::SeQueda(Instant::now() - VALE_EL_NO);
    let otra = abre(&datos, [1, 0, 0], None);
    assert_eq!(espera(&p), Some(Recado::MasNueva));
    p.quedarse();
    otra.join().unwrap();
}

/// Con «¿Cerrar esta y pasar a ella?» puesta, un amigo manda su enlace, que lo abre la copia del menú Inicio: igual a la que está abierta.
#[test]
fn el_enlace_que_llega_con_la_pregunta_puesta_es_de_la_que_se_quede() {
    for pasa in [true, false] {
        let datos = crate::sistema::carpeta_de_prueba("unica-pregunta");
        let p = abierta(&datos, [0, 9, 0]);
        let nueva = abre_mas_nueva(&p, &datos, None);
        let otra = abre(&datos, [0, 9, 0], Some(ENLACE));
        assert_eq!(espera(&p), Some(Recado::Asomate));
        thread::sleep(3 * VUELTA);
        assert!(!otra.is_finished() && p.recado().is_none());
        let queda = if pasa {
            p.cerrar();
            drop(p);
            // Si se lo ganara la del enlace, que no va a abrir, la nueva se quedaría esperando.
            assert!(pronto(|| nueva.is_finished().then_some(())).is_some());
            let p = primera(nueva.join().unwrap());
            p.abierta();
            p
        } else {
            p.quedarse();
            assert!(matches!(nueva.join().unwrap(), Copia::Entregado));
            p
        };
        assert!(matches!(otra.join().unwrap(), Copia::Entregado));
        assert_eq!(espera(&queda), su_enlace(), "pasa: {pasa}");
    }
}

/// Así la que trae un enlace, que llegó después que la nueva, no se le mete.
#[test]
fn el_lugar_se_da_en_el_orden_en_que_llegaron() {
    let datos = crate::sistema::carpeta_de_prueba("unica-orden-de-la-fila");
    let lugar = a_solas(&datos).unwrap();
    let fila = [(); 4].map(|()| {
        let turno = formarse(cerrojo(&datos).unwrap()).unwrap();
        thread::sleep(Duration::from_millis(50));
        turno
    });
    drop(lugar);
    for turno in fila {
        turno.recv_timeout(PLAZO).unwrap().unwrap();
    }
}

/// Las viejas ya publicadas miran cada tanto si el lugar quedó libre. Una que se abra mientras la otra se cierra no se lo gana a la nueva.
#[cfg(windows)]
#[test]
fn el_lugar_es_de_la_que_lo_estaba_esperando() {
    for _ in 0..5 {
        let datos = crate::sistema::carpeta_de_prueba("unica-fila");
        let p = abierta(&datos, [0, 9, 0]);
        let nueva = abre_mas_nueva(&p, &datos, None);
        p.cerrar();
        let suya = datos.clone();
        let mira = thread::spawn(move || {
            let hasta = Instant::now() + 3 * VUELTA;
            while Instant::now() < hasta {
                if a_solas(&suya).unwrap().is_some() {
                    return true;
                }
                thread::sleep(Duration::from_millis(1));
            }
            false
        });
        thread::sleep(2 * VUELTA);
        drop(p);
        let queda = primera(nueva.join().unwrap());
        assert!(
            !mira.join().unwrap(),
            "le ganó el lugar una que solo miraba"
        );
        drop(queda);
    }
}

/// Cerró la vieja con la pregunta puesta: un «no» que llegue tarde no despide a la nueva.
#[test]
fn decir_que_no_al_cerrar_no_deja_a_la_persona_sin_ninguna() {
    let datos = crate::sistema::carpeta_de_prueba("unica-x");
    let p = abierta(&datos, [0, 9, 0]);
    let nueva = abre(&datos, [0, 10, 0], None);
    assert_eq!(espera(&p), Some(Recado::MasNueva));
    p.cerrar();
    p.quedarse();
    thread::sleep(2 * VUELTA);
    drop(p);
    assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
}

#[test]
fn a_la_nueva_no_la_despide_una_vuelta_sin_respuesta() {
    let datos = crate::sistema::carpeta_de_prueba("unica-falla");
    let lugar = a_solas(&datos).unwrap().unwrap();
    let sitio = canal::sitio(&datos);
    let puesto = Puesto {
        modo: Mutex::new(Modo::Abierta),
        version: [0, 9, 0],
    };
    let oido = canal::Oido::nuevo(&sitio).unwrap();
    let nueva = abre(&datos, [0, 10, 0], None);
    let r = oido.siguiente(&puesto).unwrap();
    assert_eq!(r, Some(Recado::MasNueva));
    drop(oido);
    // Se conecta, y la cuelgan sin contestarle.
    let mudo = canal::Oido::nuevo(&sitio).unwrap();
    thread::sleep(2 * VUELTA);
    drop(mudo);
    thread::sleep(VUELTA);
    assert!(!nueva.is_finished(), "se rindió a la primera");
    // Vuelve a contestar, y esta vez que se cierra.
    let oido = canal::Oido::nuevo(&sitio).unwrap();
    *puesto.modo() = Modo::Cerrando;
    assert_eq!(oido.siguiente(&puesto).unwrap(), None);
    drop((oido, lugar));
    assert!(matches!(nueva.join().unwrap(), Copia::Primera(p) if p.relevo));
}

/// La 0.1.2 suelta el cerrojo al cerrarse, pero el canal hasta que termina su proceso: la nueva toma el lugar en medio.
#[test]
fn la_nueva_no_se_queda_sorda_si_la_vieja_tarda_en_soltar_el_canal() {
    let datos = crate::sistema::carpeta_de_prueba("unica-sorda");
    let vieja = canal::Oido::nuevo(&canal::sitio(&datos)).unwrap();
    let p = abierta(&datos, mi_version());
    // Quien llega en medio se conecta con la que se va, que lo cuelga sin contestarle.
    let otra = abre(&datos, mi_version(), Some(ENLACE));
    thread::sleep(2 * VUELTA);
    drop(vieja);
    assert!(matches!(otra.join().unwrap(), Copia::Entregado));
    assert_eq!(espera(&p), su_enlace());
}

#[test]
fn al_cerrarse_suelta_primero_el_canal() {
    let datos = crate::sistema::carpeta_de_prueba("unica-orden");
    drop(abierta(&datos, mi_version()));
    canal::Oido::nuevo(&canal::sitio(&datos)).unwrap();
}

/// La que todavía no pudo poner su canal tampoco hace esperar al cerrarse.
#[test]
fn sin_canal_se_cierra_igual_de_pronto() {
    let datos = crate::sistema::carpeta_de_prueba("unica-sin-canal");
    let _ocupado = canal::Oido::nuevo(&canal::sitio(&datos)).unwrap();
    let p = abierta(&datos, mi_version());
    let empezo = Instant::now();
    drop(p);
    assert!(empezo.elapsed() < TURNO, "{:?}", empezo.elapsed());
    assert!(a_solas(&datos).unwrap().is_some());
}

#[test]
fn toma_el_lugar_en_cuanto_queda_libre() {
    let datos = crate::sistema::carpeta_de_prueba("unica-pronto");
    let lugar = a_solas(&datos).unwrap().unwrap();
    let oido = canal::Oido::nuevo(&canal::sitio(&datos)).unwrap();
    let puesto = Puesto {
        modo: Mutex::new(Modo::Cerrando),
        version: [0, 9, 0],
    };
    let nueva = abre(&datos, [0, 10, 0], None);
    assert_eq!(oido.siguiente(&puesto).unwrap(), None);
    // El canal se va antes que el cerrojo, y ya no va a volver.
    drop(oido);
    thread::sleep(VUELTA);
    let libre = Instant::now();
    drop(lugar);
    assert!(matches!(nueva.join().unwrap(), Copia::Primera(_)));
    assert!(libre.elapsed() < PLAZO / 2, "{:?}", libre.elapsed());
}

/// Está abierta y sorda. A quien llega se le dice pronto, y si la cierran, la siguiente vuelta toma el lugar.
#[test]
fn a_la_que_no_contesta_no_se_le_espera_de_mas() {
    let datos = crate::sistema::carpeta_de_prueba("unica-no-contesta");
    let lugar = a_solas(&datos).unwrap().unwrap();
    let empezo = Instant::now();
    assert!(abrir(&datos, None).is_err());
    let tardo = empezo.elapsed();
    assert!(tardo >= PLAZO && tardo < 2 * PLAZO, "{tardo:?}");
    drop(lugar);
    assert!(matches!(abrir(&datos, None).unwrap(), Copia::Primera(_)));
}

/// La que no contestaba se cierra mientras esta sigue esperando su respuesta: no se dice que no contesta.
#[test]
fn si_le_toca_el_lugar_antes_de_rendirse_lo_toma() {
    let datos = crate::sistema::carpeta_de_prueba("unica-al-final");
    let lugar = a_solas(&datos).unwrap();
    let _sorda = canal::Oido::nuevo(&canal::sitio(&datos)).unwrap();
    let otra = abre(&datos, mi_version(), None);
    thread::sleep(VUELTA);
    drop(lugar);
    primera(otra.join().unwrap());
}

#[test]
fn a_solas_no_convive_con_otra_copia() {
    let datos = crate::sistema::carpeta_de_prueba("unica-solas");
    let p = abierta(&datos, mi_version());
    assert!(a_solas(&datos).unwrap().is_none());
    // Preguntar no molesta a la que está abierta.
    assert_eq!(p.recado(), None);
    drop(p);
    let sola = a_solas(&datos).unwrap();
    assert!(sola.is_some() && a_solas(&datos).unwrap().is_none());
}
