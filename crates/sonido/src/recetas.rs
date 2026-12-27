//! La receta de cada sonido, con las piezas de [`crate::instrumento`].
use crate::{
    Sonido,
    instrumento::{BARRA, COPA, Lienzo, Soplo, golpe},
};

// Mi mayor con novena (Mi, Fa sostenido, Sol sostenido, Si), en hercios.
const MI2: f32 = 82.407;
const MI3: f32 = 164.814;
const SI3: f32 = 246.942;
const MI4: f32 = 329.628;
const FA4: f32 = 369.994;
const SOL4: f32 = 415.305;
const SI4: f32 = 493.883;
const MI5: f32 = 659.255;
const FA5: f32 = 739.989;
const SOL5: f32 = 830.609;
const SI5: f32 = 987.767;
const MI6: f32 = 1_318.51;
const FA6: f32 = 1_479.978;
const SOL6: f32 = 1_661.219;
const SI6: f32 = 1_975.533;

/// La melodía de los toques seguidos.
pub(crate) const ESCALA: [f32; 8] = [MI5, FA5, SOL5, SI5, MI6, FA6, SOL6, SI6];
pub(crate) const BURBUJAS: [f32; 9] = [MI4, FA4, SOL4, SI4, MI5, FA5, SOL5, SI5, MI6];

/// Lo que suena de noche, casi sin oírse: Mi, Si, Fa sostenido, Sol sostenido.
pub(crate) const COLCHON: [f32; 4] = [MI3, SI3, FA4, SOL4];

/// (cents, decibeles) de cada variante.
const VARIANTES: [(f32, f32); 4] = [(0.0, 0.0), (-6.0, 0.5), (5.0, -0.5), (-3.0, -0.25)];

/// Un sonido en estéreo a `frecuencia` muestras por segundo (8000 como mínimo). Con los mismos datos sale siempre igual.
///
/// Hay [`Sonido::variantes`] de cada uno. En [`Sonido::Gota`] los tres bits de abajo son el paso de la melodía.
pub fn muestras(sonido: Sonido, variante: u32, frecuencia: u32) -> Vec<[f32; 2]> {
    let variante = variante % sonido.variantes();
    let (paso, cual) = match sonido {
        Sonido::Gota => (variante % 8, variante / 8),
        _ => (0, variante),
    };
    let (cents, db) = VARIANTES[cual as usize];
    let f = frecuencia.clamp(8_000, 384_000) as f32;
    let semilla = sonido.indice() as u32 * 64 + variante;
    let mut l = Lienzo::nuevo(sonido.segundos(), f, semilla, cents);
    let eco = tocar(&mut l, sonido, paso);
    l.lugar(eco);
    match sonido {
        Sonido::Zambullida => l.velo(11_000.0, 420.0, 0.05, 1.1),
        Sonido::Superficie => l.velo(380.0, 14_000.0, 0.1, 0.85),
        _ => {}
    }
    let (lufs, tope) = sonido.nivel();
    l.rematar(lufs + db, tope)
}

/// Lo pinta y dice cuánto lugar lleva.
fn tocar(l: &mut Lienzo, sonido: Sonido, paso: u32) -> f32 {
    match sonido {
        Sonido::Gota => {
            let hz = ESCALA[paso as usize];
            l.gota(golpe(0.0, hz, 1.0, 0.05 * (MI5 / hz).sqrt()));
            // Un filo de vidrio apenas, para que se sepa qué se tocó.
            l.vidrio(BARRA, golpe(0.004, hz * 2.0, 0.1, 0.09).mazo(0.2));
            0.22
        }
        Sonido::Cambio(encendido) => {
            let (a, b) = if encendido { (SI5, MI6) } else { (MI6, SI5) };
            l.vidrio(BARRA, golpe(0.0, a, 0.6, 0.045).mazo(0.12).lado(-0.25));
            l.vidrio(BARRA, golpe(0.055, b, 1.0, 0.075).mazo(0.12).lado(0.08));
            0.22
        }
        Sonido::Hoja => {
            l.aire(Soplo {
                cuando: 0.0,
                dura: 0.34,
                viaje: (420.0, 2_600.0),
                fuerza: 1.0,
                q: 1.2,
                cima: 0.6,
            });
            l.vidrio(COPA, golpe(0.17, SI5, 0.11, 0.16).lado(-0.2).lejos(0.3));
            l.vidrio(COPA, golpe(0.2, FA6, 0.1, 0.16).lado(0.25).lejos(0.3));
            0.3
        }
        Sonido::Despertar => {
            l.burbuja(golpe(0.0, SI5, 0.8, 0.06), 0.36);
            l.vidrio(COPA, golpe(0.13, FA6, 0.45, 0.2).lado(0.2).lejos(0.7));
            0.45
        }
        Sonido::Mensaje => {
            l.gota(golpe(0.0, MI5, 1.0, 0.062).lado(-0.2));
            l.gota(golpe(0.105, SOL5, 0.95, 0.06).lado(0.25));
            // Un vidrio que los toques no tienen: así se nota que habló otra persona.
            l.vidrio(COPA, golpe(0.105, SI5, 0.35, 0.16).mazo(0.4).lado(0.2));
            0.28
        }
        Sonido::Entrar => {
            l.vidrio(COPA, golpe(0.0, SI5, 0.7, 0.16).mazo(0.26).lado(-0.22));
            l.vidrio(COPA, golpe(0.14, MI6, 1.0, 0.23).mazo(0.26).lado(0.18));
            // Quien entra viene del agua.
            l.burbuja(golpe(0.0, MI5, 0.24, 0.07), 0.3);
            l.burbuja(golpe(0.15, SI5, 0.24, 0.06), 0.3);
            0.32
        }
        Sonido::Salir => {
            l.vidrio(COPA, golpe(0.0, MI6, 0.75, 0.15).mazo(0.42).lado(0.3));
            l.vidrio(
                COPA,
                golpe(0.15, SI5, 1.0, 0.21)
                    .mazo(0.42)
                    .lado(-0.22)
                    .lejos(0.2),
            );
            0.38
        }
        Sonido::Listo => {
            l.vidrio(BARRA, golpe(0.0, MI6, 1.0, 0.25).mazo(0.2).lado(-0.08));
            l.vidrio(BARRA, golpe(0.012, SI6, 0.3, 0.19).mazo(0.2).lado(0.25));
            0.32
        }
        Sonido::Toque => {
            for (cuando, fuerza) in [(0.0, 0.85), (0.17, 1.0)] {
                l.vidrio(
                    BARRA,
                    golpe(cuando, MI6, fuerza, 0.085).mazo(0.16).lado(0.04),
                );
                // El cuerpo del cristal: sin esto es un tic y no alguien tocando.
                l.vidrio(
                    BARRA,
                    golpe(cuando, MI5, fuerza * 0.7, 0.06).mazo(0.4).lado(-0.15),
                );
                l.burbuja(golpe(cuando, MI4, fuerza * 0.4, 0.035), -0.12);
            }
            0.34
        }
        Sonido::Invitacion => {
            l.vidrio(COPA, golpe(0.0, SOL5, 0.75, 0.18).lado(-0.3));
            l.vidrio(COPA, golpe(0.15, SI5, 0.8, 0.2));
            l.vidrio(COPA, golpe(0.31, FA6, 1.0, 0.28).lado(0.28));
            // Una nota de abajo que sostiene la pregunta.
            l.vidrio(COPA, golpe(0.31, MI5, 0.3, 0.26).mazo(0.6).lado(-0.1));
            0.34
        }
        Sonido::Inflar => {
            inflar(l);
            0.36
        }
        Sonido::Jugar => {
            jugar(l);
            0.36
        }
        Sonido::Reventar => {
            // La piel que se rompe: un chasquido ancho y la burbuja entera que se desploma. Sin pegar de golpe: sería un susto.
            l.aire(Soplo {
                cuando: 0.0,
                dura: 0.05,
                viaje: (3_600.0, 1_300.0),
                fuerza: 0.8,
                q: 0.5,
                cima: 0.2,
            });
            l.burbuja(golpe(0.0, MI4, 0.6, 0.12), -1.4);
            l.aire(Soplo {
                cuando: 0.01,
                dura: 0.3,
                viaje: (1_500.0, 420.0),
                fuerza: 0.45,
                q: 0.6,
                cima: 0.1,
            });
            // Las gotas que caen al mar.
            l.gota(golpe(0.11, SI5, 0.41, 0.032).lado(-0.5));
            l.gota(golpe(0.175, MI6, 0.34, 0.032).lado(0.45));
            l.gota(golpe(0.25, SOL5, 0.29, 0.032).lado(0.1));
            l.gota(golpe(0.36, FA6, 0.16, 0.032).lado(-0.3));
            l.gota(golpe(0.5, SI5, 0.09, 0.032).lado(0.5));
            0.3
        }
        Sonido::Error => {
            // Una burbuja grande que se hunde en vez de subir.
            l.burbuja(golpe(0.0, MI3, 0.45, 0.12), -0.22);
            // El peso va una octava arriba: las bocinas de una laptop no llegan a lo grave.
            l.burbuja(golpe(0.0, MI4, 1.0, 0.10).lado(0.3), -0.22);
            l.vidrio(COPA, golpe(0.0, MI4, 0.5, 0.14).mazo(0.45).lado(-0.1));
            0.28
        }
        Sonido::Zambullida => {
            l.aire(Soplo {
                cuando: 0.0,
                dura: 0.5,
                viaje: (1_900.0, 240.0),
                fuerza: 1.6,
                q: 0.5,
                cima: 0.05,
            });
            l.burbuja(golpe(0.004, MI2, 1.0, 0.15), -0.9);
            l.burbuja(golpe(0.05, MI3, 0.6, 0.12).lado(0.15), 0.4);
            l.estela(0.09, 1.7, &BURBUJAS[..7], 34, 0.6);
            l.aire(Soplo {
                cuando: 0.25,
                dura: 1.6,
                viaje: (420.0, 160.0),
                fuerza: 0.35,
                q: 0.6,
                cima: 0.25,
            });
            0.32
        }
        Sonido::Superficie => {
            l.aire(Soplo {
                cuando: 0.0,
                dura: 1.0,
                viaje: (260.0, 1_500.0),
                fuerza: 0.6,
                q: 0.55,
                cima: 0.72,
            });
            l.estela(0.05, 0.7, &BURBUJAS[2..8], 14, 0.17);
            // El agua que se rompe al salir y el chorrito que escurre.
            l.aire(Soplo {
                cuando: 0.66,
                dura: 0.5,
                viaje: (2_600.0, 900.0),
                fuerza: 0.7,
                q: 0.5,
                cima: 0.12,
            });
            l.estela(0.74, 1.0, &BURBUJAS[5..], 16, 0.3);
            l.vidrio(COPA, golpe(0.8, MI5, 0.55, 0.44).lado(-0.25).lejos(0.1));
            l.vidrio(COPA, golpe(0.83, SI5, 0.42, 0.4).lado(0.3).lejos(0.1));
            l.vidrio(COPA, golpe(0.89, FA6, 0.24, 0.34).lejos(0.3));
            0.4
        }
    }
}

/// El momento más grande: aire que crece, una membrana que se tensa y, al abrirse, un acorde de vidrio con aire alrededor.
fn inflar(l: &mut Lienzo) {
    let abre = 0.62;
    l.aire(Soplo {
        cuando: 0.0,
        dura: abre + 0.12,
        viaje: (240.0, 2_100.0),
        fuerza: 1.1,
        q: 0.8,
        cima: 0.84,
    });
    l.membrana(0.03, abre - 0.03, 110.0, MI4, 0.36);
    l.burbuja(golpe(abre, MI4, 0.55, 0.09), 0.35);
    // Las notas se abren una detrás de otra, como los dedos de una mano.
    l.vidrio(COPA, golpe(abre, MI5, 0.62, 0.34).lado(-0.1));
    l.vidrio(COPA, golpe(abre + 0.035, SI5, 0.55, 0.3).lado(0.35));
    l.vidrio(COPA, golpe(abre + 0.075, MI6, 0.48, 0.3).lado(-0.4));
    l.vidrio(COPA, golpe(abre + 0.12, SOL6, 0.28, 0.28).lado(0.2));
    l.vidrio(COPA, golpe(abre + 0.175, SI6, 0.13, 0.26).lado(-0.1));
    l.aire(Soplo {
        cuando: abre - 0.02,
        dura: 0.95,
        viaje: (2_800.0, 1_200.0),
        fuerza: 0.2,
        q: 0.5,
        cima: 0.12,
    });
    l.estela(abre + 0.08, 0.7, &BURBUJAS[4..], 8, 0.12);
}

/// La señal de salida: un arpegio que sube y se abre en acorde.
fn jugar(l: &mut Lienzo) {
    let paso = 0.09;
    for (i, hz) in [MI5, SOL5, SI5, MI6, FA6].into_iter().enumerate() {
        let i = i as f32;
        l.vidrio(
            COPA,
            golpe(i * paso, hz, 0.6 + 0.07 * i, 0.15 + 0.015 * i)
                .mazo(0.26)
                .lado(-0.4 + 0.2 * i),
        );
    }
    let llega = paso * 5.0 + 0.03;
    l.aire(Soplo {
        cuando: 0.1,
        dura: llega + 0.5,
        viaje: (500.0, 3_200.0),
        fuerza: 0.16,
        q: 0.6,
        cima: 0.62,
    });
    let abajo = [(MI4, 0.4, 0.0), (SI4, 0.3, -0.3), (MI5, 0.5, 0.3)];
    let arriba = [(SI5, 0.5, -0.45), (SOL6, 0.5, 0.45), (SI6, 0.24, 0.0)];
    for (hz, fuerza, lado) in abajo.into_iter().chain(arriba) {
        l.vidrio(COPA, golpe(llega, hz, fuerza, 0.34).mazo(0.26).lado(lado));
    }
    l.burbuja(golpe(llega, MI3, 0.22, 0.14), 0.2);
}
