source ${0:A:h}/../base.zsh
cd $W
print hola > normal.txt; print hola > orden.command; print hola > GRITO.COMMAND; print '#!/bin/sh' > guion; print hola > permiso; chmod +x permiso
print -n '\xcf\xfa\xed\xfe0000' > macho; print -n 'book\0\0\0\0mark\0\0' > aliasx; print x > enlaceweb.webloc; print x > guionpy.py
print '#!/bin/sh' > disfraz.txt; mkfifo tubo; print x > cerrado; chmod 000 cerrado; : > vacio
ln -s orden.command foto.jpg; ln -s normal.txt enlace.txt; ln -s nada roto; ln -s orden.command cadena1; ln -s cadena1 cadena2
mkdir -p App.app/Contents; ln -s App.app programa; print x > cambia.command; print x > cambia.txt; ln -s normal.txt salto.command
abrir 120 50
pedir_abrir() { elegir "$1"; k Enter; ver "menú de $1" 'Abrir con su app'; k a }
sin_aviso() { olvidar open; pedir_abrir "$1"; ver "$1 se abre" Abierto.; ver_registro "$1: ruta real" open "$2" }
con_aviso() {  # nombre, motivo, destino
  olvidar open; pedir_abrir "$1"; ver "$1 avisa" "$2"; ver "$1 dice el destino" "$(basename $3)"
  k Enter; ver "$1: Intro no abre" 'No se abrió.'; es "$1 sin abrir" "$(registro open)" ''
  pedir_abrir "$1"; ver "$1 avisa otra vez" "$2"; k Escape; ver "$1: Esc no abre" 'No se abrió.'; es "$1 sin abrir (Esc)" "$(registro open)" ''
  pedir_abrir "$1"; ver "$1 avisa de nuevo" "$2"; k s; ver "$1: s abre" Abierto.; ver_registro "$1: abre el destino" open "$3"
}
nunca() { olvidar open; pedir_abrir "$1"; ver "$1 no se abre" "$2"; es "$1: sin open" "$(registro open)" '' }
sin_aviso normal.txt $W/normal.txt
sin_aviso enlace.txt $W/normal.txt
sin_aviso vacio $W/vacio
con_aviso orden.command 'Este tipo puede ejecutar algo.' $W/orden.command
con_aviso GRITO.COMMAND 'Este tipo puede ejecutar algo.' $W/GRITO.COMMAND
con_aviso guion 'Es un script ejecutable.' $W/guion
con_aviso disfraz.txt 'Es un script ejecutable.' $W/disfraz.txt
con_aviso permiso 'Tiene permiso de ejecución.' $W/permiso
con_aviso macho 'Es un programa.' $W/macho
con_aviso aliasx 'Es un alias: no sé a qué' $W/aliasx
con_aviso enlaceweb.webloc 'Este tipo puede ejecutar algo.' $W/enlaceweb.webloc
con_aviso guionpy.py 'Este tipo puede ejecutar algo.' $W/guionpy.py
con_aviso foto.jpg 'Este tipo puede ejecutar algo.' $W/orden.command
con_aviso cadena2 'Este tipo puede ejecutar algo.' $W/orden.command
con_aviso salto.command 'Este tipo puede ejecutar algo.' $W/normal.txt
nunca roto 'Enlace roto: no lo abrí.'
nunca tubo 'Archivo especial: no lo abrí.'
nunca cerrado 'No se puede leer: no lo abrí.'
olvidar open; pedir_abrir cambia.command; ver 'pregunta' 'Abrir igualmente'; print otro >> cambia.command; k s
ver 'si cambia durante la pregunta no se abre' 'Ha cambiado: no lo abrí.'; es 'sin open' "$(registro open)" ''
olvidar open; elegir cambia.txt; k Enter; ver menú 'Abrir con su app'; rm cambia.txt; k a; ver 'si desaparece' 'Ya no existe.'
es 'sin open' "$(registro open)" ''
simular open <<<'print -u2 "No hay app para eso"; exit 1'
pedir_abrir normal.txt; ver 'muestra el error de open' 'No hay app para eso'
# Finder: una carpeta se abre, un paquete solo se señala
simular open </dev/null; olvidar open
k 5; elegir 'Abrir la carpeta en Finder'; k Enter; ver Finder 'Abierta en Finder.'; ver_registro 'carpeta normal' open $W
olvidar open; litd 'cd App.app'; kd Enter; libre; k Enter; ver_registro 'un paquete solo se señala' open "-R $W/App.app"
fin
