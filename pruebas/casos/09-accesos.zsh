source ${0:A:h}/../base.zsh
simular claude <<<'print CLAUDE-FALSO'
simular pmset <<<$'print "Now drawing from \'Battery Power\'\n -InternalBattery-0 (id=1)\t83%; discharging; 4:10 remaining present: true"'
simular memory_pressure <<<'print "System-wide memory free percentage: 61%"'
abrir; k 5; ver accesos 'Disco, batería y memoria'
elegir 'Disco,'; k Enter; ver batería 'Batería: 83 %, en uso'; ver memoria 'Memoria: 61 % disponible'; ver disco 'GB libres de'
elegir 'Fondo: países'; k Enter; ver fondo 'Fondo cambiado.'; ver_registro 'grupo pedido' fondo paises
elegir 'Fondo: universo'; k Enter; ver 'fondo que falla' 'Fondo roto'
elegir 'Abrir Claude'; k Enter; esperar 5 _en derecha CLAUDE-FALSO && bien 'claude se ejecuta' || mal claude "$(derecha)"
es 'foco en la shell' "$(I display-message -p '#{pane_id}')" $D
simular pmset <<<'print nada'; simular memory_pressure <<<'exit 1'
elegir 'Disco,'; k Enter; ver 'sin batería' 'Batería: sin datos'; ver 'sin memoria' 'Memoria: sin datos'
fin
