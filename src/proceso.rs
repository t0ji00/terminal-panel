//! Ejecutar otros programas sin shell, con límite de tiempo y sin colgar el panel.
use std::io::{ErrorKind, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub struct Salida {
    pub codigo: i32,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}

impl Salida {
    pub fn ok(&self) -> bool {
        self.codigo == 0
    }

    pub fn texto(&self) -> String {
        String::from_utf8_lossy(&self.out).into_owned()
    }

    fn fallo(codigo: i32, err: impl Into<String>) -> Self {
        Salida { codigo, out: Vec::new(), err: err.into().into_bytes() }
    }
}

/// Ejecuta y espera. 127: no existe; 124: tardó demasiado (se cierra).
pub fn correr(orden: &mut Command, segundos: u64) -> Salida {
    let limite = Instant::now() + Duration::from_secs(segundos);
    let hijo = orden.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let mut hijo = match hijo {
        Ok(h) => h,
        Err(e) if e.kind() == ErrorKind::NotFound => return Salida::fallo(127, "no está instalado"),
        Err(e) => return Salida::fallo(1, e.to_string()),
    };
    let (tx, rx) = mpsc::channel();
    let leer = |es_error: bool, tubo: Option<Box<dyn Read + Send>>| {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(mut t) = tubo {
                let _ = t.read_to_end(&mut b);
            }
            let _ = tx.send((es_error, b));
        });
    };
    leer(false, hijo.stdout.take().map(|t| Box::new(t) as _));
    leer(true, hijo.stderr.take().map(|t| Box::new(t) as _));
    let mut s = Salida { codigo: 1, out: Vec::new(), err: Vec::new() };
    for _ in 0..2 {
        match rx.recv_timeout(limite.saturating_duration_since(Instant::now())) {
            Ok((true, b)) => s.err = b,
            Ok((false, b)) => s.out = b,
            Err(_) => return cortar(hijo),
        }
    }
    loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => {
                s.codigo = estado.code().unwrap_or(1);
                return s;
            }
            Ok(None) if Instant::now() < limite => thread::sleep(Duration::from_micros(200)),
            _ => return cortar(hijo),
        }
    }
}

fn cortar(mut hijo: std::process::Child) -> Salida {
    let _ = hijo.kill();
    let _ = hijo.wait();
    Salida::fallo(124, "tardó demasiado")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn codigos() {
        let s = correr(Command::new("/bin/sh").args(["-c", "echo a; echo b >&2; exit 3"]), 5);
        assert_eq!((s.codigo, s.out.as_slice(), s.err.as_slice()), (3, &b"a\n"[..], &b"b\n"[..]));
        assert_eq!(correr(&mut Command::new("no-existe-esto"), 5).codigo, 127);
        let t = Instant::now();
        assert_eq!(correr(Command::new("/bin/sleep").arg("20"), 1).codigo, 124);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn salida_grande() {
        let s = correr(Command::new("/bin/sh").args(["-c", "yes | head -c 300000; yes | head -c 300000 >&2"]), 10);
        assert_eq!((s.out.len(), s.err.len()), (300000, 300000));
    }
}
