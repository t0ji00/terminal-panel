//! Mirar a dónde lleva una ruta antes de abrirla con `open`.
use std::fs::{self, Metadata, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use nix::libc::{O_NOFOLLOW, O_NONBLOCK};

/// Tipos que ejecutan, instalan, configuran o llevan a otro sitio al abrirse.
const PELIGROSOS: &[&str] = &[
    ".app",
    ".command",
    ".tool",
    ".terminal",
    ".workflow",
    ".action",
    ".shortcut",
    ".scpt",
    ".scptd",
    ".applescript",
    ".py",
    ".pyw",
    ".jar",
    ".jnlp",
    ".pkg",
    ".mpkg",
    ".dmg",
    ".prefpane",
    ".saver",
    ".webloc",
    ".inetloc",
    ".fileloc",
    ".ftploc",
    ".afploc",
    ".vncloc",
    ".url",
    ".mobileconfig",
    ".configprofile",
];
const PROGRAMAS: [[u8; 4]; 8] = [
    *b"\xfe\xed\xfa\xce",
    *b"\xfe\xed\xfa\xcf",
    *b"\xce\xfa\xed\xfe",
    *b"\xcf\xfa\xed\xfe",
    *b"\xca\xfe\xba\xbe",
    *b"\xbe\xba\xfe\xca",
    *b"\xca\xfe\xba\xbf",
    *b"\xbf\xba\xfe\xca",
];
const SF_DATALESS: u32 = 0x4000_0000; // está en la nube: leerlo lo descargaría

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Estado {
    Bien,
    /// Puede ejecutar algo: hay que preguntar.
    Avisa,
    /// No se debe abrir.
    No,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Examen {
    pub estado: Estado,
    pub real: PathBuf,
    pub motivo: &'static str,
    huella: Option<[i128; 6]>,
}

fn huella(m: &Metadata) -> [i128; 6] {
    let ns = |s: i64, n: i64| i128::from(s) * 1_000_000_000 + i128::from(n);
    [
        MetadataExt::dev(m).into(),
        MetadataExt::ino(m).into(),
        MetadataExt::mode(m).into(),
        MetadataExt::size(m).into(),
        ns(MetadataExt::mtime(m), MetadataExt::mtime_nsec(m)),
        ns(MetadataExt::ctime(m), MetadataExt::ctime_nsec(m)),
    ]
}

fn peligroso(ruta: &Path) -> bool {
    let r = ruta.to_string_lossy().to_lowercase();
    PELIGROSOS.iter().any(|x| r.ends_with(x))
}

/// Una app o un paquete: `open` lo ejecutaría en vez de enseñarlo.
pub fn es_paquete(real: &Path) -> bool {
    peligroso(real) || ["Info.plist", "MacOS"].iter().any(|x| real.join("Contents").join(x).symlink_metadata().is_ok())
}

pub fn examinar(ruta: &Path) -> Examen {
    let no = |real: &Path, motivo, huella| Examen { estado: Estado::No, real: real.into(), motivo, huella };
    let (real, m) = match fs::canonicalize(ruta).and_then(|r| fs::symlink_metadata(&r).map(|m| (r, m))) {
        Ok(x) => x,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return no(ruta, "Sin permiso: no lo abrí.", None),
        Err(_) if ruta.is_symlink() => return no(ruta, "Enlace roto: no lo abrí.", None),
        Err(_) => return no(ruta, "Ya no existe.", None),
    };
    let h = Some(huella(&m));
    let con = |motivo: &'static str| Examen {
        estado: if motivo.is_empty() { Estado::Bien } else { Estado::Avisa },
        real: real.clone(),
        motivo,
        huella: h,
    };
    if m.is_dir() {
        return con(if es_paquete(&real) { "Es una app o un paquete." } else { "" });
    }
    if !m.is_file() {
        return no(&real, "Archivo especial: no lo abrí.", h);
    }
    let contenido = if m.st_flags() & SF_DATALESS != 0 {
        "Está en la nube, sin comprobar."
    } else {
        match cabecera(&real, &m) {
            Ok(Some(motivo)) => motivo,
            Ok(None) => return no(&real, "Ha cambiado: no lo abrí.", h),
            Err(_) => return no(&real, "No se puede leer: no lo abrí.", h),
        }
    };
    con(if !contenido.is_empty() {
        contenido
    } else if peligroso(&real) || peligroso(ruta) {
        "Este tipo puede ejecutar algo."
    } else if MetadataExt::mode(&m) & 0o111 != 0 {
        "Tiene permiso de ejecución."
    } else {
        ""
    })
}

/// Qué dicen los primeros bytes. `None` si ya no es el mismo archivo.
fn cabecera(real: &Path, m: &Metadata) -> std::io::Result<Option<&'static str>> {
    let f = OpenOptions::new().read(true).custom_flags(O_NONBLOCK | O_NOFOLLOW).open(real)?;
    let ahora = f.metadata()?;
    if (ahora.dev(), ahora.ino()) != (m.dev(), m.ino()) || !ahora.is_file() {
        return Ok(None);
    }
    let mut b = Vec::new();
    f.take(16).read_to_end(&mut b)?;
    Ok(Some(if b.starts_with(b"#!") {
        "Es un script ejecutable."
    } else if b.starts_with(b"book\0\0\0\0mark") {
        "Es un alias: no sé a qué apunta."
    } else if PROGRAMAS.iter().any(|p| b.starts_with(p)) {
        "Es un programa."
    } else {
        ""
    }))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rutas_conocidas() {
        assert_eq!(examinar(Path::new("/bin/ls")).motivo, "Es un programa.");
        assert_eq!(examinar(Path::new("/dev/null")).estado, Estado::No);
        assert_eq!(examinar(Path::new("/usr")).estado, Estado::Bien);
        assert_eq!(examinar(Path::new("/no/existe")).motivo, "Ya no existe.");
        assert!(es_paquete(Path::new("/System/Applications/Notes.app")));
        assert!(peligroso(Path::new("/a/B.WebLoc")) && !peligroso(Path::new("/a/b.txt")));
    }

    #[test]
    fn se_nota_un_cambio() {
        let p = std::env::temp_dir().join(format!("panel-abrir-{}", std::process::id()));
        fs::write(&p, "a").unwrap();
        let antes = examinar(&p);
        assert_eq!(antes, examinar(&p));
        fs::write(&p, "ab").unwrap();
        assert_ne!(antes, examinar(&p));
        fs::remove_file(&p).unwrap();
    }
}
