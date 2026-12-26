//! Comandos guardados (comandos.json) y el último del historial de zsh.
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::proceso::correr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comando {
    pub nombre: String,
    pub comando: String,
}

/// `Err` si el archivo existe pero no se entiende.
pub fn leer(ruta: &Path) -> Result<Vec<Comando>, ()> {
    match fs::read(ruta) {
        Ok(b) => interpretar(&b).ok_or(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err(()),
    }
}

fn interpretar(b: &[u8]) -> Option<Vec<Comando>> {
    let texto = |v: &Value| match v {
        Value::String(s) => s.clone(),
        otro => otro.to_string(),
    };
    let datos: Value = serde_json::from_slice(b).ok()?;
    datos
        .as_array()?
        .iter()
        .map(|x| Some(Comando { nombre: texto(x.get("nombre")?), comando: texto(x.get("comando")?) }))
        .collect()
}

fn formato(lista: &[Comando]) -> String {
    if lista.is_empty() {
        return "[]".into();
    }
    let j = |s: &str| Value::from(s).to_string();
    let filas: Vec<String> = lista
        .iter()
        .map(|c| format!("  {{\n    \"nombre\": {},\n    \"comando\": {}\n  }}", j(&c.nombre), j(&c.comando)))
        .collect();
    format!("[\n{}\n]", filas.join(",\n"))
}

/// Escribe en un archivo nuevo (permisos 600) y lo pone en su sitio de una vez.
fn guardar(ruta: &Path, lista: &[Comando]) -> io::Result<()> {
    let tmp = ruta.with_file_name(format!(".comandos-{}", std::process::id()));
    let _ = fs::remove_file(&tmp); // resto de un corte anterior con el mismo número
    let r = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(formato(lista).as_bytes()))
        .and_then(|()| fs::rename(&tmp, ruta));
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

/// Cambia, añade o borra un comando. Relee antes el archivo: puede haber otro panel abierto.
pub fn cambiar(ruta: &Path, viejo: Option<&Comando>, nuevo: Option<Comando>) -> Result<&'static str, String> {
    let mut lista = match leer(ruta) {
        Ok(l) => l,
        Err(()) => {
            let fecha = correr(Command::new("/bin/date").arg("+%Y%m%d-%H%M%S"), 5).texto();
            let copia = ruta.with_file_name(format!("comandos.json.ilegible-{}", fecha.trim()));
            fs::rename(ruta, copia).map_err(|_| "No puedo guardar.")?;
            Vec::new()
        }
    };
    let bien = if nuevo.is_some() { "Guardado." } else { "Borrado." };
    match lista.iter().position(|c| Some(c) == viejo) {
        Some(i) => {
            lista.splice(i..=i, nuevo);
        }
        None => lista.extend(nuevo),
    }
    lista.sort_by_key(|c| c.nombre.to_lowercase());
    guardar(ruta, &lista).map_err(|e| {
        format!(
            "No se guardó: {}",
            if e.kind() == ErrorKind::PermissionDenied { "sin permiso".into() } else { e.to_string() }
        )
    })?;
    Ok(bien)
}

pub fn ultimo_del_historial(ruta: &Path) -> Option<String> {
    let mut f = File::open(ruta).ok()?;
    let largo = f.seek(SeekFrom::End(0)).ok()?;
    f.seek(SeekFrom::Start(largo.saturating_sub(65536))).ok()?;
    let mut b = Vec::new();
    f.read_to_end(&mut b).ok()?;
    ultimo(&b)
}

fn ultimo(crudo: &[u8]) -> Option<String> {
    // zsh guarda algunos bytes como 0x83 + (byte ^ 32)
    let mut b = Vec::with_capacity(crudo.len());
    let mut it = crudo.iter().copied();
    while let Some(c) = it.next() {
        b.push(if c == 0x83 { it.next().map_or(c, |s| s ^ 32) } else { c });
    }
    let texto = String::from_utf8_lossy(&b);
    let mut entradas = Vec::new();
    let mut actual = String::new();
    for l in texto.trim_end_matches('\n').split('\n') {
        if let Some(sigue) = l.strip_suffix('\\') {
            actual = actual + sigue + " ";
        } else {
            entradas.push(std::mem::take(&mut actual) + l);
        }
    }
    entradas.iter().rev().map(|e| sin_fecha(e).trim()).find_map(|e| {
        let primera = e.split_whitespace().next()?;
        (primera != "panel" && primera != "exit").then(|| e.to_string())
    })
}

/// Quita el prefijo `: 1700000000:0;` del historial extendido.
fn sin_fecha(e: &str) -> &str {
    let numero = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    e.strip_prefix(": ")
        .and_then(|r| r.split_once(';'))
        .filter(|(f, _)| f.split_once(':').is_some_and(|(a, b)| numero(a) && numero(b)))
        .map_or(e, |(_, orden)| orden)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c(n: &str, o: &str) -> Comando {
        Comando { nombre: n.into(), comando: o.into() }
    }

    #[test]
    fn ida_y_vuelta() {
        let l = vec![c("ñ \"x\"", "echo \\ \t 😀\u{1}"), c("b", "")];
        assert_eq!(interpretar(formato(&l).as_bytes()), Some(l));
        assert_eq!(formato(&[]), "[]");
        assert_eq!(formato(&[c("a", "b")]), "[\n  {\n    \"nombre\": \"a\",\n    \"comando\": \"b\"\n  }\n]");
        for malo in ["", "{}", "null", "[1]", "[{\"nombre\":\"a\"}]", "[{\"nombre\":\"\\ud800\",\"comando\":\"\"}]"] {
            assert_eq!(interpretar(malo.as_bytes()), None, "{malo}");
        }
    }

    #[test]
    fn historial() {
        assert_eq!(ultimo(b": 1:0;ls; pwd\n").as_deref(), Some("ls; pwd"));
        assert_eq!(ultimo(b"a\\\nb\npanel x\nexit\n").as_deref(), Some("a b"));
        assert_eq!(ultimo(b": no fecha;x\n").as_deref(), Some(": no fecha;x"));
        assert_eq!(ultimo(b"\n\n"), None);
        assert_eq!(ultimo(b"\x83\xe3\x83\x91").as_deref(), Some("ñ"));
    }
}
