//! GameCube y Wii de un toque: lo que ve quien aloja, lo que ve quien entra, y cuando algo se atraviesa.
use super::*;
use comun::api::{Estado, Piloto};

pub fn todas() -> Vec<Pantalla> {
    vec![
        foto("d01-alojar", "dolphin-alojar", calma),
        con(foto("d01b-con-mi-juego", "dolphin-alojar", calma), |e| {
            enterado(e);
            piloto(e, |p| {
                (p.archivo, p.falta_archivo) = (Some("Bosque de Faroles.rvz".into()), false);
            });
        }),
        con(foto("d02-abriendo", "dolphin-abriendo", calma), enterado),
        con(foto("d03-esperando", "dolphin-esperando", calma), enterado),
        con(foto("d04-falta", "dolphin-falta", calma), enterado),
        con(
            foto("d05-otra-region", "dolphin-otra-region", calma),
            enterado,
        ),
        con(foto("d06-sin-saber", "dolphin-sin-saber", calma), enterado),
        con(foto("d07-listos", "dolphin-listos", calma), enterado),
        // La primera vez, con su aviso.
        foto("d07b-la-primera-vez", "dolphin-listos", calma),
        con(foto("d08-empezando", "dolphin-empezando", calma), enterado),
        con(foto("d09-jugando", "dolphin-jugando", calma), enterado),
        con(foto("d10-otra-vez", "dolphin-otra-vez", calma), enterado),
        foto("d11-pregunta", "dolphin-pregunta", calma),
        foto("d12-a-mano", "dolphin-a-mano", calma),
        con(foto("d13-windows", "dolphin-esperando", calma), |e| {
            enterado(e);
            en_sala(e, |s| {
                s.aloja.iter_mut().for_each(|a| a.lista = false);
                s.escudo.bloqueados_por_windows = vec!["Dolphin.exe".into()];
            });
        }),
        con(foto("d14-mas-lejos", "dolphin-lejos", calma), enterado),
        foto("d15-no-se-deja", "dolphin-no-se-deja", calma),
        foto("d16-bloqueada", "dolphin-bloqueada", calma),
        foto("d20-entrar", "dolphin-entrar", calma),
        foto("d21-entrando", "dolphin-entrando", calma),
        con(foto("d22-dentro", "dolphin-dentro", calma), enterado),
        con(foto("d23-me-falta", "dolphin-me-falta", calma), enterado),
        foto("d24-mi-version", "dolphin-mi-version", calma),
        foto("d25-tarde", "dolphin-tarde", calma),
        foto("d26-cerro", "dolphin-cerro", calma),
        foto("d27-sala-de-antes", "dolphin-sala-de-antes", calma),
        con(
            foto("d30-hoja-listos", "dolphin-listos", abre!(Hoja::ComoJugar)),
            enterado,
        ),
        con(
            foto("d31-hoja-falta", "dolphin-falta", abre!(Hoja::ComoJugar)),
            enterado,
        ),
        foto(
            "d32-hoja-pregunta",
            "dolphin-pregunta",
            abre!(Hoja::ComoJugar),
        ),
        foto("d32b-hoja-a-mano", "dolphin-a-mano", abre!(Hoja::ComoJugar)),
        foto("d33-hoja-entro", "dolphin-dentro", abre!(Hoja::ComoJugar)),
        con(
            foto("d34-hoja-persona", "dolphin-falta", |t| {
                let v = amigo(t, "Diego")?;
                hoja(t, Hoja::Persona(v));
                Ok(())
            }),
            enterado,
        ),
    ]
}

fn piloto(e: &mut Estado, f: impl FnOnce(&mut Piloto)) {
    en_sala(e, |s| {
        if let Some(p) = &mut s.piloto {
            f(p);
        }
    });
}

/// Ya leyó el aviso de una sola vez.
fn enterado(e: &mut Estado) {
    portadas(e);
    e.ajustes.leyo_piloto = true;
}
