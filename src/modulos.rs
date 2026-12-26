//! Lo instalado con Homebrew, npm y pip. Solo consulta.
use std::process::Command;

use serde_json::Value;

use crate::proceso::{Salida, correr};
use crate::texto::ultima_linea;

pub struct Grupo {
    pub titulo: &'static str,
    /// (nombre, versión)
    pub items: Vec<(String, String)>,
    pub error: Option<String>,
}

fn pedir(programa: &str, args: &[&str]) -> Salida {
    let env = [("HOMEBREW_NO_AUTO_UPDATE", "1"), ("HOMEBREW_NO_ANALYTICS", "1"), ("NO_UPDATE_NOTIFIER", "1")];
    correr(Command::new(programa).args(args).envs(env), 60)
}

fn grupo(titulo: &'static str, s: &Salida, items: Option<Vec<(String, String)>>) -> Grupo {
    let error = items.is_none().then(|| match ultima_linea(&s.err) {
        e if e.is_empty() => "sin respuesta".into(),
        e => e,
    });
    let mut items = items.unwrap_or_default();
    items.sort_by_key(|x| x.0.to_lowercase());
    Grupo { titulo, items, error }
}

fn lineas(t: &str) -> Vec<(String, String)> {
    t.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split_once(' ').unwrap_or((l, "")))
        .map(|(n, v)| (n.into(), v.into()))
        .collect()
}

fn texto(v: Option<&Value>) -> String {
    v.map_or(String::new(), |v| v.as_str().map_or_else(|| v.to_string(), String::from))
}

fn de_npm(b: &[u8]) -> Option<Vec<(String, String)>> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let deps = v.as_object()?.get("dependencies").and_then(Value::as_object);
    Some(deps.map_or(Vec::new(), |d| d.iter().map(|(k, v)| (k.clone(), texto(v.get("version")))).collect()))
}

fn de_pip(b: &[u8]) -> Option<Vec<(String, String)>> {
    let v: Value = serde_json::from_slice(b).ok()?;
    Some(v.as_array()?.iter().map(|x| (texto(x.get("name")), texto(x.get("version")))).collect())
}

pub fn cargar() -> Vec<Grupo> {
    let brew = |titulo, tipo| {
        let s = pedir("brew", &["list", tipo, "--versions"]);
        let items = s.ok().then(|| lineas(&s.texto()));
        grupo(titulo, &s, items)
    };
    let mut grupos = vec![brew("Homebrew: fórmulas", "--formula"), brew("Homebrew: apps", "--cask")];
    let s = pedir("npm", &["ls", "-g", "--depth=0", "--json"]);
    grupos.push(grupo("npm global", &s, de_npm(&s.out)));
    // El panel no necesita Python: si no hay pip3, esta parte no sale.
    let s = pedir("pip3", &["list", "--format=json", "--disable-pip-version-check"]);
    if s.codigo != 127 {
        grupos.push(grupo("pip (pip3)", &s, de_pip(&s.out)));
    }
    grupos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formatos() {
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(lineas("a 1 2\n\nb\n"), [p("a", "1 2"), p("b", "")]);
        assert_eq!(de_npm(br#"{"dependencies":{"x":{"version":"1"},"y":{}}}"#), Some(vec![p("x", "1"), p("y", "")]));
        assert_eq!(de_npm(b"{}"), Some(vec![]));
        assert_eq!(de_npm(b"nada"), None);
        assert_eq!(de_pip(br#"[{"name":"x","version":"2"}]"#), Some(vec![p("x", "2")]));
        assert_eq!(de_pip(b"{}"), None);
    }
}
