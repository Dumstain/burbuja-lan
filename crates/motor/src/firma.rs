//! Dos cosas firmadas con la llave de identidad: «estoy en esta sala con este cable» y «sigo aquí, y te lo digo a ti». La primera no
//! caduca: un anfitrión tramposo puede guardarla y enseñarla otro día. La segunda contesta a un número que nadie había visto.
use crate::mensajes::ClaveSala;
use comun::Id;
use iroh::{PublicKey, SecretKey, Signature};
use red::Llave;
use serde::{Deserialize, Serialize};

/// Un número al azar que se le manda a alguien para que lo firme.
pub(crate) type Reto = [u8; 16];

/// En qué sala y con qué cable está quien firma.
#[derive(Clone, Copy)]
pub(crate) struct Lugar<'a> {
    pub sala: &'a ClaveSala,
    pub anfitrion: Id,
    pub cable: Id,
}

/// 64 bytes en dos mitades: `serde` no sabe leer un arreglo tan largo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Firma([u8; 32], [u8; 32]);

impl Lugar<'_> {
    /// Quién abrió la sala también se firma: otro anfitrión no puede reusarla en una suya con la misma clave.
    fn estoy(&self) -> Vec<u8> {
        let partes: [&[u8]; 4] = [
            b"burbuja/en-la-sala/1\0",
            self.sala,
            &self.anfitrion.0,
            &self.cable.0,
        ];
        partes.concat()
    }
    fn sigo(&self, para: Id, reto: &Reto) -> Vec<u8> {
        let partes: [&[u8]; 6] = [
            b"burbuja/sigo-aqui/1\0",
            self.sala,
            &self.anfitrion.0,
            &self.cable.0,
            &para.0,
            reto,
        ];
        partes.concat()
    }
}

impl Firma {
    pub fn nueva(yo: &Llave, sala: &ClaveSala, anfitrion: Id, cable: Id) -> Firma {
        let lugar = Lugar {
            sala,
            anfitrion,
            cable,
        };
        Self::firmar(yo, &lugar.estoy())
    }
    pub fn vale(&self, de: Id, sala: &ClaveSala, anfitrion: Id, cable: Id) -> bool {
        let lugar = Lugar {
            sala,
            anfitrion,
            cable,
        };
        self.es_de(de, &lugar.estoy())
    }

    /// Lo que contesto al reto de `para`.
    pub fn sigo_aqui(yo: &Llave, mio: Lugar, para: Id, reto: &Reto) -> Firma {
        Self::firmar(yo, &mio.sigo(para, reto))
    }
    /// `de` contestó el reto que le mandé yo.
    pub fn contesta(&self, de: Id, suyo: Lugar, yo: Id, reto: &Reto) -> bool {
        self.es_de(de, &suyo.sigo(yo, reto))
    }

    fn firmar(yo: &Llave, dicho: &[u8]) -> Firma {
        let firma = SecretKey::from_bytes(&yo.secreto()).sign(dicho).to_bytes();
        let (mut a, mut b) = ([0; 32], [0; 32]);
        a.copy_from_slice(&firma[..32]);
        b.copy_from_slice(&firma[32..]);
        Firma(a, b)
    }
    fn es_de(&self, quien: Id, dicho: &[u8]) -> bool {
        let mut firma = [0; 64];
        firma[..32].copy_from_slice(&self.0);
        firma[32..].copy_from_slice(&self.1);
        let firma = Signature::from_bytes(&firma);
        PublicKey::from_bytes(&quien.0).is_ok_and(|llave| llave.verify(dicho, &firma).is_ok())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_vale_para_lo_que_dice() {
        let (yo, otra) = (Llave::nueva(), Llave::nueva().id());
        let (sala, cable) = ([3; 16], Llave::nueva().id());
        let f = Firma::nueva(&yo, &sala, otra, cable);
        assert!(f.vale(yo.id(), &sala, otra, cable));
        assert!(!f.vale(otra, &sala, otra, cable), "de otra persona");
        assert!(!f.vale(yo.id(), &[4; 16], otra, cable), "de otra sala");
        assert!(!f.vale(yo.id(), &sala, yo.id(), cable), "de otro anfitrión");
        assert!(!f.vale(yo.id(), &sala, otra, otra), "con otro cable");
        assert!(
            !f.vale(Id([0xff; 32]), &sala, otra, cable),
            "llave imposible"
        );
        assert!(!Firma([0; 32], [0; 32]).vale(yo.id(), &sala, otra, cable));
    }

    #[test]
    fn contestar_un_reto_no_sirve_para_otro() {
        let (yo, ana, beto) = (Llave::nueva(), Llave::nueva().id(), Llave::nueva().id());
        let (sala, cable, reto) = ([3; 16], Llave::nueva().id(), [8; 16]);
        let lugar = Lugar {
            sala: &sala,
            anfitrion: ana,
            cable,
        };
        let f = Firma::sigo_aqui(&yo, lugar, beto, &reto);
        assert!(f.contesta(yo.id(), lugar, beto, &reto));
        assert!(!f.contesta(yo.id(), lugar, beto, &[9; 16]), "de otra vez");
        assert!(!f.contesta(yo.id(), lugar, ana, &reto), "a otra persona");
        assert!(!f.contesta(beto, lugar, beto, &reto), "de otra persona");
        let otro = Lugar {
            cable: ana,
            ..lugar
        };
        assert!(!f.contesta(yo.id(), otro, beto, &reto), "con otro cable");
        // Una no se puede pasar por la otra.
        assert!(!f.vale(yo.id(), &sala, ana, cable));
        let vieja = Firma::nueva(&yo, &sala, ana, cable);
        assert!(!vieja.contesta(yo.id(), lugar, beto, &reto));
    }
}
