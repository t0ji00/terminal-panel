# Base de las pruebas de comportamiento. No depende del lenguaje del panel: lo maneja desde fuera con tmux.
# Cada caso usa su propia carpeta temporal, HOME ficticio y sockets propios; nunca toca ~/.config/panel.
emulate -R zsh
setopt extended_glob no_nomatch
unset TMUX TMUX_PANE
AQUI=${${(%):-%x}:A:h}
EXE=${1:?Uso: caso.zsh EJECUTABLE}; EXE=${EXE:A}
export LC_ALL=en_US.UTF-8
T=${$(mktemp -d ${TMPDIR:-/tmp}/pp.XXXXXX):A}
H=$T/home; W=$H/trabajo; CONF=$H/.config/panel
integer BIEN=0 MAL=0
ESC=$'\e'

mkdir -p $W $CONF $T/{bin,base,log,tmux}
cp $EXE $CONF/${EXE:t}
cp $AQUI/../{panel.zsh,tmux.conf} $CONF/
[[ $EXE == *.py ]] && sed -i '' -e 's|"exec ${(q)dir}/panel"|"exec python3 ${(q)dir}/panel.py"|' -e 's|-x $dir/panel |-r $dir/panel.py |' $CONF/panel.zsh
ln -s =tmux $T/base/tmux
[[ $EXE == *.py ]] && ln -s =python3 $T/base/python3
RUTAS=$T/bin:$T/base:/usr/bin:/bin:/usr/sbin:/sbin
if [[ $EXE == *.py ]]; then ORDEN="exec python3 $CONF/${EXE:t}"; else ORDEN="exec $CONF/${EXE:t}"; fi
cat > $H/.zshrc <<FIN
PATH=$RUTAS; unset HISTFILE; PROMPT='$ '; unsetopt PROMPT_SP
fondo() { print -r -- "\$1" >> $T/log/fondo; [[ \$1 != universo ]] || { print -u2 'Fondo roto'; return 1 } }
source ~/.config/panel/panel.zsh
FIN
ENTORNO=(env -i HOME=$H PATH=$RUTAS LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 TERM=xterm-256color SHELL=/bin/zsh TMUX_TMPDIR=$T/tmux)

I() { $ENTORNO tmux -L panel "$@" }        # el tmux del panel
F() { $ENTORNO tmux -S $T/fuera "$@" }     # el de fuera, que hace de app Terminal

# simular NOMBRE <<'X' : programa falso que anota sus argumentos en log/NOMBRE
simular() {
  { print -r -- '#!/bin/zsh -f'; print -r -- "printf '%s\n' \"\$*\" >> $T/log/$1"; cat } > $T/bin/$1
  chmod +x $T/bin/$1
}
registro() { cat $T/log/$1 2>/dev/null }
olvidar() { rm -f $T/log/$1 }
for x in open brew npm pip3; do simular $x </dev/null; done

abrir() {  # abrir [columnas] [filas]
  F -f /dev/null new-session -d -x ${1:-120} -y ${2:-40} -s f \
    "env -u TMUX -u TMUX_PANE tmux -L panel -f $CONF/tmux.conf new-session -c $W \\; split-window -d -hbf -l 34 -c $W ${(qq)ORDEN}; sleep 60" \
    \; set-option -g status off \; set-option -g escape-time 0
  local i
  for i in {1..200}; do
    P=$(I list-panes -F '#{?@panel,#{pane_id},}' 2>/dev/null | grep -m1 %)
    D=$(I list-panes -F '#{?@libre,#{pane_id},}' 2>/dev/null | grep -m1 %)
    [[ -n $P && -n $D ]] && libre && return 0
    sleep .05
  done
  print "  FALLO no arrancó: $(F capture-pane -p | head -20)"; MAL+=1; fin
}
libre() { local i; for i in {1..100}; do [[ $(I display-message -p -t $D '#{@libre}') == 1 ]] && return 0; sleep .05; done; return 1 }
pantalla() { I capture-pane -p -t $P 2>/dev/null }
derecha() { I capture-pane -p -J -t $D 2>/dev/null }
linea() { derecha | sed 's/ *$//' | grep -v '^$' | tail -1 }   # última línea de la shell
k() { I send-keys -t $P "$@"; sleep .03 }
_lit() { local s=$2; [[ $s == *\; ]] && s="${s%;}\\;"; I send-keys -t $1 -l -- "$s"; sleep .03 }   # tmux se come un ; final
lit() { _lit $P "$1" }
kd() { I send-keys -t $D "$@"; sleep .03 }
litd() { _lit $D "$1" }
raton() {  # raton BOTÓN x y (desde 0): 0 clic, 64 rueda arriba, 65 abajo
  local s="${ESC}[<$1;$(( $2 + 1 ));$(( $3 + 1 ))M"; (( $1 < 64 )) && s+="${ESC}[<$1;$(( $2 + 1 ));$(( $3 + 1 ))m"
  F send-keys -t f -l -- "$s"; sleep .08
}
fila() {  # número de línea (desde 0) donde sale el texto, de la lista para abajo
  local n; n=$(pantalla | tail -n +4 | grep -nF -m1 -- "$1" | cut -d: -f1); print $(( ${n:--99} + 2 ))
}
elegir() { local f; f=$(fila "$1"); k Home; (( f > 3 )) && k -N $(( f - 3 )) Down; (( f >= 3 )) }
esperar() {  # esperar SEGUNDOS orden...
  local -F fin=$(( EPOCHREALTIME + $1 )); shift
  while ! "$@"; do (( EPOCHREALTIME < fin )) || return 1; sleep .05; done
}
zmodload zsh/datetime
# previo ORDEN... : fallo conocido de panel.py, ya corregido en Rust. Con panel.py se anota aparte.
integer PREVIOS=0
previo() {
  [[ $EXE == *.py ]] || { "$@"; return }
  local -i m=$MAL; "$@" >/dev/null; (( MAL > m )) && { MAL=$m; PREVIOS+=1; print -r -- "  previo $2" }
}
_en() { [[ $($1) == *"$2"* ]] }
_no_en() { [[ $($1) != *"$2"* ]] }
bien() { BIEN+=1; [[ -n $VER_TODO ]] && print -r -- "  bien  $1"; return 0 }
mal() { MAL+=1; print -r -- "  FALLO $1"; shift; (( $# )) && print -rl -- "$@" | sed 's/^/        | /'; return 1 }
ver() { esperar ${3:-5} _en pantalla "$2" && bien "$1" || mal "$1" "falta: $2" "$(pantalla)" }
no_ver() { esperar 3 _no_en pantalla "$2" && bien "$1" || mal "$1" "sobra: $2" "$(pantalla)" }
_linea_es() { [[ $(linea) == "$1" ]] }
ver_linea() { esperar 5 _linea_es "$2" && bien "$1" || mal "$1" "esperaba: $2" "shell: $(linea)" }
es() { [[ $2 == "$3" ]] && bien "$1" || mal "$1" "esperaba: ${(V)3}" "obtuve:   ${(V)2}" }
cumple() { local d=$1; shift; esperar 5 "$@" && bien "$d" || mal "$d" "no se cumple: $*" "$(pantalla)" }
_registro_es() { [[ $(registro $1) == "$2" ]] }
ver_registro() { esperar 5 _registro_es "$2" "$3" && bien "$1" || mal "$1" "esperaba: $3" "obtuve: $(registro $2)" }
valor_de_linea() {  # qué recibiría un programa con lo escrito en la shell, sin ejecutarlo como orden
  rm -f $T/valor; kd C-a; litd 'printf %s\\0 '; kd C-e; litd " >| $T/valor"; kd Enter
  esperar 5 test -s $T/valor; libre; VALOR=$(<$T/valor); VALOR=${VALOR%$'\0'}
}
_carpeta() { [[ $(I display-message -p -t $D '#{pane_current_path}') == "$1" ]] }
fin() {
  cd /
  I kill-server 2>/dev/null; F kill-server 2>/dev/null
  chmod -R u+rwx $T 2>/dev/null
  [[ -n $GUARDAR ]] && print "  carpeta: $T" || rm -rf -- $T
  (( PREVIOS )) && print "$BIEN bien, $MAL mal, $PREVIOS fallos previos" || print "$BIEN bien, $MAL mal"; exit $(( MAL > 0 ))
}
limpieza() { I kill-server 2>/dev/null; F kill-server 2>/dev/null; [[ -n $GUARDAR || $T != */pp.* ]] || rm -rf -- $T }
trap limpieza EXIT; trap "exit 130" INT TERM
