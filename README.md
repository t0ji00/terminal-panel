# Panel de Terminal

Un panel a la izquierda de la app Terminal de macOS, hecho con tmux y Rust. Es un solo programa de menos de 1 MB. En reposo espera teclas y no sondea.

## Secciones

1. **Carpetas**: recorrer carpetas, cambiar la de la shell y abrir archivos. Avisa antes de abrir algo que pueda ejecutarse.
2. **Comandos**: guardar comandos y escribirlos en la shell. No los ejecuta: el Intro lo pulsas tú.
3. **Módulos**: lo instalado con Homebrew, npm y, si lo tienes, pip. Solo lectura.
4. **Git**: estado del repositorio de la carpeta actual.
5. **Accesos**: Claude Code, Finder, estado del sistema y fondos de Terminal.
6. **Microsoft**: PowerShell, sus módulos y herramientas instaladas. No instala ni actualiza nada.

## Instalar

Hace falta macOS, tmux, las Command Line Tools de Xcode y Rust. Rust solo se usa para compilar:

```bash
brew install tmux rustup
```

```bash
"$(brew --prefix rustup)/bin/rustup" toolchain install stable --profile minimal
```

Este paso compila el panel y lo copia a `~/.config/panel`. Si ya había uno, guarda antes una copia en `~/.config/panel/respaldo-FECHA`:

```bash
./instalar.sh
```

Añade esta línea a `~/.zshrc` y abre una ventana nueva:

```bash
[[ -r ~/.config/panel/panel.zsh ]] && source ~/.config/panel/panel.zsh
```

## Usar

- `panel` abre el panel o salta a él. `panel auto no` evita que se abra solo; `panel auto si` lo recupera.
- `1` a `6` cambian de sección, F1 salta entre el panel y la shell y `q` lo cierra. Las teclas de cada sección salen abajo.
- Cambiar el fondo desde Accesos usa una función `fondo` de tu `~/.zshrc`, que no viene incluida.

## Cambiar el código

El código está en `src`. Con `cargo` en el PATH (`export PATH="$(brew --prefix rustup)/bin:$PATH"`):

```bash
cargo build --release
```

```bash
cargo test
```

Las pruebas de comportamiento abren el panel en un tmux aparte, con una carpeta personal ficticia, y lo manejan como lo haría una persona. No tocan el panel instalado:

```bash
pruebas/correr.zsh target/release/panel
```

## Privacidad

Todo se queda en el Mac. Los comandos guardados están en `~/.config/panel/comandos.json`, que git ignora. La tecla `h` lee el último comando de `~/.zsh_history` para guardarlo si quieres.

## Licencia

[PolyForm Noncommercial 1.0.0](LICENSE.md): puedes usarlo, modificarlo y compartirlo, pero no con fines comerciales.

Required Notice: Copyright t0ji00

Las bibliotecas de terceros que incluye el programa y sus avisos están en [LICENCIAS-TERCEROS.md](LICENCIAS-TERCEROS.md).
