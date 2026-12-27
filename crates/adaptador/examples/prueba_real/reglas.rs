//! Las reglas del firewall que Burbuja dejó puestas, vistas desde fuera.
use super::{que, sistema};
use serde_json::{Value, json};

fn regla() -> String {
    format!("{}-sala", comun::NOMBRE)
}

/// Cuenta también la que solo existe mientras se cambian las otras: puesta después, sobra.
pub fn cuantas() -> usize {
    con_nombre(&regla()) + con_nombre(&format!("{}-cambio", comun::NOMBRE))
}
fn con_nombre(regla: &str) -> usize {
    let (hay, texto) = sistema(
        "netsh.exe",
        &[
            "advfirewall",
            "firewall",
            "show",
            "rule",
            &format!("name={regla}"),
        ],
    );
    if hay { texto.matches(regla).count() } else { 0 }
}
/// Las reglas como las guarda Windows. netsh no enseña a qué tarjeta están atadas.
pub fn guardadas() -> Vec<String> {
    const DONDE: &str = r"HKLM\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
    let regla = regla();
    let (_, texto) = sistema("reg.exe", &["query", DONDE, "/f", &regla, "/d"]);
    let nombre = format!("|Name={regla}|");
    let nuestras = texto.lines().filter(|l| l.contains(&nombre));
    nuestras.map(|l| l.trim().to_string()).collect()
}
/// La de la sala solo vale para la tarjeta de Burbuja y su red; la del cable, solo para este programa por UDP.
pub fn estrechas() -> Result<Value, String> {
    let v = guardadas();
    let yo = std::env::current_exe().unwrap();
    let programa = format!("|App={}|", yo.display());
    let tiene = |que: &[&str]| {
        v.iter()
            .filter(|l| que.iter().all(|q| l.contains(q)))
            .count()
    };
    let sala = tiene(&[
        "|Dir=In|",
        "|IF={3F0F6F0E-7C1B-4B7A-9D1E-B0BB0B0A5A1A}|",
        "|RA4=192.168.213.0/255.255.255.0|",
    ]);
    let cable = tiene(&["|Dir=In|", "|Protocol=17|", &programa]);
    que((v.len(), sala, cable) == (2, 1, 1), json!(v))
}
