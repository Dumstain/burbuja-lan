use comun::Id;
use iroh::{EndpointId, SecretKey};
use std::fmt;

/// Llave secreta Ed25519. La de identidad se guarda y dura para siempre; la de cada cable se tira al cerrar la sala.
#[derive(Clone)]
pub struct Llave(SecretKey);

impl Llave {
    pub fn nueva() -> Self {
        Llave(SecretKey::generate())
    }
    pub fn de_bytes(bytes: &[u8; 32]) -> Self {
        Llave(SecretKey::from_bytes(bytes))
    }
    /// Los 32 bytes secretos, para guardarlos cifrados. Quien los tenga puede hacerse pasar por esta persona.
    pub fn secreto(&self) -> [u8; 32] {
        self.0.to_bytes()
    }
    pub fn id(&self) -> Id {
        id_de(self.0.public())
    }
    pub(crate) fn iroh(&self) -> &SecretKey {
        &self.0
    }
}

impl fmt::Debug for Llave {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Llave(de {})", self.id().corta())
    }
}

pub(crate) fn id_de(e: EndpointId) -> Id {
    Id(*e.as_bytes())
}

/// `None` si los 32 bytes no son una llave pública posible.
pub(crate) fn a_iroh(id: &Id) -> Option<EndpointId> {
    EndpointId::from_bytes(&id.0).ok()
}
