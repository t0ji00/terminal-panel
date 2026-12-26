#!/bin/bash
# Compila el panel y lo pone en ~/.config/panel. Antes guarda allí una copia con fecha de lo que había.
# No toca ~/.zshrc, tus comandos guardados ni los paneles abiertos.
set -euo pipefail
cd "$(dirname "$0")"
D="$HOME/.config/panel"; F="$(date '+%Y%m%d-%H%M%S')"
CARGO="$(command -v cargo || true)"
[ -n "$CARGO" ] || CARGO=/opt/homebrew/opt/rustup/bin/cargo
[ -x "$CARGO" ] || { echo 'Falta Rust. Instálalo con: brew install rustup && $(brew --prefix rustup)/bin/rustup toolchain install stable --profile minimal' >&2; exit 1; }
PATH="$(dirname "$CARGO"):$PATH" "$CARGO" build --release --locked
mkdir -p "$D"
if [ -n "$(find "$D" -maxdepth 1 -type f -print -quit)" ]; then
  mkdir "$D/respaldo-$F"
  find "$D" -maxdepth 1 -type f -exec cp -p {} "$D/respaldo-$F/" \;
  echo "Copia de lo anterior: $D/respaldo-$F"
fi
# Cada archivo se cambia de una vez. panel.zsh va el último: es el que empieza a usar el programa nuevo.
for f in target/release/panel tmux.conf panel.zsh; do
  n="$D/.nuevo-$$"; cp "$f" "$n"; mv -f "$n" "$D/$(basename "$f")"
done
echo "Instalado en $D"
grep -qs 'config/panel/panel.zsh' "$HOME/.zshrc" || echo 'Añade esta línea a ~/.zshrc:  [[ -r ~/.config/panel/panel.zsh ]] && source ~/.config/panel/panel.zsh'
