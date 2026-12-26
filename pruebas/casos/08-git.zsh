source ${0:A:h}/../base.zsh
g() { $ENTORNO git -C $W -c user.name=x -c user.email=x@x "$@" }
abrir; k 4; ver 'sin git' 'Esta carpeta no usa git.'
g init -q -b principal; k r; ver 'rama sin commits' 'principal (sin commits)'; ver 'sin cambios' 'Sin cambios'
print a > $W/viejo; print b > "$W/con espacio"; print c > $W/borrado; g add -A; g commit -qm x
k r; ver rama 'Rama: principal'; ver limpio 'Sin cambios'
g mv viejo renombrado; print z >> "$W/con espacio"; rm $W/borrado; print n > "$W/ñ;nuevo"; print m > "$W/"$'raro\nx'
k r; ver cuenta '5 cambios'; ver renombrado 'R  renombrado'; ver modificado ' M con espacio'; ver borrado ' D borrado'; ver nuevo '?? ñ;nuevo'
no_ver 'el nombre viejo no sale' viejo
elegir 'ñ;nuevo'; f=$(fila 'ñ;nuevo'); k Home; k -N $(( f - 5 )) Down; k Enter; ver aviso 'Ruta escrita a la derecha.'
valor_de_linea; es 'ruta exacta' "$VALOR" "$W/ñ;nuevo"
f=$(fila 'raro?x'); k Home; k -N $(( f - 5 )) Down; k Enter; ver aviso 'Ruta escrita a la derecha.'; valor_de_linea; es 'ruta con salto exacta' "$VALOR" "$W/"$'raro\nx'
mkdir $W/sub; litd 'cd sub'; kd Enter; libre; k r; ver 'desde una subcarpeta' '~/trabajo/sub'; f=$(fila renombrado); k Home; k -N $(( f - 5 )) Down; k Enter; ver aviso 'Ruta escrita'
valor_de_linea; es 'ruta desde la raíz' "$VALOR" "$W/renombrado"
# git falso: nombres con bytes inválidos
simular git <<X
case "\$*" in *status*) printf '## rara\0?? mal\377byte\0' ;; *) print $W ;; esac
X
k r; ver 'byte inválido' 'mal?byte'; k Home; k Enter; ver aviso 'Ruta escrita'; valor_de_linea; LC_ALL=C es 'byte inválido exacto' "$VALOR" "$W/mal"$'\xff'"byte"
[[ $(registro git) == *'core.fsmonitor=false'* ]] && bien 'fsmonitor apagado' || mal 'fsmonitor apagado' "$(registro git)"
simular git <<<'print -u2 "fatal: índice dañado"; exit 128'; k r; ver 'otros errores' 'fatal: índice dañado'
fin
