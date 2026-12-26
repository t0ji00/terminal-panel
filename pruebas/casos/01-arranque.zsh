source ${0:A:h}/../base.zsh
mkdir -p $W/{beta,Alfa,.oculta}; print x > $W/zeta.txt; print x > $W/Archivo.txt; print x > $W/.secreto
es 'sin tmux explica cómo abrirlo' "$($ENTORNO ${=ORDEN#exec } 2>&1; print $?)" $'Abre el panel con el comando: panel\n1'
abrir
ver 'pestañas' '1Carp 2Cmds 3Mód 4Git 5Más 6Micro'
ver 'título' Carpetas
ver 'ruta con ~' '~/trabajo'
ver 'ayuda' '1-6 sección  F1 shell  q cerrar'
es 'carpetas primero, luego archivos, sin mayúsculas' "$(pantalla | sed -n '4,8p' | sed 's/ *$//')" $'..\nAlfa/\nbeta/\nArchivo.txt\nzeta.txt'
no_ver 'ocultos fuera' .secreto
k .; ver 'punto muestra ocultos' .secreto; ver 'carpeta oculta' .oculta/
k .; no_ver 'punto los quita' .secreto
for par in '2 Comandos' '4 Git' '5 Accesos' '1 Carpetas'; do k ${par% *}; ver "tecla ${par% *}" ${par#* }; done
k Tab; ver 'Tab avanza' Comandos
k BTab; ver 'Mayús+Tab retrocede' Carpetas
k BTab; ver 'Mayús+Tab da la vuelta' Microsoft
k Tab; ver 'Tab da la vuelta' Carpetas
F send-keys -t f F1; sleep .2; es 'F1 pasa al panel' "$(I display-message -p '#{pane_id}')" $P
F send-keys -t f F1; sleep .2; es 'F1 vuelve a la shell' "$(I display-message -p '#{pane_id}')" $D
k q; cumple 'q cierra solo el panel' eval '[[ $(I list-panes | wc -l) -eq 1 ]]'
cumple 'la shell sigue' _carpeta $W
fin
