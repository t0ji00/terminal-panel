source ${0:A:h}/../base.zsh
mkdir $W/{aa,bb,cc}; for i in {10..70}; do print x > $W/f$i.txt; done
simular brew <<<'print "uno 1\ndos 2"'
abrir
raton 0 6 0; ver 'clic en la pestaña' Comandos; raton 0 1 0; ver 'clic en la primera' Carpetas
raton 0 3 5; sleep .2; cumple 'un clic solo elige' _carpeta $W; I select-pane -t $P; raton 0 3 5; cumple 'el segundo clic usa' _carpeta $W/bb; libre
k Enter; cumple vuelve _carpeta $W; libre
elegir f10.txt; k Enter; ver menú 'Abrir con su app'; f=$(pantalla | grep -n 'Cancelar' | cut -d: -f1); raton 0 2 $(( f - 1 )); no_ver 'clic en una opción' Cancelar
k 1; k s; k Home; k Down; for i in {1..25}; do raton 65 3 10; done; previo ver 'la rueda baja hasta el final' f70.txt 1
k End; ver 'final' f70.txt; for i in {1..25}; do raton 64 3 10; done; ver 'la rueda sube hasta el principio' aa/
k Home; ver Inicio '..'; k End; ver Fin f70.txt; k PageUp; k PageUp; k PageUp; ver 'RePág' aa/; k NPage; k NPage; no_ver 'AvPág' aa/
k 3; ver módulos 'dos'; f=$(fila ' uno'); raton 0 3 $f; raton 0 3 $f; sleep .2; ver_linea 'en Módulos los clics no escriben' '$'
fin
