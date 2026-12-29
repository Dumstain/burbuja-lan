//! Lo que se suelta en la ventana. Casi todo termina en una pregunta y el motor solo recuerda la última cápsula que miró, así que
//! se hace fila: se atiende uno a la vez, en su orden, y nada se mira hasta que se pueda preguntar por él.
use super::{Asunto, Hoja, Interfaz, ParaQue, Sonido, partida::Sigue};
use eframe::egui::Context;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
};

/// Las que la biblioteca de imágenes sabe abrir (ver `image` en el Cargo.toml de la raíz).
const IMAGENES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "bmp"];
#[cfg(windows)]
const PROGRAMAS: [&str; 3] = ["exe", "lnk", "url"];
#[cfg(not(windows))]
const PROGRAMAS: [&str; 5] = ["exe", "desktop", "sh", "appimage", "x86_64"];
/// Con más, alguien soltó una carpeta entera sin querer.
const TOPE: usize = 50;

#[derive(Default)]
pub struct Fila(VecDeque<Formado>);

struct Formado {
    que: ParaQue,
    ruta: PathBuf,
    /// Se soltó en la ventana. Si no, se eligió desde la hoja que lo pedía.
    suelto: bool,
}

impl Interfaz {
    /// Lo que se soltó de una vez. De varias imágenes, la foto es la primera.
    pub fn soltar_todo(&mut self, ctx: &Context, rutas: impl IntoIterator<Item = PathBuf>) {
        let mut con_foto = false;
        for ruta in rutas {
            if !(es(&ruta, &IMAGENES) && std::mem::replace(&mut con_foto, true)) {
                self.soltar(ctx, ruta);
            }
        }
    }

    pub fn soltar(&mut self, ctx: &Context, ruta: PathBuf) {
        // Con la pregunta de una cápsula abierta, lo que se suelte es su programa, se llame como se llame.
        if let (Some(Hoja::ProgramaCapsula), Some(p)) =
            (self.hojas.cual(), &self.memoria.por_encender)
        {
            return self.elegido(ParaQue::Programa(p.id.clone()), ruta);
        }
        let piloto = self.visto.sala.as_ref().and_then(|s| s.piloto.as_ref());
        if let Some(p) = piloto.filter(|p| es(&ruta, p.emulador.extensiones())) {
            return self.elegido(ParaQue::DelEmulador(p.emulador, Sigue::Nada), ruta);
        }
        let que = if es(&ruta, &IMAGENES) {
            ParaQue::MiFoto
        } else if self.nacer.is_some() {
            return self.sonidos.push((Sonido::Error, 0.));
        } else if es_capsula(&ruta) {
            ParaQue::Capsula
        } else if es(&ruta, &PROGRAMAS) {
            ParaQue::Juego
        } else {
            return self.quejarse(ctx, self.frases().archivo_ajeno);
        };
        self.formar(ctx, que, ruta, true);
    }

    /// Al final de la fila, si no estaba ya: ni en ella, ni mirándose, ni en la pregunta puesta.
    pub(super) fn formar(&mut self, ctx: &Context, que: ParaQue, ruta: PathBuf, suelto: bool) {
        let mira = |a: &Asunto| match (a, &que) {
            (Asunto::MirarCapsula(r), ParaQue::Capsula)
            | (Asunto::AgregarJuego(r), ParaQue::Juego) => *r == ruta,
            _ => false,
        };
        let (cual, m) = (self.hojas.cual(), &self.memoria);
        let puesta = match cual {
            Some(Hoja::InstalarCapsula) => m.por_instalar.as_ref().and_then(|p| p.ruta()),
            Some(Hoja::Atajo) => m.por_agregar.as_ref().map(|p| &p.ruta),
            _ => None,
        };
        let ya = puesta == Some(&ruta)
            || self.fila.0.iter().any(|f| f.ruta == ruta)
            || self.mandados.alguno(mira)
            || self.por_abrir.iter().any(|(a, _)| mira(a));
        if !ya && self.fila.0.len() < TOPE {
            self.fila.0.push_back(Formado { que, ruta, suelto });
        }
        self.atender_fila(ctx);
    }

    /// Le toca al que sigue, si ya no hay nada que contestar ni que esperar.
    pub(super) fn atender_fila(&mut self, ctx: &Context) {
        let puede_salir_una = |a: &Asunto| {
            matches!(
                a,
                Asunto::MirarCapsula(_)
                    | Asunto::InstalarCapsula(_)
                    | Asunto::MirarOferta
                    | Asunto::InstalarOferta
                    | Asunto::MirarPrograma { .. }
                    | Asunto::AgregarJuego(_)
                    | Asunto::MoverJuego { .. }
            )
        };
        while self.por_abrir.is_empty()
            && !self.mandados.alguno(puede_salir_una)
            && self.puede_preguntar()
        {
            let Some(Formado { que, ruta, suelto }) = self.fila.0.pop_front() else {
                return;
            };
            match que {
                ParaQue::MiFoto if suelto && self.nacer.is_none() => self.abrir(ctx, Hoja::Tu),
                ParaQue::Juego if suelto => {
                    let juego = self.visto.sala.as_ref().and_then(|s| s.juego.as_ref());
                    // Si la sala pregunta dónde está el mío, con esto queda contestado: no hay más que ver.
                    if juego.is_none_or(|j| j.mio.is_some()) {
                        self.memoria.juegos.en_capsulas(false);
                        self.abrir(ctx, Hoja::Juegos);
                    }
                }
                _ => {}
            }
            self.elegido(que, ruta);
        }
    }
}

pub(super) fn es_capsula(ruta: &Path) -> bool {
    es(ruta, &["burbuja"])
}

fn es(ruta: &Path, lista: &[&str]) -> bool {
    let extension = ruta.extension().map(|e| e.to_string_lossy().to_lowercase());
    extension.is_some_and(|e| lista.contains(&&*e))
}
