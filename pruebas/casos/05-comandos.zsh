source ${0:A:h}/../base.zsh
C=$CONF/comandos.json
abrir; k 2
ver vacío 'Aún no hay comandos.'; ver pista 'Pulsa a para guardar uno.'
k a; ver 'pide comando' 'Comando:'; lit 'echo "zeta" \ 😀'; k Enter; ver 'pide nombre' 'Nombre:'; ver 'propone el comando' 'echo "zeta"'
k C-u; lit 'Zeta ñ'; k Enter; ver guardado Guardado.; ver 'sale en la lista' 'Zeta ñ'
es 'formato exacto' "$(<$C)" $'[\n  {\n    "nombre": "Zeta ñ",\n    "comando": "echo \\"zeta\\" \\\\ 😀"\n  }\n]'
es 'sin salto final' "$(tail -c1 $C)" ']'
es 'permisos 600' "$(stat -f %Lp $C)" 600
k a; ver pide 'Comando:'; lit '  ls  '; k Enter; ver nombre 'Nombre:'; k C-u; k Enter; ver 'nombre vacío usa el comando' Guardado.
previo es 'nombre propuesto sin espacios' "$(grep -c '"nombre": "ls"' $C)" 1
es 'orden alfabético y recortado' "$(grep -E 'nombre|comando' $C | sed 's/^ *//; s/"  ls  "/"ls"/')" $'"nombre": "ls",\n"comando": "ls"\n"nombre": "Zeta ñ",\n"comando": "echo \\"zeta\\" \\\\ 😀"'
antes=$(<$C)
k a; ver pide 'Comando:'; lit abc; k Escape; ver 'Esc cancela' Cancelado.; k a; ver pide 'Comando:'; k Enter; ver 'vacío cancela' Cancelado.
k a; ver pide 'Comando:'; lit abc; k Enter; ver nombre 'Nombre:'; k Escape; ver 'Esc en el nombre cancela' Cancelado.; es 'archivo igual' "$(<$C)" "$antes"
# edición de la línea
k a; ver pide 'Comando:'; lit 'xbñ😀d'; k Left; k BSpace; lit 'c'; k C-a; k DC; lit 'a'; k Home; k Right; k Right; lit '-'; k End; lit 'e'; k C-e; lit 'f'; k BSpace; k Enter
ver nombre 'Nombre:'; k C-u; lit 'edicion'; k Enter; ver guardado Guardado.
grep -q '"comando": "ab-ñcde"' $C && bien 'edición de la línea' || mal 'edición de la línea' "$(<$C)"
largo=${(l:90::0123456789:)}; k a; ver pide 'Comando:'; lit $largo; ver 'línea larga se desplaza' 789; k Enter; ver nombre 'Nombre:'; k C-u; lit largo; k Enter; ver guardado Guardado.
grep -q "\"$largo\"" $C && bien 'línea larga entera' || mal 'línea larga entera' "$(<$C)"
# editar y borrar
elegir edicion; k e; ver 'edita el comando' 'ab-ñcde'; k C-u; lit 'nuevo q 1'; k Enter; ver 'edita el nombre' Nombre:; k Enter; ver guardado Guardado.
grep -q '"comando": "nuevo q 1"' $C && bien editado || mal editado "$(<$C)"
elegir largo; k x; ver 'pregunta' '¿Borrar «largo»?'; k n; no_ver 'n no borra' '¿Borrar'; grep -q largo $C && bien 'sigue' || mal sigue
elegir largo; k x; ver pregunta '¿Borrar'; k Enter; ver 'Intro no borra' '¿Borrar'; k s; ver borrado Borrado.; grep -q largo $C && mal borrado || bien borrado
# otro panel guarda a la vez
print '[{"nombre":"edicion","comando":"nuevo q 1"},{"nombre":"otro panel","comando":"echo otro"}]' > $C
k a; ver pide 'Comando:'; lit 'echo mio'; k Enter; ver nombre 'Nombre:'; k Enter; ver guardado Guardado.
grep -q 'otro panel' $C && grep -q 'echo mio' $C && bien 'no pisa lo de otro panel' || mal 'no pisa lo de otro panel' "$(<$C)"
# buscar
k /; ver buscar 'Buscar (vacío = todo):'; lit 'OTRO'; k Enter; ver filtro 'Buscando: OTRO'; ver encuentra 'otro panel'; no_ver 'esconde el resto' 'echo mio'
k Enter; ver_linea 'usa el elegido del filtro' '$ echo otro'; kd C-c; libre
k /; ver buscar Buscar; lit zzz; k Enter; ver 'sin resultados' 'Nada por aquí.'
k /; ver buscar Buscar; k C-u; k Enter; ver 'vacío muestra todo' 'echo mio'
# dañado
for malo in '{mal' '{"nombre":1}' '["a"]' '[{"nombre":"x"}]' 'null' $'[{"nombre":"\xff","comando":"b"}]' ''; do
  print -rn -- "$malo" > $C; k r; ver "avisa: ${(V)malo}" 'comandos.json no se puede leer'
  es 'mirar no lo cambia' "$(<$C)" "$malo"
done
print -rn -- '{mal' > $C; k r; k a; ver pide 'Comando:'; lit 'echo salvado'; k Enter; ver nombre Nombre:; k Enter; ver guardado Guardado.
copias=($CONF/comandos.json.ilegible-<->-<->(N)); es 'aparta el dañado' "${#copias} $(cat $copias)" '1 {mal'
es 'sin temporales' "$(print -rl -- $CONF/.comandos-*(N))" ''
print '[{"nombre":5,"comando":true}]' > $C; k r; ver 'valores que no son texto' 5
print -r '[{"nombre":"A\u0301 x","comando":"\ud83d\ude00 y","sobra":[1]}]' > $C; k r; ver 'escapes \u y campos de más' '😀 y'
chmod 500 $CONF; k a; ver pide 'Comando:'; lit 'z'; k Enter; ver nombre Nombre:; k Enter; ver 'sin permiso para guardar' 'No se guardó'; chmod 700 $CONF
fin
