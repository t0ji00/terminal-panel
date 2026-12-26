//! La terminal: modo directo, tamaño y dibujo. Solo se envían las filas que cambian.
use std::fmt::Write as _;
use std::io::{self, Write as _, stdin, stdout};

use rustix::termios::{InputModes, LocalModes, OptionalActions, Termios, tcgetattr, tcgetwinsize, tcsetattr};

use crate::texto::{ancho, limpio, recortar};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Estilo {
    /// Color SGR (30-37); 0 es el de la terminal.
    color: u8,
    negrita: bool,
    inverso: bool,
}

pub const NORMAL: Estilo = Estilo { color: 0, negrita: false, inverso: false };
pub const ROJO: Estilo = Estilo { color: 31, ..NORMAL };
pub const VERDE: Estilo = Estilo { color: 32, ..NORMAL };
pub const AMARILLO: Estilo = Estilo { color: 33, ..NORMAL };
pub const AZUL: Estilo = Estilo { color: 34, ..NORMAL };
pub const CIAN: Estilo = Estilo { color: 36, ..NORMAL };

impl Estilo {
    pub const fn negrita(self) -> Self {
        Estilo { negrita: true, ..self }
    }

    pub const fn inverso(self) -> Self {
        Estilo { inverso: true, ..self }
    }

    fn sgr(self, out: &mut String) {
        *out += "\x1b[0";
        if self.negrita {
            *out += ";1";
        }
        if self.inverso {
            *out += ";7";
        }
        if self.color != 0 {
            let _ = write!(out, ";{}", self.color);
        }
        out.push('m');
    }
}

/// Una columna. La segunda mitad de un carácter ancho va vacía.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Celda {
    texto: String,
    estilo: Estilo,
}

fn blanca() -> Celda {
    Celda { texto: " ".into(), estilo: NORMAL }
}

pub struct Pantalla {
    antes: Termios,
    pub alto: usize,
    pub ancho: usize,
    filas: Vec<Vec<Celda>>,
    puestas: Vec<Vec<Celda>>,
    /// Dónde va el cursor (fila, columna); `None` lo esconde.
    pub cursor: Option<(usize, usize)>,
}

impl Pantalla {
    pub fn new() -> io::Result<Self> {
        let antes = tcgetattr(stdin())?;
        let mut t = antes.clone();
        t.local_modes -= LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG | LocalModes::IEXTEN;
        t.input_modes -= InputModes::ICRNL | InputModes::IXON;
        tcsetattr(stdin(), OptionalActions::Now, &t)?;
        // pantalla aparte y ratón (clics y rueda, formato SGR)
        enviar("\x1b[?1049h\x1b[?25l\x1b[?1000h\x1b[?1006h")?;
        let mut p = Pantalla { antes, alto: 0, ancho: 0, filas: vec![], puestas: vec![], cursor: None };
        p.medir();
        Ok(p)
    }

    /// Vuelve a mirar el tamaño y obliga a dibujarlo todo.
    pub fn medir(&mut self) {
        if let Ok(t) = tcgetwinsize(stdin()) {
            (self.alto, self.ancho) = (t.ws_row.into(), t.ws_col.into());
        }
        self.puestas.clear();
        self.borrar();
    }

    pub fn borrar(&mut self) {
        self.filas = vec![vec![blanca(); self.ancho]; self.alto];
        self.cursor = None;
    }

    /// Escribe limpio y recortado; la última columna queda siempre libre.
    pub fn poner(&mut self, y: usize, x: usize, s: &str, estilo: Estilo) {
        if y >= self.alto || x + 1 >= self.ancho {
            return;
        }
        let fila = &mut self.filas[y];
        let mut col = x;
        let mut junto = String::new();
        for c in recortar(&limpio(s), self.ancho - 1 - x).chars() {
            junto.push(c);
            let fin = x + ancho(&junto);
            if fin <= col {
                // tilde suelta: va con el carácter anterior
                if let Some(celda) = fila[..col].iter_mut().rev().find(|c| !c.texto.is_empty()) {
                    celda.texto.push(c);
                }
                continue;
            }
            fila[col] = Celda { texto: c.into(), estilo };
            for celda in &mut fila[col + 1..fin.min(self.ancho)] {
                *celda = Celda { texto: String::new(), estilo };
            }
            col = fin;
        }
    }

    pub fn tapar(&mut self, y: usize) {
        self.poner(y, 0, &" ".repeat(self.ancho.saturating_sub(1)), NORMAL);
    }

    pub fn mostrar(&mut self) {
        let mut out = String::from("\x1b[?25l");
        for (y, fila) in self.filas.iter().enumerate() {
            if self.puestas.get(y) != Some(fila) {
                pintar(y, fila, &mut out);
            }
        }
        if let Some((y, x)) = self.cursor {
            let _ = write!(out, "\x1b[{};{}H\x1b[?25h", y + 1, x + 1);
        }
        self.puestas.clone_from(&self.filas);
        let _ = enviar(&out);
    }
}

fn pintar(y: usize, fila: &[Celda], out: &mut String) {
    let _ = write!(out, "\x1b[{};1H\x1b[0m", y + 1);
    let fin = fila.iter().rposition(|c| *c != blanca()).map_or(0, |i| i + 1);
    let mut estilo = NORMAL;
    let mut recolocar = false;
    for (x, c) in fila[..fin].iter().enumerate() {
        if c.texto.is_empty() {
            continue;
        }
        if recolocar {
            // la terminal puede medir un emoji de otra forma: así no descoloca el resto
            let _ = write!(out, "\x1b[{}G", x + 1);
        }
        if c.estilo != estilo {
            c.estilo.sgr(out);
            estilo = c.estilo;
        }
        *out += &c.texto;
        recolocar = !c.texto.is_ascii();
    }
    *out += "\x1b[0m";
    if fin < fila.len() {
        let _ = write!(out, "\x1b[{}G\x1b[K", fin + 1);
    }
}

fn enviar(s: &str) -> io::Result<()> {
    let mut o = stdout().lock();
    o.write_all(s.as_bytes())?;
    o.flush()
}

impl Drop for Pantalla {
    fn drop(&mut self) {
        let _ = enviar("\x1b[0m\x1b[?1006l\x1b[?1000l\x1b[?25h\x1b[?1049l");
        let _ = tcsetattr(stdin(), OptionalActions::Now, &self.antes);
    }
}
