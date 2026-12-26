//! Panel izquierdo para Terminal (se abre con el comando `panel`).
//!
//! Espera teclas sin sondear: en reposo no usa CPU. Nunca ejecuta nada a partir del nombre de un archivo.
mod abrir;
mod comandos;
mod derecha;
mod entrada;
mod git;
mod microsoft;
mod modulos;
mod panel;
mod pantalla;
mod proceso;
mod sistema;
mod texto;

use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let yo = env::var("TMUX_PANE").unwrap_or_default();
    if yo.is_empty() || env::var_os("TMUX").is_none_or(|t| t.is_empty()) {
        eprintln!("Abre el panel con el comando: panel");
        return ExitCode::FAILURE;
    }
    match panel::Panel::new(yo).map(|mut p| p.bucle()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("El panel no puede usar esta terminal: {e}");
            ExitCode::FAILURE
        }
    }
}
