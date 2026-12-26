source ${0:A:h}/../base.zsh
simular brew <<'X'
[[ "$HOMEBREW_NO_AUTO_UPDATE" == 1 ]] || { print -u2 'se iba a actualizar'; exit 1 }
sleep .6
case $2 in --formula) print 'zlib 1.3\nAda 2.0 2.1\nsola' ;; --cask) print -u2 'aviso\nError: brew roto'; exit 1 ;; esac
X
simular npm <<'X'
print '{"dependencies":{"npm":{"version":"11.0.0"},"@scope/cosa":{"version":"2.0"},"rara":{}}}'
X
simular pip3 <<'X'
print 'no es json'; print -u2 'pip averiado'; exit 1
X
abrir; k 3; ver cargando Cargando…; k 2; ver 'no bloquea' 'Comandos'; k 3
ver fórmulas 'Homebrew: fórmulas (3)'; ver 'versión a la derecha' '2.0 2.1'; ver 'error de casks' 'Error: brew roto'; ver npm 'npm global (3)'; ver paquete '@scope/cosa'; ver pip 'pip (pip3) (0)'; ver 'error de pip' 'pip averiado'
es 'orden sin mayúsculas' "$(pantalla | sed -n '5,7p' | awk '{print $1}' | xargs)" 'Ada sola zlib'
k /; ver buscar Buscar; lit ADA; k Enter; ver filtra 'fórmulas (1)'; no_ver 'esconde' zlib
k /; ver buscar Buscar; k C-u; k Enter; ver todo zlib
olvidar brew; k r; ver recarga Cargando…; ver vuelve zlib; es 'solo consulta' "$(registro brew)" $'list --formula --versions\nlist --cask --versions'
rm $T/bin/npm; simular pip3 <<<'print "[{\"name\":\"Uno\",\"version\":\"1\"}]"'; k r; ver recarga Cargando…; ver 'pip bien' 'pip (pip3) (1)'
# aunque haya un npm real en otro sitio, aquí no está en el PATH
ver 'npm que falta' 'no está instalado'
fin
