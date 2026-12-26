#!/bin/zsh -f
# Uso: pruebas/correr.zsh EJECUTABLE [caso...]     p. ej. pruebas/correr.zsh panel.py 03 05
# VER_TODO=1 lista también lo que va bien. GUARDAR=1 conserva las carpetas temporales. TANDA=n casos a la vez (4).
emulate -R zsh; setopt extended_glob
aqui=${0:A:h}; exe=${1:?Uso: correr.zsh EJECUTABLE [caso...]}; shift
[[ -r $exe ]] || { print -u2 "No existe: $exe"; exit 2 }
casos=($aqui/casos/*.zsh); (( $# )) && { pat="$aqui/casos/(${(j:|:)@})*.zsh"; casos=($~pat) }
sal=$(mktemp -d ${TMPDIR:-/tmp}/ps.XXXXXX); export VER_TODO GUARDAR
print -l $casos | xargs -P ${TANDA:-4} -I{} zsh -fc 'zsh -f "$1" "$2" > "$3/${1:t}" 2>&1; echo $? > "$3/${1:t}.fin"' - {} ${exe:A} $sal
integer malos=0
for c in $casos; do
  r=$(<$sal/${c:t}.fin); print -r -- "${${c:t}:r}: $(tail -1 $sal/${c:t})"
  [[ -n $VER_TODO || $r != 0 ]] && sed '$d' $sal/${c:t}
  (( r )) && malos+=1
done
rm -rf -- $sal
(( malos )) && print "$malos casos con fallos" || print "Todo bien"
exit $(( malos > 0 ))
