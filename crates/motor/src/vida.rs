//! Saber, desde un trabajo suelto, si todavía existe aquello para lo que se lanzó.
use std::sync::{Arc, Weak};

/// La tiene la sala, o el servidor. Al soltarla, sus testigos lo notan.
#[derive(Default)]
pub(crate) struct Vida(Arc<()>);
pub(crate) struct Testigo(Weak<()>);

impl Vida {
    pub fn testigo(&self) -> Testigo {
        Testigo(Arc::downgrade(&self.0))
    }
}
impl Testigo {
    pub fn vive(&self) -> bool {
        self.0.strong_count() > 0
    }
}
