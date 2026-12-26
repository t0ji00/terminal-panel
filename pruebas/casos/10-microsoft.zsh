source ${0:A:h}/../base.zsh
M=$H/.local/share/powershell/Modules
mod() { mkdir -p $M/$1/$2; print -r -- "@{ ModuleVersion = '$2'
CompanyName = '$3'
Author = '$4'
$5 }" > $M/$1/$2/$1.psd1 }
mkdir -p $T/ps; print -r '#include <stdio.h>
int main(void){char b[999]; do {printf("PS /x> "); fflush(stdout);} while (fgets(b,999,stdin)); return 0;}' | clang -x c - -o $T/ps/pwsh; ln -s $T/ps/pwsh $T/bin/pwsh
print '{"x":{"Microsoft.PowerShell.SDK": "7.9.1"}}' > $T/ps/pwsh.deps.json
mkdir -p $T/net/sdk/{9.0.100,10.0.2}; print '#!/bin/sh' > $T/net/dotnet; chmod +x $T/net/dotnet; ln -s $T/net/dotnet $T/bin/dotnet
mkdir -p $T/m3/bin; print '{"version": "11.2.0"}' > $T/m3/package.json; print '#!/bin/sh' > $T/m3/bin/m365; chmod +x $T/m3/bin/m365; ln -s $T/m3/bin/m365 $T/bin/m365
mkdir -p $T/Cellar/azure-cli/2.80.0/bin; print '#!/bin/sh' > $T/Cellar/azure-cli/2.80.0/bin/az; chmod +x $T/Cellar/azure-cli/2.80.0/bin/az; ln -s $T/Cellar/azure-cli/2.80.0/bin/az $T/bin/az
print '#!/bin/sh' > $T/bin/azd; chmod +x $T/bin/azd
mod Microsoft.Graph 2.9.0 'Microsoft Corporation' x; mod Microsoft.Graph 2.10.0 'Microsoft Corporation' x
mod Microsoft.Graph.Users 2.10.0 Microsoft x; mod Pester 5.5.0 Autor Persona; mod MicrosoftTeams 6.0 Microsoft x; mod Utilidad 1.0.0 'Microsoft Corp' x
mod ExchangeOnlineManagement 3.7.0 Microsoft x "PrivateData = @{ PSData = @{
Prerelease = '-Preview1'
} }"
mkdir $M/Plano; print "@{\n 'ModuleVersion' = \"4.2\"\n}" > $M/Plano/plano.PSD1; mkdir $M/UnaLinea; print "@{ ModuleVersion = '3.3'; Author = 'x' }" > $M/UnaLinea/UnaLinea.psd1; mkdir $M/SoloPsm; : > $M/SoloPsm/SoloPsm.psm1; mkdir $M/NoEsModulo; print x > $M/NoEsModulo/LEEME
mkdir -p $M/Utf16/1.5.0; { printf '\xff\xfe'; print "@{ ModuleVersion = '1.5.0'\nCompanyName = 'Microsoft Ñ' }" | iconv -f UTF-8 -t UTF-16LE } > $M/Utf16/1.5.0/Utf16.psd1
mkdir -p $M/Bom/2.5; printf '\xef\xbb\xbfModuleVersion = "2.5"\nAuthor = "Microsoft"\n' > $M/Bom/2.5/Bom.psd1
mkdir -p "$M/Mal'nombre"; print "ModuleVersion = '1.0'" > "$M/Mal'nombre/Mal'nombre.psd1"
mkdir -p $M/Invalido/1.0; printf "ModuleVersion = '1.0'\nAuthor = '\xff\xfa'\n" > $M/Invalido/1.0/Invalido.psd1
mkfifo $M/tubo.psd1; mkdir $M/ConTubo; mkfifo $M/ConTubo/ConTubo.psd1
abrir 120 50; k 6; ver abrir 'Abrir PowerShell'
_par() { pantalla | grep -E "^ *$1 .* $2 *\$" >/dev/null }
par() { cumple "$1 $2" _par "$1" "$2" }
par pwsh 7.9.1; par dotnet 10.0.2; par m365 11.2.0; par az 2.80.0; par azd instalado
ver graph '▸ Graph (2)'; par '▸ Graph \(2\)' 2.10.0; par '▸ Exchange \(1\)' 3.7.0-Preview1; ver teams '▸ Teams (1)'; ver 'otros de MS' 'Otros de Microsoft (3)'; ver 'otros autores' 'De otros autores (7)'
elegir '▸ Graph'; k Enter; ver abierta '▾ Graph (2)'; par Microsoft.Graph '2.10.0 \+1'; ver 'nombre corto' '  Users'
elegir '  Microsoft.Graph'; ver 'nombre completo arriba' Microsoft.Graph
k Enter; ver menú 'Ver sus comandos'; k v; ver versiones 'Versiones instaladas:'; ver lista '2.10.0, 2.9.0'
k Enter; ver menú Importar; k i; ver aviso 'Carga todo: tardará.'; ver_linea importar "\$ pwsh -NoProfile -NoLogo -NoExit -Command 'Import-Module Microsoft.Graph'"; kd C-c; libre
k Enter; ver menú Importar; k c; ver aviso 'Escrito.'; ver_linea 'comandos del conjunto' "\$ pwsh -NoProfile -Command 'Get-Command -Module Microsoft.Graph.*'"; kd C-c; libre
elegir '  Users'; k Enter; ver menú Importar; k c; ver_linea 'comandos del módulo' "\$ pwsh -NoProfile -Command 'Get-Command -Module Microsoft.Graph.Users'"; kd C-c; libre
elegir '▾ Graph'; k Enter; ver cerrada '▸ Graph'
elegir ' dotnet'; k Enter; ver_linea herramienta '$ dotnet --help'; kd C-c; libre
k /; ver buscar Buscar; lit "mal'"; k Enter; ver encuentra "Mal'nombre"; elegir "  Mal'nombre"; k Enter; ver menú 'Ver versiones'; no_ver 'nombre raro no se puede importar' Importar; k n
k /; ver buscar Buscar; k C-u; k Enter; ver todo Herramientas
elegir '▸ De otros'; k Enter; ver plano Plano; par Plano 4.2; previo par UnaLinea 3.3; par SoloPsm '¿\?'; ver tubo ConTubo; no_ver 'carpeta cualquiera' NoEsModulo; k Enter; ver cerrada '▸ De otros'
elegir '▸ Otros de M'; k Enter; par Utf16 1.5.0; par Bom 2.5
# avisos del sistema, sin tocar nada
mod Az.Accounts 5.0.0 Microsoft x; ver 'aparece un módulo nuevo solo' '▸ Azure (Az) (1)' 6
mod Az.Accounts 5.1.0 Microsoft x; cumple 'versión nueva' _par '▸ Azure \(Az\) \(1\)' 5.1.0
rm -r $M/Az.Accounts; no_ver 'desaparece' 'Azure (Az)'; esperar 6 _no_en pantalla 'Azure (Az)' && bien 'desaparece solo' || mal 'desaparece solo'
# pwsh a la derecha
litd $T/bin/pwsh; kd Enter; esperar 5 _en derecha 'PS /x>'
elegir 'Abrir PowerShell'; k Enter; ver 'ya abierto' 'Ya está abierto a la derecha.'
elegir '▸ Teams'; k Enter; ver abierta '▾ Teams'; elegir '  MicrosoftTeams'; k Enter; ver menú Importar; k i; ver aviso Escrito.; ver_linea 'directa en pwsh' 'PS /x> Import-Module MicrosoftTeams'
k Enter; ver menú Importar; k i; ver 'a medias no escribe' 'pwsh está ocupado o a medias.'; ver_linea 'queda igual' 'PS /x> Import-Module MicrosoftTeams'
fin
