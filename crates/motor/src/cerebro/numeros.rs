//! El número de 16 cifras de cada persona que se ve en la pantalla. Cada cuenta tarda décimas de segundo y ocupa 64 MB.
use super::Cerebro;
use crate::avisos::Aviso;
use comun::Id;
use red::Numero;
use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};

/// Después de la cuenta de un desconocido se descansa este tanto de lo que tardó: por muchos que toquen, esta PC les dedica
/// como mucho una décima parte de su tiempo.
const DESCANSO: u32 = 9;
/// Lo más que se descansa. `tardó` cuenta también la espera por otra cuenta que ya estuviera en marcha.
const DESCANSO_MAXIMO: Duration = Duration::from_secs(5);
/// Números que se recuerdan de gente que ya no está a la vista.
const TOPE: usize = 300;

#[derive(Default)]
pub(super) struct Numeros {
    sabidos: BTreeMap<Id, String>,
    contando: bool,
    /// Cuándo le toca al siguiente desconocido.
    extranos: Option<Instant>,
}

impl Numeros {
    /// Lo guardado: lo que no sea un número se vuelve a calcular.
    pub fn recordar(mut guardados: BTreeMap<Id, String>) -> Self {
        guardados.retain(|_, n| n.len() == 16 && n.parse::<Numero>().is_ok());
        Numeros {
            sabidos: guardados,
            ..Numeros::default()
        }
    }
    /// Vacío mientras no se sabe.
    pub fn de(&self, id: &Id) -> String {
        self.sabidos.get(id).cloned().unwrap_or_default()
    }
}

impl Cerebro {
    /// Desconocidos cuyo número está a la vista: quien pide amistad y la gente de la sala.
    fn extranos_a_la_vista(&self) -> impl Iterator<Item = Id> {
        let sala = self.sala.iter();
        let gente = sala.flat_map(|s| {
            let gente = s.gente.iter().map(|p| p.id);
            gente.chain(s.tocando.iter().map(|t| t.de))
        });
        gente.chain(self.pendientes.recibidas.iter().map(|s| s.de))
    }

    /// Calcula el siguiente que falte, de uno en uno: primero los de mis amigos.
    pub(super) fn pedir_numeros(&mut self) {
        if self.numeros.contando {
            return;
        }
        let falta = |id: &Id| !self.numeros.sabidos.contains_key(id);
        let amigo = self.amigos.iter().map(|a| a.id).find(falta);
        let descansa = self.numeros.extranos.is_some_and(|t| Instant::now() < t);
        let extrano = || {
            let mut v = self.extranos_a_la_vista();
            v.find(falta).filter(|_| !descansa)
        };
        let Some(id) = amigo.or_else(extrano) else {
            return;
        };
        self.numeros.contando = true;
        self.lanzar(async move {
            let desde = Instant::now();
            let numero = Numero::de(&id).await.to_string();
            Some(Aviso::Numero(id, numero, desde.elapsed()))
        });
    }

    pub(super) fn numero_listo(&mut self, id: Id, numero: String, tardo: Duration) {
        self.numeros.contando = false;
        if !self.es_amigo(id) {
            let descanso = (tardo * DESCANSO).min(DESCANSO_MAXIMO);
            self.numeros.extranos = Some(Instant::now() + descanso);
            self.luego(descanso, Aviso::OtroNumero);
        }
        self.numeros.sabidos.insert(id, numero);
        if self.numeros.sabidos.len() > TOPE {
            let quedan: HashSet<Id> = self
                .extranos_a_la_vista()
                .chain(self.amigos.iter().map(|a| a.id))
                .collect();
            self.numeros.sabidos.retain(|id, _| quedan.contains(id));
        }
        self.guardar_numeros();
    }

    /// Se guardan los de quienes también se guardan: amigos y solicitudes.
    pub(super) fn guardar_numeros(&self) {
        let recibidas = self.pendientes.recibidas.iter().map(|s| s.de);
        let guardados: BTreeMap<Id, String> = self
            .amigos
            .iter()
            .map(|a| a.id)
            .chain(recibidas)
            .filter_map(|id| Some((id, self.numeros.sabidos.get(&id)?.clone())))
            .collect();
        self.escritor.guardar("numeros", &guardados);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_guardado_que_no_es_un_numero_no_se_cree() {
        let n = |s: &str| s.to_string();
        let guardados = BTreeMap::from([
            (Id([1; 32]), n("4242424242424242")),
            (Id([2; 32]), n("4242424242424243")),
            (Id([3; 32]), n("4242 4242 4242 4242")),
            (Id([4; 32]), n("")),
        ]);
        let v = Numeros::recordar(guardados);
        assert_eq!(v.de(&Id([1; 32])), "4242424242424242");
        for i in 2..=4 {
            assert_eq!(v.de(&Id([i; 32])), "");
        }
    }
}
