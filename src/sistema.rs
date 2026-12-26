//! Disco, batería y memoria.
use std::path::Path;
use std::process::Command;

use nix::sys::statvfs::statvfs;

use crate::proceso::correr;

/// Los dígitos que hay justo antes de `marca`.
fn numero_antes<'a>(s: &'a str, marca: &str) -> Option<(&'a str, &'a str)> {
    let fin = s.find(marca)?;
    let ini = s[..fin].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    (ini < fin).then(|| (&s[ini..fin], &s[fin + marca.len()..]))
}

fn bateria(s: &str) -> Option<String> {
    let (n, resto) = numero_antes(s, "%; ")?;
    let estado = resto.split_once(';')?.0.trim();
    let estado = match estado {
        "charging" => "cargando",
        "discharging" => "en uso",
        "charged" => "cargada",
        "AC attached" => "enchufada",
        "finishing charge" => "terminando",
        otro => otro,
    };
    Some(format!("Batería: {n} %, {estado}"))
}

fn memoria(s: &str) -> Option<String> {
    let resto = &s[s.find("free percentage: ")?..];
    Some(format!("Memoria: {} % disponible", numero_antes(resto, "%")?.0))
}

pub fn estado(casa: &Path) -> Vec<String> {
    let disco = statvfs(casa).map_or("Disco: sin datos".into(), |d| {
        let gb = |bloques: u64| bloques as f64 * d.fragment_size() as f64 / 1e9;
        format!("Disco: {:.0} GB libres de {:.0}", gb(d.blocks_available().into()), gb(d.blocks().into()))
    });
    let b = correr(Command::new("pmset").args(["-g", "batt"]), 5).texto();
    let m = correr(Command::new("memory_pressure").arg("-Q"), 5).texto();
    vec![disco, bateria(&b).unwrap_or("Batería: sin datos".into()), memoria(&m).unwrap_or("Memoria: sin datos".into())]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn textos() {
        let s = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t80%; AC attached; not charging";
        assert_eq!(bateria(s).as_deref(), Some("Batería: 80 %, enchufada"));
        assert_eq!(bateria("nada"), None);
        assert_eq!(
            memoria("x: 1%\nSystem-wide memory free percentage: 61%\n").as_deref(),
            Some("Memoria: 61 % disponible")
        );
    }
}
