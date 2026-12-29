//! Prueba la tarjeta de verdad: la crea, manda y recibe paquetes por ella, comprueba que los avisos y los grupos de los
//! juegos pasan, la quita y mira que no quede nada. CAMBIA EL SISTEMA mientras corre (en Windows instala el controlador de
//! Wintun y al final lo quita; en Linux pone reglas en el firewall): está hecha para una máquina desechable.
//!
//! `prueba_real [informe.json]`, como administrador (en Linux, con `sudo`). Sale con 0 solo si todo salió bien.
//! `prueba_real informe.json --repetir 4` abre y cierra la tarjeta muchas veces: cuatro por cada pausa, con el procesador libre y ocupado.
#[cfg_attr(windows, path = "prueba_real/windows.rs")]
#[cfg_attr(not(windows), path = "prueba_real/linux.rs")]
mod prueba;

fn main() {
    prueba::main();
}
