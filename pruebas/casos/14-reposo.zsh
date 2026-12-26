source ${0:A:h}/../base.zsh
mkdir -p $H/.local/share/powershell/Modules/Az/1.0
abrir; pid=$(I display-message -p -t $P '#{pane_pid}')
for s in 1 6; do
  k $s; sleep 2; a=$(ps -o cputime= -p $pid); sleep 6; es "sección $s: 6 s sin CPU" "$(ps -o cputime= -p $pid)" "$a"
done
fin
