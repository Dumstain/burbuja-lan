//! Las imágenes de los demás: cuáles faltan, a quién se le piden y cuándo se borran.
use super::Cerebro;
use crate::{
    avisos::Aviso,
    cubeta::Cubeta,
    imagenes::Huella,
    mensajes::{MsjPuerta, MsjSala},
};
use comun::{Id, api::Foto};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

/// Después de este rato se puede volver a pedir una imagen que no llegó.
const PEDIR_OTRA_VEZ: Duration = Duration::from_secs(20);
/// Una que llegó y no sirve no va a mejorar pronto.
const TRAS_UNA_MALA: Duration = Duration::from_secs(600);

struct Pedida {
    hasta: Instant,
    /// Ya llegó y se está mirando: otra igual no hace falta.
    llego: bool,
}

pub(super) struct Pedidas {
    cuales: HashMap<Huella, Pedida>,
    /// Entre todas las personas: alguien con muchas llaves puede inventar cuantas fotos quiera.
    tope: Cubeta,
}
impl Default for Pedidas {
    fn default() -> Self {
        Pedidas {
            cuales: HashMap::new(),
            tope: Cubeta::cada(Duration::from_secs(2), 40),
        }
    }
}

impl Cerebro {
    /// Si es una imagen que no tengo y no acabo de pedir, dice cuál pedir.
    fn falta_imagen(&mut self, foto: &Foto) -> Option<Huella> {
        let Foto::Imagen(h) = *foto else { return None };
        let ahora = Instant::now();
        self.pedidas.cuales.retain(|_, p| p.hasta > ahora);
        if self.pedidas.cuales.contains_key(&h)
            || self.album.dar(&h).is_some()
            || !self.pedidas.tope.cabe(ahora)
        {
            return None;
        }
        let pedida = Pedida {
            hasta: ahora + PEDIR_OTRA_VEZ,
            llego: false,
        };
        self.pedidas.cuales.insert(h, pedida);
        Some(h)
    }

    pub(super) fn pedir_foto_a_amigo(&mut self, de: Id) {
        let foto = self.amigos.iter().find(|a| a.id == de).map(|a| &a.foto);
        let (Some(foto), Some(_)) = (foto.cloned(), self.salida_a(de)) else {
            return;
        };
        if let Some(h) = self.falta_imagen(&foto) {
            self.decir(de, MsjPuerta::DameImagen(h));
        }
    }
    pub(super) fn pedir_foto_en_sala(&mut self, id: Id) {
        let persona = self.sala.as_ref().and_then(|s| s.persona(id));
        let Some(foto) = persona
            .filter(|p| p.enlace.is_some())
            .map(|p| p.foto.clone())
        else {
            return;
        };
        if let Some(h) = self.falta_imagen(&foto) {
            self.decir_en_sala(id, MsjSala::DameImagen(h));
        }
    }
    /// Las que se perdieron en un corte, o no cupieron en el tope.
    pub(super) fn pedir_las_que_faltan(&mut self) {
        for id in self.amigos.iter().map(|a| a.id).collect::<Vec<_>>() {
            self.pedir_foto_a_amigo(id);
        }
        for id in self.gente_de_sala() {
            self.pedir_foto_en_sala(id);
        }
    }

    pub(super) fn dar_mi_foto(&mut self, a: Id, h: Huella) {
        let cabe = self
            .contactos
            .get_mut(&a)
            .is_some_and(|c| c.fotos.cabe(Instant::now()));
        let conocido = self.es_amigo(a) || self.gente_de_sala().contains(&a);
        if !cabe || !conocido || self.perfil.foto != Foto::Imagen(h) {
            return;
        }
        if let Some(salida) = self.salida_a(a) {
            let album = self.album.clone();
            self.lanzar_pesado(move || {
                if let Some(datos) = album.leer(&h) {
                    let _ = salida.try_send(MsjPuerta::Imagen(h, datos));
                }
                None
            });
        }
    }
    pub(super) fn dar_mi_foto_en_sala(&mut self, a: Id, h: Huella) {
        let Some(c) = self.sala.as_mut().and_then(|s| s.persona_mut(a)) else {
            return;
        };
        let Some(salida) = c.enlace.as_ref().map(|e| e.salida.clone()) else {
            return;
        };
        if self.perfil.foto != Foto::Imagen(h) || !c.fotos.cabe(Instant::now()) {
            return;
        }
        let album = self.album.clone();
        self.lanzar_pesado(move || {
            if let Some(datos) = album.leer(&h) {
                let _ = salida.try_send(MsjSala::Imagen(h, datos));
            }
            None
        });
    }

    /// Solo se mira si se pidió, y una vez.
    pub(super) fn llego_imagen(&mut self, h: Huella, datos: Vec<u8>) {
        let Some(p) = self.pedidas.cuales.get_mut(&h).filter(|p| !p.llego) else {
            return;
        };
        p.llego = true;
        let album = self.album.clone();
        self.lanzar_pesado(move || Some(Aviso::ImagenRecibida(h, album.poner_ajena(&h, &datos))));
    }
    pub(super) fn imagen_recibida(&mut self, h: Huella, bien: bool) {
        if bien {
            self.pedidas.cuales.remove(&h);
            self.despertar = true;
            // La que tenía antes esa persona ya no es de nadie.
            self.limpiar_album();
        } else if let Some(p) = self.pedidas.cuales.get_mut(&h) {
            p.hasta = Instant::now() + TRAS_UNA_MALA;
        }
    }

    /// Borra las imágenes que ya no son de nadie que yo conozca.
    pub(super) fn limpiar_album(&self) {
        let de_sala = self
            .sala
            .iter()
            .flat_map(|s| s.gente.iter().map(|p| &p.foto));
        let usadas: HashSet<Huella> = std::iter::once(&self.perfil.foto)
            .chain(self.amigos.iter().map(|a| &a.foto))
            .chain(de_sala)
            .filter_map(|f| match f {
                Foto::Imagen(h) => Some(*h),
                Foto::Figura(_) => None,
            })
            .collect();
        let album = self.album.clone();
        self.lanzar_pesado(move || {
            album.limpiar(&usadas);
            None
        });
    }
}
