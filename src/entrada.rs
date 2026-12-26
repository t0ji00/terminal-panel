//! Teclado, ratón, tamaño de la ventana y cambios en carpetas, con una sola espera (kqueue).
//! Nada de sondeos: mientras no pasa nada, no se usa CPU.
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use nix::errno::Errno;
use nix::libc::{O_EVTONLY, O_NONBLOCK, timespec};
use nix::sys::event::{EvFlags, EventFilter, FilterFlag, KEvent, Kqueue};
use nix::sys::resource::{Resource, getrlimit, setrlimit};
use nix::sys::signal::Signal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tecla {
    Car(char),
    Intro,
    Esc,
    Tab,
    MayusTab,
    Retroceso,
    Supr,
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
    Inicio,
    Fin,
    RePag,
    AvPag,
    Clic {
        x: usize,
        y: usize,
    },
    RuedaArriba,
    RuedaAbajo,
    /// Algo que el panel no usa.
    Otra,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Suceso {
    Tecla(Tecla),
    Tamano,
    /// Cambió algo en las carpetas vigiladas.
    Cambio,
    /// Terminó el trabajo del hilo (ver `Aviso`).
    Listo,
    /// Se acabó el tiempo pedido.
    Nada,
    /// La terminal ya no está.
    Adios,
}

#[derive(Debug, PartialEq, Eq)]
enum Leida {
    Una(Tecla, usize),
    Falta,
}

/// Interpreta la primera tecla de `b`, que no está vacío.
fn interpretar(b: &[u8]) -> Leida {
    use Leida::{Falta, Una};
    match b[0] {
        0x1b => match b.get(1) {
            None => Falta,
            Some(b'[') => secuencia(b),
            Some(b'O') => match b.get(2) {
                None => Falta,
                Some(&c) => cursor(c).map_or(Una(Tecla::Esc, 1), |t| Una(t, 3)),
            },
            Some(_) => Una(Tecla::Esc, 1),
        },
        b'\r' | b'\n' => Una(Tecla::Intro, 1),
        b'\t' => Una(Tecla::Tab, 1),
        0x7f | 0x08 => Una(Tecla::Retroceso, 1),
        c if c < 0x80 => Una(Tecla::Car(c.into()), 1),
        c => {
            let n = match c {
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => return Una(Tecla::Otra, 1),
            };
            let trozo = &b[..n.min(b.len())];
            match std::str::from_utf8(trozo) {
                Ok(s) => Una(s.chars().next().map_or(Tecla::Otra, Tecla::Car), n),
                Err(e) if e.error_len().is_none() => Falta,
                Err(e) => Una(Tecla::Otra, e.error_len().unwrap_or(1)),
            }
        }
    }
}

fn cursor(c: u8) -> Option<Tecla> {
    Some(match c {
        b'A' => Tecla::Arriba,
        b'B' => Tecla::Abajo,
        b'C' => Tecla::Derecha,
        b'D' => Tecla::Izquierda,
        b'H' => Tecla::Inicio,
        b'F' => Tecla::Fin,
        b'M' => Tecla::Intro,
        _ => return None,
    })
}

/// Lo que empieza por `ESC [`.
fn secuencia(b: &[u8]) -> Leida {
    use Leida::{Falta, Una};
    let Some(fin) = b[2..].iter().position(|c| !(0x20..=0x3f).contains(c)) else {
        return if b.len() > 32 { Una(Tecla::Otra, b.len()) } else { Falta };
    };
    let (args, ultimo, n) = (&b[2..2 + fin], b[2 + fin], fin + 3);
    let t = match (args, ultimo) {
        ([b'<', r @ ..], b'M' | b'm') => raton(r, ultimo == b'M'),
        ([], b'Z') => Tecla::MayusTab,
        (b"1" | b"7", b'~') => Tecla::Inicio,
        (b"4" | b"8", b'~') => Tecla::Fin,
        (b"3", b'~') => Tecla::Supr,
        (b"5", b'~') => Tecla::RePag,
        (b"6", b'~') => Tecla::AvPag,
        ([], b'M') => Tecla::Otra,
        ([], c) => cursor(c).unwrap_or(Tecla::Otra),
        _ => Tecla::Otra,
    };
    Una(t, n)
}

/// Ratón en formato SGR: `botón;columna;fila`, desde 1.
fn raton(r: &[u8], pulsado: bool) -> Tecla {
    let n: Vec<usize> = String::from_utf8_lossy(r).split(';').map_while(|x| x.parse().ok()).collect();
    let [boton, x, y] = n[..] else { return Tecla::Otra };
    match boton & !0b11100 {
        // sin contar Mayús, Opción y Control
        0 if pulsado => Tecla::Clic { x: x.saturating_sub(1), y: y.saturating_sub(1) },
        64 => Tecla::RuedaArriba,
        65 => Tecla::RuedaAbajo,
        _ => Tecla::Otra,
    }
}

const HILO: usize = 1;

/// Para avisar al panel desde otro hilo.
pub struct Aviso(Arc<Kqueue>);

impl Aviso {
    pub fn listo(self) {
        let e = KEvent::new(HILO, EventFilter::EVFILT_USER, EvFlags::empty(), FilterFlag::NOTE_TRIGGER, 0, 0);
        let _ = self.0.kevent(&[e], &mut [], None);
    }
}

pub struct Entrada {
    kq: Arc<Kqueue>,
    pendientes: VecDeque<u8>,
    vigiladas: HashMap<PathBuf, File>,
    tamano: bool,
    cambio: bool,
    listo: bool,
    adios: bool,
}

impl Entrada {
    pub fn new() -> io::Result<Self> {
        // cada carpeta vigilada usa un descriptor y Terminal da 256
        if let Ok((blando, duro)) = getrlimit(Resource::RLIMIT_NOFILE)
            && blando < 4096
        {
            let _ = setrlimit(Resource::RLIMIT_NOFILE, duro.min(4096), duro);
        }
        let kq = Kqueue::new()?;
        let nuevo = |id, filtro, modo| KEvent::new(id, filtro, EvFlags::EV_ADD | modo, FilterFlag::empty(), 0, 0);
        let lista = [
            nuevo(io::stdin().as_raw_fd() as usize, EventFilter::EVFILT_READ, EvFlags::empty()),
            nuevo(Signal::SIGWINCH as usize, EventFilter::EVFILT_SIGNAL, EvFlags::empty()),
            nuevo(HILO, EventFilter::EVFILT_USER, EvFlags::EV_CLEAR),
        ];
        kq.kevent(&lista, &mut [], None)?;
        Ok(Entrada {
            kq: Arc::new(kq),
            pendientes: VecDeque::new(),
            vigiladas: HashMap::new(),
            tamano: false,
            cambio: false,
            listo: false,
            adios: false,
        })
    }

    pub fn aviso(&self) -> Aviso {
        Aviso(self.kq.clone())
    }

    /// Lo siguiente que pase, como mucho en `espera` (`None`: sin límite). Las teclas van primero.
    pub fn siguiente(&mut self, espera: Option<Duration>) -> Suceso {
        self.esperar(espera, true)
    }

    /// Igual, pero deja para luego los cambios en carpetas y el trabajo del hilo: para los diálogos.
    pub fn tecla(&mut self, espera: Option<Duration>) -> Suceso {
        self.esperar(espera, false)
    }

    fn esperar(&mut self, espera: Option<Duration>, todo: bool) -> Suceso {
        let limite = espera.map(|e| std::time::Instant::now() + e);
        loop {
            if std::mem::take(&mut self.tamano) {
                return Suceso::Tamano;
            }
            let mut falta = false;
            if !self.pendientes.is_empty() {
                match interpretar(self.pendientes.make_contiguous()) {
                    Leida::Una(t, n) => {
                        self.pendientes.drain(..n);
                        return Suceso::Tecla(t);
                    }
                    Leida::Falta => falta = true,
                }
            }
            if self.adios {
                return Suceso::Adios;
            }
            if todo && !falta && std::mem::take(&mut self.cambio) {
                return Suceso::Cambio;
            }
            if todo && !falta && std::mem::take(&mut self.listo) {
                return Suceso::Listo;
            }
            if falta {
                // el resto de una secuencia llega enseguida; si no, era la tecla Esc
                if !self.recoger(Some(Duration::from_millis(25))) {
                    let c = self.pendientes.pop_front();
                    return Suceso::Tecla(if c == Some(0x1b) { Tecla::Esc } else { Tecla::Otra });
                }
                continue;
            }
            let queda = limite.map(|l| l.saturating_duration_since(std::time::Instant::now()));
            if !self.recoger(queda) && limite.is_some_and(|l| std::time::Instant::now() >= l) {
                return Suceso::Nada;
            }
        }
    }

    /// Espera avisos del sistema y los apunta. Falso si no llegó ninguno.
    fn recoger(&mut self, espera: Option<Duration>) -> bool {
        let vacio = KEvent::new(0, EventFilter::EVFILT_USER, EvFlags::empty(), FilterFlag::empty(), 0, 0);
        let mut avisos = [vacio; 64];
        let t = espera.map(|d| timespec { tv_sec: d.as_secs() as i64, tv_nsec: d.subsec_nanos().into() });
        let n = match self.kq.kevent(&[], &mut avisos, t) {
            Ok(n) => n,
            Err(Errno::EINTR) => return true,
            Err(_) => {
                self.adios = true;
                return true;
            }
        };
        for e in &avisos[..n] {
            match e.filter() {
                Ok(EventFilter::EVFILT_READ) => {
                    let mut b = [0; 4096];
                    match io::stdin().lock().read(&mut b) {
                        Ok(0) => self.adios = true,
                        Ok(n) => self.pendientes.extend(&b[..n]),
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => self.adios = true,
                    }
                }
                Ok(EventFilter::EVFILT_SIGNAL) => self.tamano = true,
                Ok(EventFilter::EVFILT_USER) => self.listo = true,
                Ok(EventFilter::EVFILT_VNODE) => {
                    self.cambio = true;
                    if e.fflags().intersects(FilterFlag::NOTE_DELETE | FilterFlag::NOTE_RENAME) {
                        self.vigiladas.retain(|_, f| f.as_raw_fd() as usize != e.ident());
                    }
                }
                _ => {}
            }
        }
        n > 0
    }

    /// Vigila justo esas rutas (o la carpeta superior si aún no existen). Cierto si hay alguna nueva.
    pub fn vigilar(&mut self, rutas: &HashSet<PathBuf>) -> bool {
        let existente = |r: &PathBuf| r.ancestors().find(|p| p.exists()).map(PathBuf::from);
        let quiero: HashSet<PathBuf> = rutas.iter().filter_map(existente).collect();
        self.vigiladas.retain(|r, _| quiero.contains(r)); // al cerrarse, dejan de avisar
        if quiero.is_empty() {
            self.cambio = false;
        }
        let mut nuevas = false;
        for r in quiero {
            if self.vigiladas.contains_key(&r) {
                continue;
            }
            let Ok(f) = OpenOptions::new().read(true).custom_flags(O_EVTONLY | O_NONBLOCK).open(&r) else { continue };
            let notas =
                FilterFlag::NOTE_WRITE | FilterFlag::NOTE_EXTEND | FilterFlag::NOTE_DELETE | FilterFlag::NOTE_RENAME;
            let modo = EvFlags::EV_ADD | EvFlags::EV_CLEAR;
            let e = KEvent::new(f.as_raw_fd() as usize, EventFilter::EVFILT_VNODE, modo, notas, 0, 0);
            if self.kq.kevent(&[e], &mut [], None).is_ok() {
                self.vigiladas.insert(r, f);
                nuevas = true;
            }
        }
        nuevas
    }
}

#[cfg(test)]
mod pruebas {
    use super::Leida::*;
    use super::*;

    #[test]
    fn teclas() {
        for (b, t) in [
            (&b"a"[..], Tecla::Car('a')),
            ("ñ".as_bytes(), Tecla::Car('ñ')),
            ("😀".as_bytes(), Tecla::Car('😀')),
            (b"\r", Tecla::Intro),
            (b"\x01", Tecla::Car('\x01')),
            (b"\x1b[A", Tecla::Arriba),
            (b"\x1bOB", Tecla::Abajo),
            (b"\x1b[Z", Tecla::MayusTab),
            (b"\x1b[3~", Tecla::Supr),
            (b"\x1b[1;5C", Tecla::Otra),
            (b"\x1b[<0;5;1M", Tecla::Clic { x: 4, y: 0 }),
            (b"\x1b[<0;5;1m", Tecla::Otra),
            (b"\x1b[<65;5;9M", Tecla::RuedaAbajo),
            (b"\x1b[<;;M", Tecla::Otra),
            (b"\xff", Tecla::Otra),
        ] {
            assert_eq!(interpretar(b), Una(t, b.len()), "{b:?}");
        }
        for b in [&b"\x1b"[..], b"\x1b[", b"\x1b[<0;1", b"\x1bO", b"\xc3", b"\xf0\x9f"] {
            assert_eq!(interpretar(b), Falta, "{b:?}");
        }
        assert_eq!(interpretar(b"\x1bhola"), Una(Tecla::Esc, 1));
        assert_eq!(interpretar(b"\xc3("), Una(Tecla::Otra, 1));
    }
}
