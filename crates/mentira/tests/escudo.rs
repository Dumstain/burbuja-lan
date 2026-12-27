//! Lo que se enseña y se decide de esta PC dentro de una sala.
mod ayudas;

use ayudas::{codigo, escena, hacer};
use comun::api::{Ajustes, Codigo, Motivo, Motor, Orden};

#[test]
fn ocultar_mi_ip_vale_desde_la_siguiente_sala() {
    let m = escena("casa");
    let ocultar = |ocultar_ip| {
        let ajustes = m.estado().ajustes.clone();
        hacer(
            &m,
            Orden::Ajustar(Ajustes {
                ocultar_ip,
                ..ajustes
            }),
        );
    };
    let ocultando = || m.estado().sala.as_ref().unwrap().ocultando_ip;
    ocultar(true);
    hacer(&m, Orden::AbrirSala);
    assert!(ocultando());
    ocultar(false);
    assert!(ocultando(), "esta sala ya nació");
    hacer(&m, Orden::Salir);
    hacer(&m, Orden::AbrirSala);
    assert!(!ocultando());
}

#[test]
fn dejar_pasar_un_programa() {
    let m = escena("escudo");
    let puertas = || m.estado().sala.as_ref().unwrap().escudo.puertas.clone();
    let antes = puertas();
    let programa = "Fábrica de Nubes".to_string();
    let pasar = |programa: &str| Orden::PasarPrograma {
        programa: programa.into(),
    };
    for otro in ["Impresora de la casa", "Carpetas compartidas", "Nadie", ""] {
        assert_eq!(codigo(&m, pasar(otro)), Codigo::Interno, "{otro}");
    }
    assert_eq!(puertas(), antes);
    hacer(&m, pasar(&programa));
    for (p, era) in puertas().into_iter().zip(antes) {
        if p.programa == programa {
            assert!(p.abierta && p.motivo == Motivo::Mano);
        } else {
            assert_eq!(p, era);
        }
    }
    assert_eq!(
        codigo(&escena("casa"), pasar(&programa)),
        Codigo::SalaCerrada
    );
}

#[test]
fn un_programa_que_ya_corria_pide_pasar_con_todos_sus_puertos() {
    let m = escena("escudo-pregunta");
    let esperan = |m: &mentira::Mentira| {
        let e = m.estado();
        let puertas = e.sala.as_ref().unwrap().escudo.puertas.iter();
        let calladas = puertas.filter(|p| p.tocada && !p.abierta && p.motivo == Motivo::Antes);
        calladas.map(|p| p.programa.clone()).collect::<Vec<_>>()
    };
    let nubes = "Fábrica de Nubes";
    assert_eq!(esperan(&m), [nubes, nubes, "Hangar 9"]);
    let pasar = || Orden::PasarPrograma {
        programa: nubes.into(),
    };
    hacer(&m, pasar());
    assert_eq!(esperan(&m), ["Hangar 9"]);
    // Tocar dos veces no es un error.
    hacer(&m, pasar());
}

#[test]
fn el_escudo_no_abre_lo_que_siempre_va_cerrado() {
    let m = escena("sala");
    for puerto in [22, 137, 445, 3389, 5905, 7680] {
        assert_eq!(
            codigo(
                &m,
                Orden::Puerta {
                    puerto,
                    udp: false,
                    abierta: true
                }
            ),
            Codigo::Interno,
            "{puerto}"
        );
    }
    hacer(
        &m,
        Orden::Puerta {
            puerto: 25565,
            udp: false,
            abierta: true,
        },
    );
    hacer(
        &m,
        Orden::Puerta {
            puerto: 25565,
            udp: false,
            abierta: false,
        },
    );
    let p = m.estado().sala.as_ref().unwrap().escudo.puertas.clone();
    assert!(p.len() == 1 && !p[0].abierta && p[0].motivo == Motivo::Mano);
}
