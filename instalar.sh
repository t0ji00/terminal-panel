#!/bin/bash
# Copia el panel a ~/.config/panel. Si ya había uno, guarda antes una copia de cada archivo que cambie.
# No toca ~/.zshrc ni tus comandos guardados.
set -euo pipefail
cd "$(dirname "$0")"
D="$HOME/.config/panel"; F="$(date '+%Y%m%d-%H%M%S')"
mkdir -p "$D"
for f in panel.py panel.zsh tmux.conf; do
  if [ -e "$D/$f" ] && ! cmp -s "$f" "$D/$f"; then cp -p "$D/$f" "$D/$f.respaldo-$F"; fi
  cp "$f" "$D/$f"
done
echo "Instalado en $D"
grep -qs 'config/panel/panel.zsh' "$HOME/.zshrc" || echo 'Añade esta línea a ~/.zshrc:  [[ -r ~/.config/panel/panel.zsh ]] && source ~/.config/panel/panel.zsh'
