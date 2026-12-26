source ${0:A:h}/../base.zsh
an() { I display-message -p -t $P '#{pane_width}' }
_an() { [[ $(an) == $1 ]] }
for n in "${(l:60::x:)}" "日本語のとても長いフォルダの名前です、はい" "😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀" $'e\u0301e\u0301 combinado'; do mkdir -p "$W/$n"; done
abrir 120 40; cumple 'ancho 34' _an 34; ver recorte …; ver combinado combinado
sin_salirse() { I capture-pane -p -t $P | perl -CS -Mutf8 -ne 'BEGIN{$m=0} chomp; s/\p{Mn}//g; $n=0; $n += /[\x{1100}-\x{115f}\x{2e80}-\x{a4cf}\x{ac00}-\x{d7a3}\x{f900}-\x{faff}\x{fe30}-\x{fe6f}\x{ff00}-\x{ff60}\x{1f300}-\x{1faff}]/ ? 2 : 1 for split //; $m=$n if $n>$m; END{print $m}' }
(( $(sin_salirse) <= $(an) - 1 )) && bien 'nada se sale' || mal 'nada se sale' "$(sin_salirse) de $(an)"
F resize-window -t f -x 60 -y 40; cumple 'ventana estrecha: 2/5' _an 24; ver 'pestañas cortas' '1 2 3 4 5 6'; F resize-window -t f -x 120 -y 40; cumple 'vuelve a su ancho' _an 34
I resize-pane -t $P -x 50; cumple 'tu ancho' _an 50; sleep .3; F resize-window -t f -x 60 -y 40; cumple encoge _an 24; F resize-window -t f -x 140 -y 40; cumple 'recuerda tu ancho' _an 50
F resize-window -t f -x 40 -y 40; cumple mínimo _an 18; ver 'sigue dibujando' '1 2 3 4 5 6'
F resize-window -t f -x 120 -y 8; ver 'demasiado baja' 'Agranda la'; k 2; k Down; k Enter; F resize-window -t f -x 120 -y 40; ver 'se recupera' Comandos
F resize-window -t f -x 120 -y 12; ver 'baja pero útil' 'q cerrar'; F resize-window -t f -x 120 -y 40
k 1; k 2; k a; ver pide Comando:; lit 'algo escrito'; F resize-window -t f -x 100 -y 30; sleep .3; ver 'el diálogo aguanta el cambio' 'algo escrito'; k Escape; ver cancela Cancelado.
print x > "$W/"$'\u200bcero'$'\u202egro'; k 1; ver 'caracteres invisibles se ven como ?' '?cero?gro'
fin
