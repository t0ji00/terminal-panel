//! La shell de la derecha, manejada con tmux.
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;

use crate::proceso::{Salida, correr};
use crate::texto::{imprimible, limpio, limpio_bytes, primeros};

/// Atajo definido en panel.zsh: aparta lo que haya a medio escribir.
const APARTAR: &str = "\x1b[990~";
const FORMATO: &str = "#{pane_id}\t#{@libre}\t#{pane_last}\t#{pane_current_command}\t#{pane_current_path}";
const MEDIDAS: &str = "#{window_width} #{pane_width} #{window_panes}";

pub fn tmux(args: &[&str]) -> Salida {
    correr(Command::new("tmux").args(args), 5)
}

pub struct Medidas {
    pub ventana: usize,
    pub panel: usize,
    pub paneles: usize,
}

fn leer_medidas(s: &str) -> Option<Medidas> {
    let n: Vec<usize> = s.split_whitespace().map_while(|x| x.parse().ok()).collect();
    let [ventana, panel, paneles] = n[..] else { return None };
    Some(Medidas { ventana, panel, paneles })
}

pub struct Derecha {
    yo: String,
    pub id: String,
    pub libre: bool,
    pub programa: String,
    pub ruta: Option<PathBuf>,
}

impl Derecha {
    pub fn new(yo: String) -> Self {
        Derecha { yo, id: String::new(), libre: false, programa: String::new(), ruta: None }
    }

    /// Lo que hace falta al arrancar, en una sola llamada: marcar el panel, mirar la derecha y medir.
    pub fn empezar(&mut self) -> Option<Medidas> {
        let yo = self.yo.clone();
        let s = tmux(&[
            "set-option",
            "-p",
            "-t",
            &yo,
            "@panel",
            "1",
            ";",
            "list-panes",
            "-t",
            &yo,
            "-F",
            FORMATO,
            ";",
            "display-message",
            "-p",
            "-t",
            &yo,
            MEDIDAS,
        ]);
        self.leer(&s);
        s.texto().lines().last().and_then(leer_medidas)
    }

    pub fn medidas(&self) -> Option<Medidas> {
        leer_medidas(&tmux(&["display-message", "-p", "-t", &self.yo, MEDIDAS]).texto())
    }

    pub fn mi_ancho(&self, w: usize) {
        tmux(&["resize-pane", "-t", &self.yo, "-x", &w.to_string()]);
    }

    /// Actualiza qué hay a la derecha. Falso si no hay otra shell.
    pub fn mirar(&mut self) -> bool {
        let s = tmux(&["list-panes", "-t", &self.yo, "-F", FORMATO]);
        self.leer(&s)
    }

    fn leer(&mut self, s: &Salida) -> bool {
        self.id.clear();
        if !s.ok() {
            return false;
        }
        let otras: Vec<Vec<&[u8]>> = s
            .out
            .split(|&b| b == b'\n')
            .map(|l| l.splitn(5, |&b| b == b'\t').collect::<Vec<_>>())
            .filter(|p| p.len() == 5 && p[0] != self.yo.as_bytes())
            .collect();
        let Some(p) = otras.iter().find(|p| p[2] == b"1").or(otras.first()) else { return false };
        self.id = String::from_utf8_lossy(p[0]).into_owned();
        self.programa = limpio_bytes(p[3]);
        self.ruta = (!p[4].is_empty()).then(|| OsStr::from_bytes(p[4]).into());
        self.libre = p[1] == b"1" && self.es_zsh();
        true
    }

    fn es_zsh(&self) -> bool {
        self.programa.trim_start_matches('-') == "zsh"
    }

    pub fn enfocar(&self) {
        tmux(&["select-pane", "-t", &self.id]);
    }

    /// Envía texto tal cual, nunca nombres de teclas.
    pub fn enviar(&self, texto: &str) -> Salida {
        // tmux toma un ';' final como separador de órdenes
        let arg = match texto.strip_suffix(';') {
            Some(t) => format!("{t}\\;"),
            None => texto.to_string(),
        };
        tmux(&["send-keys", "-t", &self.id, "-l", "--", &arg])
    }

    /// Escribe en la línea de zsh; con `intro` también la ejecuta. El error es un aviso para la persona.
    pub fn escribir(&mut self, texto: &str, intro: bool) -> Result<(), String> {
        if !texto.chars().all(imprimible) {
            return Err("Tiene caracteres de control.".into());
        }
        if !self.mirar() {
            return Err("No encuentro la otra shell.".into());
        }
        if !self.libre {
            return Err(if self.es_zsh() {
                "La derecha está ocupada.".into()
            } else {
                format!("Derecha ocupada con: {}", self.programa)
            });
        }
        let mut s = self.enviar(APARTAR);
        if s.ok() {
            s = self.enviar(texto);
        }
        if s.ok() && intro {
            s = tmux(&["send-keys", "-t", &self.id, "Enter"]);
        }
        fallo_tmux(&s)?;
        if !intro {
            self.enfocar();
        }
        Ok(())
    }

    /// Cierto si la línea del cursor es el indicador «PS ruta>» sin nada escrito.
    fn pwsh_libre(&self) -> bool {
        let y = tmux(&["display-message", "-p", "-t", &self.id, "#{cursor_y}"]);
        let Ok(y) = y.texto().trim().parse::<usize>() else { return false };
        let (desde, hasta) = (y.saturating_sub(5).to_string(), y.to_string());
        let s = tmux(&["capture-pane", "-p", "-J", "-t", &self.id, "-S", &desde, "-E", &hasta]);
        s.ok() && es_indicador_ps(s.texto().trim_end_matches('\n').rsplit('\n').next().unwrap_or(""))
    }

    /// Escribe una orden de PowerShell sin ejecutarla: directa en pwsh, envuelta en zsh.
    /// `orden` solo lleva nombres ya validados con `nombre_seguro`, sin comillas.
    pub fn escribir_ps(&mut self, orden: &str, quedarse: bool) -> Result<(), String> {
        if self.mirar() && self.programa == "pwsh" {
            if !self.pwsh_libre() {
                return Err("pwsh está ocupado o a medias.".into());
            }
            fallo_tmux(&self.enviar(orden))?;
            self.enfocar();
            return Ok(());
        }
        let extra = if quedarse { "-NoLogo -NoExit " } else { "" };
        self.escribir(&format!("pwsh -NoProfile {extra}-Command '{orden}'"), false)
    }
}

fn fallo_tmux(s: &Salida) -> Result<(), String> {
    if s.ok() {
        return Ok(());
    }
    Err(format!("tmux falló: {}", primeros(&limpio(String::from_utf8_lossy(&s.err).trim()), 60)))
}

fn es_indicador_ps(l: &str) -> bool {
    l.trim_end().strip_prefix("PS ").and_then(|r| r.strip_suffix('>')).is_some_and(|r| !r.contains('>'))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn elige_la_otra() {
        let mut d = Derecha::new("%1".into());
        let s = |t: &str| Salida { codigo: 0, out: t.as_bytes().to_vec(), err: vec![] };
        assert!(d.leer(&s("%1\t\t0\tpanel\t/x\n%0\t1\t1\t-zsh\t/a b\n%2\t\t0\tvim\t/c\n120 34 3\n")));
        assert_eq!((d.id.as_str(), d.libre, d.ruta.as_deref()), ("%0", true, Some(std::path::Path::new("/a b"))));
        assert!(d.leer(&s("%1\t\t0\tpanel\t/x\n%2\t1\t0\tvim\t/c\n")) && !d.libre);
        assert!(!d.leer(&s("%1\t\t0\tpanel\t/x\n")));
    }

    #[test]
    fn indicador() {
        assert!(es_indicador_ps("PS /Users/x> "));
        assert!(!es_indicador_ps("PS /x> Get-Item") && !es_indicador_ps(">> ") && !es_indicador_ps("PS /x> a>"));
    }
}
