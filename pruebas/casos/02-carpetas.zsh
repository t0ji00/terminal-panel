source ${0:A:h}/../base.zsh
raras=('con espacio' "com'illa" 'dos"comillas' 'punto;coma;' '$(touch PELIGRO)' '`touch PELIGRO`' '-rf' '~' 'aster*isco' '!hist' '#num' 'ñandú' '日本' '😀 cara' '&fondo' 'barra\inversa' '%s{a,b}')
for r in $raras; do mkdir -- "$W/$r"; done
print x > "$W/z archivo;.txt"
mkdir "$W/"$'salto\nlinea' "$W/"$'esc\e[31mrojo'
abrir 120 50
ver 'lista' 'com'
for r in $raras; do
  elegir "$r/" || { mal "encontrar «$r»"; continue }
  k Enter; cumple "cd a «$r»" _carpeta "$W/$r"; libre
  ver "el panel entra en «$r»" "trabajo/"; k Enter  # «..» está elegida
  cumple "vuelve de «$r»" _carpeta $W; libre
done
elegir 'salto?linea/' && k Enter; cumple 'cd a nombre con salto de línea' _carpeta "$W/"$'salto\nlinea'; libre
k Enter; cumple 'vuelve' _carpeta $W; libre
elegir 'esc?[31mrojo/' && k Enter; cumple 'cd a nombre con escape' _carpeta "$W/"$'esc\e[31mrojo'; libre
k Enter; cumple 'vuelve' _carpeta $W; libre
es 'ningún nombre se ejecutó' "$(print -rl -- $T/**/PELIGRO(N))" ''
elegir 'z archivo;.txt'; k Enter; ver 'menú de archivo' 'Abrir con su app'
k r; ver 'aviso' 'Ruta escrita a la derecha.'
ver_linea 'ruta escrita, sin ejecutar' "\$ ~/'trabajo/z archivo;.txt'"
valor_de_linea; es 'la ruta llega exacta' "$VALOR" "$W/z archivo;.txt"
es 'el foco pasa a la shell' "$(I display-message -p '#{pane_id}')" $D
elegir 'z archivo;.txt'; k Enter; ver 'menú' Cancelar; k n; no_ver 'n cancela' 'Abrir con su app'
es 'nada abierto' "$(registro open)" ''
# moverse sin tocar la shell
elegir 'ñandú/'; k Right; ver '→ entra solo en el panel' '~/trabajo/ñandú'; cumple 'la shell no se mueve' _carpeta $W
k Left; no_ver '← sube' 'trabajo/ñandú'
k Right; ver '← deja elegida la carpeta de antes' '~/trabajo/ñandú'
k BSpace; no_ver 'Retroceso sube' 'trabajo/ñandú'
k Left; ver 'más arriba' 'trabajo/'; k s; ver 's vuelve a la de la shell' '~/trabajo'
litd 'cd con\ espacio'; kd Enter; libre; k s; ver 's sigue a la shell' '~/trabajo/con espacio'
chmod 000 "$W/#num"; k Left; elegir '#num/'; k Right; ver 'carpeta sin permiso' 'Sin permiso para leerla.'
fin
