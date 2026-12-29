//! Lo que la interfaz pide de fuera de ella: elegir un archivo, instalarse, quitarse. La aplicación trae los de verdad;
//! las pruebas y las fotos, unos que no tocan la computadora.
use comun::{Id, api::Emulador};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueArchivo {
    Imagen,
    /// Un juego.
    Programa,
    Capsula,
    /// El programa de una cápsula, que se puede llamar de una de estas formas.
    Llamado(Vec<String>),
    /// Un juego de los que abre ese emulador.
    DelEmulador(Emulador),
}

/// Las terminaciones de esos nombres. Nada si alguno no tiene: entonces hay que enseñar todos los archivos.
pub fn terminaciones(nombres: &[String]) -> Option<Vec<&str>> {
    let mut todas: Vec<&str> = nombres
        .iter()
        .map(|n| Path::new(n).extension()?.to_str())
        .collect::<Option<_>>()?;
    todas.sort_unstable();
    todas.dedup();
    (!todas.is_empty()).then_some(todas)
}

/// Cómo está la copia de Burbuja del menú Inicio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Copia {
    /// No hay nada que ofrecer: ya está, o aquí la pone el paquete.
    #[default]
    AlDia,
    Falta,
    /// Está, pero la que se abrió es más nueva.
    Vieja,
}

/// Lo que la persona pidió para cuando Burbuja termine de cerrar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlCerrar {
    /// Quitarse de esta PC. `perfil`: también lo mío, sin vuelta atrás.
    Quitar { perfil: bool },
    /// Solo lo mío: aquí no hay nada instalado.
    BorrarPerfil,
}

/// Cómo va lo que se está bajando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Avance {
    /// En qué tanto por ciento.
    Va(u8),
    /// Completa y comprobada.
    Lista,
}

pub trait Servicios {
    /// Abre el selector del sistema sin detener la ventana. El canal se cierra vacío si la persona se arrepiente.
    fn elegir(&self, que: QueArchivo, titulo: &str) -> Receiver<PathBuf>;
    /// Mira el disco: se pregunta al abrir y después de instalar, no en cada cuadro.
    fn copia(&self) -> Copia;
    /// Deja esta misma Burbuja en el menú Inicio, o cambia la que había por esta.
    fn instalar(&self) -> anyhow::Result<()>;
    /// Si hay algo que quitar de esta PC.
    fn se_puede_quitar(&self) -> bool;
    /// Si al quitar Burbuja el sistema va a pedir permiso. Mirarlo tarda un poco; sin respuesta, no se sabe.
    fn pedira_permiso(&self) -> Receiver<bool>;
    /// Pide ese permiso, si hace falta, y quita lo que solo un administrador puede. El canal contesta o se cierra al terminar,
    /// haya dicho la persona que sí o que no.
    fn quitar_con_permiso(&self) -> Receiver<()>;
    fn al_cerrar(&self, que: AlCerrar);
    /// Abre la lista de licencias que viene dentro del programa.
    fn abrir_licencias(&self) -> anyhow::Result<()>;
    /// El número de alguien de quien solo se tiene la llave. Calcularlo tarda; el canal se cierra vacío si no se pudo.
    fn numero_de(&self, quien: Id) -> Receiver<String>;
    /// Borra lo que sobró de la vez pasada y, si `pregunta`, contesta si hay una Burbuja más nueva de la que avisar. A GitHub le
    /// pregunta a lo más una vez al día, aunque se llame más.
    fn buscar_version(&self, pregunta: bool) -> Receiver<()>;
    /// No volver a avisar de esa hasta mañana, o hasta la que siga.
    fn dejar_version(&self);
    /// La baja y la comprueba. Si el canal se cierra sin decir que está lista, no se pudo; soltarlo la cancela. Nada si aquí no
    /// se puede cambiar el programa: entonces hay que ir a la página.
    fn bajar_version(&self) -> Option<Receiver<Avance>>;
    /// Abre la que se bajó, que le va a pedir el lugar a esta. El canal se cierra si no llegó a pedirlo.
    fn abrir_version(&self) -> Receiver<()>;
}

/// No hace nada y lo dice: para fotos, videos y pruebas.
#[derive(Default)]
pub struct Ninguno {
    pub instalable: bool,
    /// Quitar Burbuja pediría permiso.
    pub con_permiso: bool,
    /// Hay una versión nueva. Al bajarla se queda en ese tanto por ciento o, si no lo dice, falla.
    pub version: Option<Option<u8>>,
    pub bajando: RefCell<Vec<Sender<Avance>>>,
}
impl Servicios for Ninguno {
    fn elegir(&self, _: QueArchivo, _: &str) -> Receiver<PathBuf> {
        std::sync::mpsc::channel().1
    }
    fn copia(&self) -> Copia {
        if self.instalable {
            Copia::Falta
        } else {
            Copia::AlDia
        }
    }
    fn instalar(&self) -> anyhow::Result<()> {
        Ok(())
    }
    fn se_puede_quitar(&self) -> bool {
        self.instalable
    }
    fn pedira_permiso(&self) -> Receiver<bool> {
        let (dice, oye) = std::sync::mpsc::channel();
        let _ = dice.send(self.con_permiso);
        oye
    }
    fn quitar_con_permiso(&self) -> Receiver<()> {
        std::sync::mpsc::channel().1
    }
    fn al_cerrar(&self, _: AlCerrar) {}
    fn abrir_licencias(&self) -> anyhow::Result<()> {
        Ok(())
    }
    fn numero_de(&self, _: Id) -> Receiver<String> {
        std::sync::mpsc::channel().1
    }
    fn buscar_version(&self, pregunta: bool) -> Receiver<()> {
        let (dice, oye) = std::sync::mpsc::channel();
        if pregunta && self.version.is_some() {
            let _ = dice.send(());
        }
        oye
    }
    fn dejar_version(&self) {}
    fn bajar_version(&self) -> Option<Receiver<Avance>> {
        let (dice, oye) = std::sync::mpsc::channel();
        if let Some(va) = self.version? {
            let _ = dice.send(Avance::Va(va));
            self.bajando.borrow_mut().push(dice);
        }
        Some(oye)
    }
    fn abrir_version(&self) -> Receiver<()> {
        std::sync::mpsc::channel().1
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn el_selector_ensena_lo_que_busca_la_capsula() {
        let de = |nombres: &[&str]| {
            let nombres: Vec<String> = nombres.iter().map(|n| (*n).into()).collect();
            super::terminaciones(&nombres).map(|t| t.join(" "))
        };
        assert_eq!(de(&["mp_server.py"]).as_deref(), Some("py"));
        let varios = de(&["servidor.exe", "servidor.x86_64", "otro.exe"]);
        assert_eq!(varios.as_deref(), Some("exe x86_64"));
        // En Linux un programa puede no tener terminación: se enseña todo.
        assert_eq!(de(&["servidor.exe", "servidor"]), None);
        assert_eq!(de(&[]), None);
    }
}
