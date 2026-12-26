//! Estado del repositorio de una carpeta. No toma candados ni arranca fsmonitor.
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::proceso::{Salida, correr};
use crate::texto::{limpio, limpio_bytes, primeros};

pub struct Cambio {
    /// Las dos letras de `git status --porcelain`.
    pub estado: String,
    pub nombre: String,
    pub ruta: PathBuf,
}

pub struct Repo {
    pub rama: String,
    pub cambios: Vec<Cambio>,
}

fn git(ruta: &Path, args: &[&str], segundos: u64) -> Salida {
    let mut c = Command::new("git");
    c.args(["-c", "core.fsmonitor=false", "-C"]).arg(ruta).args(args).env("GIT_OPTIONAL_LOCKS", "0");
    correr(&mut c, segundos)
}

pub fn leer(ruta: &Path) -> Result<Repo, String> {
    let s = git(ruta, &["status", "--porcelain=v1", "-b", "-z"], 15);
    if !s.ok() {
        let e = String::from_utf8_lossy(&s.err);
        return Err(if s.codigo == 127 || e.contains("not a git repository") {
            "Esta carpeta no usa git.".into()
        } else {
            primeros(&limpio(e.trim()), 80)
        });
    }
    let raiz = git(ruta, &["rev-parse", "--show-toplevel"], 5).out;
    let raiz = raiz.strip_suffix(b"\n").unwrap_or(&raiz);
    Ok(interpretar(&s.out, Path::new(OsStr::from_bytes(raiz))))
}

fn interpretar(b: &[u8], raiz: &Path) -> Repo {
    let mut partes = b.split(|&c| c == 0);
    let rama = partes.next().and_then(|p| p.strip_prefix(b"## ")).map_or("?".into(), limpio_bytes);
    let rama = rama.strip_prefix("No commits yet on ").map(|r| format!("{r} (sin commits)")).unwrap_or(rama);
    let mut cambios = Vec::new();
    while let Some(p) = partes.next() {
        if p.len() < 4 {
            continue;
        }
        cambios.push(Cambio {
            estado: limpio_bytes(&p[..2]),
            nombre: limpio_bytes(&p[3..]),
            ruta: raiz.join(OsStr::from_bytes(&p[3..])),
        });
        if matches!(p[0], b'R' | b'C') {
            partes.next(); // nombre anterior
        }
    }
    Repo { rama, cambios }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_z() {
        let r = interpretar(b"## main...origin/main\0R  nuevo\0viejo\0 M a b\0?? m\xff\0", Path::new("/r"));
        assert_eq!(r.rama, "main...origin/main");
        let v: Vec<_> = r.cambios.iter().map(|c| (c.estado.as_str(), c.nombre.as_str())).collect();
        assert_eq!(v, [("R ", "nuevo"), (" M", "a b"), ("??", "m?")]);
        assert_eq!(r.cambios[2].ruta.as_os_str().as_bytes(), b"/r/m\xff");
        assert_eq!(interpretar(b"## No commits yet on x\0", Path::new("/")).rama, "x (sin commits)");
    }
}
