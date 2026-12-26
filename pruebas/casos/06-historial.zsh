source ${0:A:h}/../base.zsh
Z=$H/.zsh_history
abrir; k 2; k h; ver 'sin historial' 'El historial está vacío.'
probar() { printf "$2" > $Z; k h; ver "$1" "$3"; k Escape; ver cancela Cancelado. }
probar simple 'echo primero\necho segundo\n' 'echo segundo'
probar 'con fecha' ': 1700000000:0;echo fechado; ls\n' 'echo fechado; ls'
probar 'salta panel y exit' 'echo bueno\npanel\n: 1700000000:0;exit\n\n' 'echo bueno'
probar 'varias líneas' 'uno \\\ndos\n' 'uno  dos'
probar 'metacodificado (ñ y emoji)' "$(print -n 'echo ñ 😀 fin' | perl -pe 's/([\x83-\xa2])/"\x83".chr(ord($1)^32)/ge')\n" 'echo ñ 😀 fin'
probar 'bytes inválidos' 'echo \377 raro\n' 'raro'
{ for i in {1..9000}; do print "echo relleno $i"; done; print 'echo el-ultimo' } > $Z; k h; ver 'historial grande' el-ultimo; k Escape
printf 'panel\nexit\n' > $Z; k h; ver 'solo panel y exit' 'El historial está vacío.'
fin
