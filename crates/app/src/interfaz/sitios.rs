//! Los lugares del mar. Cada persona conserva el suyo mientras siga ahí: nadie brinca porque otro llegue o se vaya.
use comun::Id;

/// Uno de los lugares fijos: posición, radio y distancia, en las unidades de la escena.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sitio {
    pub lugar: (f32, f32),
    pub radio: f32,
    pub prof: f32,
}
const fn s(x: f32, y: f32, radio: f32, prof: f32) -> Sitio {
    Sitio {
        lugar: (x, y),
        radio,
        prof,
    }
}

pub const DESPIERTOS: [Sitio; 8] = [
    s(-0.235, 0.085, 0.062, 10.),
    s(0.240, 0.055, 0.062, 10.),
    s(-0.150, 0.225, 0.050, 11.),
    s(0.165, 0.215, 0.050, 11.),
    s(-0.345, -0.005, 0.050, 11.),
    s(0.345, -0.010, 0.050, 11.),
    s(-0.345, 0.165, 0.044, 12.),
    s(0.360, 0.170, 0.044, 12.),
];
pub const DORMIDOS: [Sitio; 6] = [
    s(-0.205, -0.128, 0.033, 13.),
    s(0.195, -0.124, 0.030, 14.),
    s(-0.295, -0.152, 0.028, 15.),
    s(0.295, -0.152, 0.028, 15.),
    s(-0.100, -0.145, 0.026, 16.),
    s(0.095, -0.145, 0.026, 16.),
];
/// Fuera de mi burbuja abierta. La derecha primero: quien toca llega por donde está el sol.
pub const FUERA: [Sitio; 6] = [
    s(0.400, 0.110, 0.046, 11.),
    s(-0.400, 0.110, 0.046, 11.),
    s(0.410, -0.035, 0.042, 11.5),
    s(-0.410, -0.035, 0.042, 11.5),
    s(0.410, 0.235, 0.040, 12.),
    s(-0.410, 0.235, 0.040, 12.),
];
/// La burbuja «+».
pub const RADIO_MAS: f32 = 0.036;

/// Quién está en cada lugar de una fila de `N`.
#[derive(Clone, Debug)]
pub struct Fila<const N: usize>([Option<Id>; N]);
impl<const N: usize> Default for Fila<N> {
    fn default() -> Self {
        Fila([None; N])
    }
}

impl<const N: usize> Fila<N> {
    /// Reparte los lugares, a lo más `tope`. Van primero en la lista quienes más importa ver: si no caben todos, los
    /// últimos ceden el suyo. Devuelve quiénes se quedaron sin lugar.
    pub fn repartir(&mut self, gente: &[Id], tope: usize) -> Vec<Id> {
        let (caben, sobran) = gente.split_at(gente.len().min(tope.min(N)));
        for lugar in &mut self.0 {
            if lugar.is_some_and(|id| !caben.contains(&id)) {
                *lugar = None;
            }
        }
        for id in caben {
            if self.donde(*id).is_none()
                && let Some(libre) = self.0.iter_mut().find(|l| l.is_none())
            {
                *libre = Some(*id);
            }
        }
        sobran.to_vec()
    }

    pub fn donde(&self, id: Id) -> Option<usize> {
        self.0.iter().position(|l| *l == Some(id))
    }

    pub fn en(&self, i: usize) -> Option<Id> {
        self.0.get(i).copied().flatten()
    }

    /// El primer lugar que nadie ocupa.
    pub fn libre(&self) -> Option<usize> {
        self.0.iter().position(Option::is_none)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn id(n: u8) -> Id {
        Id([n; 32])
    }

    #[test]
    fn cada_quien_conserva_su_lugar() {
        let mut f = Fila::<4>::default();
        assert!(f.repartir(&[id(1), id(2), id(3)], 4).is_empty());
        assert_eq!(f.donde(id(3)), Some(2));
        // Se va el primero: los demás no se mueven, y quien llega ocupa el hueco.
        f.repartir(&[id(2), id(3)], 4);
        assert_eq!((f.donde(id(2)), f.donde(id(3))), (Some(1), Some(2)));
        assert_eq!(f.libre(), Some(0));
        f.repartir(&[id(9), id(2), id(3)], 4);
        assert_eq!(f.donde(id(9)), Some(0));
    }

    #[test]
    fn quien_no_cabe_se_dice_y_cede_el_ultimo() {
        let mut f = Fila::<4>::default();
        f.repartir(&[id(1), id(2), id(3)], 3);
        // Llega alguien que importa más: va primero, y el último pierde su lugar.
        assert_eq!(f.repartir(&[id(7), id(1), id(2), id(3)], 3), vec![id(3)]);
        assert_eq!(f.donde(id(3)), None);
        assert_eq!(f.donde(id(1)), Some(0));
        assert_eq!(f.donde(id(7)), Some(2));
        assert_eq!(f.libre(), Some(3));
    }
}
