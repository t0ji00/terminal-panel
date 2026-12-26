source ${0:A:h}/../base.zsh
mkdir $W/sub; print x > $W/a.txt
cat > $CONF/comandos.json <<X
[{"nombre":"a-fin","comando":"echo uno;"},{"nombre":"b-guion","comando":"-n --raro"},{"nombre":"c-tecla","comando":"Enter"},{"nombre":"d-control","comando":"touch $T/PELIGRO\n"},{"nombre":"e-escape","comando":"x\u001b[31m"},{"nombre":"f-acentos","comando":"echo 'año 😀 日本' \$HOME"},{"nombre":"g-orden","comando":"touch $T/PELIGRO"},{"nombre":"h-dos","comando":"echo a;;"}]
X
abrir
k 2; ver comandos a-fin
usar() { elegir "$1"; k Enter; ver "$1 aviso" 'Escrito. Pulsa Intro allí.' }
limpiar() { kd C-c; sleep .1; libre }
usar a-fin; ver_linea 'conserva el ; final' '$ echo uno;'; limpiar
usar h-dos; ver_linea 'conserva ;; final' '$ echo a;;'; limpiar
usar b-guion; ver_linea 'no lo toma como opción' '$ -n --raro'; limpiar
usar c-tecla; ver_linea '«Enter» es texto' '$ Enter'; limpiar
usar f-acentos; ver_linea 'acentos y emojis' "\$ echo 'año 😀 日本' \$HOME"; limpiar
usar g-orden; ver_linea 'no se ejecuta' "\$ touch $T/PELIGRO"; sleep .3; cumple 'de verdad no se ejecuta' test ! -e $T/PELIGRO; limpiar
for c in d-control e-escape; do elegir $c; k Enter; ver "$c rechazado" 'Tiene caracteres de control.'; done
ver_linea 'nada escrito' '$'
# lo que estaba a medias vuelve después
litd 'echo a medias'; k 1; ver carpetas sub/; elegir sub/; k Enter; cumple 'cd con algo a medias' _carpeta $W/sub; libre
ver_linea 'lo que estaba a medias vuelve' '$ echo a medias'; limpiar
k Enter; cumple 'vuelve' _carpeta $W; libre
# ocupada
litd 'sleep 30'; kd Enter; cumple 'ocupada' eval '[[ $(I display-message -p -t $D "#{pane_current_command}") == sleep ]]'
elegir sub/; k Enter; ver 'ocupada con un programa' 'Derecha ocupada con: sleep'; cumple 'no entra' _carpeta $W
ver 'el panel no se mueve' '~/trabajo'; limpiar
litd 'read x'; kd Enter; sleep .3; k Enter; ver 'ocupada con la propia zsh' 'La derecha está ocupada.'; limpiar
# Esc entrega lo tecleado
I select-pane -t $P; lit "${ESC}hola;"; ver_linea 'Esc y lo siguiente pasan a la shell' '$ hola;'
es 'Esc cambia el foco' "$(I display-message -p '#{pane_id}')" $D; limpiar
I select-pane -t $P; k Escape; sleep .2; es 'Esc solo cambia el foco' "$(I display-message -p '#{pane_id}')" $D
# al cerrar la shell, el panel se cierra
litd exit; kd Enter; cumple 'sin shell, el panel se cierra' eval '! I list-panes >/dev/null 2>&1'
fin
