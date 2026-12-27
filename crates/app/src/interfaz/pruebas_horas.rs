//! Abierta toda la tarde: lo que se guarda no crece con las hojas que se abren, la gente que pasa ni los avisos que salen.
use super::*;
use crate::resorte::cuantos;
use comun::api::{Miembro, Presencia, Solicitud};

/// De cada cosa, lo más que llegó a haber.
type Cuentas = Vec<(&'static str, usize)>;

impl Mesa {
    fn cuentas(&self) -> Cuentas {
        let i = &self.i;
        vec![
            ("lo que recuerda egui", self.ctx.data(|d| d.len())),
            (
                "texturas",
                self.ctx.tex_manager().read().allocated().count(),
            ),
            ("resortes", cuantos(&self.ctx)),
            ("caras", i.caras.cuantas()),
            ("avisos", i.avisos.cuantos()),
            ("sonidos", i.sonidos.len()),
            ("golpes", i.golpes.len()),
            ("contestadas", i.contestadas.len()),
            ("por abrir", i.por_abrir.len()),
            ("por confianza", i.por_confianza.len()),
            ("el mar", i.mundo.cuantos()),
        ]
    }
}

fn alguien(n: u32) -> Persona {
    let mut id = [7; 32];
    id[..4].copy_from_slice(&n.to_be_bytes());
    Persona(id)
}

/// Pasa otro rato: cambia una persona de la sala o de la casa, otra toca, sale un aviso y se abre una hoja distinta.
fn un_rato(m: &mut Mesa, motor: &Titere, n: u32, mas: &mut Cuentas) {
    let id = alguien(n);
    let nombre = format!("Persona {n}");
    let mut e = (**motor.estado.lock().unwrap()).clone();
    let foto = e.amigos[n as usize % e.amigos.len()].foto.clone();
    let toca = Solicitud {
        de: alguien(n + 1_000_000),
        nombre: format!("Otra {n}"),
        numero: format!("{n:016}"),
        foto: foto.clone(),
        cuando: Default::default(),
    };
    let ultimo = e.amigos.len() - 1;
    let amigo = &mut e.amigos[ultimo];
    (amigo.id, amigo.nombre, amigo.presencia) = (id, nombre.clone(), Presencia::Despierto);
    if let Some(s) = &mut e.sala {
        let ultimo = s.gente.len() - 1;
        let sale: &mut Miembro = &mut s.gente[ultimo];
        (sale.id, sale.nombre, sale.foto) = (id, nombre, foto);
        s.tocando = vec![toca];
    } else {
        e.solicitudes = vec![toca];
    }
    *motor.estado.lock().unwrap() = Arc::new(e);
    motor.suceden(&[
        Suceso::Entro(id),
        Suceso::Toco(alguien(n + 1_000_000)),
        Suceso::Dijo {
            de: id,
            texto: format!("hola {n}"),
        },
    ]);
    let ctx = m.ctx.clone();
    m.i.avisos.decir(&ctx, format!("aviso {n}"), Clase::Normal);
    let mut pasa = |m: &mut Mesa, cuadros: u32| {
        for _ in 0..cuadros {
            m.cuadro(vec![]);
            for (mas, (_, hay)) in mas.iter_mut().zip(m.cuentas()) {
                mas.1 = mas.1.max(hay);
            }
        }
    };
    let hojas = [
        Hoja::Agregar,
        Hoja::Persona(id),
        Hoja::Juegos,
        Hoja::Tu,
        Hoja::Invitar,
        Hoja::Lista,
        Hoja::ComoJugar,
        Hoja::Escudo,
    ];
    m.i.abrir(&ctx, hojas[n as usize % hojas.len()]);
    pasa(m, 10);
    m.i.hojas.cerrar(&ctx);
    pasa(m, 5);
}

fn abierta_por_horas(escena: &str) {
    // Con la escena salen también los nombres y las tarjetas de quien llama.
    let l = (!lienzo::se_salta()).then(|| lienzo::Lienzo::nuevo(8, 8).unwrap());
    let fondo = l.as_ref().map(|l| Fondo::nuevo(l.gl()));
    let mut m = Mesa::ante(escena, Idioma::Es, Copia::AlDia, fondo.unwrap_or_default());
    m.ctx.disable_accesskit();
    let motor = m.con_estado((*m.motor.estado()).clone());
    // Cada rato son 15 cuadros. En los primeros sale todo lo que puede salir; los últimos 1 500 cuadros ya no guardan más.
    let mut nada = m.cuentas();
    (0..20).for_each(|n| un_rato(&mut m, &motor, n, &mut nada));
    let (mut antes, mut despues) = (m.cuentas(), m.cuentas());
    (20..80).for_each(|n| un_rato(&mut m, &motor, n, &mut antes));
    (80..180).for_each(|n| un_rato(&mut m, &motor, n, &mut despues));
    println!("{antes:?}\n{despues:?}");
    for (a, d) in antes.iter().zip(&despues) {
        assert!(d.1 <= a.1, "{}: de {} a {}", a.0, a.1, d.1);
    }
}

#[test]
fn la_sala_llena_abierta_por_horas_no_guarda_cada_vez_mas() {
    abierta_por_horas("sala-llena");
}

#[test]
fn la_casa_abierta_por_horas_no_guarda_cada_vez_mas() {
    abierta_por_horas("casa");
}

/// Con la ventana guardada nadie recoge lo que se iba a pintar.
#[test]
fn guardada_por_horas_tampoco() {
    let (mut m, motor) = Mesa::con_titere("sala-llena");
    for n in 0..500 {
        motor.suceden(&[Suceso::Toco(alguien(n))]);
        m.guardada(20.);
        let ctx = m.ctx.clone();
        m.i.avisos.decir(&ctx, format!("aviso {n}"), Clase::Mal);
        m.i.sonidos();
    }
    let hay = (m.i.avisos.cuantos(), m.i.golpes.len());
    assert!(hay.0 <= 6 && hay.1 <= 16, "{hay:?}");
}
